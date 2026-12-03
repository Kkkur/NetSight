use gpui::{AnyElement, Context, Div, FontWeight, ParentElement, SharedString, Styled, div, prelude::*, px};

use crate::ui::data::{GAME_MODES, Live, game_mode_index, game_mode_line};
use crate::ui::glass::{Material, surface};
use crate::ui::theme::{self, color, glyph, radius, text};
use crate::ui::widgets::{chip, glow, icon, list_card, row, section, segmented, sub};
use crate::ui::{Dashboard, settings};

pub fn game(d: &Dashboard, live: &Live, cx: &mut Context<Dashboard>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(20.))
        .child(hero(d, live, cx))
        .child(section("Right now", now(live)))
        .child(section("Options", settings::game_options(d, live, cx)))
        .into_any_element()
}

fn hero(d: &Dashboard, live: &Live, cx: &mut Context<Dashboard>) -> Div {
    let gs = live.game();
    let shown = d.game_mode_shown(live);
    let material = if gs.active { Material::tinted(color::GREEN, 1.0) } else { Material::card() };
    let badge = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(56.))
        .rounded_full()
        .bg(theme::hex(gs.tone, 0.18))
        .when(gs.active, |b| b.shadow(glow(gs.tone, 24., 0.5)))
        .child(icon(glyph::GAME, px(24.), theme::tone(gs.tone)));
    surface(material, radius::XL)
        .flex()
        .flex_col()
        .gap(px(18.))
        .p(px(20.))
        .child(
            div().flex().items_center().gap(px(16.)).child(badge).child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(div().text_size(text::TITLE3).font_weight(FontWeight::SEMIBOLD).text_color(if gs.active { theme::tone(gs.tone) } else { theme::fg() }).truncate().child(gs.title.clone()))
                    .child(sub(gs.note)),
            ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(16.))
                .child(segmented(d, cx, "gm", &["Auto", "On", "Off"], Some(game_mode_index(&shown)), 88., true, |this, i, cx| this.choose_game_mode(GAME_MODES[i], cx)))
                .child(div().flex_1().min_w(px(180.)).text_size(text::FOOTNOTE).text_color(theme::secondary()).child(game_mode_line(&shown))),
        )
}

fn names(live: &Live, key: &str) -> Vec<String> {
    live.v["game_mode"][key].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).map(|s| s.trim_end_matches(".exe").to_string()).collect()).unwrap_or_default()
}

fn chips(names: Vec<String>, empty: &'static str) -> AnyElement {
    if names.is_empty() {
        return div().text_size(text::BODY).text_color(theme::secondary()).child(empty).into_any_element();
    }
    div().flex().flex_wrap().justify_end().max_w(px(360.)).gap(px(6.)).children(names.into_iter().map(|n| chip(SharedString::from(n)))).into_any_element()
}

fn now(live: &Live) -> Div {
    let gm = &live.v["game_mode"];
    let caps = names(live, "upload_caps");
    let caps: AnyElement = if caps.is_empty() && gm["upload_caps_need_admin"].as_bool() == Some(true) {
        div().text_size(text::BODY).text_color(theme::tone(color::AMBER)).child("Needs admin features").into_any_element()
    } else {
        chips(caps, "None")
    };
    let blocked = gm["phone_apps_blocked"].as_u64().unwrap_or(0);
    let phone = if blocked > 0 { format!("Blocked for {blocked} apps") } else { "Not blocked".to_string() };
    list_card(vec![
        row("Paused apps", None, chips(names(live, "paused_apps"), "None")).into_any_element(),
        row("Upload caps", None, caps).into_any_element(),
        row("Phone background data", None, div().text_size(text::BODY).text_color(theme::secondary()).child(phone)).into_any_element(),
    ])
}
