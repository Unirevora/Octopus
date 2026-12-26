//! Bounded latest-frame queue, ANSI writer and throughput counters.
use super::*;

struct OutputState {
    pending: Option<FrameSnapshot>,
    recycle: Vec<Canvas>,
    closing: bool,
    counters: OutputCounters,
}

struct FrameSnapshot {
    canvas: Canvas,
    clear: bool,
}

#[derive(Clone, Default)]
pub(super) struct OutputCounters {
    pub(super) submitted_frames: u64,
    pub(super) overwritten_frames: u64,
    pub(super) encoded_frames: u64,
    pub(super) full_frames: u64,
    pub(super) diff_frames: u64,
    pub(super) unchanged_frames: u64,
    pub(super) sgr_bytes: u64,
    pub(super) cursor_bytes: u64,
    pub(super) glyph_bytes: u64,
    pub(super) changed_cells: u64,
    pub(super) visible_cells: u64,
    pub(super) diff_estimates: u64,
    pub(super) full_estimate_bytes: u64,
    pub(super) diff_estimate_bytes: u64,
    pub(super) written_frames: u64,
    pub(super) written_bytes: u64,
    pub(super) encode_ns: u64,
    pub(super) max_encode_ns: u64,
    pub(super) write_ns: u64,
    pub(super) max_write_ns: u64,
}

pub(super) struct TerminalOutput {
    shared: Arc<(Mutex<OutputState>, Condvar)>,
    worker: Option<JoinHandle<io::Result<()>>>,
}

impl TerminalOutput {
    pub(super) fn new() -> io::Result<Self> {
        let shared = Arc::new((
            Mutex::new(OutputState {
                pending: None,
                recycle: Vec::new(),
                closing: false,
                counters: OutputCounters::default(),
            }),
            Condvar::new(),
        ));
        let worker_shared = Arc::clone(&shared);
        let worker = thread::Builder::new()
            .name("octopus-terminal".to_string())
            .spawn(move || {
                #[cfg(target_os = "windows")]
                boost_terminal_writer_priority();
                terminal_writer_main(worker_shared)
            })?;
        Ok(Self {
            shared,
            worker: Some(worker),
        })
    }

    pub(super) fn submit_canvas(&self, canvas: &mut Canvas, clear_before: bool) {
        let (lock, ready) = &*self.shared;
        let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
        state.enqueue(canvas, clear_before);
        ready.notify_one();
    }

    pub(super) fn finish(mut self) -> io::Result<OutputCounters> {
        {
            let (lock, ready) = &*self.shared;
            let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
            state.closing = true;
            ready.notify_one();
        }
        self.join()?;
        let (lock, _) = &*self.shared;
        Ok(lock
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .counters
            .clone())
    }

    fn join(&mut self) -> io::Result<()> {
        let Some(worker) = self.worker.take() else {
            return Ok(());
        };
        match worker.join() {
            Ok(result) => result,
            Err(_) => Err(io::Error::other("terminal writer thread panicked")),
        }
    }
}

impl Drop for TerminalOutput {
    fn drop(&mut self) {
        if self.worker.is_none() {
            return;
        }
        {
            let (lock, ready) = &*self.shared;
            let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
            state.closing = true;
            ready.notify_one();
        }
        let _ = self.join();
    }
}

#[cfg(target_os = "windows")]
fn boost_terminal_writer_priority() {
    use std::ffi::c_void;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentThread() -> *mut c_void;
        fn SetThreadPriority(thread: *mut c_void, priority: i32) -> i32;
    }
    const THREAD_PRIORITY_HIGHEST: i32 = 2;
    unsafe {
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
    }
}

fn terminal_writer_main(shared: Arc<(Mutex<OutputState>, Condvar)>) -> io::Result<()> {
    let (lock, ready) = &*shared;
    let mut encoder = FrameEncoder::new();
    let mut encoded = Vec::new();
    let mut terminal = TerminalWriter::new()?;
    loop {
        let snapshot = {
            let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if let Some(snapshot) = state.pending.take() {
                    break snapshot;
                }
                if state.closing {
                    return Ok(());
                }
                state = ready.wait(state).unwrap_or_else(|e| e.into_inner());
            }
        };
        let encode_started = Instant::now();
        let report = encoder.encode(&snapshot.canvas, snapshot.clear, &mut encoded);
        let encode_elapsed = encode_started.elapsed();
        let write_started = Instant::now();
        let write_result = if report.bytes > 0 {
            terminal.write(&encoded)
        } else {
            Ok(())
        };
        let write_elapsed = write_started.elapsed();
        {
            let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
            state.counters.encoded_frames += 1;
            match report.kind {
                FrameKind::Full => state.counters.full_frames += 1,
                FrameKind::Diff => state.counters.diff_frames += 1,
                FrameKind::Unchanged => state.counters.unchanged_frames += 1,
            }
            let encode_ns = encode_elapsed.as_nanos() as u64;
            state.counters.encode_ns += encode_ns;
            state.counters.max_encode_ns = state.counters.max_encode_ns.max(encode_ns);
            state.counters.changed_cells += report.changed_cells as u64;
            state.counters.visible_cells += report.visible_cells as u64;
            state.counters.sgr_bytes += report.sgr_bytes as u64;
            state.counters.cursor_bytes += report.cursor_bytes as u64;
            state.counters.glyph_bytes += report.glyph_bytes as u64;
            if report.full_cost != usize::MAX {
                state.counters.full_estimate_bytes += report.full_cost as u64;
            }
            if report.diff_cost != usize::MAX {
                state.counters.diff_estimates += 1;
                state.counters.diff_estimate_bytes += report.diff_cost as u64;
            }
            if write_result.is_ok() && report.bytes > 0 {
                state.counters.written_frames += 1;
                state.counters.written_bytes += report.bytes as u64;
                let write_ns = write_elapsed.as_nanos() as u64;
                state.counters.write_ns += write_ns;
                state.counters.max_write_ns = state.counters.max_write_ns.max(write_ns);
            }
            if state.recycle.len() < 4 {
                state.recycle.push(snapshot.canvas);
            }
        }
        write_result?;
    }
}

