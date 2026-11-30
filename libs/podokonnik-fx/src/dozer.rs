//! Снегоуборщик на панели задач (как в Подоконнике 5.x): когда снега на панели много (или по расписанию),
//! приезжает бульдозер, сгребает снег и сбрасывает его за край. Осенью сгребает листья, весной и летом
//! вместо него — газонокосилка: стрижёт траву, обрезки летят.

use crate::caps::{CW, Cap, SEA_AUTUMN, SEA_SPRING, SEA_SUMMER, max_depth};
use crate::draw::Canvas;
use crate::engine::{Engine, P, T_BIT, T_CLUMP, T_LEAF, World};
use crate::play::BallState;

const PI: f32 = std::f32::consts::PI;

#[derive(Clone, Copy)]
struct Puff {
    x: f32,
    y: f32,
    r: f32,
    age: f32,
}

pub struct Dozer {
    pub active: bool,
    x: f32,
    dir: i32,
    /// сколько снега перед отвалом (площадь, px²)
    pile: f32,
    cooldown: f32,
    puff_t: f32,
    dumped: bool,
    cap: isize,
    next_dir: i32,
    /// с последнего выезда, секунд
    timer: f32,
    /// попросили приехать сейчас
    pub requested: bool,
    puffs: Vec<Puff>,
    /// 0 — выезжает: поднимается из-за края дока и растёт; 1 — едет; 2 — уезжает: опускается и уменьшается
    phase: u8,
    /// ход появления/ухода, 0..1
    t: f32,
}

/// сколько длится появление и уход, секунд
const RISE_S: f32 = 0.9;
const SINK_S: f32 = 0.8;

impl Default for Dozer {
    fn default() -> Self {
        Self {
            active: false,
            x: 0.0,
            dir: 1,
            pile: 0.0,
            cooldown: 25.0,
            puff_t: 0.0,
            dumped: false,
            cap: 0,
            next_dir: 1,
            timer: 0.0,
            requested: false,
            puffs: Vec::new(),
            phase: 0,
            t: 0.0,
        }
    }
}

const LEAVES: [(f32, f32, f32); 5] =
    [(214., 72., 30.), (236., 122., 32.), (242., 178., 40.), (166., 92., 42.), (200., 140., 44.)];

impl Engine {
    fn mows(&self) -> bool {
        self.season == SEA_SPRING || self.season == SEA_SUMMER
    }

    /// панель задач для поездки: сначала главного монитора (если её знаем), горизонтальная и видная
    fn dozer_cap(&self, w: &World) -> Option<isize> {
        let s = self.s;
        let primary = w.mons.iter().copied().find(|m| m.l <= w.work.l && m.r >= w.work.r && m.t <= w.work.t && m.b >= w.work.b);
        for pass in 0..2 {
            for wi in &self.wins {
                let Some(c) = self.caps.get(&wi.h) else { continue };
                if !c.taskbar || c.no_snow {
                    continue;
                }
                if pass == 0
                    && let Some(m) = primary
                    && !(c.r.l >= m.l && c.r.r <= m.r && c.r.t >= m.t && c.r.b <= m.b)
                {
                    continue;
                }
                if c.r.w() < c.r.h() * 3 {
                    continue; // вертикальная панель — не катаемся
                }
                let v: i32 = c.vis.iter().map(|&x| x as i32).sum();
                if (v * CW) as f32 >= 200.0 * s {
                    return Some(c.h);
                }
            }
        }
        None
    }

    fn pile_bit(&mut self, x: f32, y: f32, r: f32, vx: f32, vy: f32) {
        if self.parts.len() >= 5000 {
            return;
        }
        let s = self.s;
        let p = if self.season == SEA_AUTUMN {
            P {
                x,
                y,
                r: self.rng.range(3.0, 5.2) * s,
                col: (self.rng.next() % 5) as u8,
                vx,
                vy: self.rng.range(30.0, 55.0) * s,
                vrot: vy.min(-60.0 * s),
                life: -1.0,
                amp: self.rng.range(25.0, 50.0) * s,
                freq: self.rng.range(0.35, 0.7),
                ph: self.rng.range(0.0, 6.28),
                rot: self.rng.range(0.0, 6.28),
                z: self.rng.f(),
                a: 1.0,
                kind: T_LEAF,
                ..Default::default()
            }
        } else {
            P { x, y, r, vx, vy, a: 1.0, clump: true, kind: T_CLUMP, ..Default::default() }
        };
        self.parts.push(p);
    }

