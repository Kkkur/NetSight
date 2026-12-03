use gpui::{AnyElement, Context, Div, FontWeight, ParentElement, Stateful, Styled, div, prelude::*, px};

use crate::fmt;
use crate::ui::data::{GAME_MODES, Live, SPARK_LEN, game_mode_index, nice_ceiling, sinr_tone, sinr_word};
use crate::ui::theme::{self, color, glyph, text};
use crate::ui::widgets::{area_chart, avatar, card, card_head, icon, label, legend, note, ping_strip, ring, segmented, share_bar, sub, value};
use crate::ui::{Dashboard, Page};

pub fn now(d: &Dashboard, live: &Live, cx: &mut Context<Dashboard>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(hero(d, live))
        .child(div().flex().gap(px(12.)).child(signal_tile(live, cx)).child(game_tile(d, live, cx)).child(data_tile(d, cx)))
        .child(apps(live))
        .into_any_element()
}

fn hero(d: &Dashboard, live: &Live) -> Div {
    let q = live.quality;
    let ping_text = match (live.stale, live.ping) {
        (true, _) => "—".to_string(),
        (false, Some(p)) => p.to_string(),
        (false, None) => "Lost".to_string(),
    };
    let gateway = live.v["gateway_ms"].as_i64().map_or("—".to_string(), |g| format!("{g} ms"));
    let target = live.v["ping_target"].as_str().filter(|t| !t.is_empty()).map_or("Ping".to_string(), |t| format!("Ping to {t}"));
    let detail = if live.stale { "No live data. The collector is not running.".to_string() } else { format!("{} · {}% lost · gateway {gateway}", q.verdict(), live.loss) };
    let ping_block = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .gap(px(2.))
        .child(label(target))
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(px(6.))
                .child(div().text_size(text::DISPLAY).line_height(px(54.)).font_weight(FontWeight::SEMIBOLD).text_color(theme::tone(q.tone())).child(ping_text))
                .when(!live.stale && live.ping.is_some(), |d| d.child(div().text_size(text::TITLE3).text_color(theme::secondary()).child("ms"))),
        )
        .child(div().text_size(text::FOOTNOTE).text_color(theme::secondary()).truncate().child(detail));
    let speed = |g: char, name: &'static str, bps: f64, tone: u32| {
        div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .min_w(px(116.))
            .child(div().flex().items_center().gap(px(6.)).child(icon(g, px(11.), theme::tone(tone))).child(label(name)))
            .child(value(&fmt::rate(bps), text::TITLE, theme::fg()))
            .child(div().text_size(text::CAPTION).text_color(theme::tertiary()).child(fmt::mbps(bps)))
    };
    let peak = d.spark.iter().chain(d.spark_up.iter()).copied().fold(0.0, f64::max);
    let max = nice_ceiling(peak.max(64.0 * 1024.0) * 1.05);
    let chart = div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(14.))
                .child(legend("Download", color::BLUE))
                .child(legend("Upload", color::VIOLET))
                .child(div().flex_1())
                .child(div().text_size(text::CAPTION).text_color(theme::tertiary()).child(format!("Last 3 min · top {}", fmt::rate(max)))),
        )
        .child(area_chart(d.spark.iter().copied().collect(), d.spark_up.iter().copied().collect(), max, SPARK_LEN, px(112.)))
        .child(ping_strip(d.pings.iter().copied().collect(), SPARK_LEN, px(22.)))
        .child(div().flex().justify_between().text_size(text::CAPTION).text_color(theme::tertiary()).child("Ping, one bar every 2 s").child("now"));
    card()
        .gap(px(18.))
        .child(
            div()
                .flex()
                .items_start()
                .gap(px(24.))
                .child(ping_block)
                .child(speed(glyph::DOWN, "Download", live.f("pc_down_bps"), color::BLUE))
                .child(speed(glyph::UP, "Upload", live.f("pc_up_bps"), color::VIOLET)),
        )
        .child(chart)
}

fn link_tile(id: &'static str, page: Page, name: &'static str, cx: &mut Context<Dashboard>) -> Stateful<Div> {
    card()
        .id(id)
        .flex_1()
        .min_w_0()
        .gap(px(10.))
        .cursor_pointer()
        .hover(|s| s.bg(theme::white(0.075)))
        .active(|s| s.bg(theme::white(0.045)))
        .on_click(cx.listener(move |this, _, _, cx| this.go(page, cx)))
        .child(div().flex().items_center().justify_between().child(label(name)).child(icon(glyph::CHEVRON, px(10.), theme::tertiary())))
}

