use std::f32::consts::{FRAC_PI_2, TAU};

use gpui::{
    App, Bounds, BoxShadow, ClickEvent, Corners, Div, ElementId, FontWeight, Hsla, PathBuilder, Pixels, ScrollHandle, SharedString, Stateful, Window, canvas,
    div, fill, linear_color_stop, linear_gradient, point, prelude::*, px, relative, size,
};

use super::glass::{GlassStyle, glass_card};
use super::theme::{self, color, radius, text};

pub fn icon(glyph: char, size: Pixels, tone: Hsla) -> Div {
    div().flex_none().font_family(theme::ICONS).text_size(size).line_height(size).text_color(tone).child(glyph.to_string())
}

pub fn card() -> Div {
    glass_card(&GlassStyle::card()).flex().flex_col().gap(px(12.)).p(px(16.))
}

pub fn heading(title: impl Into<SharedString>) -> Div {
    let title: SharedString = title.into();
    div().text_size(text::XS).font_weight(FontWeight::SEMIBOLD).text_color(theme::muted_fg()).whitespace_nowrap().child(SharedString::from(title.to_uppercase()))
}

pub fn card_title(title: impl Into<SharedString>, tone: u32) -> Div {
    div().flex().items_center().gap(px(8.)).child(dot(tone, 6.)).child(heading(title))
}

pub fn sub(text: impl Into<SharedString>) -> Div {
    div().text_size(text::SM).text_color(theme::muted_fg()).truncate().child(text.into())
}

pub fn dot(tone: u32, size: f32) -> Div {
    div().flex_none().size(px(size)).rounded_full().bg(theme::hex(tone, 1.0)).shadow(glow(tone, size, 0.7))
}

pub fn glow(tone: u32, blur: f32, alpha: f32) -> Vec<BoxShadow> {
    vec![BoxShadow { color: theme::hex(tone, alpha), offset: point(px(0.), px(0.)), blur_radius: px(blur), spread_radius: px(0.) }]
}

pub fn pill(label: impl Into<SharedString>, tone: u32) -> Div {
    let label: SharedString = label.into();
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(7.))
        .h(px(26.))
        .px(px(11.))
        .rounded_full()
        .bg(theme::hex(tone, 0.14))
        .border_1()
        .border_color(theme::hex(tone, 0.32))
        .text_size(text::SM)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme::hex(tone, 1.0))
        .whitespace_nowrap()
        .child(dot(tone, 7.))
        .child(label)
}

pub fn chip(label: impl Into<SharedString>) -> Div {
    let label: SharedString = label.into();
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(px(24.))
        .px(px(10.))
        .rounded_full()
        .bg(theme::white(0.06))
        .border_1()
        .border_color(theme::white(0.08))
        .text_size(text::SM)
        .whitespace_nowrap()
        .child(label)
}

pub fn big_value(value: &str, size: Pixels, tone: Hsla) -> Div {
    let (num, unit) = value.rsplit_once(' ').unwrap_or((value, ""));
    div()
        .flex()
        .items_baseline()
        .gap(px(5.))
        .whitespace_nowrap()
        .child(div().text_size(size).line_height(size * 1.15).font_weight(FontWeight::SEMIBOLD).text_color(tone).child(num.to_string()))
        .child(div().text_size(text::BASE).text_color(theme::muted_fg()).child(unit.to_string()))
}

pub fn line(label: impl Into<SharedString>, value: impl IntoElement) -> Div {
    let label: SharedString = label.into();
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .min_h(px(22.))
        .text_size(text::BASE)
        .child(div().flex_none().whitespace_nowrap().text_color(theme::muted_fg()).child(label))
        .child(div().flex_1().min_w_0().flex().justify_end().text_right().text_color(theme::fg()).child(value))
}

pub fn rates(down: String, up: String) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .whitespace_nowrap()
        .child(div().flex().items_center().gap(px(4.)).child(icon(theme::glyph::DOWN, px(10.), theme::primary())).child(down))
        .child(div().flex().items_center().gap(px(4.)).child(icon(theme::glyph::UP, px(10.), theme::hex(color::VIOLET, 1.0))).child(up))
}

