use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::core::{BOOL, s, w};

const WIN11_BUILD: u32 = 22000;
const ACCENT_ENABLE_BLURBEHIND: u32 = 3;
const WCA_ACCENT_POLICY: u32 = 0x13;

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

pub fn smooth_blur(window: &impl HasWindowHandle) {
    if windows_build() >= WIN11_BUILD {
        return;
    }
    let Ok(handle) = window.window_handle() else { return };
    let RawWindowHandle::Win32(h) = handle.as_raw() else { return };
    let hwnd = HWND(h.hwnd.get() as *mut _);
    unsafe {
        let Ok(user32) = GetModuleHandleW(w!("user32.dll")) else { return };
        let Some(proc) = GetProcAddress(user32, s!("SetWindowCompositionAttribute")) else { return };
        let set: SetAttribute = std::mem::transmute(proc);
        let mut accent = AccentPolicy { state: ACCENT_ENABLE_BLURBEHIND, flags: 2, gradient: 0, animation: 0 };
        let mut data = CompositionData { attrib: WCA_ACCENT_POLICY, data: &mut accent as *mut _ as *mut _, size: std::mem::size_of::<AccentPolicy>() };
        let _ = set(hwnd, &mut data);
    }
}
