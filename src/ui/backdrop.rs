//! The claude tools backdrop (`ct-app/src/backdrop/`): ct's classic dither waves drawn on
//! the GPU through `Window::paint_dither` (patched gpui, see its PATCHES.md), with ct's
//! overlay gradient on top. The look is fixed to claude tools' defaults for the oled
//! theme and the blue accent: no profile config is read here.

use std::time::{Duration, Instant};

use gpui::{Context, DitherParams, Hsla, Rgba, Subscription, Window, canvas, div, linear_color_stop, linear_gradient, prelude::*};

/// The waves move slowly; 20 fps is smooth enough and keeps the window light.
const FRAME: Duration = Duration::from_millis(50);
/// ct `toDitherProps` with nothing playing: `speed * 0.015`.
const SPEED: f32 = 0.015;
/// ct's blue accent (`oklch(0.62 0.19 259.8)`), as 0..1 sRGB.
const BLUE: [f32; 3] = [57. / 255., 129. / 255., 246. / 255.];
/// The oled theme background.
const BACKGROUND: [f32; 3] = [0.0, 0.0, 0.0];

pub struct Backdrop {
    phase: f64,
    last: Option<Instant>,
    ticking: bool,
    _activation: Subscription,
}

impl Backdrop {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Ticks stop while the window is in the background; this starts them again.
        let activation = cx.observe_window_activation(window, |_, _, cx| cx.notify());
        Self { phase: 0.0, last: None, ticking: false, _activation: activation }
    }

    fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.ticking || !window.is_window_active() {
            return;
        }
        self.ticking = true;
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(FRAME).await;
            this.update(cx, |this, cx| {
                this.ticking = false;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

fn rgba(c: [f32; 3], a: f32) -> Hsla {
    Rgba { r: c[0], g: c[1], b: c[2], a }.into()
}

impl Render for Backdrop {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = Instant::now();
        // A long gap (window in the background) counts as a tenth of a second, as in ct.
        let dt = self.last.map_or(0.0, |last| (now - last).as_secs_f32()).clamp(0.0, 0.1);
        self.last = Some(now);
        self.phase += (dt * SPEED) as f64;
        self.tick(window, cx);

        // ct BACKDROP_DEFAULTS, classic style, "cover" colors with no music = the plain accent.
        let params = DitherParams {
            time: self.phase as f32,
            wave_speed: 1.0,
            wave_frequency: 2.5,
            wave_amplitude: 0.3,
            wave_color: BLUE,
            accent_color: BLUE,
            glow_color: BLUE,
            background_color: BACKGROUND,
            zoom: 0.0,
            glow: 0.0,
            crest: 0.0,
            drift: 1.5,
            color_num: 4.0,
            pixel_size: 3.0,
            opacity: 0.4,
        };

        // ct: from-background/10 via-background/40 to-background/85, top to bottom.
        let half = |from: f32, to: f32| {
            div().flex_1().bg(linear_gradient(180., linear_color_stop(rgba(BACKGROUND, from), 0.), linear_color_stop(rgba(BACKGROUND, to), 1.)))
        };
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .child(canvas(|_, _, _| {}, move |bounds, _, window, _| window.paint_dither(bounds, params)).absolute().size_full())
            .child(div().absolute().size_full().flex().flex_col().child(half(0.1, 0.4)).child(half(0.4, 0.85)))
    }
}