fn track() -> Div {
    div().w_full().h(px(4.)).rounded_full().bg(theme::white(0.06)).overflow_hidden().flex()
}

pub fn bar(share: f32, tone: u32) -> Div {
    let share = share.clamp(0.0, 1.0).max(0.015);
    track().child(
        div().h_full().w(relative(share)).rounded_full().bg(linear_gradient(90., linear_color_stop(theme::hex(tone, 0.55), 0.), linear_color_stop(theme::hex(tone, 1.0), 1.))),
    )
}

pub fn split_bar(down: f32, up: f32) -> Div {
    let (down, up) = (down.clamp(0.0, 1.0), up.clamp(0.0, 1.0));
    let down = if down + up < 0.015 { 0.015 } else { down };
    track()
        .child(div().h_full().w(relative(down)).bg(linear_gradient(90., linear_color_stop(theme::hex(color::PRIMARY, 0.6), 0.), linear_color_stop(theme::primary(), 1.))))
        .child(div().h_full().w(relative(up)).bg(theme::hex(color::VIOLET, 1.0)))
}

pub fn avatar(name: &str, size: f32) -> Div {
    let tone = color::AVATARS[name.bytes().fold(0usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize)) % color::AVATARS.len()];
    let letter = name.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().to_string()).unwrap_or_else(|| "?".into());
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(size))
        .rounded(radius::MD)
        .bg(linear_gradient(135., linear_color_stop(theme::hex(tone, 0.38), 0.), linear_color_stop(theme::hex(tone, 0.16), 1.)))
        .border_1()
        .border_color(theme::hex(tone, 0.35))
        .text_size(px(size * 0.45))
        .font_weight(FontWeight::BOLD)
        .text_color(theme::hex(tone, 1.0))
        .child(letter)
}

pub fn segment(id: impl Into<ElementId>, label: &'static str, on: bool, large: bool, click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .h(px(if large { 34. } else { 26. }))
        .min_w(px(if large { 74. } else { 48. }))
        .px(px(12.))
        .rounded(radius::MD)
        .text_size(if large { text::MD } else { text::SM })
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .when(on, |d| {
            d.bg(linear_gradient(180., linear_color_stop(theme::hex(0x6aa1ff, 1.0), 0.), linear_color_stop(theme::primary(), 1.)))
                .text_color(theme::white(1.0))
                .shadow(vec![BoxShadow { color: theme::hex(color::PRIMARY, 0.5), offset: point(px(0.), px(2.)), blur_radius: px(12.), spread_radius: px(0.) }])
        })
        .when(!on, |d| d.text_color(theme::muted_fg()).hover(|s| s.bg(theme::hover_bg()).text_color(theme::fg())))
        .on_click(click)
        .child(label)
}

