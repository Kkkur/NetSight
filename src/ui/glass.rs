use gpui::{Bounds, BoxShadow, Div, Hsla, PathBuilder, Pixels, Styled, canvas, div, linear_color_stop, linear_gradient, point, prelude::*, px};

use super::theme::{self, access};

#[derive(Clone, Copy)]
pub struct Material {
    pub fill_top: Hsla,
    pub fill_bottom: Hsla,
    pub rim_top: f32,
    pub rim_bottom: f32,
    pub shadow: Option<(f32, f32, f32)>,
}

impl Material {
    pub const fn glass() -> Self {
        Self { fill_top: white(0.095), fill_bottom: white(0.035), rim_top: 0.42, rim_bottom: 0.07, shadow: Some((0.24, 34.0, 12.0)) }
    }

    pub const fn control() -> Self {
        Self { fill_top: white(0.11), fill_bottom: white(0.045), rim_top: 0.38, rim_bottom: 0.06, shadow: Some((0.28, 10.0, 3.0)) }
    }

    pub const fn card() -> Self {
        Self { fill_top: white(0.05), fill_bottom: white(0.028), rim_top: 0.16, rim_bottom: 0.045, shadow: Some((0.10, 22.0, 6.0)) }
    }

    pub const fn well() -> Self {
        Self { fill_top: black(0.30), fill_bottom: black(0.18), rim_top: 0.05, rim_bottom: 0.11, shadow: None }
    }

    pub fn tinted(tone: u32, strength: f32) -> Self {
        Self {
            fill_top: theme::hex(tone, 0.20 * strength),
            fill_bottom: theme::hex(tone, 0.07 * strength),
            rim_top: 0.48,
            rim_bottom: 0.10,
            shadow: Some((0.30, 26.0, 8.0)),
        }
    }
}

const fn white(a: f32) -> Hsla {
    Hsla { h: 0.0, s: 0.0, l: 1.0, a }
}

const fn black(a: f32) -> Hsla {
    Hsla { h: 0.0, s: 0.0, l: 0.0, a }
}

fn boost(m: Material) -> Material {
    if !access().high_contrast {
        return m;
    }
    Material { rim_top: (m.rim_top * 1.8).min(0.9), rim_bottom: (m.rim_bottom * 3.0).min(0.6), ..m }
}

pub fn surface(m: Material, radius: Pixels) -> Div {
    let m = boost(m);
    let shadow = match m.shadow {
        Some((alpha, blur, y)) => vec![
            BoxShadow { color: theme::black(alpha), offset: point(px(0.), px(y)), blur_radius: px(blur), spread_radius: px(0.) },
            BoxShadow { color: theme::black(alpha * 0.6), offset: point(px(0.), px(1.)), blur_radius: px(2.), spread_radius: px(0.) },
        ],
        None => Vec::new(),
    };
    div()
        .relative()
        .rounded(radius)
        .bg(linear_gradient(180., linear_color_stop(m.fill_top, 0.), linear_color_stop(m.fill_bottom, 1.)))
        .shadow(shadow)
        .child(rim(radius, m.rim_top, m.rim_bottom))
}

pub fn rim(radius: Pixels, top: f32, bottom: f32) -> impl IntoElement {
    let r = f32::from(radius);
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let Some(path) = rounded_outline(bounds, r) else { return };
            window.paint_path(path, linear_gradient(180., linear_color_stop(theme::white(top), 0.), linear_color_stop(theme::white(bottom), 1.)));
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

fn rounded_outline(b: Bounds<Pixels>, radius: f32) -> Option<gpui::Path<Pixels>> {
    let (x0, y0) = (f32::from(b.left()) + 0.5, f32::from(b.top()) + 0.5);
    let (x1, y1) = (f32::from(b.right()) - 0.5, f32::from(b.bottom()) - 0.5);
    if x1 - x0 < 2.0 || y1 - y0 < 2.0 {
        return None;
    }
    let r = (radius - 0.5).min((x1 - x0) / 2.0).min((y1 - y0) / 2.0).max(0.0);
    let p = |x: f32, y: f32| point(px(x), px(y));
    let corner = point(px(r), px(r));
    let mut path = PathBuilder::stroke(px(1.));
    path.move_to(p(x0 + r, y0));
    path.line_to(p(x1 - r, y0));
    path.arc_to(corner, px(0.), false, true, p(x1, y0 + r));
    path.line_to(p(x1, y1 - r));
    path.arc_to(corner, px(0.), false, true, p(x1 - r, y1));
    path.line_to(p(x0 + r, y1));
    path.arc_to(corner, px(0.), false, true, p(x0, y1 - r));
    path.line_to(p(x0, y0 + r));
    path.arc_to(corner, px(0.), false, true, p(x0 + r, y0));
    path.close();
    path.build().ok()
}
