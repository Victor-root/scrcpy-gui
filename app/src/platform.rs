//! The window: creation, the pixel buffer behind it, and the translation of
//! Windows messages into plain events for the application.

use crate::gfx::Canvas;
use crate::win32::*;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, AtomicU32, AtomicU8, AtomicUsize, Ordering};

#[derive(Clone, Debug)]
pub enum Input {
    Move(f32, f32),
    Down(f32, f32),
    Up(f32, f32),
    Wheel(f32, f32, f32),
    Leave,
    Key(u32, bool, bool),
    Char(char),
    Focus(bool),
    Resized,
    Hotkey(i32),
    Files(Vec<String>),
    Minimized(bool),
    Wake,
    Dpi,
}

pub const HK_SHOT: i32 = 1;
pub const HK_CENTER: i32 = 2;
pub const HK_DRAG: i32 = 3;

static CLOSING_PLACEMENT: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
pub static BUSY: AtomicBool = AtomicBool::new(false);
pub static RESIZE_HOOK: AtomicUsize = AtomicUsize::new(0);
pub static HWND_G: AtomicIsize = AtomicIsize::new(0);
pub static CURSOR_KIND: AtomicU8 = AtomicU8::new(0);
static SCALE_BITS: AtomicU32 = AtomicU32::new(0x3f800000);
static MIN_W: AtomicI32 = AtomicI32::new(1280);
static MIN_H: AtomicI32 = AtomicI32::new(800);

thread_local! {
    static QUEUE: RefCell<VecDeque<Input>> = const { RefCell::new(VecDeque::new()) };
    static MINIMIZED: Cell<bool> = const { Cell::new(false) };
    static TRACKING: RefCell<bool> = const { RefCell::new(false) };
}

static mut BACK: Back = Back { dc: 0, bmp: 0, old: 0 };

struct Back {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
}

pub const WM_WAKE: u32 = WM_APP + 1;

pub fn push(i: Input) {
    QUEUE.with(|q| q.borrow_mut().push_back(i));
}

pub fn drain() -> Vec<Input> {
    QUEUE.with(|q| q.borrow_mut().drain(..).collect())
}

pub fn scale() -> f32 {
    f32::from_bits(SCALE_BITS.load(Ordering::Relaxed))
}

pub fn set_scale(s: f32) {
    SCALE_BITS.store(s.to_bits(), Ordering::Relaxed);
}

pub fn set_min_logical(w: i32, h: i32) {
    MIN_W.store(w, Ordering::Relaxed);
    MIN_H.store(h, Ordering::Relaxed);
}

pub fn now_ms_f() -> f64 {
    now_ms()
}

pub fn hwnd() -> HWND {
    HWND_G.load(Ordering::Relaxed)
}

pub fn wake() {
    let h = hwnd();
    if h != 0 {
        unsafe { PostMessageW(h, WM_WAKE, 0, 0) };
    }
}

