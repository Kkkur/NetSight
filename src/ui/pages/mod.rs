mod game;
mod history;
mod now;
mod phone;

use gpui::{AnyElement, Context, Div, ParentElement, SharedString, Styled, div, prelude::*, px};

pub use game::game;
pub use history::history;
pub use now::now;
pub use phone::phone;

use super::data::{Live, Period};
use super::theme::{self, text};
use super::widgets::{avatar, bar, segmented, sub};
use super::{Dashboard, Page};
use crate::fmt;

pub fn header(d: &Dashboard, live: &Live, cx: &mut Context<Dashboard>) -> (String, String, Option<AnyElement>) {
    match d.page {
        Page::Now => ("Now".into(), if live.stale { "Waiting for the collector".into() } else { live.connection() }, None),
        Page::Phone => {
            let p = &live.v["phone"];
            let parts: Vec<&str> = [p["model"].as_str(), p["carrier"].as_str(), p["network"].as_str()].into_iter().flatten().filter(|s| !s.is_empty() && *s != "?").collect();
            ("Phone".into(), if parts.is_empty() || live.stale { "The phone this PC is tethered to".into() } else { parts.join(" · ") }, None)
        }
        Page::History => {
            let subtitle = d.history.as_ref().filter(|h| h.period == d.period).map_or("Loading".to_string(), |h| h.subtitle.clone());
            let control = segmented(d, cx, "period", &Period::LABELS, Some(d.period.index()), 76., false, |this, i, cx| this.set_period(Period::ALL[i], cx));
            ("History".into(), subtitle, Some(control.into_any_element()))
        }
        Page::Game => ("Game mode".into(), "Holds back background traffic while you play".into(), None),
        Page::Settings => ("Settings".into(), "Claude, startup and how NetSight measures".into(), None),
    }
}

pub fn ranked(apps: &[(String, i64)], tone: u32, empty: &'static str) -> Div {
    let mut list = div().flex().flex_col().gap(px(12.));
    if apps.is_empty() {
        return list.child(sub(empty));
    }
    let top = apps.first().map_or(1, |a| a.1.max(1));
    for (name, bytes) in apps {
        list = list.child(
            div().flex().items_center().gap(px(10.)).child(avatar(name, 28.)).child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(5.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .text_size(text::BODY)
                            .child(div().flex_1().min_w_0().truncate().child(SharedString::from(name.clone())))
                            .child(div().flex_none().text_size(text::FOOTNOTE).text_color(theme::secondary()).child(fmt::bytes(*bytes))),
                    )
                    .child(bar(*bytes as f32 / top as f32, tone)),
            ),
        );
    }
    list
}
