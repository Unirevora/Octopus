#[cfg(target_os = "windows")]
mod platform {
    use core::ffi::c_void;
    use core::ptr;
    use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

    type Hwnd = *mut c_void;
    type Hkl = *mut c_void;

    #[link(name = "user32")]
    extern "system" {
        fn GetForegroundWindow() -> Hwnd;
        fn GetAncestor(window: Hwnd, flags: u32) -> Hwnd;
        fn GetClassNameW(window: Hwnd, class_name: *mut u16, max_count: i32) -> i32;
        fn GetAsyncKeyState(key: i32) -> i16;
        fn GetWindowThreadProcessId(window: Hwnd, process_id: *mut u32) -> u32;
        fn GetKeyboardLayout(thread_id: u32) -> Hkl;
        fn LoadKeyboardLayoutW(layout_id: *const u16, flags: u32) -> Hkl;
        fn IsWindow(window: Hwnd) -> i32;
        fn SendMessageTimeoutW(
            window: Hwnd,
            message: u32,
            wparam: usize,
            lparam: isize,
            flags: u32,
            timeout: u32,
            result: *mut usize,
        ) -> isize;
    }

    #[link(name = "imm32")]
    extern "system" {
        fn ImmGetDefaultIMEWnd(window: Hwnd) -> Hwnd;
    }

    const GA_ROOT: u32 = 2;
    const WM_INPUTLANGCHANGEREQUEST: u32 = 0x0050;
    const WM_IME_CONTROL: u32 = 0x0283;
    const IMC_GETCONVERSIONMODE: usize = 0x0001;
    const IMC_SETCONVERSIONMODE: usize = 0x0002;
    const IMC_SETOPENSTATUS: usize = 0x0006;
    const IME_CMODE_NATIVE: usize = 0x0001;
    const IME_CMODE_NOCONVERSION: usize = 0x0100;
    const SMTO_ABORTIFHUNG: u32 = 0x0002;
    const VK_MENU: i32 = 0x12;

    static ORIGINAL_LAYOUT: AtomicIsize = AtomicIsize::new(0);
    static TERMINAL_WINDOW: AtomicIsize = AtomicIsize::new(0);
    static BLUR_RESTORE_DONE: AtomicBool = AtomicBool::new(false);
    static BLUR_TERMINAL_RESTORED: AtomicBool = AtomicBool::new(false);

    fn window_class(window: Hwnd) -> String {
        if window.is_null() {
            return String::new();
        }
        let mut buffer = [0u16; 96];
        // SAFETY: `window` is a caller-provided HWND (validated non-null),
        // `buffer` is a valid writable UTF-16 buffer of exactly 96 elements
        // and Win32 writes at most `buffer.len()` code units.
        let len = unsafe { GetClassNameW(window, buffer.as_mut_ptr(), buffer.len() as i32) };
        if len <= 0 {
            String::new()
        } else {
            String::from_utf16_lossy(&buffer[..len as usize])
        }
    }

    fn is_terminal_window(window: Hwnd) -> bool {
        let name = window_class(window);
        name == "CASCADIA_HOSTING_WINDOW_CLASS" || name == "ConsoleWindowClass"
    }

    fn is_shell_or_switcher(window: Hwnd) -> bool {
        matches!(
            window_class(window).as_str(),
            "Progman"
                | "WorkerW"
                | "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "MultitaskingViewFrame"
                | "XamlExplorerHostIslandWindow"
                | "ForegroundStaging"
                | "TaskListThumbnailWnd"
                | "NotifyIconOverflowWindow"
        )
    }

    fn foreground_root() -> Hwnd {
        // SAFETY: GetForegroundWindow takes no arguments and may return null
        // when no window has focus; the null result is checked below.
        let foreground = unsafe { GetForegroundWindow() };
        if foreground.is_null() {
            return ptr::null_mut();
        }
        // SAFETY: `foreground` is a non-null HWND obtained from Win32 and is
        // only used as an opaque handle; GetAncestor accepts any HWND.
        let root = unsafe { GetAncestor(foreground, GA_ROOT) };
        if root.is_null() {
            foreground
        } else {
            root
        }
    }

    fn foreground_terminal() -> Hwnd {
        let root = foreground_root();
        if is_terminal_window(root) {
            root
        } else {
            ptr::null_mut()
        }
    }