pub fn button(id: impl Into<ElementId>, label: impl Into<SharedString>, primary: bool, click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Stateful<Div> {
    let label: SharedString = label.into();
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(px(28.))
        .px(px(14.))
        .rounded(radius::MD)
        .text_size(text::SM)
        .font_weight(FontWeight::SEMIBOLD)
        .whitespace_nowrap()
        .cursor_pointer()
        .border_1()
        .when(primary, |d| {
            d.bg(linear_gradient(180., linear_color_stop(theme::hex(0x6aa1ff, 1.0), 0.), linear_color_stop(theme::primary(), 1.)))
                .border_color(theme::hex(0x8ab4ff, 0.5))
                .text_color(theme::white(1.0))
                .hover(|s| s.shadow(glow(color::PRIMARY, 12., 0.5)))
        })
        .when(!primary, |d| d.bg(theme::white(0.06)).border_color(theme::white(0.1)).text_color(theme::fg()).hover(|s| s.bg(theme::white(0.1))))
        .on_click(click)
        .child(label)
}

pub fn ring(share: Option<f32>, tone: Hsla, size: Pixels, stroke: f32) -> Div {
    div().flex_none().size(size).child(
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let r = f32::from(bounds.size.width.min(bounds.size.height)) / 2.0 - stroke / 2.0 - 0.5;
                let center = bounds.center();
                let at = |angle: f32| point(center.x + px(r * angle.cos()), center.y + px(r * angle.sin()));
                const SEGMENTS: f32 = 96.;
                let mut track = PathBuilder::stroke(px(stroke));
                let full: Vec<_> = (0..SEGMENTS as usize).map(|i| at(-FRAC_PI_2 + TAU * i as f32 / SEGMENTS)).collect();
                track.add_polygon(&full, true);
                if let Ok(path) = track.build() {
                    window.paint_path(path, theme::white(0.08));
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

pub struct Series {
    pub values: Vec<f64>,
    pub tone: u32,
}

pub fn chart(series: Vec<Series>, max: f64, slots: usize, height: Pixels) -> Div {
    div().w_full().h(height).child(
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let (x0, y0) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
                let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
                for k in 0..4 {
                    let y = (y0 + (h - 1.0) * k as f32 / 3.0).round();
                    window.paint_quad(fill(Bounds::new(point(px(x0), px(y)), size(px(w), px(1.))), theme::white(if k == 3 { 0.10 } else { 0.04 })));
                }
                let step = w / (slots.max(2) - 1) as f32;
                for s in &series {
                    if s.values.len() < 2 {
                        continue;
                    }
                    let start = x0 + w - step * (s.values.len() - 1) as f32;
                    let top = |v: f64| y0 + 2.0 + (h - 3.0) * (1.0 - (v / max).clamp(0.0, 1.0) as f32);
                    let pts: Vec<_> = s.values.iter().enumerate().map(|(i, &v)| point(px(start + step * i as f32), px(top(v)))).collect();
                    let mut area = PathBuilder::fill();
                    area.move_to(point(pts[0].x, px(y0 + h)));
                    for p in &pts {
                        area.line_to(*p);
                    }
                    area.line_to(point(pts[pts.len() - 1].x, px(y0 + h)));
                    area.close();
                    if let Ok(path) = area.build() {
                        window.paint_path(path, linear_gradient(180., linear_color_stop(theme::hex(s.tone, 0.42), 0.), linear_color_stop(theme::hex(s.tone, 0.0), 1.)));
                    }
                    let mut stroke = PathBuilder::stroke(px(1.75));
                    stroke.add_polygon(&pts, false);
                    if let Ok(path) = stroke.build() {
                        window.paint_path(path, theme::hex(s.tone, 1.0));
                    }
                    let last = pts[pts.len() - 1];
                    window.paint_quad(fill(Bounds::new(point(last.x - px(3.), last.y - px(3.)), size(px(6.), px(6.))), theme::hex(s.tone, 1.0)).corner_radii(Corners::all(px(3.))));
                }
            },
        )
        .size_full(),
    )
}

const THUMB: f32 = 4.;
const INSET: f32 = 3.;
const MIN_THUMB: f32 = 28.;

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

fn paint_thumb(handle: &ScrollHandle, window: &mut Window) {
    let area = handle.bounds();
    let extent = f32::from(handle.max_offset().height);
    let view = f32::from(area.size.height);
    if extent <= 0. || view <= 0. {
        return;
    }
    let hovered = area.contains(&window.mouse_position());
    let tone = theme::white(if hovered { 0.24 } else { 0.10 });
    let track = view - INSET * 2.;
    let thumb_len = (track * view / (view + extent)).clamp(MIN_THUMB.min(track), track);
    let progress = (-f32::from(handle.offset().y) / extent).clamp(0., 1.);
    let y = f32::from(area.top()) + INSET + (track - thumb_len) * progress;
    let x = f32::from(area.right()) - INSET - THUMB;
    window.paint_quad(fill(Bounds::new(point(px(x), px(y)), size(px(THUMB), px(thumb_len))), tone).corner_radii(Corners::all(px(THUMB / 2.))));
}
