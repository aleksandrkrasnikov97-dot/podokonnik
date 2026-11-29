//! След за курсором (как в Подоконнике 5.x): снежинки, листья, лепестки, искры, радуга или звёздочки
//! тянутся за мышкой. Рисуется на том же прозрачном слое, что и снег; мышь не перехватывает.

use crate::caps::{SEA_AUTUMN, SEA_SPRING, SEA_WINTER};
use crate::draw::Canvas;
use crate::engine::Rng;

const MAX: usize = 260;
const PI: f32 = std::f32::consts::PI;

const K_SNOW: u8 = 0;
const K_LEAF: u8 = 1;
const K_PETAL: u8 = 2;
const K_GLOW: u8 = 3;
const K_SPARK: u8 = 4;
const K_RAINBOW: u8 = 5;
const K_STAR: u8 = 6;

const LEAVES: [(f32, f32, f32); 5] =
    [(214., 72., 30.), (236., 122., 32.), (242., 178., 40.), (166., 92., 42.), (200., 140., 44.)];
const PETALS: [(f32, f32, f32); 4] = [(255., 183., 197.), (255., 207., 218.), (248., 160., 186.), (255., 232., 238.)];
const STARS: [(f32, f32, f32); 3] = [(255., 236., 140.), (190., 225., 255.), (255., 200., 235.)];

#[derive(Clone, Copy, Default)]
struct Tp {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    age: f32,
    life: f32,
    r: f32,
    rot: f32,
    vrot: f32,
    ph: f32,
    kind: u8,
    col: u8,
}

#[derive(Default)]
pub struct Trail {
    parts: Vec<Tp>,
    prev: Option<(f32, f32)>,
    raw: (i32, i32),
    acc: f32,
    hue: f32,
    moved: f64,
}