    fn alt_down() -> bool {
        // SAFETY: GetAsyncKeyState is a pure query for the fixed virtual-key
        // constant VK_MENU and has no pointer arguments or side effects.
        (unsafe { GetAsyncKeyState(VK_MENU) } as u16 & 0x8000) != 0
    }

    fn thread_layout(window: Hwnd) -> isize {
        // SAFETY: `window` is an opaque HWND supplied by callers after
        // non-null validation; passing a null process_id pointer is allowed
        // when the process id is not requested.
        let thread = unsafe { GetWindowThreadProcessId(window, ptr::null_mut()) };
        // SAFETY: `thread` is the thread id just returned by Win32; querying
        // its keyboard layout is a read-only call for any thread id.
        unsafe { GetKeyboardLayout(thread) as isize }
    }

    fn english_layout() -> isize {
        static ENGLISH: AtomicIsize = AtomicIsize::new(0);
        let cached = ENGLISH.load(Ordering::Relaxed);
        if cached != 0 {
            return cached;
        }
        let id: Vec<u16> = "00000409"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        // SAFETY: `id` is a NUL-terminated UTF-16 string that stays alive for
        // the duration of the call; LoadKeyboardLayoutW only reads it.
        let layout = unsafe { LoadKeyboardLayoutW(id.as_ptr(), 0) } as isize;
        if layout != 0 {
            ENGLISH.store(layout, Ordering::Relaxed);
        }
        layout
    }

    fn chinese_layout() -> isize {
        static CHINESE: AtomicIsize = AtomicIsize::new(0);
        let cached = CHINESE.load(Ordering::Relaxed);
        if cached != 0 {
            return cached;
        }
        let id: Vec<u16> = "00000804"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        // SAFETY: `id` is a NUL-terminated UTF-16 string that stays alive for
        // the duration of the call; LoadKeyboardLayoutW only reads it.
        let layout = unsafe { LoadKeyboardLayoutW(id.as_ptr(), 0) } as isize;
        if layout != 0 {
            CHINESE.store(layout, Ordering::Relaxed);
        }
        layout
    }

    fn is_chinese_layout(layout: isize) -> bool {
        layout != 0 && ((layout as usize) & 0x03ff) == 0x04
    }

    fn chinese_restore_layout() -> isize {
        let original = ORIGINAL_LAYOUT.load(Ordering::Relaxed);
        if is_chinese_layout(original) {
            return original;
        }
        let chinese = chinese_layout();
        if chinese != 0 {
            chinese
        } else {
            original
        }
    }

    fn request_layout(window: Hwnd, layout: isize) {
        if window.is_null() || layout == 0 || thread_layout(window) == layout {
            return;
        }
        let mut result = 0usize;
        // SAFETY: `window` is a nullable HWND (already rejected above);
        // `window` is an opaque handle, `&mut result` is a valid writable
        // usize for the synchronous message, and SMTO_ABORTIFHUNG bounds the
        // wait so a hanging target cannot block this thread indefinitely.
        unsafe {
            SendMessageTimeoutW(
                window,
                WM_INPUTLANGCHANGEREQUEST,
                0,
                layout,
                SMTO_ABORTIFHUNG,
                120,
                &mut result,
            );
        }
    }

    fn activate_chinese_ime(window: Hwnd) {
        // SAFETY: `IsWindow` only validates the opaque handle value; a zero
        // return is checked and prevents using a destroyed window.
        if window.is_null() || unsafe { IsWindow(window) } == 0 {
            return;
        }
        // SAFETY: `window` is a live HWND as verified by IsWindow; the call
        // returns the default IME window handle or null, which is checked.
        let ime_window = unsafe { ImmGetDefaultIMEWnd(window) };
        if ime_window.is_null() {
            return;
        }
        let mut result = 0usize;
        let mut conversion = 0usize;
        // SAFETY: `ime_window` is non-null and checked above; the message
        // payloads are integer constants, `&mut conversion` is valid for
        // writing, and SMTO_ABORTIFHUNG caps the wait time.
        let sent = unsafe {
            SendMessageTimeoutW(
                ime_window,
                WM_IME_CONTROL,
                IMC_GETCONVERSIONMODE,
                0,
                SMTO_ABORTIFHUNG,
                80,
                &mut conversion,
            )
        };
        let target_mode = if sent != 0 {
            (conversion & !IME_CMODE_NOCONVERSION) | IME_CMODE_NATIVE
        } else {
            IME_CMODE_NATIVE
        };
        // SAFETY: `ime_window` is non-null and checked above; both messages
        // pass integer constants and a valid writable `&mut result`, and the
        // timeout flag prevents blocking indefinitely on a hung IME window.
        unsafe {
            SendMessageTimeoutW(
                ime_window,
                WM_IME_CONTROL,
                IMC_SETOPENSTATUS,
                1,
                SMTO_ABORTIFHUNG,
                80,
                &mut result,
            );
            SendMessageTimeoutW(
                ime_window,
                WM_IME_CONTROL,
                IMC_SETCONVERSIONMODE,
                target_mode as isize,
                SMTO_ABORTIFHUNG,
                80,
                &mut result,
            );
        }
    }

