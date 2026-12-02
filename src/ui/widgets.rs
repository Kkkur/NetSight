//! Small glass widgets, after claude tools' `panel/widgets.rs`, `quota_rings.rs` and
//! `scroll.rs`: pills, label rows, thin meters, a segmented switch, a ring, an area
//! graph and a slim scrollbar.

use std::f32::consts::{FRAC_PI_2, TAU};

use gpui::{
    Bounds, ClickEvent, Corners, Div, ElementId, FontWeight, Hsla, PathBuilder, Pixels, ScrollHandle, SharedString, Stateful, Window, canvas, div,
    fill, linear_color_stop, linear_gradient, point, prelude::*, px, relative, size,
};

use super::theme::{self, color, radius, text};

/// Small caps section title, ct `heading`.
pub fn heading(title: impl Into<SharedString>) -> Div {
    let title: SharedString = title.into();
    div()
        .text_size(text::XS)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme::muted_fg())
        .whitespace_nowrap()
        .child(SharedString::from(title.to_uppercase()))
}

/// A status pill: a glowing dot and the text, in one tone.
pub fn pill(label: impl Into<SharedString>, tone: u32) -> Div {
    let label: SharedString = label.into();
    let c = theme::hex(tone, 1.0);
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(6.))
        .h(px(24.))
        .px(px(10.))
        .rounded_full()
        .bg(theme::pill_bg(tone))
        .border_1()
        .border_color(theme::hex(tone, 0.30))
        .text_size(text::SM)
        .font_weight(FontWeight::MEDIUM)
        .text_color(c)
        .whitespace_nowrap()
        .child(dot(tone, 7.))
        .child(label)
}

/// A round dot with a soft glow.
pub fn dot(tone: u32, size: f32) -> Div {
    div().flex_none().size(px(size)).rounded_full().bg(theme::hex(tone, 1.0)).shadow(vec![gpui::BoxShadow {
        color: theme::hex(tone, 0.6),
        offset: point(px(0.), px(0.)),
        blur_radius: px(size),
        spread_radius: px(0.),
    }])
}

/// Label on the left, value on the right.
pub fn line(label: impl Into<SharedString>, value: impl IntoElement) -> Div {
    let label: SharedString = label.into();
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.))
        .text_size(text::SM)
        .child(div().flex_none().whitespace_nowrap().text_color(theme::muted_fg()).child(label))
        .child(div().flex_1().min_w_0().text_right().text_color(theme::fg()).child(value))
}

/// A 3 px meter on a faint track, the fill a blue to violet gradient.
pub fn thin_bar(share: f32) -> Div {
    let share = share.clamp(0.0, 1.0).max(0.02);
    div().w_full().h(px(3.)).rounded_full().bg(theme::hex(0xffffff, 0.06)).child(
        div()
            .h_full()
            .w(relative(share))
            .rounded_full()
            .bg(linear_gradient(90., linear_color_stop(theme::primary(), 0.), linear_color_stop(theme::hex(color::VIOLET, 1.0), 1.))),
    )
}

/// One segment of a switch. `on` paints it in the primary color.
pub fn segment(id: impl Into<ElementId>, label: &'static str, on: bool, click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .h(px(24.))
        .px(px(12.))
        .rounded(radius::SM)
        .text_size(text::SM)
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .when(on, |d| {
            d.bg(theme::primary()).text_color(theme::fg()).shadow(vec![gpui::BoxShadow {
                color: theme::hex(color::PRIMARY, 0.45),
                offset: point(px(0.), px(2.)),
                blur_radius: px(10.),
                spread_radius: px(0.),
            }])
        })
        .when(!on, |d| d.text_color(theme::muted_fg()).hover(|s| s.bg(theme::hover_bg()).text_color(theme::fg())))
        .on_click(click)
        .child(label)
}

