use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, BoxShadow, ClickEvent, Context, Corners, Div, ElementId, FontWeight, Hsla, PathBuilder, Pixels, ScrollHandle, SharedString, Stateful,
    Window, canvas, div, fill, linear_color_stop, linear_gradient, point, prelude::*, px, relative, size,
};

use super::Dashboard;
use super::data::Quality;
use super::glass::{Material, surface};
use super::theme::{self, color, radius, text};

pub fn icon(glyph: char, size: Pixels, tone: Hsla) -> Div {
    div().flex_none().font_family(theme::ICONS).text_size(size).line_height(size).text_color(tone).child(glyph.to_string())
}

pub fn card() -> Div {
    surface(Material::card(), radius::XL).flex().flex_col().gap(px(12.)).p(px(18.))
}

pub fn title(t: impl Into<SharedString>) -> Div {
    div().text_size(text::HEADLINE).font_weight(FontWeight::SEMIBOLD).text_color(theme::fg()).truncate().child(t.into())
}

pub fn label(t: impl Into<SharedString>) -> Div {
    div().text_size(text::CAPTION).font_weight(FontWeight::MEDIUM).text_color(theme::secondary()).whitespace_nowrap().child(t.into())
}

pub fn sub(t: impl Into<SharedString>) -> Div {
    div().text_size(text::FOOTNOTE).text_color(theme::secondary()).truncate().child(t.into())
}

pub fn note(t: impl Into<SharedString>) -> Div {
    div().text_size(text::FOOTNOTE).line_height(px(18.)).text_color(theme::tertiary()).child(t.into())
}

pub fn card_head(t: impl Into<SharedString>, trailing: impl IntoElement) -> Div {
    div().flex().items_center().justify_between().gap(px(12.)).min_h(px(22.)).child(div().flex_1().min_w_0().child(title(t))).child(trailing)
}

pub fn value(v: &str, size: Pixels, tone: Hsla) -> Div {
    let (num, unit) = v.rsplit_once(' ').unwrap_or((v, ""));
    div()
        .flex()
        .items_baseline()
        .gap(px(4.))
        .whitespace_nowrap()
        .child(div().text_size(size).line_height(size * 1.12).font_weight(FontWeight::SEMIBOLD).text_color(tone).child(num.to_string()))
        .when(!unit.is_empty(), |d| d.child(div().text_size(text::FOOTNOTE).font_weight(FontWeight::MEDIUM).text_color(theme::secondary()).child(unit.to_string())))
}

pub fn dot(tone: u32, size: f32) -> Div {
    div().flex_none().size(px(size)).rounded_full().bg(theme::tone(tone))
}

pub fn glow(tone: u32, blur: f32, alpha: f32) -> Vec<BoxShadow> {
    vec![BoxShadow { color: theme::hex(tone, alpha), offset: point(px(0.), px(0.)), blur_radius: px(blur), spread_radius: px(0.) }]
}

pub fn pill(t: impl Into<SharedString>, tone: u32) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(6.))
        .h(px(24.))
        .px(px(10.))
        .rounded_full()
        .bg(theme::hex(tone, 0.15))
        .text_size(text::CAPTION)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme::tone(tone))
        .whitespace_nowrap()
        .child(dot(tone, 6.))
        .child(t.into())
}

pub fn chip(t: impl Into<SharedString>) -> Div {
    surface(Material::control(), px(12.)).flex().flex_none().items_center().h(px(24.)).px(px(10.)).text_size(text::CAPTION).whitespace_nowrap().child(t.into())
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
        .rounded(px(size * 0.32))
        .bg(linear_gradient(180., linear_color_stop(theme::hex(tone, 0.34), 0.), linear_color_stop(theme::hex(tone, 0.16), 1.)))
        .text_size(px((size * 0.44).max(11.)))
        .font_weight(FontWeight::BOLD)
        .text_color(theme::tone(tone))
        .child(letter)
}

fn track(h: f32) -> Div {
    div().flex().w_full().h(px(h)).rounded_full().bg(theme::white(0.07)).overflow_hidden()
}

