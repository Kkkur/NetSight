use gpui::{AnyElement, Context, Div, FontWeight, ParentElement, SharedString, Styled, div, prelude::*, px, relative};

use super::ranked;
use crate::fmt;
use crate::ui::Dashboard;
use crate::ui::data::{Bar, History, Quality, SLOW_MS};
use crate::ui::theme::{self, color, text};
use crate::ui::widgets::{card, card_head, dot, label, legend, sub, value};

pub fn history(d: &Dashboard, cx: &mut Context<Dashboard>) -> AnyElement {
    let Some(h) = d.history.as_ref() else {
        return card().child(sub("Loading history…")).into_any_element();
    };
    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(stats(h))
        .child(usage(d, h, cx))
        .child(slow(h))
        .child(
            div()
                .flex()
                .items_start()
                .gap(px(12.))
                .child(card().flex_1().min_w_0().child(card_head("Top PC apps", div())).child(ranked(&h.pc_apps, color::BLUE, "Nothing recorded yet.")))
                .child(card().flex_1().min_w_0().child(card_head("Top phone apps", div())).child(ranked(&h.phone_apps, color::CYAN, if h.phone_seen { "Phone apps were quiet." } else { "No phone recorded." }))),
        )
        .into_any_element()
}

fn stats(h: &History) -> Div {
    let stat = |name: &'static str, v: String, note: &'static str, tone: u32| {
        card()
            .flex_1()
            .min_w_0()
            .gap(px(6.))
            .child(div().flex().items_center().gap(px(8.)).child(dot(tone, 8.)).child(label(name)))
            .child(value(&v, text::TITLE, theme::fg()))
            .child(sub(note))
    };
    let phone = |b: i64| if h.phone_seen { fmt::bytes(b) } else { "—".into() };
    div()
        .flex()
        .gap(px(12.))
        .child(stat("This PC", fmt::bytes(h.pc), "Internet adapter", color::BLUE))
        .child(stat("Phone apps", phone(h.own), "Not counting this PC", color::CYAN))
        .child(stat("Cellular", phone(h.cell), "Everything the phone used", color::IDLE))
}

fn bar_summary(b: &Bar) -> String {
    let ping = b.ping.map_or(String::new(), |p| format!(" · {} ms", p.round() as i64));
    format!("{} · PC {} · phone {}{ping}", b.name, fmt::bytes(b.pc), fmt::bytes(b.own))
}

fn usage(d: &Dashboard, h: &History, cx: &mut Context<Dashboard>) -> Div {
    let hover = d.bar_hover.filter(|i| *i < h.bars.len());
    let head = match hover {
        Some(i) => bar_summary(&h.bars[i]),
        None => format!("Total · PC {} · phone {}", fmt::bytes(h.pc), if h.phone_seen { fmt::bytes(h.own) } else { "—".into() }),
    };
    let top = h.bars.iter().map(|b| b.pc + b.own).max().unwrap_or(0).max(1) as f32;
    let gap = if h.bars.len() > 24 { 2. } else { 3. };
    let mut columns = div().flex().items_end().gap(px(gap)).h(px(140.)).border_b_1().border_color(theme::white(0.12));
    let mut dots = div().flex().gap(px(gap));
    let mut axis = div().flex().gap(px(gap));
    for (i, b) in h.bars.iter().enumerate() {
        let total = b.pc + b.own;
        let lit = match hover {
            Some(x) => x == i,
            None => i == h.current,
        };
        let alpha = if lit { 1.0 } else { 0.55 };
        let share = if total > 0 { (total as f32 / top).max(0.025) } else { 0.0 };
        let own_share = if total > 0 { b.own as f32 / total as f32 } else { 0.0 };
        columns = columns.child(
            div()
                .id(("bar", i))
                .flex()
                .flex_col()
                .justify_end()
                .flex_1()
                .min_w_0()
                .h_full()
                .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                    if *over {
                        this.bar_hover = Some(i);
                    } else if this.bar_hover == Some(i) {
                        this.bar_hover = None;
                    }
                    cx.notify();
                }))
                .when(total > 0, |c| {
                    c.child(
                        div()
                            .flex()
                            .flex_col()
                            .w_full()
                            .h(relative(share))
                            .rounded_t(px(3.))
                            .overflow_hidden()
                            .when(own_share > 0.0, |s| s.child(div().w_full().h(relative(own_share)).bg(theme::hex(color::CYAN, alpha))))
                            .child(div().w_full().flex_1().bg(theme::hex(color::BLUE, alpha))),
                    )
                }),
        );
        let tone = if b.quality == Quality::Unknown { theme::white(0.12) } else { theme::hex(b.quality.tone(), if lit { 1.0 } else { 0.8 }) };
        dots = dots.child(div().flex().flex_1().min_w_0().justify_center().child(div().size(px(5.)).rounded_full().bg(tone)));
        axis = axis.child(
            div()
                .flex()
                .flex_1()
                .min_w_0()
                .justify_center()
                .whitespace_nowrap()
                .text_size(text::CAPTION)
                .text_color(if lit { theme::fg() } else { theme::tertiary() })
                .child(SharedString::from(b.axis.clone())),
        );
    }
    card()
        .gap(px(12.))
        .child(card_head("Data used", div().text_size(text::FOOTNOTE).text_color(theme::secondary()).whitespace_nowrap().child(head)))
        .child(div().flex().flex_col().gap(px(8.)).child(columns).child(dots).child(axis))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(16.))
                .child(legend("This PC", color::BLUE))
                .child(legend("Phone apps", color::CYAN))
                .child(div().flex_1())
                .child(div().text_size(text::CAPTION).text_color(theme::tertiary()).child("Dots show ping quality")),
        )
}

fn slow(h: &History) -> Div {
    let count = match h.slow_count {
        0 => String::new(),
        1 => "1 in total".to_string(),
        n => format!("{n} in total"),
    };
    let mut c = card().gap(px(10.)).child(card_head("Slow moments", label(count)));
    if h.slow.is_empty() {
        return c.child(div().flex().items_center().gap(px(10.)).child(dot(color::GREEN, 8.)).child(div().text_size(text::BODY).child(format!("No slow moments. Ping stayed under {SLOW_MS} ms."))));
    }
    for s in &h.slow {
        c = c.child(
            div().flex().items_center().gap(px(10.)).child(dot(color::RED, 8.)).child(div().flex_1().min_w_0().text_size(text::BODY).font_weight(FontWeight::NORMAL).truncate().child(SharedString::from(s.clone()))),
        );
    }
    c
}
