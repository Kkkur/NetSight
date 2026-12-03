use gpui::{AnyElement, Div, FontWeight, ParentElement, SharedString, Styled, div, prelude::*, px};

use super::ranked;
use crate::fmt;
use crate::ui::Dashboard;
use crate::ui::data::{Live, short_app, sinr_share, sinr_tone, sinr_word};
use crate::ui::theme::{self, color, glyph, text};
use crate::ui::widgets::{card, card_head, empty_state, icon, label, legend, note, pill, ring, separator, split_bar, sub, value};

pub fn phone(d: &Dashboard, live: &Live) -> AnyElement {
    let mut col = div().flex().flex_col().gap(px(12.));
    if live.phone_missing() {
        col = col.child(empty_state(
            glyph::PHONE,
            "No phone linked",
            vec![
                SharedString::from(format!("{}.", live.phone_hint())),
                "Plug the phone in over USB, turn on USB debugging in Developer options, then allow this PC when the phone asks.".into(),
            ],
        ));
        if d.today.phone_seen {
            col = col.child(today(d));
        }
        return col.into_any_element();
    }
    col.child(signal(live)).child(flow(live)).child(today(d)).into_any_element()
}

fn signal_block(band: &'static str, sinr: Option<i64>, rsrp: Option<i64>) -> Div {
    let tone = sinr_tone(sinr);
    div()
        .flex()
        .flex_1()
        .min_w_0()
        .items_center()
        .gap(px(16.))
        .child(
            div().relative().flex_none().size(px(76.)).child(ring(sinr_share(sinr), theme::tone(tone), px(76.), 6.)).child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .child(div().text_size(text::TITLE3).font_weight(FontWeight::SEMIBOLD).text_color(theme::tone(tone)).child(sinr.map_or("—".into(), |s| s.to_string())))
                    .child(div().text_size(text::CAPTION).text_color(theme::secondary()).child("dB")),
            ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .gap(px(2.))
                .child(div().text_size(text::HEADLINE).font_weight(FontWeight::SEMIBOLD).child(band))
                .child(div().text_size(text::FOOTNOTE).text_color(theme::tone(tone)).child(if sinr.is_some() { sinr_word(sinr) } else { "Not in use" }))
                .child(sub(rsrp.map_or("RSRP —".to_string(), |r| format!("RSRP {r} dBm")))),
        )
}

fn signal(live: &Live) -> Div {
    let p = &live.v["phone"];
    let main = live.signal();
    card()
        .gap(px(16.))
        .child(card_head("Signal", pill(sinr_word(main.sinr), sinr_tone(main.sinr))))
        .child(div().flex().gap(px(16.)).child(signal_block("5G", p["nr"]["sinr"].as_i64(), p["nr"]["rsrp"].as_i64())).child(signal_block("4G", p["lte"]["sinr"].as_i64(), p["lte"]["rsrp"].as_i64())))
        .child(note("Signal quality (SINR): 13 dB and up is good, 0 to 13 is fair, below 0 is poor."))
}

fn flow(live: &Live) -> Div {
    let p = &live.v["phone"];
    let f = |k: &str| p[k].as_f64().unwrap_or(0.0);
    let to_pc = f("to_pc_bps") + f("from_pc_bps");
    let own = f("own_down_bps") + f("own_up_bps");
    let rate = |g: char, tone: u32, bps: f64| div().flex().items_center().gap(px(6.)).child(icon(g, px(11.), theme::tone(tone))).child(value(&fmt::rate(bps), text::TITLE3, theme::fg()));
    let busiest = &p["busiest_app_last_min"];
    let busiest = busiest["app"].as_str().map_or("Nothing yet".to_string(), |a| format!("{} · {}", short_app(a), fmt::rate(busiest["bps"].as_f64().unwrap_or(0.0))));
    card()
        .gap(px(14.))
        .child(card_head("Where the data goes", label("Cellular now")))
        .child(div().flex().items_center().gap(px(24.)).child(rate(glyph::DOWN, color::BLUE, f("cell_down_bps"))).child(rate(glyph::UP, color::VIOLET, f("cell_up_bps"))))
        .child(split_bar(&[(to_pc as f32, color::BLUE), (own as f32, color::CYAN)], 10.))
        .child(div().flex().flex_wrap().gap(px(18.)).child(legend(format!("To this PC · {}", fmt::rate(to_pc)), color::BLUE)).child(legend(format!("Phone apps · {}", fmt::rate(own)), color::CYAN)))
        .child(separator())
        .child(div().flex().items_center().justify_between().gap(px(12.)).child(sub("Busiest phone app, last minute")).child(div().text_size(text::BODY).truncate().child(busiest)))
}

fn today(d: &Dashboard) -> Div {
    let t = &d.today;
    let stat = |name: &'static str, v: String| div().flex().flex_col().gap(px(2.)).child(label(name)).child(value(&v, text::TITLE3, theme::fg()));
    let seen = |b: i64| if t.phone_seen { fmt::bytes(b) } else { "—".into() };
    card()
        .gap(px(14.))
        .child(card_head("Today on the phone", div()))
        .child(div().flex().gap(px(32.)).child(stat("Cellular, all use", seen(t.cell))).child(stat("Phone apps", seen(t.own))))
        .child(separator())
        .child(label("Top phone apps"))
        .child(ranked(&t.phone_apps, color::CYAN, if t.phone_seen { "Phone apps were quiet today." } else { "Nothing recorded today." }))
}
