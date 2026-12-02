use gpui::{Background, BoxShadow, Div, Hsla, ParentElement, Pixels, Styled, div, hsla, linear_color_stop, linear_gradient, point, px};

use super::theme::{self, radius};

#[derive(Clone, Copy, Debug)]
pub struct GlassStyle {
    pub tint: Hsla,
    pub rim: Hsla,
    pub highlight: f32,
    pub inner_glow: f32,
    pub shadow: Option<(f32, f32, f32)>,
    pub radius: Pixels,
}

impl GlassStyle {
    pub fn card() -> Self {
        Self { tint: theme::white(0.045), rim: theme::white(0.08), highlight: 0.16, inner_glow: 0.035, shadow: Some((0.22, 24.0, 8.0)), radius: radius::XL }
    }

    pub fn inset() -> Self {
        Self { tint: hsla(0.0, 0.0, 0.0, 0.22), rim: theme::white(0.06), highlight: 0.0, inner_glow: 0.0, shadow: None, radius: radius::LG }
    }

    pub fn lit(tone: u32) -> Self {
        Self { tint: theme::hex(tone, 0.12), rim: theme::hex(tone, 0.45), highlight: 0.22, inner_glow: 0.05, ..Self::card() }
    }
}

fn glass_fill(style: &GlassStyle) -> Background {
    let mut top = style.tint;
    top.a = (style.tint.a + style.inner_glow).min(1.0);
    linear_gradient(180.0, linear_color_stop(top, 0.0), linear_color_stop(style.tint, 1.0))
}

fn edge_fill(toward_right: bool, highlight: f32) -> Background {
    let clear = theme::white(0.0);
    let lit = theme::white(highlight);
    if toward_right {
        linear_gradient(90.0, linear_color_stop(lit, 0.0), linear_color_stop(clear, 1.0))
    } else {
        linear_gradient(90.0, linear_color_stop(clear, 0.0), linear_color_stop(lit, 1.0))
    }
}

pub trait GlassExt: Styled + Sized {
    fn glass(self, style: &GlassStyle) -> Self {
        let shadow = match style.shadow {
            Some((alpha, blur, y)) => vec![BoxShadow { color: hsla(0.0, 0.0, 0.0, alpha), offset: point(px(0.), px(y)), blur_radius: px(blur), spread_radius: px(0.) }],
            None => Vec::new(),
        };
        self.bg(glass_fill(style)).border_1().border_color(style.rim).rounded(style.radius).shadow(shadow)
    }
}

impl<E: Styled + Sized> GlassExt for E {}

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
