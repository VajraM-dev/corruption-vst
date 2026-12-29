//! Native file drag out of the plugin window.

use std::path::Path;

#[cfg(any(target_os = "windows", target_os = "macos"))]
use std::path::PathBuf;

pub const SUPPORTED: bool = cfg!(any(target_os = "windows", target_os = "macos"));

#[cfg(any(target_os = "windows", target_os = "macos"))]
struct ParentHandle {
    value: usize,
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
impl raw_window_handle::HasWindowHandle for ParentHandle {
    fn window_handle(&self) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError> {
        use raw_window_handle::{HandleError, RawWindowHandle};
        #[cfg(target_os = "windows")]
        let raw = {
            let hwnd = std::num::NonZeroIsize::new(self.value as isize).ok_or(HandleError::Unavailable)?;
            RawWindowHandle::Win32(raw_window_handle::Win32WindowHandle::new(hwnd))
        };
        #[cfg(target_os = "macos")]
        let raw = {
            let view = std::ptr::NonNull::new(self.value as *mut std::ffi::c_void).ok_or(HandleError::Unavailable)?;
            RawWindowHandle::AppKit(raw_window_handle::AppKitWindowHandle::new(view))
        };
        Ok(unsafe { raw_window_handle::WindowHandle::borrow_raw(raw) })
    }
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
fn prepare(path: &Path) -> Result<PathBuf, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("cannot drag {}: {e}", path.display()))?;
    if !meta.is_file() {
        return Err(format!("cannot drag {}: not a file", path.display()));
    }
    Ok(path.to_path_buf())
}

// Small PNG preview accepted by both WIC and NSImage.
#[cfg(any(target_os = "windows", target_os = "macos"))]
const PREVIEW_PNG: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 32, 0, 0, 0, 32, 8, 6, 0, 0, 0, 115, 122, 122,
    244, 0, 0, 0, 71, 73, 68, 65, 84, 120, 218, 237, 215, 177, 13, 0, 48, 12, 2, 65, 239, 47, 175, 75, 157, 236, 0, 20,
    46, 254, 37, 250, 107, 153, 161, 171, 237, 238, 115, 87, 3, 72, 178, 86, 65, 36, 128, 10, 34, 5, 196, 136, 6, 32,
    66, 180, 0, 54, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 192, 9, 64, 115, 92, 189, 179, 125, 3, 221, 59, 55, 26, 134, 65, 245,
    0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];

#[cfg(target_os = "windows")]
mod win {
    use std::ffi::c_void;

    #[link(name = "kernel32")]
    extern "system" {
        pub fn GetCurrentThreadId() -> u32;
        pub fn GetModuleHandleExW(flags: u32, address: *const c_void, module: *mut *mut c_void) -> i32;
    }

    #[link(name = "user32")]
    extern "system" {
        pub fn GetWindowThreadProcessId(hwnd: *mut c_void, pid: *mut u32) -> u32;
        pub fn GetCapture() -> *mut c_void;
        pub fn GetCursorPos(point: *mut [i32; 2]) -> i32;
        pub fn CreateWindowExW(ex: u32, class: *const u16, text: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: *mut c_void, menu: *mut c_void, module: *mut c_void, param: *mut c_void) -> *mut c_void;
        pub fn SetLayeredWindowAttributes(hwnd: *mut c_void, key: u32, alpha: u8, flags: u32) -> i32;
        pub fn SetWindowPos(hwnd: *mut c_void, after: *mut c_void, x: i32, y: i32, w: i32, h: i32, flags: u32) -> i32;
        pub fn SendMessageW(hwnd: *mut c_void, msg: u32, w: usize, l: isize) -> isize;
        pub fn PeekMessageW(msg: *mut [u64; 8], hwnd: *mut c_void, min: u32, max: u32, remove: u32) -> i32;
        pub fn DispatchMessageW(msg: *const [u64; 8]) -> isize;
        pub fn DestroyWindow(hwnd: *mut c_void) -> i32;
        pub fn PostMessageW(hwnd: *mut c_void, msg: u32, w: usize, l: isize) -> i32;
        pub fn AttachThreadInput(attach: u32, attach_to: u32, yes: i32) -> i32;
    }