    fn dump_pile(&mut self, x: f32, y: f32, dir: i32) {
        let s = self.s;
        let mut cnt = (self.dozer.pile / (6.0 * s * s)).clamp(0.0, 60.0) as i32;
        if self.season == SEA_AUTUMN {
            cnt = cnt.min(35);
        }
        for _ in 0..cnt {
            let (dx, dy, r) = (self.rng.range(-4.0, 4.0) * s, self.rng.range(0.0, 10.0) * s, self.rng.range(1.4, 3.4) * s);
            let (vx, vy) = (dir as f32 * self.rng.range(30.0, 140.0) * s, self.rng.range(-120.0, 0.0) * s);
            self.pile_bit(x + dx, y - dy, r, vx, vy);
        }
        self.dozer.pile = 0.0;
    }

    fn dozer_done(&mut self) {
        self.dozer.active = false;
        self.dozer.cooldown = if self.mows() { 120.0 } else { 45.0 };
        self.dozer.timer = 0.0;
        self.dozer.pile = 0.0;
        self.dozer.phase = 0;
        self.dozer.t = 0.0;
    }

    pub fn update_dozer(&mut self, dt: f32, w: &World) {
        let s = self.s;
        let d = 1.25 * s;
        let dirf = self.dozer.dir as f32;
        for p in self.dozer.puffs.iter_mut() {
            p.age += dt;
            p.y -= 14.0 * s * dt;
            p.r += 3.0 * s * dt;
            p.x -= dirf * 6.0 * s * dt;
        }
        self.dozer.puffs.retain(|p| p.age <= 1.3);

        if !self.dozer.active {
            self.dozer.cooldown -= dt;
            self.dozer.timer += dt;
            let Some(h) = self.dozer_cap(w) else {
                self.dozer.requested = false;
                return;
            };
            let on = self.set.dozer;
            let every = self.set.dozer_every;
            let mut go = self.dozer.requested;
            if !go && on && every > 0 && self.dozer.timer >= every as f32 {
                go = true;
            }
            if !go && on && every == 0 && self.dozer.cooldown <= 0.0 {
                let c = &self.caps[&h];
                let (mut sum, mut v) = (0.0, 0);
                for j in 0..c.n() as usize {
                    if c.vis[j] != 0 {
                        sum += c.d[j];
                        v += 1;
                    }
                }
                let md = max_depth(self.season, true, s);
                if v > 0 && sum / v as f32 > (if self.mows() { 0.8 } else { 0.5 }) * md {
                    go = true;
                }
            }
            if !go {
                return;
            }
            self.dozer.requested = false;
            self.dozer.timer = 0.0;
            self.dozer.active = true;
            self.dozer.dir = self.dozer.next_dir;
            self.dozer.next_dir = -self.dozer.next_dir;
            self.dozer.cap = h;
            self.dozer.pile = 0.0;
            self.dozer.dumped = false;
            self.dozer.phase = 0;
            self.dozer.t = 0.0;
            let c = &self.caps[&h];
            // встаёт у самого края дока (задом к краю) и поднимается из-за него
            self.dozer.x = if self.dozer.dir > 0 { c.r.l as f32 + 14.0 * d } else { c.r.r as f32 - 14.0 * d };
            return;
        }
        let Some(mut c) = self.caps.remove(&self.dozer.cap) else {
            self.dozer.active = false;
            self.dozer.pile = 0.0;
            return;
        };
        self.dozer_step(dt, d, &mut c);
        self.caps.insert(c.h, c);
    }

