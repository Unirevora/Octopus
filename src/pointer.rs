use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};

use crossterm::event::MouseButton;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerEvent {
    Motion { dx: i32, dy: i32 },
    Down(MouseButton),
    Up(MouseButton),
    WheelUp,
    WheelDown,
    Cancel,
}

fn event_queue() -> &'static Mutex<VecDeque<PointerEvent>> {
    static QUEUE: OnceLock<Mutex<VecDeque<PointerEvent>>> = OnceLock::new();
    QUEUE.get_or_init(|| Mutex::new(VecDeque::new()))
}

fn push_event(event: PointerEvent) {
    let Ok(mut queue) = event_queue().lock() else {
        return;
    };
    if let PointerEvent::Motion { dx, dy } = event {
        if let Some(PointerEvent::Motion {
            dx: last_x,
            dy: last_y,
        }) = queue.back_mut()
        {
            *last_x = last_x.saturating_add(dx);
            *last_y = last_y.saturating_add(dy);
            return;
        }
    }
    if queue.len() < 1024 {
        queue.push_back(event);
    }
}

pub fn take_events() -> Vec<PointerEvent> {
    let Ok(mut queue) = event_queue().lock() else {
        return Vec::new();
    };
    queue.drain(..).collect()
}

#[cfg(target_os = "windows")]
mod platform {
    use super::{push_event, PointerEvent};
    use core::ffi::c_void;
    use core::ptr;
    use crossterm::event::MouseButton;
    use std::cell::Cell;
    use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
    use std::thread;
    use std::time::Duration;

    type Hwnd = *mut c_void;
    type Hinstance = *mut c_void;
    type Hicon = *mut c_void;
    type Hcursor = *mut c_void;
    type Hbrush = *mut c_void;
    type Wparam = usize;
    type Lparam = isize;
    type Lresult = isize;
    /// Win32 window procedure signature; `overlay_proc` implements it and
    /// documents the ABI/lifetime invariants required for the callback.
    type WndProc = unsafe extern "system" fn(Hwnd, u32, Wparam, Lparam) -> Lresult;

    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct Msg {
        hwnd: Hwnd,
        message: u32,
        wparam: Wparam,
        lparam: Lparam,
        time: u32,
        pt: Point,
        private: u32,
    }

    #[repr(C)]
    struct WndClassW {
        style: u32,
        wnd_proc: Option<WndProc>,
        class_extra: i32,
        window_extra: i32,
        instance: Hinstance,
        icon: Hicon,
        cursor: Hcursor,
        background: Hbrush,
        menu_name: *const u16,
        class_name: *const u16,
    }

