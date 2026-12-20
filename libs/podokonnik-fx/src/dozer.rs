//! Снегоуборщик на панели задач (как в Подоконнике 5.x): когда снега на панели много (или по расписанию),
//! приезжает бульдозер, сгребает снег и сбрасывает его за край. Осенью сгребает листья, весной и летом
//! вместо него — газонокосилка: стрижёт траву, обрезки летят.

use crate::caps::{CW, Cap, SEA_AUTUMN, SEA_SPRING, SEA_SUMMER, max_depth};
use crate::draw::Canvas;
use crate::engine::{Engine, P, T_BIT, T_CLUMP, T_LEAF, World};
use crate::play::{Ball, BallState};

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

    /// насколько завален край: средняя толщина снега на видной части / обычный предел (0 — чисто)
    fn fullness(&self, c: &Cap) -> f32 {
        let (mut sum, mut v) = (0.0, 0);
        for j in 0..c.n() as usize {
            if c.vis[j] != 0 {
                sum += c.d[j];
                v += 1;
            }
        }
        if v == 0 {
            return 0.0;
        }
        sum / v as f32 / max_depth(self.season, c.taskbar, self.s)
    }

    /// 6.1.4: куда ехать — панель задач или (если включено «Чистит и окна») верх окна, где снега больше всего.
    /// Окно — только целиком видное сверху, горизонтально широкое и не развёрнутое на весь экран.
    fn dozer_target(&self, w: &World) -> Option<isize> {
        let tb = self.dozer_cap(w);
        if !self.set.dozer_windows || self.mows() {
            return tb;
        }
        let s = self.s;
        let mut best = tb.and_then(|h| self.caps.get(&h)).map(|c| (c.h, self.fullness(c)));
        for wi in &self.wins {
            let Some(c) = self.caps.get(&wi.h) else { continue };
            if c.taskbar || c.no_snow || c.zoomed || c.n() == 0 {
                continue;
            }
            if ((c.r.w()) as f32) < 200.0 * s || c.vis.iter().any(|&v| v == 0) {
                continue;
            }
            let f = self.fullness(c);
            if best.is_none_or(|(_, bf)| f > bf + 0.05) {
                best = Some((c.h, f));
            }
        }
        best.map(|(h, _)| h)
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

    /// 6.1.4: роторный снегоочиститель (зимой и осенью; весной и летом — та же газонокосилка)
    fn rotary(&self) -> bool {
        self.set.dozer_kind == 1 && !self.mows()
    }

    /// ротор забирает снег и выбрасывает его струёй из жёлоба назад и вверх — перед машиной кучи нет
    fn throw_snow(&mut self, dt: f32, d: f32, c: &Cap) {
        let s = self.s;
        let dirf = self.dozer.dir as f32;
        let per_bit = if self.season == SEA_AUTUMN { 14.0 } else { 4.5 } * s * s;
        let max_n = ((if self.season == SEA_AUTUMN { 40.0 } else { 160.0 }) * dt).ceil() as i32;
        let n = ((self.dozer.pile / per_bit) as i32).min(max_n);
        let (mx, my) = (self.dozer.x + dirf * 7.0 * d, c.r.t as f32 - 23.5 * d);
        for _ in 0..n {
            let r = self.rng.range(1.0, 2.4) * s;
            let vx = -dirf * self.rng.range(70.0, 190.0) * s;
            let vy = -self.rng.range(150.0, 280.0) * s;
            let (dx, dy) = (self.rng.range(-1.5, 1.5) * s, self.rng.range(-1.5, 1.5) * s);
            self.pile_bit(mx + dx, my + dy, r, vx, vy);
        }
        // что не поместилось в струю за кадр — останется до следующего (но не копится горой)
        self.dozer.pile = (self.dozer.pile - n as f32 * per_bit).clamp(0.0, per_bit * 40.0);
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
            let Some(h) = self.dozer_target(w) else {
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
                let full = self.fullness(&self.caps[&h]);
                if full > if self.mows() { 0.8 } else { 0.5 } {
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
            if self.rotary() {
                self.throw_snow(dt, d, c);
            }
        }
        if self.season == SEA_AUTUMN {
            let left = c.r.l as f32;
            c.decor.retain(|dd| {
                let x = left + dd.rx;
                x < lo || x > hi
            });
        }
        // 6.1.4: снеговики и снежки на пути едут перед ковшом (раньше разлетались и разбивались) и остаются у края
        push_balls(&mut self.play.balls, c, rear, front, dirf);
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
        // дымок из трубы (у роторного — сзади, над кузовом)
        self.dozer.puff_t += dt;
        if self.dozer.puff_t > 0.16 {
            self.dozer.puff_t = 0.0;
            let (px, py) = if self.rotary() { (-11.5, -17.5) } else { (4.7, -18.0) };
            self.dozer.puffs.push(Puff {
                x: self.dozer.x + dirf * px * d,
                y: c.r.t as f32 + py * d,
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
        if self.rotary() {
            self.rotary_paint(cv, gx, gy, d, dir, autumn);
            return;
        }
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

    /// 6.1.4: роторный снегоочиститель: грузовичок, спереди крутится ротор в жёлтом кожухе, жёлоб выбрасывает снег
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn rotary_paint(&self, cv: &mut Canvas, gx: f32, gy: f32, d: f32, dir: f32, autumn: bool) {
        let x = |lx: f32| gx + dir * lx * d;
        let y = |ly: f32| gy + ly * d;
        let rect = |cv: &mut Canvas, x0: f32, y0: f32, x1: f32, y1: f32, c: (f32, f32, f32)| {
            fill_rect(cv, x(x0), y(y0), x(x1), y(y1), c.0, c.1, c.2);
        };
        // осенью — зелёный коммунальный, зимой — красный
        let body = if autumn { (60.0, 150.0, 80.0) } else { (205.0, 45.0, 45.0) };
        let dark = (body.0 * 0.7, body.1 * 0.7, body.2 * 0.7);
        let yellow = (240.0, 190.0, 30.0);
        // рама и колёса
        rect(cv, -13.0, -6.8, 9.5, -3.6, (55.0, 55.0, 60.0));
        for wx in [-8.5, 4.5] {
            cv.disc(x(wx), y(-3.2), 3.2 * d, 38.0, 38.0, 42.0, 1.0, 1.0, 0.0);
            cv.disc(x(wx), y(-3.2), 1.2 * d, 165.0, 165.0, 172.0, 1.0, 1.0, 0.0);
        }
        // кузов с полосой
        rect(cv, -13.5, -15.5, -1.5, -6.5, body);
        rect(cv, -13.5, -10.2, -1.5, -9.0, (245.0, 245.0, 245.0));
        rect(cv, -13.5, -15.5, -1.5, -14.6, dark);
        // кабина
        rect(cv, -1.5, -17.5, 8.0, -6.5, body);
        rect(cv, -1.5, -18.4, 8.0, -17.3, dark);
        rect(cv, 0.6, -16.0, 6.8, -11.0, (160.0, 210.0, 240.0));
        rect(cv, 1.2, -15.4, 2.6, -11.6, (215.0, 238.0, 252.0));
        // рычаг к ротору
        rect(cv, 7.5, -9.0, 11.0, -6.0, (70.0, 70.0, 76.0));
        // кожух ротора и сам ротор: три лопасти-спирали крутятся
        let (rx, ry) = (x(13.0), y(-6.2));
        cv.disc(rx, ry, 6.2 * d, yellow.0, yellow.1, yellow.2, 1.0, 1.0, 0.1);
        cv.disc(rx, ry, 4.8 * d, 60.0, 60.0, 66.0, 1.0, 1.0, 0.0);
        let spin = self.time as f32 * 14.0 * dir;
        for k in 0..3 {
            let a0 = spin + k as f32 * 2.0 * PI / 3.0;
            let mut px = rx;
            let mut py = ry;
            for q in 1..=5 {
                let f = q as f32 / 5.0;
                let a = a0 + f * 1.1 * dir;
                let (nx, ny) = (rx + a.cos() * 4.4 * d * f, ry + a.sin() * 4.4 * d * f);
                cv.thin_line(px, py, nx, ny, 200.0, 205.0, 215.0, 1.0);
                px = nx;
                py = ny;
            }
        }
        cv.disc(rx, ry, 1.0 * d, 200.0, 205.0, 215.0, 1.0, 1.0, 0.0);
        // жёлоб: вверх от кожуха и козырьком назад
        rect(cv, 10.6, -22.5, 13.0, -11.5, yellow);
        rect(cv, 6.0, -24.8, 13.0, -21.8, yellow);
        rect(cv, 6.0, -24.8, 6.9, -21.8, (120.0, 95.0, 20.0));
        // мигалка
        let blink = 0.5 + 0.5 * (self.time * 9.0).sin() as f32;
        cv.disc(x(3.5), y(-19.4), 1.4 * d, 255.0, 120.0, 20.0, 0.6 + 0.4 * blink, 1.0, 0.0);
        cv.disc(x(3.5), y(-19.4), 3.2 * d, 255.0, 150.0, 40.0, 0.18 * blink, 2.0, 0.0);
    }
}

/// прямоугольник со сглаженными краями (углы могут идти в любом порядке)
#[allow(clippy::too_many_arguments)]
/// снеговики и снежки, лежащие на этом краю перед ковшом (или под машиной), сдвигаются вперёд — один толкает
/// другой; дальше края не уезжают. Шары, что стоят на других шарах, едут вместе с нижним.
pub fn push_balls(balls: &mut [Ball], c: &Cap, rear: f32, front: f32, dirf: f32) {
    let (left, right) = (c.r.l as f32, c.r.r as f32);
    let mut order: Vec<usize> = (0..balls.len())
        .filter(|&i| {
            let b = &balls[i];
            !b.dead && b.state == BallState::Rest && b.below < 0 && b.cap == c.h && (b.x - rear) * dirf > 0.0
        })
        .collect();
    order.sort_by(|&a, &b| ((balls[a].x - front) * dirf).total_cmp(&((balls[b].x - front) * dirf)));
    let mut wall = front;
    for i in order {
        let b = &mut balls[i];
        let back = b.x - dirf * b.r * 0.9;
        if (back - wall) * dirf < 0.0 {
            let x = (wall + dirf * b.r * 0.9).clamp(left + b.r, (right - b.r).max(left + b.r));
            b.x = x;
            b.rel_x = x - left;
        }
        wall = b.x + dirf * b.r * 0.9;
    }
}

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

    fn ball(id: i32, x: f32, r: f32, cap: isize) -> Ball {
        Ball { id, x, y: 0.0, vx: 0.0, vy: 0.0, r, state: BallState::Rest, cap, rel_x: x, below: -1, auto_man: false, dead: false, look: 0 }
    }

    #[test]
    fn dozer_pushes_balls_instead_of_breaking_them() {
        let c = Cap { h: 5, r: crate::caps::Rect { l: 0, t: 500, r: 1000, b: 548 }, ..Default::default() };
        let mut balls = vec![ball(1, 300.0, 20.0, 5), ball(2, 330.0, 15.0, 5), ball(3, 900.0, 30.0, 5), ball(4, 100.0, 10.0, 5)];
        push_balls(&mut balls, &c, 250.0, 290.0, 1.0);
        assert!((balls[0].x - 308.0).abs() < 1e-3);
        assert!((balls[1].x - 339.5).abs() < 1e-3);
        assert_eq!(balls[2].x, 900.0);
        assert_eq!(balls[3].x, 100.0, "позади ковша — не трогаем");
        // доехал до конца: все целы и у края, за край не выпали
        for front in (300..1000).step_by(10) {
            push_balls(&mut balls, &c, front as f32 - 40.0, front as f32, 1.0);
        }
        for b in &balls {
            assert!(!b.dead && b.state == BallState::Rest);
            assert!(b.x >= b.r && b.x <= 1000.0 - b.r + 1e-3, "{} {}", b.id, b.x);
        }
        assert!(balls[2].x > 960.0);
    }

    #[test]
    fn dozer_cleans_the_snowiest_window_when_asked() {
        use crate::caps::{Rect, Wi};
        let r = Rect { l: 0, t: 0, r: 1920, b: 1080 };
        let wd = World { vx: 0, vy: 0, w: 1920, h: 1080, mons: vec![r], cursor: (0, 0), hour: 12,
            now: crate::holidays::LocalTime { year: 2026, month: 12, day: 18, hour: 12, minute: 0, sec: 0.0 },
            work: Rect { b: 1032, ..r }, works: vec![Rect { b: 1032, ..r }] };
        let mut set = crate::FxSettings::default();
        set.caps_windows = true;
        set.caps_taskbar = true;
        let mut eng = Engine::new(1.0, 8.0, set, 2);
        eng.apply_season(crate::caps::SEA_WINTER);
        eng.set_windows(vec![
            Wi { h: 1, r: Rect { l: 0, t: 1032, r: 1920, b: 1080 }, tb: true, radius: -1.0, ..Default::default() },
            Wi { h: 2, r: Rect { l: 200, t: 300, r: 900, b: 800 }, radius: -1.0, ..Default::default() },
        ], &wd);
        for (h, depth) in [(1, 2.0), (2, 10.0)] {
            eng.caps.get_mut(&h).unwrap().d.iter_mut().for_each(|d| *d = depth);
        }
        assert_eq!(eng.dozer_target(&wd), Some(1), "выключено — только панель задач");
        eng.set.dozer_windows = true;
        assert_eq!(eng.dozer_target(&wd), Some(2), "окно завалено сильнее");
        eng.caps.get_mut(&2).unwrap().vis[3] = 0;
        assert_eq!(eng.dozer_target(&wd), Some(1), "окно закрыто другим — туда не едем");
    }

    #[test]
    fn rotary_throws_snow_instead_of_piling() {
        use crate::caps::{Rect, Wi};
        let r = Rect { l: 0, t: 0, r: 1920, b: 1080 };
        let wd = World { vx: 0, vy: 0, w: 1920, h: 1080, mons: vec![r], cursor: (0, 0), hour: 12,
            now: crate::holidays::LocalTime { year: 2026, month: 12, day: 18, hour: 12, minute: 0, sec: 0.0 },
            work: Rect { b: 1032, ..r }, works: vec![Rect { b: 1032, ..r }] };
        let mut set = crate::FxSettings::default();
        set.caps_taskbar = true;
        set.dozer_kind = 1;
        let mut eng = Engine::new(1.0, 8.0, set, 3);
        eng.apply_season(crate::caps::SEA_WINTER);
        eng.set_windows(vec![Wi { h: 1, r: Rect { l: 0, t: 1032, r: 1920, b: 1080 }, tb: true, radius: -1.0, ..Default::default() }], &wd);
        eng.caps.get_mut(&1).unwrap().d.iter_mut().for_each(|d| *d = 6.0);
        let mut c = eng.caps.remove(&1).unwrap();
        eng.dozer.active = true;
        eng.dozer.phase = 1;
        eng.dozer.dir = 1;
        eng.dozer.x = 40.0;
        let before = eng.parts.len();
        for _ in 0..30 {
            eng.dozer_step(1.0 / 60.0, 1.25, &mut c);
        }
        assert!(eng.parts.len() > before + 20, "снег летит струёй");
        assert!(eng.dozer.pile <= 4.5 * 40.0 + 1.0, "перед машиной не копится гора: {}", eng.dozer.pile);
        // бульдозер — копит кучу
        eng.set.dozer_kind = 0;
        eng.dozer.pile = 0.0;
        eng.dozer.x = 600.0;
        let before = eng.parts.len();
        for _ in 0..10 {
            eng.dozer_step(1.0 / 60.0, 1.25, &mut c);
        }
        assert!(eng.dozer.pile > 100.0 && eng.parts.len() == before);
    }

    #[test]
    fn dozer_starts_idle() {
        let d = Dozer::default();
        assert!(!d.active);
        assert_eq!(d.next_dir, 1);
    }
}