    fn dozer_step(&mut self, dt: f32, d: f32, c: &mut Cap) {
        let s = self.s;
        let dir = self.dozer.dir;
        let dirf = dir as f32;
        match self.dozer.phase {
            0 => {
                // поднимается из-за края и растёт
                self.dozer.t += dt / RISE_S;
                if self.dozer.t >= 1.0 {
                    self.dozer.phase = 1;
                    self.dozer.t = 0.0;
                }
                return;
            }
            2 => {
                // опускается за край и уменьшается
                self.dozer.t += dt / SINK_S;
                if self.dozer.t >= 1.0 {
                    self.dozer_done();
                }
                return;
            }
            _ => {}
        }
        let front0 = self.dozer.x + dirf * 16.5 * d;
        self.dozer.x += dirf * 75.0 * s * dt;
        let front = self.dozer.x + dirf * 16.5 * d;
        let rear = self.dozer.x - dirf * 13.0 * d;
        let lo = rear.min(front).min(front0);
        let hi = rear.max(front).max(front0);
        let j0 = (((lo - c.r.l as f32) / CW as f32) as i32).max(0);
        let j1 = (((hi - c.r.l as f32) / CW as f32) as i32).min(c.n() - 1);
        if self.mows() {
            // газонокосилка: стрижёт траву, цветы — долой, обрезки летят
            let mut cut = false;
            for j in j0..=j1 {
                if c.d[j as usize] > 1.2 * s {
                    c.d[j as usize] = 1.0 * s;
                    cut = true;
                }
            }
            let left = c.r.l as f32;
            c.flowers.retain(|f| {
                let fx = left + f.rx;
                fx < lo || fx > hi
            });
            c.decor.retain(|dd| {
                let x = left + dd.rx;
                x < lo || x > hi
            });
            if cut && self.parts.len() < 5000 {
                for _ in 0..2 {
                    let p = P {
                        kind: T_BIT,
                        col: (17 + self.rng.next() % 2) as u8,
                        x: rear,
                        y: c.r.t as f32 - 3.0 * s,
                        vx: -dirf * self.rng.range(40.0, 160.0) * s,
                        vy: self.rng.range(-240.0, -90.0) * s,
                        vrot: self.rng.range(-14.0, 14.0),
                        life: 1.4,
                        r: 1.6 * s,
                        a: 1.0,
                        ..Default::default()
                    };
                    self.parts.push(p);
                }
            }
        } else {
            for j in j0..=j1 {
                self.dozer.pile += c.d[j as usize] * CW as f32;
                c.d[j as usize] = 0.0;
            }
        }
        if self.season == SEA_AUTUMN {
            let left = c.r.l as f32;
            c.decor.retain(|dd| {
                let x = left + dd.rx;
                x < lo || x > hi
            });
        }
        // снеговики и снежки на пути — в сторону
        let h = c.h;
        for i in 0..self.play.balls.len() {
            let b = &self.play.balls[i];
            if b.dead || b.state != BallState::Rest || b.below >= 0 || b.cap != h {
                continue;
            }
            if b.x > front - b.r && b.x < front + b.r {
                let (vx, vy) = (dirf * self.rng.range(250.0, 420.0) * s, self.rng.range(-380.0, -220.0) * s);
                let b = &mut self.play.balls[i];
                b.state = BallState::Fly;
                b.cap = 0;
                b.vx = vx;
                b.vy = vy;
            }
        }
        let max_pile = PI * (15.0 * s) * (15.0 * s);
        if self.dozer.pile > max_pile {
            // куча слишком большая — сыплется через край
            let extra = self.dozer.pile - max_pile;
            self.dozer.pile = max_pile;
            let cnt = (extra / (5.0 * s * s)).min(6.0) as i32;
            for _ in 0..cnt {
                let x = front + dirf * self.rng.range(4.0, 12.0) * s;
                let y = c.r.t as f32 - self.rng.range(14.0, 22.0) * s;
                let r = self.rng.range(1.2, 2.6) * s;
                let (vx, vy) = (dirf * self.rng.range(20.0, 90.0) * s, self.rng.range(-140.0, -60.0) * s);
                self.pile_bit(x, y, r, vx, vy);
            }
        }
        // доехал до края — сбрасывает кучу за край и уезжает вниз, уменьшаясь
        let past = if dir > 0 { front >= c.r.r as f32 } else { front <= c.r.l as f32 };
        if past {
            if !self.dozer.dumped && !self.mows() {
                let x = if dir > 0 { c.r.r as f32 } else { c.r.l as f32 };
                self.dump_pile(x, c.r.t as f32, dir);
                self.dozer.dumped = true;
            }
            self.dozer.phase = 2;
            self.dozer.t = 0.0;
        }
        let _ = rear;
        // дымок из трубы
        self.dozer.puff_t += dt;
        if self.dozer.puff_t > 0.16 {
            self.dozer.puff_t = 0.0;
            self.dozer.puffs.push(Puff {
                x: self.dozer.x + dirf * 4.7 * d,
                y: c.r.t as f32 - 18.0 * d,
                r: 1.6 * d,
                age: 0.0,
            });
        }
    }