    #[link(name = "user32")]
    extern "system" {
        fn GetForegroundWindow() -> Hwnd;
        fn GetAsyncKeyState(key: i32) -> i16;
        fn GetAncestor(window: Hwnd, flags: u32) -> Hwnd;
        fn GetClientRect(window: Hwnd, rect: *mut Rect) -> i32;
        fn ClientToScreen(window: Hwnd, point: *mut Point) -> i32;
        fn SetCursorPos(x: i32, y: i32) -> i32;
        fn SetCursor(cursor: Hcursor) -> Hcursor;
        fn LoadCursorW(instance: Hinstance, name: *const u16) -> Hcursor;
        fn GetModuleHandleW(name: *const u16) -> Hinstance;
        fn RegisterClassW(class: *const WndClassW) -> u16;
        fn CreateWindowExW(
            ex_style: u32,
            class_name: *const u16,
            window_name: *const u16,
            style: u32,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            parent: Hwnd,
            menu: *mut c_void,
            instance: Hinstance,
            param: *mut c_void,
        ) -> Hwnd;
        fn DefWindowProcW(window: Hwnd, message: u32, wparam: Wparam, lparam: Lparam) -> Lresult;
        fn ShowWindow(window: Hwnd, command: i32) -> i32;
        fn SetWindowPos(
            window: Hwnd,
            after: Hwnd,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            flags: u32,
        ) -> i32;
        fn SetLayeredWindowAttributes(window: Hwnd, key: u32, alpha: u8, flags: u32) -> i32;
        fn SetWindowLongPtrW(window: Hwnd, index: i32, value: isize) -> isize;
        fn IsIconic(window: Hwnd) -> i32;
        fn GetClassNameW(window: Hwnd, class_name: *mut u16, max_count: i32) -> i32;
        fn SetTimer(window: Hwnd, id: usize, elapse: u32, callback: *mut c_void) -> usize;
        fn PostMessageW(window: Hwnd, message: u32, wparam: Wparam, lparam: Lparam) -> i32;
        fn GetMessageW(message: *mut Msg, window: Hwnd, min: u32, max: u32) -> i32;
        fn DispatchMessageW(message: *const Msg) -> Lresult;
        fn SetCapture(window: Hwnd) -> Hwnd;
        fn ReleaseCapture() -> i32;
        fn ShowCursor(show: i32) -> i32;
        fn OpenClipboard(window: Hwnd) -> i32;
        fn CloseClipboard() -> i32;
        fn IsClipboardFormatAvailable(format: u32) -> i32;
        fn GetClipboardData(format: u32) -> *mut c_void;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalLock(handle: *mut c_void) -> *mut c_void;
        fn GlobalUnlock(handle: *mut c_void) -> i32;
    }

    const CF_UNICODETEXT: u32 = 13;
    const WM_SETCURSOR: u32 = 0x0020;
    const WM_MOUSEACTIVATE: u32 = 0x0021;
    const WM_TIMER: u32 = 0x0113;
    const WM_MOUSEMOVE: u32 = 0x0200;
    const WM_LBUTTONDOWN: u32 = 0x0201;
    const WM_LBUTTONUP: u32 = 0x0202;
    const WM_RBUTTONDOWN: u32 = 0x0204;
    const WM_RBUTTONUP: u32 = 0x0205;
    const WM_MBUTTONDOWN: u32 = 0x0207;
    const WM_MBUTTONUP: u32 = 0x0208;
    const WM_MOUSEWHEEL: u32 = 0x020A;
    const WM_APP_SYNC: u32 = 0x8001;
    const MA_NOACTIVATE: Lresult = 3;
    const WS_POPUP: u32 = 0x8000_0000;
    const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
    const WS_EX_LAYERED: u32 = 0x0008_0000;
    const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
    const GWLP_HWNDPARENT: i32 = -8;
    const GA_ROOT: u32 = 2;
    const SW_HIDE: i32 = 0;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const SWP_SHOWWINDOW: u32 = 0x0040;
    const LWA_ALPHA: u32 = 0x2;
    const IDC_ARROW: usize = 32512;
    const HWND_TOP: Hwnd = ptr::null_mut();

    static CAPTURED: AtomicBool = AtomicBool::new(false);
    static OVERLAY: AtomicIsize = AtomicIsize::new(0);
    static VISIBLE: AtomicBool = AtomicBool::new(false);