    fn apply_chinese(window: Hwnd) {
        request_layout(window, chinese_restore_layout());
        activate_chinese_ime(window);
    }

    fn reset_blur_state() {
        BLUR_RESTORE_DONE.store(false, Ordering::Relaxed);
        BLUR_TERMINAL_RESTORED.store(false, Ordering::Relaxed);
    }

    pub fn set_command_mode(command: bool) {
        if cfg!(test) || crate::live_test_duration().is_some() {
            return;
        }
        let window = foreground_terminal();
        if window.is_null() {
            return;
        }
        reset_blur_state();
        let stored = TERMINAL_WINDOW.load(Ordering::Relaxed);
        if stored != 0 && stored as Hwnd != window {
            return;
        }
        TERMINAL_WINDOW.store(window as isize, Ordering::Relaxed);

        if ORIGINAL_LAYOUT.load(Ordering::Relaxed) == 0 {
            let current = thread_layout(window);
            if current == 0 {
                return;
            }
            ORIGINAL_LAYOUT.store(current, Ordering::Relaxed);
        }

        if command {
            apply_chinese(window);
        } else {
            request_layout(window, english_layout());
        }
    }

    pub fn restore() {
        if cfg!(test) || crate::live_test_duration().is_some() {
            return;
        }
        let window = TERMINAL_WINDOW.load(Ordering::Relaxed) as Hwnd;
        // SAFETY: `IsWindow` only validates the opaque handle value; a zero
        // return skips the call on a destroyed window.
        if !window.is_null() && unsafe { IsWindow(window) } != 0 {
            apply_chinese(window);
        }
    }

    pub fn restore_on_blur() {
        if cfg!(test) || crate::live_test_duration().is_some() {
            return;
        }
        if BLUR_RESTORE_DONE.load(Ordering::Relaxed) {
            return;
        }
        let terminal = TERMINAL_WINDOW.load(Ordering::Relaxed) as Hwnd;
        let foreground = foreground_root();
        if !terminal.is_null() && foreground == terminal {
            return;
        }
        // SAFETY: `IsWindow` only validates the opaque handle value; a zero
        // return means the stored terminal window no longer exists.
        if terminal.is_null() || unsafe { IsWindow(terminal) } == 0 {
            BLUR_RESTORE_DONE.store(true, Ordering::Relaxed);
            return;
        }
        if !BLUR_TERMINAL_RESTORED.swap(true, Ordering::Relaxed) {
            apply_chinese(terminal);
        }
        if foreground.is_null() || alt_down() || is_shell_or_switcher(foreground) {
            return;
        }
        apply_chinese(foreground);
        BLUR_RESTORE_DONE.store(true, Ordering::Relaxed);
    }

    pub fn terminal_handle() -> isize {
        TERMINAL_WINDOW.load(Ordering::Relaxed)
    }

    pub fn terminal_focused() -> bool {
        if cfg!(test) || crate::live_test_duration().is_some() {
            return true;
        }
        let foreground = foreground_terminal();
        if foreground.is_null() {
            return false;
        }
        let stored = TERMINAL_WINDOW.load(Ordering::Relaxed);
        if stored == 0 {
            TERMINAL_WINDOW.store(foreground as isize, Ordering::Relaxed);
            true
        } else {
            stored as Hwnd == foreground
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod platform {
    pub fn set_command_mode(_command: bool) {}

    pub fn restore() {}

    pub fn restore_on_blur() {}

    pub fn terminal_focused() -> bool {
        true
    }
}

pub fn set_command_mode(command: bool) {
    platform::set_command_mode(command);
}

pub fn restore() {
    platform::restore();
}

pub fn restore_on_blur() {
    platform::restore_on_blur();
}

pub fn terminal_focused() -> bool {
    platform::terminal_focused()
}

#[cfg(target_os = "windows")]
pub use platform::terminal_handle;