pub fn bar(share: f32, tone: u32) -> Div {
    let share = share.clamp(0.0, 1.0).max(0.02);
    track(6.).child(div().h_full().w(relative(share)).rounded_full().bg(theme::tone(tone)))
}

pub fn share_bar(down: f32, up: f32) -> Div {
    let down = down.clamp(0.0, 1.0);
    let up = up.clamp(0.0, 1.0 - down);
    let down = if down + up < 0.02 { 0.02 } else { down };
    track(6.).child(div().h_full().w(relative(down)).bg(theme::tone(color::BLUE))).child(div().h_full().w(relative(up)).bg(theme::tone(color::VIOLET)))
}

pub fn split_bar(parts: &[(f32, u32)], h: f32) -> Div {
    let total: f32 = parts.iter().map(|p| p.0.max(0.0)).sum();
    let mut t = track(h).gap(px(2.));
    if total <= 0.0 {
        return t;
    }
    for (share, tone) in parts {
        if *share > 0.0 {
            t = t.child(div().h_full().w(relative(share / total)).bg(theme::tone(*tone)));
        }
    }
    t
}

pub fn legend(t: impl Into<SharedString>, tone: u32) -> Div {
    div().flex().items_center().gap(px(6.)).text_size(text::CAPTION).text_color(theme::secondary()).whitespace_nowrap().child(dot(tone, 8.)).child(t.into())
}