#[cfg(target_os = "windows")]
struct TerminalWriter {
    handle: *mut std::ffi::c_void,
    direct: bool,
}

#[cfg(target_os = "windows")]
impl TerminalWriter {
    fn new() -> io::Result<Self> {
        use std::ffi::c_void;
        #[link(name = "kernel32")]
        extern "system" {
            fn GetStdHandle(std_handle: u32) -> *mut c_void;
            fn GetConsoleMode(handle: *mut c_void, mode: *mut u32) -> i32;
            fn SetConsoleMode(handle: *mut c_void, mode: u32) -> i32;
            fn GetConsoleOutputCP() -> u32;
        }
        const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
        const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x0004;
        let handle = unsafe { GetStdHandle(STD_OUTPUT_HANDLE) };
        if handle.is_null() || handle as isize == -1 {
            return Err(io::Error::other("无法取得标准输出句柄"));
        }
        let mut mode = 0u32;
        let is_console = unsafe { GetConsoleMode(handle, &mut mode) } != 0;
        if is_console
            && mode & ENABLE_VIRTUAL_TERMINAL_PROCESSING == 0
            && unsafe { SetConsoleMode(handle, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING) } == 0
        {
            return Err(io::Error::last_os_error());
        }
        let direct = is_console && unsafe { GetConsoleOutputCP() } == 65001;
        Ok(Self { handle, direct })
    }

    fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        use std::ffi::c_void;
        #[link(name = "kernel32")]
        extern "system" {
            fn WriteFile(
                handle: *mut c_void,
                buffer: *const u8,
                bytes_to_write: u32,
                bytes_written: *mut u32,
                overlapped: *mut c_void,
            ) -> i32;
        }
        if !self.direct {
            let stdout = io::stdout();
            let mut stdout = stdout.lock();
            stdout.write_all(bytes)?;
            return stdout.flush();
        }
        let mut offset = 0usize;
        while offset < bytes.len() {
            let chunk = (bytes.len() - offset).min(u32::MAX as usize) as u32;
            let mut written = 0u32;
            let ok = unsafe {
                WriteFile(
                    self.handle,
                    bytes.as_ptr().add(offset),
                    chunk,
                    &mut written,
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 {
                return Err(io::Error::last_os_error());
            }
            if written == 0 {
                return Err(io::Error::new(
                    io::ErrorKind::WriteZero,
                    "终端写入返回 0 字节",
                ));
            }
            offset += written as usize;
        }
        Ok(())
    }
}

#[cfg(not(target_os = "windows"))]
struct TerminalWriter;

#[cfg(not(target_os = "windows"))]
impl TerminalWriter {
    fn new() -> io::Result<Self> {
        Ok(Self)
    }

    fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        let stdout = io::stdout();
        let mut stdout = stdout.lock();
        stdout.write_all(bytes)?;
        stdout.flush()
    }
}

impl OutputState {
    /// Give the writer the finished allocation, keeping its previous buffer for
    /// the next frame. A replaced resize frame must still request a clear.
    fn enqueue(&mut self, canvas: &mut Canvas, clear: bool) {
        let mut snapshot = if let Some(pending) = self.pending.take() {
            self.counters.overwritten_frames += 1;
            pending
        } else {
            FrameSnapshot {
                canvas: self.recycle.pop().unwrap_or_else(|| Canvas::new(0, 0)),
                clear: false,
            }
        };
        snapshot.clear |= clear;
        std::mem::swap(&mut snapshot.canvas, canvas);
        self.counters.submitted_frames += 1;
        self.pending = Some(snapshot);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resize_survives_replacing_a_queued_frame_without_copying_cells() {
        let mut state = OutputState {
            pending: None,
            recycle: vec![Canvas::new(80, 24)],
            closing: false,
            counters: OutputCounters::default(),
        };
        let mut canvas = Canvas::new(120, 36);
        let first = canvas.cells.as_ptr();
        state.enqueue(&mut canvas, true);
        assert_eq!(canvas.width, 80);
        let second = canvas.cells.as_ptr();
        state.enqueue(&mut canvas, false);
        assert_eq!(canvas.cells.as_ptr(), first);
        let pending = state.pending.unwrap();
        assert_eq!(pending.canvas.cells.as_ptr(), second);
        assert!(pending.clear);
        assert_eq!(
            (
                state.counters.submitted_frames,
                state.counters.overwritten_frames
            ),
            (2, 1)
        );
    }
}
