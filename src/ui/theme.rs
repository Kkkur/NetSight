//! Look tokens, copied from claude tools (`ct-app/src/panel/theme.rs`): ct's oled colors,
//! radii and text sizes. Views use these, never raw colors or sizes.

use gpui::{Hsla, hsla, rgb};

pub mod color {
    pub const FOREGROUND: u32 = 0xfafafa;
    pub const MUTED_FG: u32 = 0x8f8f8f;
    pub const CARD: u32 = 0x010101;
    pub const PRIMARY: u32 = 0x3981f6;
    pub const DESTRUCTIVE: u32 = 0xea3c3e;
    pub const SUCCESS: u32 = 0x24c45e;
    pub const WARNING: u32 = 0xf2ac19;
    pub const VIOLET: u32 = 0x8c5df8;
}

/// An sRGB hex color with its own alpha.
pub fn hex(color: u32, alpha: f32) -> Hsla {
    let mut c: Hsla = rgb(color).into();
    c.a = alpha;
    c
}

pub fn fg() -> Hsla {
    hex(color::FOREGROUND, 1.0)
}

pub fn muted_fg() -> Hsla {
    hex(color::MUTED_FG, 1.0)
}

pub fn primary() -> Hsla {
    hex(color::PRIMARY, 1.0)
}

/// White at 0.11, the ct `--border`.
pub fn border() -> Hsla {
    hsla(0.0, 0.0, 1.0, 0.11)
}

pub fn hover_bg() -> Hsla {
    hsla(0.0, 0.0, 1.0, 0.06)
}

/// A status pill: the tone at 0.15 behind the tone as text.
pub fn pill_bg(tone: u32) -> Hsla {
    hex(tone, 0.15)
}

pub mod radius {
    use gpui::{Pixels, px};

    pub const SM: Pixels = px(6.);
    pub const MD: Pixels = px(8.);
    pub const LG: Pixels = px(10.);
    pub const XL: Pixels = px(14.);
}

pub mod text {
    use gpui::{Pixels, px};

    pub const XS: Pixels = px(11.);
    pub const SM: Pixels = px(12.);
    pub const BASE: Pixels = px(13.);
    pub const LG: Pixels = px(16.);
    pub const BIG: Pixels = px(22.);
}

/// ct's first choice (Geist) is not installed here, so Segoe UI.
pub const SANS: &str = "Segoe UI";
