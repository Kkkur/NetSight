use std::collections::HashMap;
use std::f32::consts::PI;
use std::time::{Duration, Instant};

use gpui::{Animation, ease_out_quint};

use super::theme::access;

#[derive(Clone, Copy)]
struct Spring {
    value: f32,
    velocity: f32,
    target: f32,
}

const DAMPING: f32 = 1.0;
const RESPONSE: f32 = 0.34;

impl Spring {
    fn step(&mut self, dt: f32) -> bool {
        let stiffness = (2.0 * PI / RESPONSE).powi(2);
        let friction = 4.0 * PI * DAMPING / RESPONSE;
        let force = -stiffness * (self.value - self.target) - friction * self.velocity;
        self.velocity += force * dt;
        self.value += self.velocity * dt;
        let moving = (self.value - self.target).abs() > 0.1 || self.velocity.abs() > 0.1;
        if !moving {
            self.value = self.target;
            self.velocity = 0.0;
        }
        moving
    }
}

#[derive(Default)]
pub struct Glides {
    springs: HashMap<String, Spring>,
    last: Option<Instant>,
}

impl Glides {
    pub fn get(&mut self, key: &str, target: f32) -> f32 {
        if access().reduce_motion {
            return target;
        }
        let spring = self.springs.entry(key.to_string()).or_insert(Spring { value: target, velocity: 0.0, target });
        if (spring.target - target).abs() > 0.01 {
            spring.target = target;
            self.last.get_or_insert_with(Instant::now);
        }
        spring.value
    }

    pub fn step(&mut self) {
        let Some(last) = self.last else { return };
        let now = Instant::now();
        let mut left = now.duration_since(last).as_secs_f32().clamp(1.0 / 240.0, 1.0 / 20.0);
        let mut moving = false;
        while left > 0.0 {
            let dt = left.min(1.0 / 120.0);
            moving = false;
            for s in self.springs.values_mut() {
                moving |= s.step(dt);
            }
            left -= dt;
        }
        self.last = moving.then_some(now);
    }

    pub fn moving(&self) -> bool {
        self.last.is_some()
    }
}

pub fn enter() -> Animation {
    if access().reduce_motion {
        Animation::new(Duration::from_millis(140))
    } else {
        Animation::new(Duration::from_millis(260)).with_easing(ease_out_quint())
    }
}

pub fn rise() -> f32 {
    if access().reduce_motion { 0.0 } else { 10.0 }
}