/// A ring at `size`: a faint full track and an arc clockwise from the top for `share`.
pub fn ring(share: Option<f32>, tone: Hsla, size: Pixels, stroke: f32) -> Div {
    div().flex_none().size(size).child(
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let r = f32::from(bounds.size.width.min(bounds.size.height)) / 2.0 - stroke / 2.0 - 0.5;
                let center = bounds.center();
                let at = |angle: f32| point(center.x + px(r * angle.cos()), center.y + px(r * angle.sin()));
                const SEGMENTS: f32 = 72.;
                let mut track = PathBuilder::stroke(px(stroke));
                let full: Vec<_> = (0..SEGMENTS as usize).map(|i| at(-FRAC_PI_2 + TAU * i as f32 / SEGMENTS)).collect();
                track.add_polygon(&full, true);
                if let Ok(path) = track.build() {
                    window.paint_path(path, theme::hex(0xffffff, 0.08));
                }
                let Some(share) = share.map(|s| s.clamp(0.04, 1.0)) else { return };
                let sweep = share * TAU;
                let steps = ((share * SEGMENTS).ceil() as usize).max(2);
                let arc: Vec<_> = (0..=steps).map(|k| at(-FRAC_PI_2 + sweep * k as f32 / steps as f32)).collect();
                let mut line = PathBuilder::stroke(px(stroke));
                line.add_polygon(&arc, false);
                if let Ok(path) = line.build() {
                    window.paint_path(path, tone);
                }
            },
        )
        .size_full(),
    )
}

/// An area graph of `values` (oldest first) scaled to `max`, `slots` wide, right aligned:
/// a gradient fill fading down and a bright line on top.
pub fn area_graph(values: Vec<f64>, max: f64, slots: usize, height: Pixels) -> Div {
    div().w_full().h(height).child(
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let (x0, y0) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
                let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
                // Faint guide lines at the top, middle and bottom.
                for k in 0..3 {
                    let y = y0 + (h - 1.0) * k as f32 / 2.0;
                    window.paint_quad(fill(Bounds::new(point(px(x0), px(y)), size(px(w), px(1.))), theme::hex(0xffffff, 0.05)));
                }
                if values.len() < 2 {
                    return;
                }
                let step = w / (slots.max(2) - 1) as f32;
                let start = x0 + w - step * (values.len() - 1) as f32;
                let top = |v: f64| y0 + 1.0 + (h - 2.0) * (1.0 - (v / max).clamp(0.0, 1.0) as f32);
                let pts: Vec<_> = values.iter().enumerate().map(|(i, &v)| point(px(start + step * i as f32), px(top(v)))).collect();

                let mut area = PathBuilder::fill();
                area.move_to(point(pts[0].x, px(y0 + h)));
                for p in &pts {
                    area.line_to(*p);
                }
                area.line_to(point(pts[pts.len() - 1].x, px(y0 + h)));
                area.close();
                if let Ok(path) = area.build() {
                    let grad = linear_gradient(180., linear_color_stop(theme::hex(color::PRIMARY, 0.45), 0.), linear_color_stop(theme::hex(color::PRIMARY, 0.02), 1.));
                    window.paint_path(path, grad);
                }
                let mut stroke = PathBuilder::stroke(px(1.5));
                stroke.add_polygon(&pts, false);
                if let Ok(path) = stroke.build() {
                    window.paint_path(path, theme::hex(0x6ea4ff, 1.0));
                }
            },
        )
        .size_full(),
    )
}

const THUMB: f32 = 4.;
const INSET: f32 = 2.;
const MIN_THUMB: f32 = 24.;

/// A scrolling column with ct's slim bar on its right edge.
pub fn slim_scroll(id: impl Into<ElementId>, handle: &ScrollHandle, body: impl IntoElement) -> Stateful<Div> {
    let painted = handle.clone();
    div()
        .id(id)
        .relative()
        .size_full()
        .min_h_0()
        .overflow_y_scroll()
        .track_scroll(handle)
        .child(body)
        .child(canvas(|_, _, _| (), move |_, _, window, _| paint_thumb(&painted, window)).absolute().top_0().right_0().w(px(THUMB + INSET * 2.)).h_full())
}

/// The thumb in window coordinates, read from the handle at paint time.
fn paint_thumb(handle: &ScrollHandle, window: &mut Window) {
    let area = handle.bounds();
    let extent = f32::from(handle.max_offset().height);
    let view = f32::from(area.size.height);
    if extent <= 0. || view <= 0. {
        return;
    }
    let hovered = area.contains(&window.mouse_position());
    let color = theme::hex(0xffffff, if hovered { 0.22 } else { 0.10 });
    let track = view - INSET * 2.;
    let thumb_len = (track * view / (view + extent)).clamp(MIN_THUMB.min(track), track);
    let progress = (-f32::from(handle.offset().y) / extent).clamp(0., 1.);
    let y = f32::from(area.top()) + INSET + (track - thumb_len) * progress;
    let x = f32::from(area.right()) - INSET - THUMB;
    window.paint_quad(fill(Bounds::new(point(px(x), px(y)), size(px(THUMB), px(thumb_len))), color).corner_radii(Corners::all(px(THUMB / 2.))));
}