pub fn segmented(
    d: &Dashboard,
    cx: &mut Context<Dashboard>,
    key: &'static str,
    labels: &[&'static str],
    selected: Option<usize>,
    seg_w: f32,
    large: bool,
    on: impl Fn(&mut Dashboard, usize, &mut Context<Dashboard>) + 'static,
) -> Div {
    let h = if large { 36. } else { 30. };
    let pad = 3.;
    let inner = h - pad * 2.;
    let x = selected.map(|s| d.glide(key, s as f32 * seg_w));
    let on = Rc::new(on);
    let mut row = div().relative().flex().h_full();
    for (i, name) in labels.iter().enumerate() {
        let on = on.clone();
        let current = selected == Some(i);
        row = row.child(
            div()
                .id((key, i))
                .flex()
                .items_center()
                .justify_center()
                .w(px(seg_w))
                .h_full()
                .rounded(px(inner / 2.))
                .text_size(if large { text::BODY } else { text::FOOTNOTE })
                .font_weight(if current { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                .text_color(if current { theme::fg() } else { theme::secondary() })
                .cursor_pointer()
                .when(!current, |s| s.hover(|s| s.text_color(theme::fg()).bg(theme::white(0.04))).active(|s| s.bg(theme::white(0.08))))
                .on_click(cx.listener(move |this, _, _, cx| on(this, i, cx)))
                .child(*name),
        );
    }
    surface(Material::well(), px(h / 2.))
        .flex_none()
        .w(px(seg_w * labels.len() as f32 + pad * 2.))
        .h(px(h))
        .p(px(pad))
        .when_some(x, |d, x| d.child(surface(Material::control(), px(inner / 2.)).absolute().top(px(pad)).left(px(pad + x)).w(px(seg_w)).h(px(inner))))
        .child(row)
}

pub fn switch(d: &Dashboard, cx: &mut Context<Dashboard>, key: &'static str, on: bool, set: impl Fn(&mut Dashboard, bool, &mut Context<Dashboard>) + 'static) -> Stateful<Div> {
    let x = d.glide(key, if on { 18. } else { 2. });
    let base = if on {
        div().relative().rounded(px(12.)).bg(linear_gradient(180., linear_color_stop(theme::hex(0x46e08c, 1.0), 0.), linear_color_stop(theme::tone(color::GREEN), 1.)))
    } else {
        surface(Material::well(), px(12.))
    };
    base.id(key)
        .flex_none()
        .w(px(40.))
        .h(px(24.))
        .cursor_pointer()
        .child(
            div()
                .absolute()
                .top(px(2.))
                .left(px(x))
                .size(px(20.))
                .rounded_full()
                .bg(theme::white(0.96))
                .shadow(vec![BoxShadow { color: theme::black(0.35), offset: point(px(0.), px(1.)), blur_radius: px(3.), spread_radius: px(0.) }]),
        )
        .on_click(cx.listener(move |this, _, _, cx| set(this, !on, cx)))
}

pub fn button(id: impl Into<ElementId>, t: impl Into<SharedString>, primary: bool, click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Stateful<Div> {
    let base = if primary {
        div()
            .id(id)
            .relative()
            .rounded(px(15.))
            .bg(linear_gradient(180., linear_color_stop(theme::hex(0x6aadff, 1.0), 0.), linear_color_stop(theme::tone(color::BLUE), 1.)))
            .text_color(theme::white(1.0))
            .hover(|s| s.bg(theme::hex(0x6aadff, 1.0)))
            .active(|s| s.bg(theme::hex(0x3a82e0, 1.0)))
    } else {
        surface(Material::control(), px(15.)).id(id).text_color(theme::fg()).hover(|s| s.bg(theme::white(0.13))).active(|s| s.bg(theme::white(0.06)))
    };
    base.flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(px(30.))
        .px(px(14.))
        .text_size(text::FOOTNOTE)
        .font_weight(FontWeight::SEMIBOLD)
        .whitespace_nowrap()
        .cursor_pointer()
        .on_click(click)
        .child(t.into())
}

pub fn round_button(id: impl Into<ElementId>, glyph: char, click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Stateful<Div> {
    surface(Material::control(), px(13.))
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(26.))
        .cursor_pointer()
        .hover(|s| s.bg(theme::white(0.13)))
        .active(|s| s.bg(theme::white(0.06)))
        .on_click(click)
        .child(icon(glyph, px(10.), theme::fg()))
}

pub fn row(t: impl Into<SharedString>, detail: Option<SharedString>, control: impl IntoElement) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(16.))
        .min_h(px(52.))
        .py(px(10.))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(px(2.))
                .child(div().text_size(text::BODY).text_color(theme::fg()).child(t.into()))
                .when_some(detail, |d, detail| d.child(div().text_size(text::FOOTNOTE).line_height(px(18.)).text_color(theme::secondary()).child(detail))),
        )
        .child(div().flex().flex_none().items_center().gap(px(8.)).child(control))
}

pub fn separator() -> Div {
    div().h(px(1.)).flex_none().bg(theme::white(0.07))
}

pub fn list_card(rows: Vec<AnyElement>) -> Div {
    let mut c = surface(Material::card(), radius::XL).flex().flex_col().px(px(18.)).py(px(4.));
    for (i, r) in rows.into_iter().enumerate() {
        if i > 0 {
            c = c.child(separator());
        }
        c = c.child(r);
    }
    c
}

pub fn section(name: &'static str, body: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(div().pl(px(4.)).text_size(text::FOOTNOTE).font_weight(FontWeight::SEMIBOLD).text_color(theme::secondary()).child(name))
        .child(body)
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
                let full: Vec<_> = (0..SEGMENTS as usize).map(|i| at(-FRAC_PI_2 + TAU * i as f32 / SEGMENTS)).collect();
                let mut back = PathBuilder::stroke(px(stroke));
                back.add_polygon(&full, true);
                if let Ok(path) = back.build() {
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

fn slot_x(x0: f32, w: f32, slots: usize, s: usize) -> f32 {
    x0 + (s as f32 + 0.5) * w / slots as f32
}

pub fn area_chart(down: Vec<f64>, up: Vec<f64>, max: f64, slots: usize, height: Pixels) -> Div {
    div().w_full().h(height).child(
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let (x0, y0) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
                let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
                for (k, alpha) in [(0.0, 0.05), (0.5, 0.05), (1.0, 0.12)] {
                    let y = (y0 + (h - 1.0) * k).round();
                    window.paint_quad(fill(Bounds::new(point(px(x0), px(y)), size(px(w), px(1.))), theme::white(alpha)));
                }
                let top = |v: f64| y0 + 2.0 + (h - 3.0) * (1.0 - (v / max).clamp(0.0, 1.0) as f32);
                let points = |values: &[f64]| -> Vec<_> {
                    let offset = slots.saturating_sub(values.len());
                    values.iter().enumerate().map(|(i, &v)| point(px(slot_x(x0, w, slots, offset + i)), px(top(v)))).collect()
                };
                let pts = points(&down);
                if pts.len() >= 2 {
                    let mut area = PathBuilder::fill();
                    area.move_to(point(pts[0].x, px(y0 + h)));
                    for p in &pts {
                        area.line_to(*p);
                    }
                    area.line_to(point(pts[pts.len() - 1].x, px(y0 + h)));
                    area.close();
                    if let Ok(path) = area.build() {
                        window.paint_path(path, linear_gradient(180., linear_color_stop(theme::hex(color::BLUE, 0.40), 0.), linear_color_stop(theme::hex(color::BLUE, 0.02), 1.)));
                    }
                    let mut line = PathBuilder::stroke(px(1.75));
                    line.add_polygon(&pts, false);
                    if let Ok(path) = line.build() {
                        window.paint_path(path, theme::tone(color::BLUE));
                    }
                }
                let ups = points(&up);
                if ups.len() >= 2 {
                    let mut line = PathBuilder::stroke(px(1.5));
                    line.add_polygon(&ups, false);
                    if let Ok(path) = line.build() {
                        window.paint_path(path, theme::tone(color::VIOLET));
                    }
                }
            },
        )
        .size_full(),
    )
}

pub fn ping_strip(pings: Vec<Option<i64>>, slots: usize, height: Pixels) -> Div {
    div().w_full().h(height).child(
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let (x0, y0) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
                let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
                let slot = w / slots as f32;
                let bar_w = (slot - 1.0).max(1.0);
                let offset = slots.saturating_sub(pings.len());
                for (i, p) in pings.iter().enumerate() {
                    let x = x0 + (offset + i) as f32 * slot + (slot - bar_w) / 2.0;
                    let (share, tone) = match p {
                        Some(ms) => (((*ms).min(300) as f32 / 300.0).max(0.12), Quality::of(Some(*ms), 0).tone()),
                        None => (1.0, color::RED),
                    };
                    let bh = (h * share).max(3.0);
                    window.paint_quad(fill(Bounds::new(point(px(x), px(y0 + h - bh)), size(px(bar_w), px(bh))), theme::hex(tone, 0.85)).corner_radii(Corners::all(px((bar_w / 2.0).min(1.5)))));
                }
            },
        )
        .size_full(),
    )
}

pub fn empty_state(glyph: char, heading: &'static str, lines: Vec<SharedString>) -> Div {
    card()
        .items_center()
        .py(px(36.))
        .gap(px(10.))
        .child(surface(Material::control(), px(32.)).flex().items_center().justify_center().size(px(64.)).child(icon(glyph, px(26.), theme::secondary())))
        .child(div().text_size(text::TITLE3).font_weight(FontWeight::SEMIBOLD).child(heading))
        .children(lines.into_iter().map(|l| div().max_w(px(420.)).text_center().text_size(text::BODY).line_height(px(20.)).text_color(theme::secondary()).child(l)))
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
    let tone = theme::white(if hovered { 0.26 } else { 0.12 });
    let track = view - INSET * 2.;
    let thumb_len = (track * view / (view + extent)).clamp(MIN_THUMB.min(track), track);
    let progress = (-f32::from(handle.offset().y) / extent).clamp(0., 1.);
    let y = f32::from(area.top()) + INSET + (track - thumb_len) * progress;
    let x = f32::from(area.right()) - INSET - THUMB;
    window.paint_quad(fill(Bounds::new(point(px(x), px(y)), size(px(THUMB), px(thumb_len))), tone).corner_radii(Corners::all(px(THUMB / 2.))));
}
