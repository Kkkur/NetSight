use std::sync::LazyLock;

use gpui::{Hsla, hsla, rgb};

pub mod color {
    pub const FG: u32 = 0xf5f7fa;
    pub const SECONDARY: u32 = 0xb0b8c6;
    pub const TERTIARY: u32 = 0x939bab;
    pub const SHELL: u32 = 0x0a0c11;
    pub const BLUE: u32 = 0x4c9bff;
    pub const VIOLET: u32 = 0xa97dff;
    pub const CYAN: u32 = 0x3dd5f3;
    pub const GREEN: u32 = 0x34d17a;
    pub const AMBER: u32 = 0xf5b83d;
    pub const RED: u32 = 0xf2545b;
    pub const IDLE: u32 = 0x7c8494;
    pub const AVATARS: [u32; 6] = [0x4c9bff, 0xa97dff, 0x3dd5f3, 0x34d17a, 0xf5b83d, 0xf2709c];
}

pub fn hex(color: u32, alpha: f32) -> Hsla {
    let mut c: Hsla = rgb(color).into();
    c.a = alpha;
    c
}

pub fn tone(color: u32) -> Hsla {
    hex(color, 1.0)
}

pub fn white(alpha: f32) -> Hsla {
    hsla(0.0, 0.0, 1.0, alpha)
}

pub fn black(alpha: f32) -> Hsla {
    hsla(0.0, 0.0, 0.0, alpha)
}

pub fn fg() -> Hsla {
    tone(color::FG)
}

pub fn secondary() -> Hsla {
    tone(if access().high_contrast { color::FG } else { color::SECONDARY })
}

pub fn tertiary() -> Hsla {
    tone(if access().high_contrast { color::SECONDARY } else { color::TERTIARY })
}

pub mod radius {
    use gpui::{Pixels, px};

    pub const XL: Pixels = px(20.);
    pub const PANEL: Pixels = px(24.);
}

pub mod text {
    use gpui::{Pixels, px};

    pub const CAPTION: Pixels = px(12.);
    pub const FOOTNOTE: Pixels = px(13.);
    pub const BODY: Pixels = px(14.);
    pub const HEADLINE: Pixels = px(15.);
    pub const TITLE3: Pixels = px(20.);
    pub const TITLE: Pixels = px(26.);
    pub const DISPLAY: Pixels = px(46.);
}

pub const SANS: &str = "Segoe UI";
pub const ICONS: &str = "Segoe MDL2 Assets";
pub const MONO: &str = "Cascadia Mono";

pub mod glyph {
    pub const NOW: char = '\u{E9D9}';
    pub const PHONE: char = '\u{E8EA}';
    pub const GAME: char = '\u{E7FC}';
    pub const HISTORY: char = '\u{E81C}';
    pub const SETTINGS: char = '\u{E713}';
    pub const DOWN: char = '\u{E74B}';
    pub const UP: char = '\u{E74A}';
    pub const CLOSE: char = '\u{E8BB}';
    pub const MIN: char = '\u{E921}';
    pub const MAX: char = '\u{E922}';
    pub const RESTORE: char = '\u{E923}';
    pub const PLUG: char = '\u{E968}';
    pub const INFO: char = '\u{E946}';
    pub const CHEVRON: char = '\u{E76C}';
    pub const MINUS: char = '\u{E738}';
    pub const PLUS: char = '\u{E710}';
}

pub struct Access {
    pub reduce_motion: bool,
    pub opaque: bool,
    pub high_contrast: bool,
}

static ACCESS: LazyLock<Access> = LazyLock::new(read_access);

pub fn access() -> &'static Access {
    &ACCESS
}

fn read_access() -> Access {
    use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
    use windows::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SPI_GETHIGHCONTRAST, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW};
    let none = SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0);
    let mut animate = windows::core::BOOL(1);
    let animations = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut animate as *mut _ as *mut _), none) }.is_ok();
    let mut hc = HIGHCONTRASTW { cbSize: std::mem::size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
    let high_contrast = unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, hc.cbSize, Some(&mut hc as *mut _ as *mut _), none) }.is_ok()
        && hc.dwFlags.contains(HCF_HIGHCONTRASTON);
    Access { reduce_motion: animations && !animate.as_bool(), opaque: !transparency_on() || high_contrast, high_contrast }
}

fn transparency_on() -> bool {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    use windows::core::w;
    let mut value = 1u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("EnableTransparency"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut _ as *mut _),
            Some(&mut size),
        )
    };
    read.is_err() || value != 0
}