    thread_local! {
        static LAST_POS: Cell<(i32, i32, bool)> = const { Cell::new((0, 0, false)) };
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn root_window(window: Hwnd) -> Hwnd {
        if window.is_null() {
            return window;
        }
        // SAFETY: `window` is a non-null opaque HWND validated above;
        // GetAncestor only inspects the handle and GA_ROOT is a valid flag.
        unsafe { GetAncestor(window, GA_ROOT) }
    }

    fn is_terminal_window(window: Hwnd) -> bool {
        if window.is_null() {
            return false;
        }
        let mut buffer = [0u16; 96];
        // SAFETY: `window` is a non-null HWND, `buffer` is a valid writable
        // UTF-16 buffer of 96 elements, and Win32 writes at most that many.
        let len = unsafe { GetClassNameW(window, buffer.as_mut_ptr(), buffer.len() as i32) };
        if len <= 0 {
            return false;
        }
        let class_name = String::from_utf16_lossy(&buffer[..len as usize]);
        class_name == "CASCADIA_HOSTING_WINDOW_CLASS" || class_name == "ConsoleWindowClass"
    }

    fn set_overlay_cursor_hidden() {
        // SAFETY: SetCursor is a simple Win32 setter; passing a null HCURSOR
        // is explicitly allowed to hide the cursor until the next set.
        unsafe {
            SetCursor(ptr::null_mut());
        }
    }

    /// # Safety
    ///
    /// `window` must be the live overlay HWND owned by the overlay thread and
    /// `target` must be a valid mutable reference owned by that thread. All
    /// Win32 calls inside run on the UI thread that created the window.
    unsafe fn sync_overlay(window: Hwnd, target: &mut Hwnd) {
        let foreground = root_window(GetForegroundWindow());
        if is_terminal_window(foreground) {
            *target = foreground;
        }
        let active = CAPTURED.load(Ordering::Relaxed)
            && !target.is_null()
            && foreground == *target
            && IsIconic(*target) == 0;
        if !active {
            if VISIBLE.swap(false, Ordering::Relaxed) {
                ReleaseCapture();
                ShowWindow(window, SW_HIDE);
                push_event(PointerEvent::Cancel);
            }
            return;
        }

        let mut rect = Rect {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if GetClientRect(*target, &mut rect) == 0 {
            return;
        }
        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;
        if width < 16 || height < 16 {
            return;
        }
        let mut origin = Point { x: 0, y: 0 };
        if ClientToScreen(*target, &mut origin) == 0 {
            return;
        }

        SetWindowLongPtrW(window, GWLP_HWNDPARENT, *target as isize);
        SetWindowPos(
            window,
            HWND_TOP,
            origin.x,
            origin.y,
            width,
            height,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        VISIBLE.store(true, Ordering::Relaxed);
        let center_x = width / 2;
        let center_y = height / 2;
        let _ = SetCursorPos(origin.x + center_x, origin.y + center_y);
        LAST_POS.with(|last| last.set((center_x, center_y, true)));
        set_overlay_cursor_hidden();
    }

    fn push_mouse_move(x: i32, y: i32) {
        if !CAPTURED.load(Ordering::Relaxed) || !VISIBLE.load(Ordering::Relaxed) {
            return;
        }
        let (last_x, last_y, had_position) = LAST_POS.with(|last| last.replace((x, y, true)));
        if !had_position {
            return;
        }
        let dx = x - last_x;
        let dy = y - last_y;
        if (dx != 0 || dy != 0) && dx.abs() <= 512 && dy.abs() <= 512 {
            push_event(PointerEvent::Motion { dx, dy });
        }
    }

    fn hide_windows_cursor() {
        // SAFETY: ShowCursor only adjusts the calling thread's display counter
        // and the loop is bounded to 32 iterations; no pointers are involved.
        unsafe {
            for _ in 0..32 {
                if ShowCursor(0) < 0 {
                    break;
                }
            }
        }
    }

    fn show_windows_cursor() {
        // SAFETY: ShowCursor only adjusts the calling thread's display counter
        // and the loop is bounded to 32 iterations; no pointers are involved.
        unsafe {
            for _ in 0..32 {
                if ShowCursor(1) >= 0 {
                    break;
                }
            }
        }
    }

    /// # Safety
    ///
    /// Called by Win32 as the registered WNDPROC for the overlay window:
    /// `window` is that live HWND, `message`/`wparam`/`lparam` follow the
    /// documented message ABI, and this function never unwinds across FFI.
    unsafe extern "system" fn overlay_proc(
        window: Hwnd,
        message: u32,
        wparam: Wparam,
        lparam: Lparam,
    ) -> Lresult {
        match message {
            WM_MOUSEACTIVATE => MA_NOACTIVATE,
            WM_SETCURSOR => {
                if CAPTURED.load(Ordering::Relaxed) {
                    set_overlay_cursor_hidden();
                    1
                } else {
                    DefWindowProcW(window, message, wparam, lparam)
                }
            }
            WM_LBUTTONDOWN => {
                SetCapture(window);
                push_event(PointerEvent::Down(MouseButton::Left));
                0
            }
            WM_LBUTTONUP => {
                ReleaseCapture();
                push_event(PointerEvent::Up(MouseButton::Left));
                0
            }
            WM_RBUTTONDOWN => {
                SetCapture(window);
                push_event(PointerEvent::Down(MouseButton::Right));
                0
            }
            WM_RBUTTONUP => {
                ReleaseCapture();
                push_event(PointerEvent::Up(MouseButton::Right));
                0
            }
            WM_MBUTTONDOWN => {
                SetCapture(window);
                push_event(PointerEvent::Down(MouseButton::Middle));
                0
            }
            WM_MBUTTONUP => {
                ReleaseCapture();
                push_event(PointerEvent::Up(MouseButton::Middle));
                0
            }
            WM_MOUSEWHEEL => {
                let delta = ((wparam >> 16) & 0xffff) as i16;
                if delta > 0 {
                    push_event(PointerEvent::WheelUp);
                } else if delta < 0 {
                    push_event(PointerEvent::WheelDown);
                }
                0
            }
            WM_MOUSEMOVE => {
                let x = (lparam & 0xffff) as i16 as i32;
                let y = ((lparam >> 16) & 0xffff) as i16 as i32;
                push_mouse_move(x, y);
                0
            }
            _ => DefWindowProcW(window, message, wparam, lparam),
        }
    }

    fn run_overlay(initial_target: Hwnd) {
        thread::sleep(Duration::from_millis(20));
        // SAFETY: This block runs on the dedicated overlay thread that owns
        // every Win32 object it creates. The wide strings outlive the window
        // registration calls, class/window handles are checked before use,
        // and the message loop only dispatches messages for this window.
        unsafe {
            let instance = GetModuleHandleW(ptr::null());
            let class_name = wide("OctopusPointerCaptureHost");
            let window_name = wide("OCTOPUS Pointer Capture");
            let class = WndClassW {
                style: 0,
                wnd_proc: Some(overlay_proc),
                class_extra: 0,
                window_extra: 0,
                instance,
                icon: ptr::null_mut(),
                cursor: LoadCursorW(ptr::null_mut(), IDC_ARROW as *const u16),
                background: ptr::null_mut(),
                menu_name: ptr::null(),
                class_name: class_name.as_ptr(),
            };
            RegisterClassW(&class);
            let window = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                class_name.as_ptr(),
                window_name.as_ptr(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                ptr::null_mut(),
                ptr::null_mut(),
                instance,
                ptr::null_mut(),
            );
            if window.is_null() {
                return;
            }
            OVERLAY.store(window as isize, Ordering::SeqCst);
            SetLayeredWindowAttributes(window, 0, 1, LWA_ALPHA);

            let mut target = if is_terminal_window(initial_target) {
                initial_target
            } else {
                ptr::null_mut()
            };
            SetTimer(window, 1, 8, ptr::null_mut());
            sync_overlay(window, &mut target);

            let mut message: Msg = std::mem::zeroed();
            while GetMessageW(&mut message, window, 0, 0) > 0 {
                if message.message == WM_APP_SYNC || message.message == WM_TIMER {
                    sync_overlay(window, &mut target);
                    continue;
                }
                DispatchMessageW(&message);
            }
            OVERLAY.store(0, Ordering::SeqCst);
            VISIBLE.store(false, Ordering::Relaxed);
        }
    }

    pub fn start_capture() {
        if cfg!(test) {
            return;
        }
        if OVERLAY.load(Ordering::SeqCst) != 0 {
            return;
        }
        // SAFETY: GetForegroundWindow takes no arguments and returns a
        // nullable HWND, which root_window explicitly tolerates.
        let initial = root_window(unsafe { GetForegroundWindow() }) as isize;
        let _ = thread::Builder::new()
            .name("octopus-pointer".to_string())
            .spawn(move || run_overlay(initial as Hwnd));
    }

    pub fn recenter() -> bool {
        if cfg!(test) {
            return false;
        }
        // SAFETY: All handles are checked for null/negative sizes before use;
        // the Rect/Point structs are valid writable out-parameters and
        // SetCursorPos only takes screen coordinates.
        unsafe {
            let window = GetForegroundWindow();
            if window.is_null() {
                return false;
            }
            let mut rect = Rect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            if GetClientRect(window, &mut rect) == 0 || rect.right <= 0 || rect.bottom <= 0 {
                return false;
            }
            let mut point = Point {
                x: (rect.right - rect.left) / 2,
                y: (rect.bottom - rect.top) / 2,
            };
            if ClientToScreen(window, &mut point) == 0 {
                return false;
            }
            SetCursorPos(point.x, point.y) != 0
        }
    }

    pub fn set_hidden(hidden: bool) {
        if cfg!(test) {
            return;
        }
        CAPTURED.store(hidden, Ordering::SeqCst);
        let window = OVERLAY.load(Ordering::SeqCst) as Hwnd;
        if !window.is_null() {
            // SAFETY: `window` is the overlay HWND published by run_overlay;
            // PostMessageW is thread-safe and merely queues a notification.
            unsafe {
                PostMessageW(window, WM_APP_SYNC, 0, 0);
            }
        } else if hidden {
            hide_windows_cursor();
        } else {
            show_windows_cursor();
        }
    }

    pub fn clipboard_text() -> Option<String> {
        if cfg!(test) {
            return None;
        }
        // SAFETY: Clipboard access is bracketed by OpenClipboard/CloseClipboard
        // on every path. The global handle returned by GetClipboardData is
        // locked for reading, scanned at most 4096 UTF-16 units until NUL, and
        // unlocked before the clipboard is closed; all failures clean up.
        unsafe {
            if IsClipboardFormatAvailable(CF_UNICODETEXT) == 0
                || OpenClipboard(ptr::null_mut()) == 0
            {
                return None;
            }
            let handle = GetClipboardData(CF_UNICODETEXT);
            if handle.is_null() {
                CloseClipboard();
                return None;
            }
            let pointer = GlobalLock(handle) as *const u16;
            if pointer.is_null() {
                CloseClipboard();
                return None;
            }
            let mut units = Vec::new();
            for index in 0..4096usize {
                let unit = *pointer.add(index);
                if unit == 0 {
                    break;
                }
                units.push(unit);
            }
            GlobalUnlock(handle);
            CloseClipboard();
            Some(String::from_utf16_lossy(&units))
        }
    }

    #[allow(dead_code)]
    pub fn shift_down() -> bool {
        if cfg!(test) {
            return false;
        }
        // SAFETY: GetAsyncKeyState is a side-effect-free query for the fixed
        // virtual-key constant 0x10 (VK_SHIFT); no pointers are involved.
        (unsafe { GetAsyncKeyState(0x10) } as u16 & 0x8000) != 0
    }
}

#[cfg(not(target_os = "windows"))]
mod platform {
    pub fn start_capture() {}

    pub fn recenter() -> bool {
        false
    }

    pub fn set_hidden(_hidden: bool) {}

    pub fn clipboard_text() -> Option<String> {
        None
    }
}

pub fn start_capture() {
    platform::start_capture();
}

pub fn recenter() -> bool {
    platform::recenter()
}

pub fn set_hidden(hidden: bool) {
    platform::set_hidden(hidden);
}

pub fn ensure_visible() {
    platform::set_hidden(false);
}

pub fn clipboard_text() -> Option<String> {
    platform::clipboard_text()
}

#[cfg(all(target_os = "windows", not(test)))]
pub fn physical_shift_down() -> Option<bool> {
    Some(platform::shift_down())
}

#[cfg(not(all(target_os = "windows", not(test))))]
pub fn physical_shift_down() -> Option<bool> {
    None
}