    #[link(name = "gdi32")]
    extern "system" {
        pub fn GetStockObject(which: i32) -> *mut c_void;
    }

    #[link(name = "ole32")]
    extern "system" {
        pub fn OleInitialize(reserved: *mut c_void) -> i32;
        pub fn OleUninitialize();
    }
}

#[cfg(target_os = "windows")]
use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(target_os = "windows")]
static DRAGGING: AtomicBool = AtomicBool::new(false);

#[cfg(target_os = "windows")]
static DRAG_CRATE_OLE: AtomicBool = AtomicBool::new(false);

#[cfg(target_os = "windows")]
struct Active;

#[cfg(target_os = "windows")]
impl Drop for Active {
    fn drop(&mut self) {
        DRAGGING.store(false, Ordering::Release);
    }
}

#[cfg(target_os = "windows")]
struct OleGuard {
    // drag 2.2.0 calls OleInitialize itself once per process.
    extra: bool,
}

#[cfg(target_os = "windows")]
impl Drop for OleGuard {
    fn drop(&mut self) {
        unsafe {
            win::OleUninitialize();
            if self.extra {
                win::OleUninitialize();
            }
        }
    }
}

#[cfg(target_os = "windows")]
struct InputGuard {
    from: u32,
    to: u32,
}

#[cfg(target_os = "windows")]
impl Drop for InputGuard {
    fn drop(&mut self) {
        unsafe { win::AttachThreadInput(self.from, self.to, 0) };
    }
}

/// Shows the clip's name beside the pointer until the drag ends: many hosts leave the pointer unchanged, as if nothing were dragged.
#[cfg(target_os = "windows")]
fn follow_pointer(name: &str) {
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (class, text) = (wide("STATIC"), wide(name));
    let null = std::ptr::null_mut();
    // Topmost, tool window, layered, no activation, and transparent to the mouse, so the host below gets the drop.
    const EX: u32 = 0x8 | 0x80 | 0x8_0000 | 0x0800_0000 | 0x20;
    // Popup, visible, border, text centred both ways.
    const STYLE: u32 = 0x8000_0000 | 0x1000_0000 | 0x80_0000 | 0x1 | 0x200;
    // SAFETY: plain Win32 calls; the window belongs to this thread and the strings outlive its creation.
    unsafe {
        let mut at = [0i32; 2];
        win::GetCursorPos(&mut at);
        let hwnd = win::CreateWindowExW(EX, class.as_ptr(), text.as_ptr(), STYLE, at[0] + 18, at[1] + 18, 8 * name.len() as i32 + 24, 26, null, null, null, null);
        if hwnd.is_null() {
            return;
        }
        win::SetLayeredWindowAttributes(hwnd, 0, 235, 2);
        // WM_SETFONT with the default GUI font.
        win::SendMessageW(hwnd, 0x30, win::GetStockObject(17) as usize, 1);
        let mut msg = [0u64; 8];
        while DRAGGING.load(Ordering::Acquire) {
            while win::PeekMessageW(&mut msg, null, 0, 0, 1) != 0 {
                win::DispatchMessageW(&msg);
            }
            if win::GetCursorPos(&mut at) != 0 {
                // No resize, no reorder, no activation.
                win::SetWindowPos(hwnd, null, at[0] + 18, at[1] + 18, 0, 0, 0x1 | 0x4 | 0x10);
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        win::DestroyWindow(hwnd);
    }
}

#[cfg(target_os = "windows")]
fn drag_on_thread(path: PathBuf, parent: usize, gui_tid: u32) -> Result<(), String> {
    let hr = unsafe { win::OleInitialize(std::ptr::null_mut()) };
    if hr < 0 {
        return Err(format!("OleInitialize failed: 0x{:08X}", hr as u32));
    }
    let mut ole = OleGuard { extra: false };
    let tid = unsafe { win::GetCurrentThreadId() };
    // The new thread must share input state with the GUI thread to see the held mouse button.
    if unsafe { win::AttachThreadInput(tid, gui_tid, 1) } == 0 {
        return Err("AttachThreadInput failed".to_string());
    }
    let _input = InputGuard { from: tid, to: gui_tid };
    if !DRAG_CRATE_OLE.swap(true, Ordering::AcqRel) {
        ole.extra = true;
    }
    let handle = ParentHandle { value: parent };
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        drag::start_drag(
            &handle,
            drag::DragItem::Files(vec![path]),
            drag::Image::Raw(PREVIEW_PNG.to_vec()),
            |_, _| {},
            drag::Options::default(),
        )
    }));
    match result {
        Ok(Ok(())) => Ok(()),
        Ok(Err(e)) => Err(format!("drag failed: {e}")),
        Err(_) => Err("drag failed".to_string()),
    }
}

