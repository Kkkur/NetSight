//! Glass surfaces, copied from claude tools (`ct-app/src/panel/glass.rs`).
//! GPUI 0.2.2 cannot blur its own content, so the frost is the tint alpha plus rim and shadow.

use gpui::{Background, BoxShadow, Div, Hsla, ParentElement, Pixels, Styled, div, hsla, linear_color_stop, linear_gradient, point, px};

use super::theme::{self, color, radius};

#[derive(Clone, Copy, Debug)]
pub struct GlassStyle {
    pub tint: Hsla,
    pub rim: Hsla,
    /// White alpha of the 1 px lit top edge, 0 = none.
    pub highlight: f32,
    /// White alpha mixed into the top of the fill gradient.
    pub inner_glow: f32,
    /// (alpha, blur, y) of a black shadow, in px.
    pub shadow: Option<(f32, f32, f32)>,
    pub radius: Pixels,
}

impl GlassStyle {
    /// The header. ct `glass` over the chrome.
    pub fn chrome() -> Self {
        Self {
            tint: theme::hex(color::CARD, 0.55),
            rim: theme::border(),
            highlight: 0.10,
            inner_glow: 0.04,
            shadow: Some((0.16, 16.0, 6.0)),
            radius: radius::XL,
        }
    }

    /// Cards. ct `claudeGlass` at its default 35 %.
    pub fn surface() -> Self {
        Self {
            tint: theme::hex(color::CARD, 0.35),
            rim: theme::border(),
            highlight: 0.08,
            inner_glow: 0.03,
            shadow: Some((0.26, 34.0, 14.0)),
            radius: radius::XL,
        }
    }

    /// Tracks inside a card (the game mode switch).
    pub fn tint() -> Self {
        Self {
            tint: theme::hex(color::CARD, 0.40),
            rim: theme::border(),
            highlight: 0.0,
            inner_glow: 0.0,
            shadow: None,
            radius: radius::LG,
        }
    }

    /// A card that is lit in one tone, for game mode while it runs.
    pub fn lit(tone: u32) -> Self {
        Self { tint: theme::hex(tone, 0.10), rim: theme::hex(tone, 0.45), highlight: 0.14, inner_glow: 0.06, ..Self::surface() }
    }
}

fn glass_fill(style: &GlassStyle) -> Background {
    // Lift the top of the fill with white, then keep the tint alpha.
    let mut top = style.tint.blend(hsla(0.0, 0.0, 1.0, style.inner_glow));
    top.a = style.tint.a;
    linear_gradient(180.0, linear_color_stop(top, 0.0), linear_color_stop(style.tint, 1.0))
}

fn edge_fill(toward_right: bool, highlight: f32) -> Background {
    let clear = hsla(0.0, 0.0, 1.0, 0.0);
    let lit = hsla(0.0, 0.0, 1.0, highlight);
    if toward_right {
        linear_gradient(90.0, linear_color_stop(lit, 0.0), linear_color_stop(clear, 1.0))
    } else {
        linear_gradient(90.0, linear_color_stop(clear, 0.0), linear_color_stop(lit, 1.0))
    }
}

pub trait GlassExt: Styled + Sized {
    /// Fill (180 degree gradient), rim border, radius and shadow. No children.
    fn glass(self, style: &GlassStyle) -> Self {
        let shadow = match style.shadow {
            Some((alpha, blur, y)) => vec![BoxShadow {
                color: hsla(0.0, 0.0, 0.0, alpha),
                offset: point(px(0.), px(y)),
                blur_radius: px(blur),
                spread_radius: px(0.),
            }],
            None => Vec::new(),
        };
        self.bg(glass_fill(style)).border_1().border_color(style.rim).rounded(style.radius).shadow(shadow)
    }
}

impl<E: Styled + Sized> GlassExt for E {}

/// A relative div with `glass(style)` and the lit top edge as a 1 px child, inset by the radius.
pub fn glass_card(style: &GlassStyle) -> Div {
    let card = div().relative().glass(style);
    if style.highlight <= 0.0 {
        return card;
    }
    let edge = div()
        .absolute()
        .top(px(0.))
        .left(style.radius)
        .right(style.radius)
        .h(px(1.))
        .flex()
        .child(div().flex_1().h_full().bg(edge_fill(false, style.highlight)))
        .child(div().flex_1().h_full().bg(edge_fill(true, style.highlight)));
    card.child(edge)
}