unsafe fn key_state(vk: i32) -> bool {
    GetKeyState(vk) < 0
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let sc = scale();
    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(hwnd, &mut ps);
            let b = &*std::ptr::addr_of!(BACK);
            if b.dc != 0 {
                let r = ps.rcPaint;
                BitBlt(dc, r.left, r.top, r.right - r.left, r.bottom - r.top, b.dc, r.left, r.top, SRCCOPY);
            }
            EndPaint(hwnd, &ps);
            return 0;
        }
        WM_GETMINMAXINFO => {
            let mm = &mut *(lp as *mut MINMAXINFO);
            let mut r = RECT { left: 0, top: 0, right: (MIN_W.load(Ordering::Relaxed) as f32 * sc) as i32, bottom: (MIN_H.load(Ordering::Relaxed) as f32 * sc) as i32 };
            AdjustWindowRectExForDpi(&mut r, WS_OVERLAPPEDWINDOW, 0, 0, GetDpiForWindow(hwnd).max(96));
            mm.ptMinTrackSize = POINT { x: r.right - r.left, y: r.bottom - r.top };
            return 0;
        }
        WM_SIZE => {
            let minimized = wp == 1;
            if MINIMIZED.with(|m| m.replace(minimized)) != minimized {
                push(Input::Minimized(minimized));
            }
            // Painting right away keeps the window alive while it is being dragged larger or smaller.
            let hook = RESIZE_HOOK.load(Ordering::Relaxed);
            if !minimized && hook != 0 && !BUSY.load(Ordering::Relaxed) {
                let f: fn() = std::mem::transmute::<usize, fn()>(hook);
                f();
            } else {
                push(Input::Resized);
            }
            return 0;
        }
        WM_DPICHANGED => {
            let r = &*(lp as *const RECT);
            SetWindowPos(hwnd, 0, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            push(Input::Dpi);
            return 0;
        }
        WM_MOUSEMOVE => {
            TRACKING.with(|t| {
                if !*t.borrow() {
                    let mut te = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                    TrackMouseEvent(&mut te);
                    *t.borrow_mut() = true;
                }
            });
            push(Input::Move(loword(lp) as f32 / sc, hiword(lp) as f32 / sc));
            return 0;
        }
        WM_MOUSELEAVE => {
            TRACKING.with(|t| *t.borrow_mut() = false);
            push(Input::Leave);
            return 0;
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            SetCapture(hwnd);
            SetFocus(hwnd);
            push(Input::Down(loword(lp) as f32 / sc, hiword(lp) as f32 / sc));
            return 0;
        }
        WM_LBUTTONUP => {
            ReleaseCapture();
            push(Input::Up(loword(lp) as f32 / sc, hiword(lp) as f32 / sc));
            return 0;
        }
        WM_MOUSEWHEEL => {
            let mut pt = POINT { x: loword(lp), y: hiword(lp) };
            ScreenToClient(hwnd, &mut pt);
            let delta = hiword(wp as isize) as f32 / 120.0;
            push(Input::Wheel(delta, pt.x as f32 / sc, pt.y as f32 / sc));
            return 0;
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            push(Input::Key(wp as u32, key_state(VK_CONTROL), key_state(VK_SHIFT)));
            if msg == WM_SYSKEYDOWN {
                return DefWindowProcW(hwnd, msg, wp, lp);
            }
            return 0;
        }
        WM_CHAR => {
            if let Some(c) = char::from_u32(wp as u32) {
                if !c.is_control() {
                    push(Input::Char(c));
                }
            }
            return 0;
        }
        WM_SETFOCUS => push(Input::Focus(true)),
        WM_KILLFOCUS => push(Input::Focus(false)),
        WM_DROPFILES => {
            push(Input::Files(dropped_files(wp as isize)));
            return 0;
        }
        WM_HOTKEY => {
            push(Input::Hotkey(wp as i32));
            return 0;
        }
        WM_WAKE => {
            push(Input::Wake);
            return 0;
        }
        WM_SETCURSOR => {
            if loword(lp) == 1 {
                let id = match CURSOR_KIND.load(Ordering::Relaxed) {
                    1 => IDC_HAND,
                    2 => IDC_IBEAM,
                    _ => IDC_ARROW,
                };
                SetCursor(LoadCursorW(0, id as *const u16));
                return 1;
            }
        }
        WM_CLOSE => {
            if let Ok(mut p) = CLOSING_PLACEMENT.lock() {
                *p = Some(placement(hwnd));
            }
            DestroyWindow(hwnd);
            return 0;
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

unsafe fn dropped_files(drop: isize) -> Vec<String> {
    let count = DragQueryFileW(drop, u32::MAX, std::ptr::null_mut(), 0);
    let files = (0..count)
        .map(|i| {
            let mut path = vec![0u16; DragQueryFileW(drop, i, std::ptr::null_mut(), 0) as usize + 1];
            let n = DragQueryFileW(drop, i, path.as_mut_ptr(), path.len() as u32) as usize;
            String::from_utf16_lossy(&path[..n])
        })
        .collect();
    DragFinish(drop);
    files
}

/// Brings the main window of another process to the front; false when it has none.
pub fn focus_process_window(pid: u32) -> bool {
    struct Search {
        pid: u32,
        found: HWND,
    }
    unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> BOOL {
        let s = &mut *(data as *mut Search);
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == s.pid && IsWindowVisible(hwnd) != 0 && GetWindow(hwnd, GW_OWNER) == 0 {
            s.found = hwnd;
            return 0;
        }
        1
    }
    let mut s = Search { pid, found: 0 };
    unsafe {
        EnumWindows(visit, &mut s as *mut Search as LPARAM);
        if s.found == 0 {
            return false;
        }
        if IsIconic(s.found) != 0 {
            ShowWindow(s.found, SW_RESTORE);
        }
        SetForegroundWindow(s.found) != 0
    }
}

pub fn create_window(title: &str, logical_w: i32, logical_h: i32) -> HWND {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_PER_MONITOR_V2);
        let inst = GetModuleHandleW(std::ptr::null());
        let class = wide("ScrcpyGuiWindow");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS,
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: inst,
            hIcon: 0,
            hCursor: LoadCursorW(0, IDC_ARROW as *const u16),
            hbrBackground: 0,
            lpszMenuName: std::ptr::null(),
            lpszClassName: class.as_ptr(),
            hIconSm: 0,
        };
        RegisterClassExW(&wc);
        let t = wide(title);
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            t.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1280,
            800,
            0,
            0,
            inst,
            std::ptr::null(),
        );
        HWND_G.store(hwnd, Ordering::Relaxed);
        DragAcceptFiles(hwnd, 1);
        let dpi = GetDpiForWindow(hwnd).max(96);
        let sc = dpi as f32 / 96.0;
        set_scale(sc);
        let mut r = RECT { left: 0, top: 0, right: (logical_w as f32 * sc).round() as i32, bottom: (logical_h as f32 * sc).round() as i32 };
        AdjustWindowRectExForDpi(&mut r, WS_OVERLAPPEDWINDOW, 0, 0, dpi);
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        SetWindowPos(hwnd, 0, ((sw - w) / 2).max(0), ((sh - h) / 2).max(0), w, h, SWP_NOZORDER | SWP_NOACTIVATE);
        hwnd
    }
}