    pub fn draw_dozer(&self, cv: &mut Canvas, w: &World) {
        if !self.dozer.active {
            return;
        }
        let Some(c) = self.caps.get(&self.dozer.cap) else { return };
        let s = self.s;
        let d = 1.25 * s;
        for p in &self.dozer.puffs {
            cv.disc(p.x - w.vx as f32, p.y - w.vy as f32, p.r, 205.0, 205.0, 210.0, 0.28 * (1.0 - p.age / 1.3), 1.5, 0.0);
        }
        // появление и уход: поднимается из-за края дока и растёт (как в 5.x), уезжая — наоборот
        let ease = |t: f32| {
            let t = t.clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let e = match self.dozer.phase {
            0 => ease(self.dozer.t),
            2 => 1.0 - ease(self.dozer.t),
            _ => 1.0,
        };
        let k = 0.3 + 0.7 * e;
        let top = (c.r.t - w.vy) as f32;
        let gx = self.dozer.x - w.vx as f32;
        let gy = top + (1.0 - e) * 26.0 * d;
        let saved = cv.clip_y;
        cv.clip_y = top as i32 + 1; // ниже верха дока не рисуем — будто выезжает из-за него
        self.dozer_paint(cv, gx, gy, d * k, self.dozer.dir as f32);
        cv.clip_y = saved;
    }

    #[allow(clippy::too_many_arguments)]
    fn dozer_paint(&self, cv: &mut Canvas, gx: f32, gy: f32, d: f32, dir: f32) {
        let s = self.s;
        let x = |lx: f32| gx + dir * lx * d;
        let y = |ly: f32| gy + ly * d;
        let rect = |cv: &mut Canvas, x0: f32, y0: f32, x1: f32, y1: f32, r: f32, g: f32, b: f32| {
            fill_rect(cv, x(x0), y(y0), x(x1), y(y1), r, g, b);
        };
        if self.mows() {
            cv.disc(x(-7.0), y(-4.6), 4.6 * d, 38.0, 38.0, 42.0, 1.0, 1.0, 0.0);
            cv.disc(x(-7.0), y(-4.6), 1.7 * d, 160.0, 160.0, 165.0, 1.0, 1.0, 0.0);
            cv.disc(x(9.0), y(-3.0), 3.0 * d, 38.0, 38.0, 42.0, 1.0, 1.0, 0.0);
            cv.disc(x(9.0), y(-3.0), 1.1 * d, 160.0, 160.0, 165.0, 1.0, 1.0, 0.0);
            rect(cv, -6.0, -3.4, 11.0, -0.6, 28.0, 92.0, 40.0);
            rect(cv, -3.0, -10.0, 13.0, -4.2, 64.0, 176.0, 72.0);
            rect(cv, -3.0, -10.0, 13.0, -9.0, 120.0, 214.0, 120.0);
            rect(cv, 12.0, -9.0, 13.6, -5.0, 30.0, 60.0, 30.0);
            rect(cv, -10.0, -12.5, -3.0, -9.5, 30.0, 30.0, 32.0);
            rect(cv, -11.0, -17.0, -9.4, -10.0, 30.0, 30.0, 32.0);
            cv.thin_line(x(3.0), y(-10.0), x(0.5), y(-16.0), 40.0, 40.0, 44.0, 0.9);
            cv.thin_line(x(-1.2), y(-16.3), x(2.4), y(-16.6), 40.0, 40.0, 44.0, 0.9);
            rect(cv, -8.5, -18.5, -4.5, -12.0, 66.0, 120.0, 210.0);
            cv.thin_line(x(-5.0), y(-17.0), x(0.5), y(-16.2), 66.0, 120.0, 210.0, 0.9);
            cv.disc(x(-6.5), y(-21.0), 2.3 * d, 242.0, 204.0, 166.0, 1.0, 1.0, 0.0);
            rect(cv, -9.0, -24.0, -4.0, -22.0, 220.0, 50.0, 50.0);
            rect(cv, -4.5, -23.0, -2.2, -22.2, 220.0, 50.0, 50.0);
            return;
        }
        let autumn = self.season == SEA_AUTUMN;
        // куча снега/листьев перед отвалом
        if self.dozer.pile > 1.0 {
            let pr = (15.0 * s).min((self.dozer.pile / PI).sqrt() * 1.25);
            let saved = cv.clip_y;
            cv.clip_y = gy as i32;
            let px = x(16.5) + dir * pr * 0.55;
            if autumn {
                cv.disc(px, gy, pr, 190.0, 100.0, 40.0, 1.0, 1.0, 0.25);
                for i in 0..7 {
                    let c = LEAVES[i % 5];
                    let a = i as f32 * 0.9;
                    cv.leaf(px + a.cos() * pr * 0.5, gy - a.sin().abs() * pr * 0.6, 7.0 * s, 4.0 * s, a, c.0, c.1, c.2, 1.0, true);
                }
            } else {
                cv.disc(px, gy, pr, 250.0, 252.0, 255.0, 1.0, 1.0, 0.2);
            }
            cv.clip_y = saved;
        }
        let (br, bg, bb) = if autumn { (226.0, 108.0, 34.0) } else { (238.0, 178.0, 22.0) };
        // гусеница
        rect(cv, -13.5, -6.5, 10.5, 0.0, 45.0, 45.0, 50.0);
        rect(cv, -13.0, -6.5, 10.0, -5.5, 75.0, 75.0, 80.0);
        for wx in [-10.0, -4.5, 1.0, 6.5] {
            cv.disc(x(wx), y(-3.1), 2.3 * d, 105.0, 105.0, 112.0, 1.0, 1.0, 0.0);
            cv.disc(x(wx), y(-3.1), 0.8 * d, 60.0, 60.0, 65.0, 1.0, 1.0, 0.0);
        }
        // корпус
        rect(cv, -12.0, -12.5, 9.0, -6.5, br, bg, bb);
        rect(cv, -12.0, -7.6, 9.0, -6.5, 196.0, 140.0, 14.0);
        rect(cv, 1.0, -11.5, 9.0, -10.7, 255.0, 214.0, 90.0);
        // кабина
        rect(cv, -11.0, -22.0, -0.5, -12.5, br, bg, bb);
        rect(cv, -12.0, -23.0, 0.5, -21.8, 200.0, 145.0, 15.0);
        rect(cv, -9.0, -20.2, -2.5, -14.0, 160.0, 210.0, 240.0);
        rect(cv, -8.4, -19.6, -6.8, -15.0, 215.0, 238.0, 252.0);
        // труба
        rect(cv, 4.0, -18.0, 5.4, -12.5, 55.0, 55.0, 58.0);
        // рычаги и отвал
        rect(cv, 8.5, -9.5, 13.5, -7.5, 70.0, 70.0, 76.0);
        rect(cv, 13.0, -14.5, 16.5, 0.5, 150.0, 156.0, 166.0);
        rect(cv, 15.6, -14.5, 16.5, 0.5, 105.0, 110.0, 120.0);
        rect(cv, 13.0, -14.5, 16.5, -13.7, 190.0, 195.0, 205.0);
        // мигалка
        let blink = 0.5 + 0.5 * (self.time * 9.0).sin() as f32;
        cv.disc(x(-6.0), y(-24.2), 1.4 * d, 255.0, 120.0, 20.0, 0.6 + 0.4 * blink, 1.0, 0.0);
        cv.disc(x(-6.0), y(-24.2), 3.2 * d, 255.0, 150.0, 40.0, 0.18 * blink, 2.0, 0.0);
    }
}

/// прямоугольник со сглаженными краями (углы могут идти в любом порядке)
#[allow(clippy::too_many_arguments)]
pub fn fill_rect(cv: &mut Canvas, x0: f32, y0: f32, x1: f32, y1: f32, r: f32, g: f32, b: f32) {
    let (l, rr) = (x0.min(x1), x0.max(x1));
    let (t, bt) = (y0.min(y1), y0.max(y1));
    let (xi0, xi1) = (l.floor() as i32, rr.ceil() as i32);
    let (yi0, yi1) = (t.floor() as i32, bt.ceil() as i32);
    for yy in yi0..yi1 {
        let cy = ((yy + 1) as f32).min(bt) - (yy as f32).max(t);
        if cy <= 0.0 {
            continue;
        }
        for xx in xi0..xi1 {
            let cx = ((xx + 1) as f32).min(rr) - (xx as f32).max(l);
            if cx > 0.0 {
                cv.blend(xx, yy, r, g, b, (cx * cy).min(1.0));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dozer_starts_idle() {
        let d = Dozer::default();
        assert!(!d.active);
        assert_eq!(d.next_dir, 1);
    }
}
