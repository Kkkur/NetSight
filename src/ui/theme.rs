use gpui::{Hsla, hsla, rgb};

pub mod color {
    pub const FOREGROUND: u32 = 0xf5f7fa;
    pub const MUTED_FG: u32 = 0x9aa3b2;
    pub const FAINT_FG: u32 = 0x6b7280;
    pub const SHELL: u32 = 0x0c0f16;
    pub const SIDEBAR: u32 = 0x080a10;
    pub const PRIMARY: u32 = 0x4c8dff;
    pub const VIOLET: u32 = 0xa178ff;
    pub const CYAN: u32 = 0x38d3f5;
    pub const DESTRUCTIVE: u32 = 0xf2545b;
    pub const SUCCESS: u32 = 0x34d17a;
    pub const WARNING: u32 = 0xf5b83d;
    pub const AVATARS: [u32; 6] = [0x4c8dff, 0xa178ff, 0x38d3f5, 0x34d17a, 0xf5b83d, 0xf2709c];
}

pub fn hex(color: u32, alpha: f32) -> Hsla {
    let mut c: Hsla = rgb(color).into();
    c.a = alpha;
    c
}

pub fn white(alpha: f32) -> Hsla {
    hsla(0.0, 0.0, 1.0, alpha)
}

pub fn fg() -> Hsla {
    hex(color::FOREGROUND, 1.0)
}

pub fn muted_fg() -> Hsla {
    hex(color::MUTED_FG, 1.0)
}

pub fn faint_fg() -> Hsla {
    hex(color::FAINT_FG, 1.0)
}

pub fn primary() -> Hsla {
    hex(color::PRIMARY, 1.0)
}

pub fn hover_bg() -> Hsla {
    white(0.06)
}

pub mod radius {
    use gpui::{Pixels, px};

    pub const MD: Pixels = px(8.);
    pub const LG: Pixels = px(12.);
    pub const XL: Pixels = px(16.);
}

pub mod text {
    use gpui::{Pixels, px};

    pub const XS: Pixels = px(11.);
    pub const SM: Pixels = px(12.);
    pub const BASE: Pixels = px(13.);
    pub const MD: Pixels = px(14.);
    pub const LG: Pixels = px(18.);
    pub const BIG: Pixels = px(26.);
    pub const HERO: Pixels = px(34.);
}

pub const SANS: &str = "Segoe UI";
pub const ICONS: &str = "Segoe MDL2 Assets";
pub const MONO: &str = "Cascadia Mono";

pub mod glyph {
    pub const HOME: char = '\u{E80F}';
    pub const APPS: char = '\u{E71D}';
    pub const PHONE: char = '\u{E8EA}';
    pub const GAME: char = '\u{E7FC}';
    pub const HISTORY: char = '\u{E81C}';
    pub const DOWN: char = '\u{E896}';
    pub const UP: char = '\u{E898}';
    pub const CLOSE: char = '\u{E8BB}';
    pub const MIN: char = '\u{E921}';
    pub const MAX: char = '\u{E922}';
    pub const RESTORE: char = '\u{E923}';
    pub const NETWORK: char = '\u{E968}';
    pub const INFO: char = '\u{E946}';
    pub const SETTINGS: char = '\u{E713}';
}