/// The placement taken as the window closed, else the live one.
pub fn final_placement(hwnd: HWND) -> String {
    CLOSING_PLACEMENT.lock().ok().and_then(|p| p.clone()).unwrap_or_else(|| placement(hwnd))
}

/// Where the window stands, as "left,top,right,bottom,maximized".
pub fn placement(hwnd: HWND) -> String {
    let mut wp: WINDOWPLACEMENT = unsafe { std::mem::zeroed() };
    wp.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
    unsafe { GetWindowPlacement(hwnd, &mut wp) };
    let r = wp.normal;
    format!("{},{},{},{},{}", r.left, r.top, r.right, r.bottom, (wp.show_cmd == SW_SHOWMAXIMIZED) as u8)
}

pub fn restore_placement(hwnd: HWND, text: &str) {
    let n: Vec<i32> = text.split(',').filter_map(|v| v.trim().parse().ok()).collect();
    if n.len() != 5 || n[2] - n[0] < 200 || n[3] - n[1] < 200 {
        return;
    }
    let mut wp: WINDOWPLACEMENT = unsafe { std::mem::zeroed() };
    wp.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
    wp.show_cmd = if n[4] == 1 { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL };
    wp.normal = RECT { left: n[0], top: n[1], right: n[2], bottom: n[3] };
    unsafe { SetWindowPlacement(hwnd, &wp) };
}

pub fn show(hwnd: HWND) {
    unsafe {
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
    }
}

pub fn client_size(hwnd: HWND) -> (i32, i32) {
    let mut r = RECT::default();
    unsafe { GetClientRect(hwnd, &mut r) };
    ((r.right - r.left).max(1), (r.bottom - r.top).max(1))
}