#[cfg(target_os = "windows")]
pub fn start(path: &Path, parent: usize) -> Result<(), String> {
    if parent == 0 {
        return Err("unknown parent window".to_string());
    }
    let path = prepare(path)?;
    let hwnd = parent as *mut std::ffi::c_void;
    let gui_tid = unsafe { win::GetWindowThreadProcessId(hwnd, std::ptr::null_mut()) };
    if gui_tid == 0 {
        return Err("invalid parent window".to_string());
    }
    if DRAGGING.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).is_err() {
        return Err("a drag is already running".to_string());
    }
    let active = Active;
    // The thread runs code of this DLL: PIN | FROM_ADDRESS keeps it loaded if the host closes the plugin during a drag.
    let mut module = std::ptr::null_mut();
    unsafe { win::GetModuleHandleExW(1 | 4, start as *const std::ffi::c_void, &mut module) };
    // The drag swallows the button release, and baseview would keep the mouse captured: send it one afterwards.
    let captured = unsafe { win::GetCapture() } as usize;
    let label = path.file_stem().map(|n| n.to_string_lossy().trim_end_matches(|c: char| c.is_ascii_digit() || c == ' ').to_string()).unwrap_or_default();
    // Only decoration: the drag works without it.
    let _ = std::thread::Builder::new().name("corruption-drag-label".to_string()).spawn(move || follow_pointer(&label));
    // DoDragDrop runs a modal loop that would re-enter baseview's borrowed window procedure.
    let spawned = std::thread::Builder::new().name("corruption-file-drag".to_string()).spawn(move || {
        let _active = active;
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = drag_on_thread(path, parent, gui_tid);
        }));
        const WM_LBUTTONUP: u32 = 0x0202;
        unsafe { win::PostMessageW(captured as *mut std::ffi::c_void, WM_LBUTTONUP, 0, 0) };
    });
    match spawned {
        Ok(_) => Ok(()),
        Err(e) => {
            DRAGGING.store(false, Ordering::Release);
            Err(format!("failed to start drag thread: {e}"))
        }
    }
}

#[cfg(target_os = "macos")]
pub fn start(path: &Path, parent: usize) -> Result<(), String> {
    if parent == 0 {
        return Err("unknown parent view".to_string());
    }
    let path = prepare(path)?;
    let handle = ParentHandle { value: parent };
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        drag::start_drag(
            &handle,
            drag::DragItem::Files(vec![path]),
            drag::Image::Raw(PREVIEW_PNG.to_vec()),
            |_, _| {},
            drag::Options::default(),
        )
    }));
    match result {
        Ok(Ok(())) => Ok(()),
        Ok(Err(e)) => Err(format!("drag failed: {e}")),
        Err(_) => Err("drag failed".to_string()),
    }
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub fn start(_path: &Path, _parent: usize) -> Result<(), String> {
    Err("native file drag is not supported on this platform".to_string())
}