fn signal_tile(live: &Live, cx: &mut Context<Dashboard>) -> Stateful<Div> {
    let tile = link_tile("tile-phone", Page::Phone, "Phone signal", cx);
    if live.phone_missing() {
        return tile.child(div().text_size(text::TITLE3).font_weight(FontWeight::SEMIBOLD).text_color(theme::secondary()).child("No phone")).child(sub(live.phone_hint()));
    }
    let s = live.signal();
    let tone = sinr_tone(s.sinr);
    let network = live.v["phone"]["network"].as_str().unwrap_or("").to_string();
    tile.child(
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .child(
                div()
                    .relative()
                    .flex_none()
                    .size(px(44.))
                    .child(ring(crate::ui::data::sinr_share(s.sinr), theme::tone(tone), px(44.), 4.))
                    .child(div().absolute().top_0().left_0().size_full().flex().items_center().justify_center().text_size(text::CAPTION).font_weight(FontWeight::SEMIBOLD).child(s.band)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(value(&s.sinr.map_or("—".to_string(), |v| format!("{v} dB")), text::TITLE3, theme::tone(tone)))
                    .child(div().text_size(text::FOOTNOTE).text_color(theme::tone(tone)).child(sinr_word(s.sinr))),
            ),
    )
    .when(!network.is_empty(), |t| t.child(sub(network)))
}

fn game_tile(d: &Dashboard, live: &Live, cx: &mut Context<Dashboard>) -> Div {
    let gs = live.game();
    let shown = d.game_mode_shown(live);
    card()
        .flex_1()
        .min_w_0()
        .gap(px(10.))
        .child(label("Game mode"))
        .child(div().text_size(text::TITLE3).font_weight(FontWeight::SEMIBOLD).text_color(if gs.active { theme::tone(gs.tone) } else { theme::fg() }).w_full().truncate().child(gs.title))
        .child(segmented(d, cx, "gm-tile", &["Auto", "On", "Off"], Some(game_mode_index(&shown)), 52., false, |this, i, cx| this.choose_game_mode(GAME_MODES[i], cx)))
}

fn data_tile(d: &Dashboard, cx: &mut Context<Dashboard>) -> Stateful<Div> {
    let t = &d.today;
    let line = |name: &'static str, v: String| div().flex().items_baseline().justify_between().gap(px(8.)).child(sub(name)).child(div().text_size(text::HEADLINE).font_weight(FontWeight::SEMIBOLD).child(v));
    link_tile("tile-data", Page::History, "Data today", cx)
        .child(line("This PC", fmt::bytes(t.pc)))
        .child(line("Phone apps", if t.phone_seen { fmt::bytes(t.own) } else { "—".into() }))
        .child(line("Cellular", if t.phone_seen { fmt::bytes(t.cell) } else { "—".into() }))
}

fn apps(live: &Live) -> Div {
    let (apps, max) = live.apps_now();
    let hint = live.per_app_hint();
    let count = if hint.is_none() && !apps.is_empty() { format!("{} apps", apps.len().min(12)) } else { String::new() };
    let col = |w: f32, name: &'static str| div().w(px(w)).flex_none().flex().justify_end().child(label(name));
    let mut c = card().gap(px(4.)).child(div().pb(px(6.)).child(card_head("Apps using the network", label(count))));
    if let Some(hint) = hint {
        return c.child(div().flex().items_center().gap(px(10.)).py(px(6.)).child(icon(glyph::INFO, px(14.), theme::tone(color::BLUE))).child(note(hint)));
    }
    if apps.is_empty() || live.stale {
        return c.child(div().py(px(6.)).child(sub("Nothing is using the network right now.")));
    }
    c = c.child(div().flex().items_center().gap(px(12.)).px(px(8.)).pb(px(4.)).child(div().flex_1()).child(col(84., "Down")).child(col(84., "Up")).child(div().w(px(96.)).flex_none().pl(px(12.)).child(label("Share"))));
    for (name, down, up) in apps.into_iter().take(12) {
        c = c.child(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .h(px(42.))
                .px(px(8.))
                .rounded(px(12.))
                .hover(|s| s.bg(theme::white(0.04)))
                .child(avatar(&name, 28.))
                .child(div().flex_1().min_w_0().text_size(text::BODY).truncate().child(name))
                .child(div().w(px(84.)).flex_none().text_right().text_size(text::FOOTNOTE).child(fmt::rate(down)))
                .child(div().w(px(84.)).flex_none().text_right().text_size(text::FOOTNOTE).text_color(theme::secondary()).child(fmt::rate(up)))
                .child(div().w(px(96.)).flex_none().pl(px(12.)).child(share_bar((down / max) as f32, (up / max) as f32))),
        );
    }
    c
}