pub fn dpi_scale(hwnd: HWND) -> f32 {
    unsafe { GetDpiForWindow(hwnd).max(96) as f32 / 96.0 }
}

/// A new pixel buffer of the given size, with the old one released.
pub fn make_back(hwnd: HWND, w: i32, h: i32) -> Canvas {
    unsafe {
        let b = &mut *std::ptr::addr_of_mut!(BACK);
        if b.dc != 0 {
            SelectObject(b.dc, b.old);
            DeleteObject(b.bmp);
            DeleteDC(b.dc);
        }
        let wdc = GetDC(hwnd);
        let dc = CreateCompatibleDC(wdc);
        let bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [0],
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let bmp = CreateDIBSection(wdc, &bi, DIB_RGB_COLORS, &mut bits, 0, 0);
        ReleaseDC(hwnd, wdc);
        let old = SelectObject(dc, bmp);
        *b = Back { dc, bmp, old };
        Canvas::from_raw(bits as *mut u32, w, h)
    }
}

pub fn present(hwnd: HWND, x: i32, y: i32, w: i32, h: i32) {
    unsafe {
        let b = &*std::ptr::addr_of!(BACK);
        if b.dc == 0 {
            return;
        }
        let dc = GetDC(hwnd);
        BitBlt(dc, x, y, w, h, b.dc, x, y, SRCCOPY);
        ReleaseDC(hwnd, dc);
    }
}

/// Matches the title bar to the theme where Windows allows it, or leaves
/// Windows to paint its own accent colour when the user asked for that.
pub fn style_frame(hwnd: HWND, dark: bool, caption: u32, text: u32) {
    unsafe {
        let d: i32 = dark as i32;
        let accent = crate::sysdark::accent_on_title_bars();
        if !accent {
            DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &d as *const i32 as *const c_void, 4);
        }
        let bgr = |c: u32| (c & 0xFF) << 16 | (c & 0xFF00) | (c >> 16 & 0xFF);
        let (c, t) = if accent { (DWMWA_COLOR_DEFAULT, DWMWA_COLOR_DEFAULT) } else { (bgr(caption), bgr(text)) };
        DwmSetWindowAttribute(hwnd, DWMWA_CAPTION_COLOR, &c as *const u32 as *const c_void, 4);
        DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, &c as *const u32 as *const c_void, 4);
        DwmSetWindowAttribute(hwnd, DWMWA_TEXT_COLOR, &t as *const u32 as *const c_void, 4);
    }
}

pub fn set_icons(hwnd: HWND, big: HICON, small: HICON) {
    unsafe {
        SendMessageW(hwnd, 0x0080, 1, big);
        SendMessageW(hwnd, 0x0080, 0, small);
    }
}

/// Builds an icon from top-down BGRA pixels.
pub fn make_icon(px: &[u32], size: i32) -> HICON {
    unsafe {
        let bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size,
                biHeight: -size,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [0],
        };
        let dc = GetDC(0);
        let mut bits: *mut c_void = std::ptr::null_mut();
        let color = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, 0, 0);
        std::ptr::copy_nonoverlapping(px.as_ptr(), bits as *mut u32, px.len());
        ReleaseDC(0, dc);
        let mask_bits = vec![0u8; (size * size / 8).max(1) as usize];
        let mask = CreateBitmap(size, size, 1, 1, mask_bits.as_ptr() as *const c_void);
        let info = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color };
        let icon = CreateIconIndirect(&info);
        DeleteObject(color);
        DeleteObject(mask);
        icon
    }
}

pub fn register_hotkeys(hwnd: HWND) -> [bool; 3] {
    unsafe {
        let m = MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT;
        [
            RegisterHotKey(hwnd, HK_SHOT, m, b'S' as u32) != 0,
            RegisterHotKey(hwnd, HK_CENTER, m, b'C' as u32) != 0,
            RegisterHotKey(hwnd, HK_DRAG, m, b'W' as u32) != 0,
        ]
    }
}

