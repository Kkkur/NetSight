use std::sync::atomic::{AtomicU64, Ordering};

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{ClientToScreen, CreateRectRgn, ScreenToClient, SetWindowRgn};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetWindowRect, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTLEFT, HTRIGHT, HTTOPLEFT, HTTOPRIGHT, IsZoomed, WM_DPICHANGED, WM_NCHITTEST,
    WM_SIZE,
};
use windows::core::{BOOL, s, w};

const WIN11_BUILD: u32 = 22000;
const ACCENT_ENABLE_BLURBEHIND: u32 = 3;
const WCA_ACCENT_POLICY: u32 = 0x13;
const SUBCLASS_ID: usize = 0x4e53;
const GRIP: i32 = 6;

static CLIPPED: AtomicU64 = AtomicU64::new(0);

#[repr(C)]
struct AccentPolicy {
    state: u32,
    flags: u32,
    gradient: u32,
    animation: u32,
}

#[repr(C)]
struct CompositionData {
    attrib: u32,
    data: *mut std::ffi::c_void,
    size: usize,
}

type SetAttribute = unsafe extern "system" fn(HWND, *mut CompositionData) -> BOOL;

fn windows_build() -> u32 {
    let mut info = windows::Win32::System::SystemInformation::OSVERSIONINFOW {
        dwOSVersionInfoSize: std::mem::size_of::<windows::Win32::System::SystemInformation::OSVERSIONINFOW>() as u32,
        ..Default::default()
    };
    match unsafe { windows::Wdk::System::SystemServices::RtlGetVersion(&mut info) }.is_ok() {
        true => info.dwBuildNumber,
        false => 0,
    }
}

fn set_blur(hwnd: HWND) {
    unsafe {
        let Ok(user32) = GetModuleHandleW(w!("user32.dll")) else { return };
        let Some(proc) = GetProcAddress(user32, s!("SetWindowCompositionAttribute")) else { return };
        let set: SetAttribute = std::mem::transmute(proc);
        let mut accent = AccentPolicy { state: ACCENT_ENABLE_BLURBEHIND, flags: 2, gradient: 0, animation: 0 };
        let mut data = CompositionData { attrib: WCA_ACCENT_POLICY, data: &mut accent as *mut _ as *mut _, size: std::mem::size_of::<AccentPolicy>() };
        let _ = set(hwnd, &mut data);
    }
}

fn clip_to_client(hwnd: HWND) {
    unsafe {
        let (mut window, mut client) = (RECT::default(), RECT::default());
        let mut origin = POINT::default();
        if GetWindowRect(hwnd, &mut window).is_err() || GetClientRect(hwnd, &mut client).is_err() || !ClientToScreen(hwnd, &mut origin).as_bool() {
            return;
        }
        let (x, y) = (origin.x - window.left, origin.y - window.top);
        let key = (x as u16 as u64) << 48 | (y as u16 as u64) << 32 | (client.right as u16 as u64) << 16 | client.bottom as u16 as u64;
        if CLIPPED.swap(key, Ordering::Relaxed) == key {
            return;
        }
        let region = CreateRectRgn(x, y, x + client.right, y + client.bottom);
        SetWindowRgn(hwnd, Some(region), true);
    }
}

fn edge_hit(hwnd: HWND, lparam: LPARAM) -> Option<u32> {
    unsafe {
        if IsZoomed(hwnd).as_bool() {
            return None;
        }
        let mut p = POINT { x: (lparam.0 & 0xffff) as i16 as i32, y: ((lparam.0 >> 16) & 0xffff) as i16 as i32 };
        if !ScreenToClient(hwnd, &mut p).as_bool() {
            return None;
        }
        let mut client = RECT::default();
        GetClientRect(hwnd, &mut client).ok()?;
        let grip = GRIP * GetDpiForWindow(hwnd) as i32 / 96;
        let left = p.x < grip;
        let right = p.x >= client.right - grip;
        let top = p.y < grip;
        let bottom = p.y >= client.bottom - grip;
        match (left, right, top, bottom) {
            (true, _, _, true) => Some(HTBOTTOMLEFT),
            (_, true, _, true) => Some(HTBOTTOMRIGHT),
            (true, _, true, _) => Some(HTTOPLEFT),
            (_, true, true, _) => Some(HTTOPRIGHT),
            (true, ..) => Some(HTLEFT),
            (_, true, ..) => Some(HTRIGHT),
            (.., true) => Some(HTBOTTOM),
            _ => None,
        }
    }
}

unsafe extern "system" fn subclass(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _: usize, _: usize) -> LRESULT {
    if msg == WM_NCHITTEST {
        if let Some(hit) = edge_hit(hwnd, lparam) {
            return LRESULT(hit as isize);
        }
    }
    let result = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
    if matches!(msg, WM_SIZE | WM_DPICHANGED) {
        clip_to_client(hwnd);
    }
    result
}

pub fn smooth_blur(window: &impl HasWindowHandle) {
    if windows_build() >= WIN11_BUILD {
        return;
    }
    let Ok(handle) = window.window_handle() else { return };
    let RawWindowHandle::Win32(h) = handle.as_raw() else { return };
    let hwnd = HWND(h.hwnd.get() as *mut _);
    set_blur(hwnd);
    unsafe {
        let _ = SetWindowSubclass(hwnd, Some(subclass), SUBCLASS_ID, 0);
    }
    clip_to_client(hwnd);
}
