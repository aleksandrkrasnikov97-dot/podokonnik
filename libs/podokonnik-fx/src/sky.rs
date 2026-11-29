//! Гроза по погоде (как в 5.x): молнии бьют из-за верхнего края монитора.

use crate::draw::Canvas;
use crate::engine::{Engine, World};

#[derive(Clone, Copy)]
struct Seg {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    w: f32,
}

struct Bolt {
    seg: Vec<Seg>,
    age: f32,
    life: f32,
}

pub struct Sky {
    bolts: Vec<Bolt>,
    next: f32,
    /// сколько всего ударило молний
    pub strikes: u32,
}

impl Default for Sky {
    fn default() -> Self {
        Self { bolts: Vec::new(), next: 8.0, strikes: 0 }
    }
}

impl Sky {
    pub fn busy(&self) -> bool {
        !self.bolts.is_empty()
    }
}

/// гроза сейчас (код погоды WMO 95–99)
pub fn thunder(code: i32) -> bool {
    code >= 95
}
pub fn rain(code: i32) -> bool {
    (51..=67).contains(&code) || (80..=82).contains(&code) || code >= 95
}
pub fn snow(code: i32) -> bool {
    (71..=77).contains(&code) || code == 85 || code == 86
}

impl Engine {
    #[allow(clippy::too_many_arguments)]
    fn branch(&mut self, b: &mut Bolt, mut x: f32, mut y: f32, y_end: f32, w: f32, depth: i32, drift: f32) {
        let s = self.s;
        while y < y_end {
            let ny = y + self.rng.range(14.0, 30.0) * s;
            let nx = x + self.rng.range(-16.0, 16.0) * s + drift * s;
            b.seg.push(Seg { x0: x, y0: y, x1: nx, y1: ny, w });
            if depth < 2 && self.rng.f() < 0.22 {
                let len = self.rng.range(60.0, 160.0) * s;
                let d = if self.rng.f() < 0.5 { -10.0 } else { 10.0 };
                self.branch(b, nx, ny, y_end.min(ny + len), w * 0.55, depth + 1, d);
            }
            x = nx;
            y = ny;
            if depth > 0 && self.rng.f() < 0.08 {
                break;
            }
        }
    }

    pub fn update_sky(&mut self, dt: f32, w: &World) {
        for b in self.sky.bolts.iter_mut() {
            b.age += dt;
        }
        self.sky.bolts.retain(|b| b.age <= b.life);
        if !self.set.enabled || !self.set.weather_on || !thunder(self.set.weather_code) || w.mons.is_empty() {
            self.sky.next = self.rng.range(3.0, 8.0);
            return;
        }
        self.sky.next -= dt;
        if self.sky.next <= 0.0 {
            let s = self.s;
            let m = w.mons[(self.rng.next() as usize) % w.mons.len()];
            let x = m.l as f32 + m.w() as f32 * self.rng.range(0.1, 0.9);
            let y_end = m.t as f32 + m.h() as f32 * self.rng.range(0.35, 0.7);
            let mut b = Bolt { seg: Vec::new(), age: 0.0, life: self.rng.range(0.4, 0.6) };
            let drift = self.rng.range(-4.0, 4.0);
            self.branch(&mut b, x, m.t as f32 - 5.0 * s, y_end, 2.4 * s, 0, drift);
            self.sky.bolts.push(b);
            self.sky.strikes = self.sky.strikes.wrapping_add(1);
            self.sky.next = self.rng.range(6.0, 20.0);
        }
    }

    pub fn draw_sky(&self, cv: &mut Canvas, w: &World) {
        let s = self.s;
        for b in &self.sky.bolts {
            let t = b.age;
            let on = t < 0.08 || (t > 0.14 && t < 0.22) || (t > 0.30 && t < 0.36);
            if !on {
                continue;
            }
            let fade = 1.0 - t / b.life * 0.5;
            for sg in &b.seg {
                let (x0, y0, x1, y1) = (sg.x0 - w.vx as f32, sg.y0 - w.vy as f32, sg.x1 - w.vx as f32, sg.y1 - w.vy as f32);
                for k in [-2.0f32, -1.0, 1.0, 2.0] {
                    let o = k * sg.w * 0.9;
                    cv.thin_line(x0 + o, y0, x1 + o, y1, 170.0, 190.0, 255.0, 0.16 * fade);
                }
                cv.thin_line(x0, y0, x1, y1, 235.0, 240.0, 255.0, fade);
                if sg.w > 1.5 * s {
                    cv.thin_line(x0 + 1.0, y0, x1 + 1.0, y1, 255.0, 255.0, 255.0, 0.8 * fade);
                }
            }
        }
    }
}