pub fn clipboard_get() -> Option<String> {
    unsafe {
        if OpenClipboard(hwnd()) == 0 {
            return None;
        }
        let h = GetClipboardData(CF_UNICODETEXT);
        let out = if h != 0 {
            let p = GlobalLock(h) as *const u16;
            let s = if p.is_null() {
                None
            } else {
                let mut n = 0;
                while *p.add(n) != 0 {
                    n += 1;
                }
                Some(String::from_utf16_lossy(std::slice::from_raw_parts(p, n)))
            };
            GlobalUnlock(h);
            s
        } else {
            None
        };
        CloseClipboard();
        out
    }
}

pub fn clipboard_set(s: &str) {
    unsafe {
        if OpenClipboard(hwnd()) == 0 {
            return;
        }
        EmptyClipboard();
        let w = wide(s);
        let mem = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2);
        if mem != 0 {
            let p = GlobalLock(mem) as *mut u16;
            std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len());
            GlobalUnlock(mem);
            if SetClipboardData(CF_UNICODETEXT, mem) == 0 {
                GlobalFree(mem);
            }
        }
        CloseClipboard();
    }
}

/// Asks for one or more files.
pub fn pick_files(filter_name: &str, patterns: &str) -> Vec<String> {
    let mut file = vec![0u16; 1 << 18];
    let filter: Vec<u16> = format!("{}\0{}\0\0", filter_name, patterns).encode_utf16().collect();
    let picked = unsafe {
        let mut ofn: OPENFILENAMEW = std::mem::zeroed();
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.lpstrFilter = filter.as_ptr();
        ofn.lpstrFile = file.as_mut_ptr();
        ofn.nMaxFile = file.len() as u32;
        ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_EXPLORER | OFN_ALLOWMULTISELECT | OFN_NOCHANGEDIR;
        GetOpenFileNameW(&mut ofn) != 0
    };
    if picked {
        split_selection(&file)
    } else {
        Vec::new()
    }
}

/// Windows returns either one full path, or a folder followed by the names picked in it.
fn split_selection(buf: &[u16]) -> Vec<String> {
    let parts: Vec<String> = buf.split(|&c| c == 0).take_while(|p| !p.is_empty()).map(String::from_utf16_lossy).collect();
    match parts.split_first() {
        Some((folder, names)) if !names.is_empty() => names.iter().map(|n| format!("{}\\{}", folder.trim_end_matches('\\'), n)).collect(),
        _ => parts,
    }
}

pub fn pick_folder() -> Option<String> {
    unsafe {
        CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED);
        let mut name = vec![0u16; 260];
        let mut bi: BROWSEINFOW = std::mem::zeroed();
        bi.pszDisplayName = name.as_mut_ptr();
        bi.ulFlags = BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE;
        let pidl = SHBrowseForFolderW(&mut bi);
        if pidl.is_null() {
            return None;
        }
        let mut path = vec![0u16; 1024];
        let ok = SHGetPathFromIDListW(pidl, path.as_mut_ptr()) != 0;
        CoTaskMemFree(pidl);
        if !ok {
            return None;
        }
        let n = path.iter().position(|&c| c == 0).unwrap_or(0);
        Some(String::from_utf16_lossy(&path[..n]))
    }
}

#[cfg(test)]
mod tests {
    use super::split_selection;

    fn picked(s: &str) -> Vec<String> {
        split_selection(&s.encode_utf16().collect::<Vec<u16>>())
    }

    #[test]
    fn a_file_selection_becomes_full_paths() {
        assert_eq!(picked("C:\\a\\one.apk\0\0\0"), ["C:\\a\\one.apk"]);
        assert_eq!(picked("C:\\a\0one.apk\0two.txt\0\0"), ["C:\\a\\one.apk", "C:\\a\\two.txt"]);
        assert_eq!(picked("C:\\\0one.apk\0two.txt\0\0"), ["C:\\one.apk", "C:\\two.txt"]);
        assert!(picked("\0\0").is_empty());
    }
}