impl Trail {
    /// есть что рисовать или мышь только что двигалась
    pub fn busy(&self, mode: i32, cursor: (i32, i32), time: f64) -> bool {
        !self.parts.is_empty() || (mode != 0 && (cursor != self.raw || time - self.moved < 0.5))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        dt: f32,
        mode: i32,
        season: i32,
        cursor: (i32, i32),
        cursor_px: i32,
        s: f32,
        wind: f32,
        time: f64,
        rng: &mut Rng,
    ) {
        if mode == 0 {
            self.parts.clear();
            self.prev = None;
            return;
        }
        self.raw = cursor;
        // след идёт не из острия, а из-под стрелки (с учётом размера курсора)
        let k0 = cursor_px.max(32) as f32 * s / 32.0;
        let c = (cursor.0 as f32 + 7.0 * k0, cursor.1 as f32 + 24.0 * k0);
        let prev = self.prev.unwrap_or(c);
        let (dx, dy) = (c.0 - prev.0, c.1 - prev.1);
        let mut dist = (dx * dx + dy * dy).sqrt();
        if dist > 400.0 * s {
            dist = 0.0; // прыжок курсора (другой монитор) — без шлейфа через весь экран
        }
        if dist > 0.5 {
            self.moved = time;
        }
        self.hue += dist / (900.0 * s);
        let step = match mode {
            3 => 4.0,
            2 => 9.0,
            _ => 11.0,
        } * s;
        self.acc += dist / step;
        let n = (self.acc as i32).min(10);
        self.acc -= self.acc.floor();
        let (mvx, mvy) = if dt > 0.0 { (dx / dt, dy / dt) } else { (0.0, 0.0) };
        for i in 0..n {
            let k = (i + 1) as f32 / n as f32;
            if mode == 3 {
                self.hue += 0.004;
            }
            self.spawn(prev.0 + dx * k, prev.1 + dy * k, mvx, mvy, mode, season, s, rng);
        }
        self.prev = Some(c);

        let wind = wind * 0.3;
        self.parts.retain_mut(|t| {
            t.age += dt;
            if t.age >= t.life {
                return false;
            }
            t.ph += dt * 3.0;
            match t.kind {
                K_SNOW => {
                    t.x += (t.vx + wind + t.ph.cos() * 10.0 * s) * dt;
                    t.y += t.vy * dt;
                    t.vx *= 1.0 - 1.5 * dt;
                }
                K_LEAF | K_PETAL => {
                    t.x += (t.vx + wind + t.ph.sin() * 18.0 * s) * dt;
                    t.y += t.vy * dt;
                    t.rot += t.vrot * dt;
                }
                K_GLOW => {
                    t.x += (t.vx + (t.ph * 1.3).sin() * 12.0 * s) * dt;
                    t.y += t.vy * dt;
                }
                K_SPARK => {
                    t.vx *= 1.0 - 3.0 * dt;
                    t.vy = t.vy * (1.0 - 3.0 * dt) + 60.0 * s * dt;
                    t.x += t.vx * dt;
                    t.y += t.vy * dt;
                }
                K_RAINBOW => {
                    t.x += t.vx * dt;
                    t.y += t.vy * dt;
                }
                _ => {
                    t.x += t.vx * dt;
                    t.y += t.vy * dt;
                    t.vx *= 1.0 - 1.2 * dt;
                    t.rot += t.vrot * 0.5 * dt;
                }
            }
            true
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn spawn(&mut self, x: f32, y: f32, mvx: f32, mvy: f32, mode: i32, season: i32, s: f32, rng: &mut Rng) {
        if self.parts.len() >= MAX {
            return;
        }
        let mut t = Tp {
            x: x + rng.range(-3.0, 3.0) * s,
            y: y + rng.range(-3.0, 3.0) * s,
            ph: rng.range(0.0, 2.0 * PI),
            rot: rng.range(0.0, 2.0 * PI),
            vrot: rng.range(-3.0, 3.0),
            ..Default::default()
        };
        match mode {
            1 => {
                if season == SEA_WINTER {
                    t.kind = K_SNOW;
                    t.r = rng.range(1.1, 2.6) * s;
                    t.life = rng.range(0.9, 1.5);
                    t.vy = rng.range(10.0, 30.0) * s;
                    t.vx = rng.range(-12.0, 12.0) * s;
                } else if season == SEA_AUTUMN {
                    t.kind = K_LEAF;
                    t.r = rng.range(2.6, 4.0) * s;
                    t.life = rng.range(1.0, 1.6);
                    t.vy = rng.range(20.0, 45.0) * s;
                    t.vx = rng.range(-15.0, 15.0) * s;
                    t.col = (rng.next() % 5) as u8;
                } else if season == SEA_SPRING {
                    t.kind = K_PETAL;
                    t.r = rng.range(2.2, 3.4) * s;
                    t.life = rng.range(1.0, 1.6);
                    t.vy = rng.range(15.0, 35.0) * s;
                    t.vx = rng.range(-15.0, 15.0) * s;
                    t.col = (rng.next() % 4) as u8;
                } else {
                    t.kind = K_GLOW;
                    t.r = rng.range(1.4, 2.4) * s;
                    t.life = rng.range(0.8, 1.3);
                    t.vy = rng.range(-25.0, -5.0) * s;
                    t.vx = rng.range(-10.0, 10.0) * s;
                }
            }
            2 => {
                t.kind = K_SPARK;
                t.r = rng.range(1.0, 2.2) * s;
                t.life = rng.range(0.45, 0.9);
                let a = rng.range(0.0, 2.0 * PI);
                let sp = rng.range(30.0, 90.0) * s;
                t.vx = a.cos() * sp - mvx * 0.15;
                t.vy = a.sin() * sp - mvy * 0.15;
            }
            3 => {
                t.kind = K_RAINBOW;
                t.r = rng.range(2.6, 3.6) * s;
                t.life = 0.7;
                t.col = ((self.hue * 255.0) as i32 & 255) as u8;
                t.vx = rng.range(-6.0, 6.0) * s;
                t.vy = rng.range(-6.0, 6.0) * s;
            }
            _ => {
                t.kind = K_STAR;
                t.r = rng.range(2.2, 4.0) * s;
                t.life = rng.range(0.7, 1.2);
                t.vx = rng.range(-20.0, 20.0) * s;
                t.vy = rng.range(5.0, 30.0) * s;
                t.col = (rng.next() % 3) as u8;
            }
        }
        self.parts.push(t);
    }

    pub fn draw(&self, cv: &mut Canvas, vx: i32, vy: i32, s: f32) {
        for t in &self.parts {
            let x = t.x - vx as f32;
            let y = t.y - vy as f32;
            let k = t.age / t.life;
            let fade = (if k < 0.15 { k / 0.15 } else { 1.0 - (k - 0.15) / 0.85 }).clamp(0.0, 1.0);
            match t.kind {
                K_SNOW => cv.disc(x, y, t.r, 255.0, 255.0, 255.0, 0.9 * fade, if t.r > 2.0 * s { 1.6 } else { 1.0 }, 0.0),
                K_LEAF => {
                    let c = LEAVES[t.col as usize % 5];
                    let w = t.r * 1.25 * (0.4 + 0.6 * t.ph.cos().abs());
                    cv.leaf(x, y, t.r * 2.3, w, t.rot, c.0, c.1, c.2, fade, true);
                }
                K_PETAL => {
                    let c = PETALS[t.col as usize % 4];
                    let w = t.r * 1.25 * (0.35 + 0.65 * t.ph.cos().abs());
                    cv.leaf(x, y, t.r * 1.7, w, t.rot, c.0, c.1, c.2, fade, false);
                }
                K_GLOW => {
                    let pulse = 0.6 + 0.4 * (t.ph * 2.5).sin();
                    cv.disc(x, y, t.r * 3.2, 255.0, 236.0, 120.0, 0.18 * fade * pulse, 1.0, 0.0);
                    cv.disc(x, y, t.r, 255.0, 248.0, 190.0, 0.95 * fade, 1.0, 0.0);
                }
                K_SPARK => {
                    cv.disc(x, y, t.r * 2.6, 255.0, 196.0, 80.0, 0.22 * fade, 1.0, 0.0);
                    cv.disc(x, y, t.r, 255.0, 240.0, 200.0, fade, 1.0, 0.0);
                }
                K_RAINBOW => {
                    let (r, g, b) = hsv(t.col as f32 / 255.0, 0.75, 1.0);
                    cv.disc(x, y, t.r * (1.0 - 0.5 * k), r * 255.0, g * 255.0, b * 255.0, 0.85 * fade, 1.0, 0.0);
                }
                _ => {
                    let c = STARS[t.col as usize % 3];
                    let rr = t.r * (0.6 + 0.4 * (t.ph * 2.0).sin().abs());
                    for i in 0..2 {
                        let an = t.rot + i as f32 * PI * 0.5;
                        let (ca, sa) = (an.cos() * rr, an.sin() * rr);
                        cv.thin_line(x - ca, y - sa, x + ca, y + sa, c.0, c.1, c.2, fade);
                    }
                    cv.disc(x, y, rr * 0.35, 255.0, 255.0, 255.0, fade, 1.0, 0.0);
                }
            }
        }
    }
}

fn hsv(h: f32, s: f32, v: f32) -> (f32, f32, f32) {
    let h = h.rem_euclid(1.0) * 6.0;
    let i = h as i32;
    let f = h - i as f32;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    match i % 6 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trail_follows_mouse_and_fades() {
        let mut tr = Trail::default();
        let mut rng = Rng(7);
        tr.update(0.016, 2, 0, (100, 100), 32, 1.0, 0.0, 0.0, &mut rng);
        tr.update(0.016, 2, 0, (200, 100), 32, 1.0, 0.0, 0.1, &mut rng);
        assert!(!tr.parts.is_empty());
        for i in 0..200 {
            tr.update(0.016, 2, 0, (200, 100), 32, 1.0, 0.0, 0.2 + i as f64 * 0.016, &mut rng);
        }
        assert!(tr.parts.is_empty());
        tr.update(0.016, 0, 0, (300, 100), 32, 1.0, 0.0, 9.0, &mut rng);
        assert!(!tr.busy(0, (300, 100), 9.0));
    }
}
