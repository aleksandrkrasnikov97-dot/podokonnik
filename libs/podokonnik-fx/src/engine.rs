//! Логика эффектов без обращений к Windows: частицы (снег, листья, лепестки, пух, дождь), сугробы и трава на
//! окнах, живность (бабочки, светлячки, птицы). Перенос из sugrob.cpp и seasons.h Подоконника 5.x.
//! Окна и время приходят снаружи (os.rs), рисование — в Canvas (draw.rs).

use std::collections::HashMap;

use crate::FxSettings;
use crate::caps::*;
use crate::draw::Canvas;

pub const T_SNOW: u8 = 0;
pub const T_CLUMP: u8 = 1;
pub const T_LEAF: u8 = 2;
pub const T_PETAL: u8 = 3;
pub const T_FLUFF: u8 = 4;
pub const T_RAIN: u8 = 5;
pub const T_DROP: u8 = 6;
pub const T_BIT: u8 = 7;

pub const MAX_PARTICLES: usize = 5000;
const PI: f32 = std::f32::consts::PI;

#[derive(Clone, Copy)]
struct Rgb(f32, f32, f32);
const PAL: [Rgb; 19] = [
    Rgb(214., 72., 30.),
    Rgb(236., 122., 32.),
    Rgb(242., 178., 40.),
    Rgb(166., 92., 42.),
    Rgb(200., 140., 44.), // 0-4 осенние листья
    Rgb(255., 183., 197.),
    Rgb(255., 207., 218.),
    Rgb(248., 160., 186.),
    Rgb(255., 232., 238.), // 5-8 сакура
    Rgb(250., 250., 245.), // 9 пух
    Rgb(252., 252., 252.),
    Rgb(255., 150., 190.),
    Rgb(255., 214., 52.),
    Rgb(222., 42., 44.),
    Rgb(96., 126., 236.), // 10-14 цветы
    Rgb(255., 140., 40.),
    Rgb(176., 104., 226.), // 15-16 цветы
    Rgb(96., 168., 64.),
    Rgb(70., 140., 52.), // 17-18 зелень
];

#[derive(Clone, Copy, Default)]
pub struct P {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub r: f32,
    pub a: f32,
    pub ph: f32,
    pub amp: f32,
    pub freq: f32,
    pub z: f32,
    pub clump: bool,
    pub kind: u8,
    pub col: u8,
    pub rot: f32,
    pub vrot: f32,
    pub life: f32,
}

const CR_BUTTERFLY: i32 = 0;
const CR_FIREFLY: i32 = 1;
const CR_BIRD: i32 = 2;

#[derive(Clone, Copy, Default)]
struct Critter {
    kind: i32,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    tx: f32,
    ty: f32,
    ph: f32,
    t: f32,
    size: f32,
    alpha: f32,
    col: usize,
    /// бабочка: 0 летит, 1 сидит, 2 летит садиться
    state: i32,
    cap_h: isize,
    rel_x: f32,
}

pub struct Rng(pub u32);
impl Rng {
    #[inline]
    pub fn next(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }
    #[inline]
    pub fn f(&mut self) -> f32 {
        (self.next() >> 8) as f32 * (1.0 / 16777216.0)
    }
    #[inline]
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
}

/// что знает о мире кадр (приходит из os.rs)
#[derive(Clone)]
pub struct World {
    /// виртуальный экран: левый верхний угол и размер
    pub vx: i32,
    pub vy: i32,
    pub w: i32,
    pub h: i32,
    pub mons: Vec<Rect>,
    pub cursor: (i32, i32),
    /// время суток (час) — светлячки вечером
    pub hour: i32,
    /// местные дата и время — праздники
    pub now: crate::holidays::LocalTime,
    /// рабочая область главного монитора (без панели задач) — надпись над часами
    pub work: crate::caps::Rect,
    /// рабочие области всех мониторов (в том же порядке, что mons) — где ходит питомец
    pub works: Vec<crate::caps::Rect>,
}

pub struct Engine {
    pub s: f32,
    pub corner_r: f32,
    pub set: FxSettings,
    pub season: i32,
    pub time: f64,
    pub rng: Rng,
    pub parts: Vec<P>,
    pub caps: HashMap<isize, Cap>,
    pub wins: Vec<Wi>,
    critters: Vec<Critter>,
    bird_timer: f32,
    raining: bool,
    rain_timer: f32,
    rain_level: f32,
    acc: f32,
    racc: f32,
    win_dt: f32,
    pub trail: crate::trail::Trail,
    pub play: crate::play::Play,
    pub dozer: crate::dozer::Dozer,
    pub hol: crate::holidays::Holidays,
    pub pet: crate::pet::Pet,
    pub sky: crate::sky::Sky,
    pub nature: crate::nature::Nature,
}

impl Engine {
    pub fn new(s: f32, corner_r: f32, set: FxSettings, seed: u32) -> Self {
        Self {
            s,
            corner_r,
            set,
            season: -1,
            time: 0.0,
            rng: Rng(seed | 1),
            parts: Vec::new(),
            caps: HashMap::new(),
            wins: Vec::new(),
            critters: Vec::new(),
            bird_timer: 40.0,
            raining: false,
            rain_timer: 60.0,
            rain_level: 0.0,
            acc: 0.0,
            racc: 0.0,
            win_dt: 0.0,
            trail: crate::trail::Trail::default(),
            play: crate::play::Play::default(),
            dozer: crate::dozer::Dozer::default(),
            hol: crate::holidays::Holidays::new(),
            pet: crate::pet::Pet::default(),
            sky: crate::sky::Sky::default(),
            nature: crate::nature::Nature::default(),
        }
    }

    pub fn any_caps(&self) -> bool {
        self.set.caps_windows || self.set.caps_taskbar
    }

    fn intensity_k(&self) -> f32 {
        (self.set.intensity as f32 / 50.0).clamp(0.0, 2.0)
    }

    pub fn base_wind(&self) -> f32 {
        let s = self.s;
        let t = self.time;
        let mut w = (((t * 0.07).sin() * 12.0 + (t * 0.023 + 1.0).sin() * 9.0) as f32) * s;
        w += (self.set.wind - 50) as f32 * 1.4 * s;
        if self.season == SEA_WINTER && self.set.intensity > 75 {
            w += (28.0 + (t * 0.3).sin() as f32 * 18.0) * s;
        }
        if self.season == SEA_AUTUMN {
            w += ((t * 0.11).sin().max(0.0) * 35.0) as f32 * s;
        }
        // ветер за окном: западный несёт вправо
        if self.set.weather_on && self.set.weather_code >= 0 {
            let sp = self.set.weather_wind.min(70.0);
            let gust = 0.75 + 0.25 * (t * 0.37).sin() as f32 + 0.15 * (t * 1.3).sin() as f32;
            w += -(self.set.weather_dir.to_radians()).sin() * sp * 1.5 * s * gust;
        }
        w
    }

    /// смена сезона: всё старое убираем, новое появится само
    pub fn apply_season(&mut self, sea: i32) {
        if sea == self.season {
            return;
        }
        self.season = sea;
        self.parts.clear();
        self.critters.clear();
        self.caps.clear();
        self.rain_level = 0.0;
        self.raining = false;
        self.rain_timer = self.rng.range(20.0, 60.0);
    }

    /// есть ли что рисовать
    pub fn any_snow(&self) -> bool {
        if !self.parts.is_empty() || !self.critters.is_empty() {
            return true;
        }
        self.caps
            .values()
            .any(|c| !c.decor.is_empty() || !c.flowers.is_empty() || c.d.iter().any(|&v| v > 0.2))
    }

    // ------------------------------------------------------------ окна
    /// новый список окон (сверху вниз по Z): сугробы — переносим, у новых — заводим, закрытые осыпаются
    pub fn set_windows(&mut self, wins: Vec<Wi>, w: &World) {
        let dt = self.win_dt.max(0.016);
        self.win_dt = 0.0;
        let s = self.s;
        for c in self.caps.values_mut() {
            c.seen = false;
        }
        for wi in &wins {
            let n = ((wi.r.w()) / CW).max(1) as usize;
            let want_r = if wi.radius >= 0.0 {
                wi.radius
            } else if wi.round {
                self.corner_r
            } else {
                0.0
            };
            let mut shake: Option<(isize, f32)> = None;
            match self.caps.get_mut(&wi.h) {
                None => {
                    let mut c = Cap {
                        h: wi.h,
                        r: wi.r,
                        taskbar: wi.tb,
                        d: vec![0.0; n],
                        vis: vec![0; n],
                        man_delay: self.rng.range(6.0, 18.0),
                        round_r: want_r,
                        ..Default::default()
                    };
                    c.compute_base();
                    self.caps.insert(wi.h, c);
                }
                Some(c) => {
                    if c.r.t != wi.r.t || c.r.l != wi.r.l {
                        let push =
                            ((wi.r.l - c.r.l) as f32 / dt * 0.25).clamp(-400.0 * s, 400.0 * s);
                        shake = Some((wi.h, push));
                    } else if c.r.r != wi.r.r || c.round_r != want_r {
                        c.d.resize(n, 0.0);
                        c.vis.resize(n, 0);
                        c.r = wi.r;
                        c.round_r = want_r;
                        c.compute_base();
                        for k in n.saturating_sub(10)..n {
                            c.d[k] = 0.0;
                        }
                        let md = snow_depth(self.season, c.taskbar, s, self.set.caps_height);
                        if n > 0 {
                            c.relax(n as i32 - 1, md);
                        }
                    } else {
                        c.r = wi.r;
                    }
                    c.zoomed = wi.zoomed;
                }
            }
            if let Some((h, push)) = shake {
                // окно сдвинули — всё осыпается, на новом месте слой копится заново
                let mut c = self.caps.remove(&h).unwrap();
                self.shake_all(&mut c, push);
                c.r = wi.r;
                c.d = vec![0.0; n];
                c.vis = vec![0; n];
                c.round_r = want_r;
                c.compute_base();
                c.zoomed = wi.zoomed;
                self.caps.insert(h, c);
            }
            let c = self.caps.get_mut(&wi.h).unwrap();
            c.seen = true;
            c.taskbar = wi.tb;
            if wi.no_snow && !c.no_snow {
                let mut cc = std::mem::take(c);
                self.shake_all(&mut cc, 0.0);
                cc.decor.clear();
                cc.flowers.clear();
                *self.caps.get_mut(&wi.h).unwrap() = cc;
            }
            self.caps.get_mut(&wi.h).unwrap().no_snow = wi.no_snow;
        }
        // закрытые и свёрнутые окна — снег осыпается
        let gone: Vec<isize> = self
            .caps
            .iter()
            .filter(|(_, c)| !c.seen)
            .map(|(k, _)| *k)
            .collect();
        for k in gone {
            let mut c = self.caps.remove(&k).unwrap();
            self.shake_all(&mut c, 0.0);
        }
        // видимость ячеек: в пределах монитора и не закрыто окнами выше по Z
        for i in 0..wins.len() {
            let c = self.caps.get_mut(&wins[i].h).unwrap();
            let n = c.n();
            c.vis.iter_mut().for_each(|v| *v = 0);
            let top = c.r.t;
            let left = c.r.l;
            let cr = c.r.r;
            let mark = |c: &mut Cap, a: i32, b: i32, v: u8| {
                let j0 = (((a - left) as f64) / CW as f64).floor() as i32;
                let j1 = (((b - left) as f64) / CW as f64).ceil() as i32;
                for j in j0.max(0)..j1.min(n) {
                    c.vis[j as usize] = v;
                }
            };
            for m in &w.mons {
                if top - 1 >= m.t && top - 1 < m.b {
                    mark(c, left.max(m.l), cr.min(m.r), 1);
                }
            }
            if wins[i].auto_hid {
                if wins[i].tb_shown {
                    c.vis.iter_mut().for_each(|v| *v = 0);
                    continue;
                }
                for (k, o) in wins.iter().enumerate() {
                    if k == i {
                        continue;
                    }
                    if o.tb {
                        // 6.1.4: док у нижнего края — под ним сугроб не лежит (иначе снег рисовался бы поверх
                        // дока); слева и справа от дока снег копится до самого низа экрана
                        if !o.auto_hid && o.r.t < top && o.r.b + (40.0 * self.s) as i32 >= top {
                            mark(c, left.max(o.r.l), cr.min(o.r.r), 0);
                        }
                        continue;
                    }
                    if o.r.t < top - 2 && o.r.b >= top - 2 {
                        mark(c, left.max(o.r.l), cr.min(o.r.r), 0);
                    }
                }
                continue;
            }
            for o in wins.iter().take(i) {
                let a = o.r;
                if c.taskbar {
                    if o.tb || !(a.t < top && a.b > top + 1) {
                        continue;
                    }
                } else if !(a.t < top + 2 && a.b > top - 2) {
                    continue;
                }
                mark(c, left.max(a.l), cr.min(a.r), 0);
            }
        }
        self.wins = wins;
    }

    /// «Стряхнуть с окон»: весь снег, листья и трава слетают со всех окон
    pub fn shake_everything(&mut self) {
        let hs: Vec<isize> = self.caps.keys().copied().collect();
        for h in hs {
            if let Some(mut c) = self.caps.remove(&h) {
                let push = self.rng.range(-60.0, 60.0) * self.s;
                self.shake_all(&mut c, push);
                self.caps.insert(h, c);
            }
        }
    }

    /// всё с окна слетает (окно сдвинули, закрыли)
    fn shake_all(&mut self, c: &mut Cap, push_x: f32) {
        if self.season != SEA_WINTER {
            self.season_shake(c, push_x);
            c.d.iter_mut().for_each(|v| *v = 0.0);
            return;
        }
        let s = self.s;
        let mut j = 0;
        while j < c.n() {
            let mut mass = 0.0;
            let mut cnt = 0;
            let mut vis = false;
            for k in j..(j + 3).min(c.n()) {
                mass += c.d[k as usize];
                cnt += 1;
                if c.vis.get(k as usize).copied().unwrap_or(0) != 0 {
                    vis = true;
                }
            }
            if vis && mass * CW as f32 >= 3.0 * s {
                let avg = mass / cnt as f32;
                let x = c.r.l as f32 + (j as f32 + 1.5) * CW as f32;
                let rr = ((mass * CW as f32 / PI).sqrt() * 0.75).clamp(1.0 * s, 3.4 * s);
                let p = P {
                    x: x + self.rng.range(-1.0, 1.0),
                    y: c.edge_y(j) - avg * 0.5,
                    r: rr,
                    vx: push_x + self.rng.range(-35.0, 35.0) * s,
                    vy: self.rng.range(-90.0, 5.0) * s,
                    a: 1.0,
                    clump: true,
                    kind: T_CLUMP,
                    ..Default::default()
                };
                if self.parts.len() < MAX_PARTICLES {
                    self.parts.push(p);
                }
            }
            j += 3;
        }
        c.d.iter_mut().for_each(|v| *v = 0.0);
    }

    fn season_shake(&mut self, c: &mut Cap, push_x: f32) {
        let s = self.s;
        let cx0 = c.r.l as f32;
        if self.season == SEA_AUTUMN {
            let mut j = 0;
            while j < c.n() {
                if c.vis[j as usize] != 0
                    && c.d[j as usize] >= 1.5 * s
                    && self.parts.len() < MAX_PARTICLES
                {
                    let r = &mut self.rng;
                    let p = P {
                        kind: T_LEAF,
                        a: 1.0,
                        r: r.range(3.0, 5.2) * s,
                        col: (r.next() % 5) as u8,
                        x: cx0 + (j as f32 + 0.5) * CW as f32,
                        y: c.edge_y(j) - c.d[j as usize],
                        vx: push_x * 0.5 + r.range(-60.0, 60.0) * s,
                        vrot: -r.range(60.0, 160.0) * s,
                        life: -1.0,
                        vy: r.range(30.0, 55.0) * s,
                        amp: r.range(25.0, 50.0) * s,
                        freq: r.range(0.35, 0.7),
                        ph: r.range(0.0, 6.28),
                        rot: r.range(0.0, 6.28),
                        z: r.f(),
                        ..Default::default()
                    };
                    self.parts.push(p);
                }
                j += 4;
            }
        } else {
            for f in &c.flowers {
                if self.parts.len() >= MAX_PARTICLES {
                    break;
                }
                let r = &mut self.rng;
                self.parts.push(P {
                    kind: T_PETAL,
                    a: 1.0,
                    r: 2.0 * s,
                    col: f.col,
                    x: cx0 + f.rx,
                    y: c.r.t as f32 - 4.0 * s,
                    vx: push_x * 0.5 + r.range(-50.0, 50.0) * s,
                    vrot: -r.range(60.0, 140.0) * s,
                    life: -1.0,
                    vy: r.range(18.0, 35.0) * s,
                    amp: r.range(10.0, 25.0) * s,
                    freq: r.range(0.5, 1.0),
                    ph: r.range(0.0, 6.28),
                    rot: r.range(0.0, 6.28),
                    z: r.f(),
                    ..Default::default()
                });
            }
        }
        for d in &c.decor {
            if self.parts.len() >= MAX_PARTICLES {
                break;
            }
            if d.kind == 0 && self.season == SEA_AUTUMN && self.rng.f() < 0.5 {
                continue;
            }
            let kind = match d.kind {
                0 => T_LEAF,
                1 => T_PETAL,
                _ => T_FLUFF,
            };
            let r = &mut self.rng;
            self.parts.push(P {
                kind,
                a: 1.0,
                r: d.size,
                col: d.col,
                x: cx0 + d.rx,
                y: c.r.t as f32 - 3.0 * s,
                vx: push_x * 0.5 + r.range(-50.0, 50.0) * s,
                vrot: -r.range(60.0, 140.0) * s,
                life: if kind == T_FLUFF { 20.0 } else { -1.0 },
                vy: if d.kind == 2 {
                    10.0 * s
                } else {
                    r.range(20.0, 50.0) * s
                },
                amp: r.range(10.0, 40.0) * s,
                freq: r.range(0.3, 0.8),
                ph: r.range(0.0, 6.28),
                rot: d.ang,
                z: r.f(),
                ..Default::default()
            });
        }
        c.decor.clear();
        c.flowers.clear();
    }

    // ------------------------------------------------------------ шаг времени
    pub fn update(&mut self, dt: f32, w: &World) {
        self.time += dt as f64;
        self.win_dt += dt;
        self.update_weather(dt);
        self.spawn(dt, w);
        self.update_particles(dt, w);
        self.update_caps(dt);
        self.update_critters(dt, w);
        self.update_play(dt, w);
        self.update_nature(dt, w);
        self.update_dozer(dt, w);
        self.update_holidays(dt, w);
        self.update_pet(dt, w);
        self.update_sky(dt, w);
        let wind = self.base_wind();
        let (mode, sea, px, s, t) = (self.set.cursor_trail, self.season, self.set.cursor_px, self.s, self.time);
        self.trail.update(dt, mode, sea, w.cursor, px, s, wind, t, &mut self.rng);
    }

    /// след за курсором: есть что рисовать или мышь двигается
    pub fn trail_busy(&self, w: &World) -> bool {
        self.pet_busy() || self.others_busy(w)
    }

    fn others_busy(&self, w: &World) -> bool {
        self.play.busy() || self.dozer.active || self.holiday_busy() || self.sky.busy() || self.trail.busy(self.set.cursor_trail, w.cursor, self.time)
    }

    /// 6.1.4: на экране один питомец, и он сидит, спит или дома — столько кадров в секунду ему хватает
    pub fn calm_fps(&self, w: &World) -> Option<u32> {
        if self.set.enabled || self.any_snow() || self.play.any() || self.others_busy(w) {
            return None;
        }
        self.pet_calm_fps()
    }

    fn update_weather(&mut self, dt: f32) {
        let allow = self.season != SEA_WINTER && self.set.enabled;
        if !allow || self.set.rain_mode == 0 {
            self.raining = false;
        } else if self.set.rain_mode == 2 {
            self.raining = true;
        } else if self.set.weather_on && self.set.weather_code >= 0 {
            // как на улице
            self.raining = crate::sky::rain(self.set.weather_code);
        } else {
            self.rain_timer -= dt;
            if self.rain_timer <= 0.0 {
                self.raining = !self.raining;
                self.rain_timer = if self.raining {
                    self.rng.range(40.0, 90.0)
                } else if self.season == SEA_SUMMER {
                    self.rng.range(300.0, 600.0)
                } else {
                    self.rng.range(120.0, 300.0)
                };
            }
        }
        self.rain_level =
            (self.rain_level + if self.raining { dt / 6.0 } else { -dt / 6.0 }).clamp(0.0, 1.0);
    }

    fn spawn(&mut self, dt: f32, w: &World) {
        let s = self.s;
        if !self.set.enabled {
            self.acc = 0.0;
            self.racc = 0.0;
            return;
        }
        if self.season == SEA_WINTER {
            let rate =
                38.0 * (self.set.intensity as f32 / 50.0).powf(1.4) * (w.w as f32 / 1000.0) / s;
            self.acc += rate * dt;
            let blizz = if self.set.intensity > 75 { 1.35 } else { 1.0 };
            while self.acc >= 1.0 {
                self.acc -= 1.0;
                if self.parts.len() >= MAX_PARTICLES {
                    continue;
                }
                let r = &mut self.rng;
                let z = r.f();
                let rad = (0.7 + 2.1 * z * z) * s;
                let p = P {
                    z,
                    r: rad,
                    a: 0.45 + 0.5 * z,
                    x: w.vx as f32 + r.range(-150.0 * s, w.w as f32 + 150.0 * s),
                    y: w.vy as f32 - rad - r.range(0.0, 20.0),
                    vy: (22.0 + 50.0 * z) * s * blizz,
                    amp: r.range(5.0, 16.0) * s,
                    freq: r.range(0.5, 1.4),
                    ph: r.range(0.0, 6.283),
                    kind: T_SNOW,
                    ..Default::default()
                };
                self.parts.push(p);
            }
            return;
        }
        let k = self.intensity_k();
        let width = w.w as f32 / 1000.0 / s;
        let rate = match self.season {
            SEA_AUTUMN => 7.0 * k * width,
            SEA_SPRING => 16.0 * k * width,
            _ => 0.8 * k * width,
        };
        self.acc += rate * dt;
        while self.acc >= 1.0 && self.parts.len() < MAX_PARTICLES {
            self.acc -= 1.0;
            let season = self.season;
            let r = &mut self.rng;
            let z = r.f();
            let mut p = P {
                a: 1.0,
                ..Default::default()
            };
            if season == SEA_AUTUMN {
                p.kind = T_LEAF;
                p.r = (3.4 + 3.0 * z) * s;
                p.col = (r.next() % 5) as u8;
                p.vy = (30.0 + 30.0 * z) * s;
                p.amp = r.range(25.0, 55.0) * s;
                p.freq = r.range(0.35, 0.7);
            } else if season == SEA_SPRING {
                p.kind = T_PETAL;
                p.r = (1.6 + 1.3 * z) * s;
                p.col = (5 + r.next() % 4) as u8;
                p.vy = (20.0 + 22.0 * z) * s;
                p.amp = r.range(12.0, 30.0) * s;
                p.freq = r.range(0.5, 1.1);
            } else {
                p.kind = T_FLUFF;
                p.r = (2.4 + 1.5 * z) * s;
                p.col = 9;
                p.vy = (6.0 + 8.0 * z) * s;
                p.amp = r.range(10.0, 25.0) * s;
                p.freq = r.range(0.15, 0.35);
                p.life = r.range(25.0, 45.0);
            }
            p.z = z;
            p.a = 0.75 + 0.25 * z;
            p.x = w.vx as f32 + r.range(-200.0 * s, w.w as f32 + 200.0 * s);
            p.y = w.vy as f32 - p.r * 3.0 - r.range(0.0, 30.0);
            p.ph = r.range(0.0, 6.283);
            p.rot = r.range(0.0, 6.283);
            p.vrot = r.range(-2.5, 2.5);
            self.parts.push(p);
        }
        self.racc += 160.0 * width * self.rain_level * k.max(0.4) * dt;
        while self.racc >= 1.0 && self.parts.len() < MAX_PARTICLES {
            self.racc -= 1.0;
            let r = &mut self.rng;
            let z = r.f();
            self.parts.push(P {
                kind: T_RAIN,
                x: w.vx as f32 + r.range(-200.0 * s, w.w as f32 + 200.0 * s),
                y: w.vy as f32 - r.range(0.0, 40.0) * s,
                vy: r.range(780.0, 980.0) * s,
                z,
                a: 0.22 + 0.2 * z,
                ..Default::default()
            });
        }
    }

    /// упала ли снежинка или комок на сугроб — тогда добавляем снег
    fn collide_snow(&mut self, p: &P, y_prev: f32) -> bool {
        let s = self.s;
        let season = self.season;
        let height = self.set.caps_height;
        for wi in &self.wins {
            let Some(c) = self.caps.get_mut(&wi.h) else {
                continue;
            };
            if c.no_snow || p.x < c.r.l as f32 || p.x >= c.r.r as f32 {
                continue;
            }
            let j = ((p.x - c.r.l as f32) / CW as f32) as i32;
            if j < 0 || j >= c.n() || c.vis[j as usize] == 0 {
                continue;
            }
            let surf = c.edge_y(j) - c.d[j as usize];
            let b0 = y_prev + p.r * 0.5;
            let b1 = p.y + p.r * 0.5;
            if b0 <= surf && b1 > surf {
                let amt = if p.clump {
                    p.r * p.r * 0.55 / s
                } else {
                    p.r * 0.85
                };
                let k = self.rng.range(0.7, 1.3);
                let md = snow_depth(season, c.taskbar, s, height);
                c.deposit(j, amt * k, md);
                return true;
            }
        }
        false
    }

    /// приземление листа, лепестка, пуха, капли
    fn collide_season(&mut self, p: &P, y_prev: f32) -> bool {
        let s = self.s;
        let season = self.season;
        for i in 0..self.wins.len() {
            let h = self.wins[i].h;
            let Some(c) = self.caps.get_mut(&h) else {
                continue;
            };
            if c.no_snow || p.x < c.r.l as f32 || p.x >= c.r.r as f32 {
                continue;
            }
            let j = ((p.x - c.r.l as f32) / CW as f32) as i32;
            if j < 0 || j >= c.n() || c.vis[j as usize] == 0 {
                continue;
            }
            let dj = c.d[j as usize];
            let mut surf = c.edge_y(j) - if season == SEA_AUTUMN { dj } else { dj * 0.5 };
            if p.kind == T_RAIN {
                surf = c.edge_y(j) - dj * 0.6;
            }
            if !(y_prev <= surf && p.y > surf) {
                continue;
            }
            let md = max_depth(season, c.taskbar, s);
            match p.kind {
                T_LEAF => {
                    let k = self.rng.range(0.7, 1.3);
                    c.deposit(j, 0.55 * s * k, md);
                    c.add_decor(s, 0, p.x, p.rot, p.r, p.col, 1e9);
                    return true;
                }
                T_PETAL => {
                    if self.rng.f() < 0.6 {
                        let life = self.rng.range(25.0, 45.0);
                        c.add_decor(s, 1, p.x, p.rot, p.r, p.col, life);
                    }
                    return true;
                }
                T_FLUFF => {
                    if self.rng.f() < 0.4 {
                        let life = self.rng.range(8.0, 16.0);
                        c.add_decor(s, 2, p.x, p.rot, p.r, p.col, life);
                        return true;
                    }
                    return false;
                }
                T_RAIN => {
                    for _ in 0..2 {
                        if self.parts.len() < MAX_PARTICLES {
                            let vx = self.rng.range(-60.0, 60.0) * s;
                            let vy = self.rng.range(-140.0, -60.0) * s;
                            self.parts.push(P {
                                kind: T_DROP,
                                x: p.x,
                                y: surf - 1.0,
                                vx,
                                vy,
                                life: 0.45,
                                a: 0.5,
                                ..Default::default()
                            });
                        }
                    }
                    return true;
                }
                _ => return false,
            }
        }
        false
    }

    fn update_particles(&mut self, dt: f32, w: &World) {
        let s = self.s;
        let wind = self.base_wind();
        let bottom = (w.vy + w.h) as f32;
        let any_caps = self.any_caps();
        let mut parts = std::mem::take(&mut self.parts);
        let mut keep = Vec::with_capacity(parts.len());
        for mut p in parts.drain(..) {
            let y_prev = p.y;
            let dead;
            if p.kind >= T_LEAF {
                dead = self.season_update_p(&mut p, dt, wind, w, any_caps, y_prev);
            } else {
                if p.clump {
                    p.vy += 950.0 * s * dt;
                    p.vx *= 1.0 - 0.8 * dt;
                    p.x += p.vx * dt;
                    p.y += p.vy * dt;
                } else {
                    p.ph += p.freq * dt * 6.283 * 0.35;
                    p.x += (wind * (0.4 + 0.8 * p.z) + p.ph.cos() * p.amp * p.freq) * dt;
                    p.y += p.vy * dt;
                }
                dead = p.y - p.r > bottom
                    || p.x < w.vx as f32 - 300.0 * s
                    || p.x > (w.vx + w.w) as f32 + 300.0 * s
                    || (any_caps && self.collide_snow(&p, y_prev));
            }
            if !dead {
                keep.push(p);
            }
        }
        // за время шага могли появиться новые частицы (капли от дождя)
        keep.append(&mut self.parts);
        self.parts = keep;
    }

    /// true — удалить
    fn season_update_p(
        &mut self,
        p: &mut P,
        dt: f32,
        wind: f32,
        w: &World,
        any_caps: bool,
        y_prev: f32,
    ) -> bool {
        let s = self.s;
        match p.kind {
            T_LEAF | T_PETAL => {
                p.ph += p.freq * dt * 6.283;
                let vt = p.vy;
                p.vx += (0.0 - p.vx) * 1.5 * dt;
                let sway = p.ph.cos() * p.amp * p.freq * 2.2;
                p.x += (p.vx + wind * if p.kind == T_LEAF { 1.1 } else { 0.9 } + sway) * dt;
                let fall = vt * (0.75 + 0.45 * p.ph.sin().abs());
                p.life += dt;
                if p.life < 0.0 {
                    p.y += p.vrot * dt;
                    p.vrot += 500.0 * s * dt;
                    if p.vrot > 0.0 {
                        p.life = 0.0;
                        p.vrot = self.rng.range(-2.5, 2.5);
                    }
                } else {
                    p.y += fall * dt;
                }
                p.rot +=
                    if p.kind == T_LEAF { 1.2 } else { 2.4 } * (p.ph * 0.5).sin() * dt + 0.6 * dt;
            }
            T_FLUFF => {
                p.ph += p.freq * dt * 6.283;
                p.x += (wind * 1.4 + p.ph.cos() * p.amp * 0.6) * dt;
                p.y += (p.vy * (0.6 + 0.8 * (p.ph * 0.37 + p.z * 5.0).sin())
                    - 4.0 * s * (p.ph * 0.13).sin().max(0.0))
                    * dt;
                p.life -= dt;
                if p.life <= 0.0 {
                    return true;
                }
            }
            T_RAIN => {
                p.x += wind * 1.6 * dt;
                p.y += p.vy * dt;
            }
            _ => {
                // капли и обрезки травы
                p.vy += 900.0 * s * dt;
                p.x += p.vx * dt;
                p.y += p.vy * dt;
                p.rot += p.vrot * dt;
                p.life -= dt;
                if p.life <= 0.0 {
                    return true;
                }
                return p.y > (w.vy + w.h) as f32;
            }
        }
        if p.y - p.r > (w.vy + w.h) as f32
            || p.x < w.vx as f32 - 400.0 * s
            || p.x > (w.vx + w.w) as f32 + 400.0 * s
        {
            return true;
        }
        any_caps && p.life >= 0.0 && self.collide_season(p, y_prev)
    }

    fn update_caps(&mut self, dt: f32) {
        let s = self.s;
        let season = self.season;
        let enabled = self.set.enabled;
        let hs: Vec<isize> = self.wins.iter().map(|w| w.h).collect();
        for h in hs {
            let Some(mut c) = self.caps.remove(&h) else {
                continue;
            };
            if !c.no_snow {
                if season != SEA_WINTER {
                    self.cap_grow(&mut c, dt);
                } else if !enabled {
                    let melt = 0.9 * s * dt;
                    c.d.iter_mut().for_each(|v| *v = (*v - melt).max(0.0));
                }
            }
            self.caps.insert(h, c);
        }
    }

    /// весна и лето — трава растёт, распускаются цветы; осенью без листопада листва постепенно исчезает
    fn cap_grow(&mut self, c: &mut Cap, dt: f32) {
        let s = self.s;
        let n = c.n();
        let md = max_depth(self.season, c.taskbar, s);
        let grass = self.season == SEA_SPRING || self.season == SEA_SUMMER;
        for d in c.decor.iter_mut() {
            d.age += dt;
        }
        c.decor.retain(|d| d.age <= d.life);
        if grass {
            if self.set.enabled {
                for j in 0..n {
                    if c.vis[j as usize] == 0 {
                        continue;
                    }
                    let target =
                        md * (0.55 + 0.45 * ((hash2(j + c.r.l / CW, 7) & 255) as f32 / 255.0));
                    c.d[j as usize] += (target - c.d[j as usize]) * (dt / 35.0).min(1.0);
                }
                let mut sum = 0.0;
                let mut v = 0;
                for j in 0..n {
                    if c.vis[j as usize] != 0 {
                        sum += c.d[j as usize];
                        v += 1;
                    }
                }
                let max_f = ((v * CW) as f32 / (48.0 * s)) as usize;
                if v > 0 && sum / v as f32 > 0.55 * md && c.flowers.len() < max_f {
                    c.flower_t += dt;
                    if c.flower_t > c.man_delay {
                        c.flower_t = 0.0;
                        c.man_delay = self.rng.range(3.0, 10.0);
                        let j = (self.rng.f() * n as f32) as i32;
                        if j < n && c.vis[j as usize] != 0 {
                            let (kind, col) = if self.season == SEA_SPRING {
                                const SC: [u8; 5] = [10, 11, 12, 13, 16];
                                (
                                    (self.rng.next() % 2) as u8,
                                    SC[(self.rng.next() % 5) as usize],
                                )
                            } else {
                                const UC: [u8; 5] = [10, 12, 13, 14, 15];
                                let k = (2 + self.rng.next() % 2) as u8;
                                (
                                    k,
                                    if k == 2 {
                                        12
                                    } else {
                                        UC[(self.rng.next() % 5) as usize]
                                    },
                                )
                            };
                            c.flowers.push(Flower {
                                rx: (j as f32 + 0.5) * CW as f32,
                                grow: 0.0,
                                kind,
                                col,
                            });
                        }
                    }
                }
                for f in c.flowers.iter_mut() {
                    f.grow = (f.grow + dt / 2.5).min(1.0);
                }
            } else {
                c.d.iter_mut()
                    .for_each(|v| *v = (*v - 0.6 * s * dt).max(0.0));
                for f in c.flowers.iter_mut() {
                    f.grow -= dt / 3.0;
                }
                c.flowers.retain(|f| f.grow > 0.0);
            }
        } else if self.season == SEA_AUTUMN && !self.set.enabled {
            c.d.iter_mut()
                .for_each(|v| *v = (*v - 0.5 * s * dt).max(0.0));
            if !c.decor.is_empty() && self.rng.f() < dt * 3.0 {
                c.decor.remove(0);
            }
        }
    }

    // ------------------------------------------------------------ живность
    fn pick_butterfly_target(&mut self, c: &mut Critter, w: &World) {
        let s = self.s;
        if self.rng.f() < 0.45 && !self.wins.is_empty() {
            let h = self.wins[(self.rng.next() as usize) % self.wins.len()].h;
            if let Some(cap) = self.caps.get(&h)
                && !cap.taskbar
                && !cap.flowers.is_empty()
            {
                let f = cap.flowers[(self.rng.next() as usize) % cap.flowers.len()];
                let j = (f.rx / CW as f32) as i32;
                if j >= 0 && j < cap.n() && cap.vis[j as usize] != 0 && f.grow > 0.9 {
                    c.tx = cap.r.l as f32 + f.rx;
                    c.ty = cap.edge_y(j) - cap.d[j as usize] - 3.5 * s - 2.0 * s;
                    c.cap_h = cap.h;
                    c.rel_x = f.rx;
                    c.state = 2;
                    return;
                }
            }
        }
        c.tx = w.vx as f32 + self.rng.range(0.05, 0.95) * w.w as f32;
        c.ty = w.vy as f32 + self.rng.range(0.08, 0.75) * w.h as f32;
        c.state = 0;
    }

    fn update_critters(&mut self, dt: f32, w: &World) {
        let s = self.s;
        let on = self.set.enabled;
        let butterflies =
            self.set.critters && on && (self.season == SEA_SPRING || self.season == SEA_SUMMER);
        let fire_time = match self.set.fireflies {
            2 => true,
            1 => w.hour >= 19 || w.hour < 6,
            _ => false,
        };
        let flies = on && self.season == SEA_SUMMER && fire_time;
        let want_b = if butterflies {
            if self.season == SEA_SUMMER { 5 } else { 3 }
        } else {
            0
        };
        let want_f = if flies {
            (14.0 + 10.0 * self.intensity_k()) as i32
        } else {
            0
        };
        let nb = self
            .critters
            .iter()
            .filter(|c| c.kind == CR_BUTTERFLY)
            .count() as i32;
        let mut nf = self
            .critters
            .iter()
            .filter(|c| c.kind == CR_FIREFLY)
            .count() as i32;
        let (vx, vy, ww, wh) = (w.vx as f32, w.vy as f32, w.w as f32, w.h as f32);
        if nb < want_b && self.rng.f() < dt * 0.5 {
            let left = self.rng.f() < 0.5;
            let mut c = Critter {
                kind: CR_BUTTERFLY,
                x: if left {
                    vx - 20.0 * s
                } else {
                    vx + ww + 20.0 * s
                },
                y: vy + self.rng.range(0.1, 0.6) * wh,
                size: self.rng.range(6.0, 8.5) * s,
                col: (self.rng.next() % 4) as usize,
                ph: self.rng.range(0.0, 6.28),
                alpha: 1.0,
                ..Default::default()
            };
            self.pick_butterfly_target(&mut c, w);
            self.critters.push(c);
        }
        while nf < want_f {
            let c = Critter {
                kind: CR_FIREFLY,
                x: vx + self.rng.f() * ww,
                y: vy + self.rng.range(0.2, 0.95) * wh,
                ph: self.rng.range(0.0, 6.28),
                size: self.rng.range(0.9, 1.4) * s,
                t: self.rng.range(0.0, 10.0),
                alpha: 0.0,
                ..Default::default()
            };
            self.critters.push(c);
            nf += 1;
        }
        if self.set.critters && on && self.season == SEA_AUTUMN {
            self.bird_timer -= dt;
            if self.bird_timer <= 0.0 {
                self.bird_timer = self.rng.range(70.0, 160.0);
                let cnt = 5 + (self.rng.next() % 5) as i32;
                let dir = if self.rng.f() < 0.5 { 1.0 } else { -1.0 };
                let y0 = vy + self.rng.range(0.08, 0.3) * wh;
                for i in 0..cnt {
                    let side = if i % 2 == 1 { 1.0 } else { -1.0 };
                    let rank = ((i + 1) / 2) as f32;
                    let b = Critter {
                        kind: CR_BIRD,
                        x: (if dir > 0.0 {
                            vx - 60.0 * s
                        } else {
                            vx + ww + 60.0 * s
                        }) - dir * rank * 16.0 * s,
                        y: y0 + side * rank * 9.0 * s,
                        vx: dir * self.rng.range(105.0, 115.0) * s,
                        size: self.rng.range(4.5, 5.5) * s,
                        ph: self.rng.range(0.0, 6.28),
                        ..Default::default()
                    };
                    self.critters.push(b);
                }
            }
        }
        let (cx, cy) = (w.cursor.0 as f32, w.cursor.1 as f32);
        let mut list = std::mem::take(&mut self.critters);
        for c in list.iter_mut() {
            c.t += dt;
            let dxm = c.x - cx;
            let dym = c.y - cy;
            let dm = (dxm * dxm + dym * dym).sqrt() + 0.01;
            if c.kind == CR_BUTTERFLY {
                if c.state == 1 {
                    c.ph += dt * 2.5;
                    let cap = self.caps.get(&c.cap_h).cloned();
                    if cap.is_none() || dm < 80.0 * s || c.t > c.ty {
                        c.state = 0;
                        c.vy = -60.0 * s;
                        self.pick_butterfly_target(c, w);
                        if c.state == 2 {
                            c.state = 0;
                        }
                    } else {
                        let cap = cap.unwrap();
                        let j = (c.rel_x / CW as f32) as i32;
                        if j >= 0 && j < cap.n() {
                            c.x = cap.r.l as f32 + c.rel_x;
                            c.y = cap.edge_y(j) - cap.d[j as usize] - 3.5 * s - 2.5 * s;
                        }
                        continue;
                    }
                }
                c.ph += dt * 16.0;
                let ax = c.tx - c.x;
                let ay = c.ty - c.y;
                let dl = (ax * ax + ay * ay).sqrt() + 0.01;
                let sp = 55.0 * s;
                c.vx += (ax / dl * sp - c.vx) * 1.6 * dt + self.rng.range(-120.0, 120.0) * s * dt;
                c.vy += (ay / dl * sp - c.vy) * 1.6 * dt
                    + self.rng.range(-160.0, 160.0) * s * dt
                    + (c.ph * 0.35).sin() * 40.0 * s * dt;
                if dm < 110.0 * s {
                    c.vx += dxm / dm * 900.0 * s * dt;
                    c.vy += dym / dm * 900.0 * s * dt;
                    if c.state == 2 {
                        c.state = 0;
                    }
                }
                c.x += c.vx * dt;
                c.y += c.vy * dt;
                if c.state == 2 && dl < 4.0 * s {
                    c.state = 1;
                    c.t = 0.0;
                    c.ty = self.rng.range(4.0, 10.0);
                    c.vx = 0.0;
                    c.vy = 0.0;
                } else if dl < 10.0 * s || self.rng.f() < dt * 0.15 {
                    self.pick_butterfly_target(c, w);
                }
                if !butterflies {
                    c.tx = if c.x < vx + ww / 2.0 {
                        vx - 100.0 * s
                    } else {
                        vx + ww + 100.0 * s
                    };
                }
            } else if c.kind == CR_FIREFLY {
                c.ph += dt;
                c.vx += self.rng.range(-50.0, 50.0) * s * dt;
                c.vy += self.rng.range(-50.0, 50.0) * s * dt;
                if dm < 260.0 * s && dm > 25.0 * s {
                    c.vx -= dxm / dm * 30.0 * s * dt;
                    c.vy -= dym / dm * 30.0 * s * dt;
                }
                c.vx *= 1.0 - 0.6 * dt;
                c.vy *= 1.0 - 0.6 * dt;
                c.x += c.vx * dt;
                c.y += c.vy * dt;
                if c.y < vy + wh * 0.15 {
                    c.vy += 20.0 * s * dt;
                }
                let target = if flies { 1.0 } else { 0.0 };
                c.alpha += (target - c.alpha) * (dt * 0.5).min(1.0);
            } else {
                c.ph += dt * 9.0;
                c.x += c.vx * dt;
                c.y += (c.t * 0.8 + c.size).sin() * 6.0 * s * dt;
            }
        }
        list.retain(|c| {
            let out = c.x < vx - 200.0 * s
                || c.x > vx + ww + 200.0 * s
                || c.y < vy - 200.0 * s
                || c.y > vy + wh + 200.0 * s;
            match c.kind {
                CR_BUTTERFLY => !(out && (!butterflies || c.t > 5.0)),
                CR_FIREFLY => !((!flies && c.alpha < 0.02) || out),
                _ => !(out && c.t > 3.0),
            }
        });
        self.critters = list;
    }

    // ------------------------------------------------------------ рисование
    pub fn draw(&self, cv: &mut Canvas, w: &World) {
        self.draw_sky(cv, w);
        self.draw_holiday_under(cv, w);
        self.draw_caps(cv, w);
        self.draw_holiday_windows(cv, w);
        self.draw_dozer(cv, w);
        self.draw_particles(cv, w);
        self.draw_critters(cv, w);
        self.draw_play(cv, w);
        self.draw_pet(cv, w);
        self.trail.draw(cv, w.vx, w.vy, self.s);
        self.draw_holiday_over(cv, w);
    }

    fn draw_caps(&self, cv: &mut Canvas, w: &World) {
        for wi in self.wins.iter().rev() {
            let Some(c) = self.caps.get(&wi.h) else {
                continue;
            };
            if c.no_snow {
                continue;
            }
            match self.season {
                SEA_WINTER => self.draw_snow_cap(cv, c, w),
                SEA_AUTUMN => self.draw_litter_cap(cv, c, w),
                _ => self.draw_grass_cap(cv, c, w),
            }
        }
    }

    /// сугроб: белый сверху, голубоватый к низу, с мягкой тенью у края окна.
    /// 6.1.4: каждый столбик — одним вызовом vspan (проверки и отметки плиток один раз на столбик): высокие сугробы
    /// (настройка «Высота сугробов») — это сотни тысяч пикселей за кадр. Картинка та же, что раньше.
    fn draw_snow_cap(&self, cv: &mut Canvas, c: &Cap, w: &World) {
        let n = c.n();
        let left = c.r.l - w.vx;
        for j in 0..n {
            if c.vis[j as usize] == 0 {
                continue;
            }
            let d0 = c.smooth_d(j);
            let d1 = if j + 1 < n && c.vis[(j + 1) as usize] != 0 { c.smooth_d(j + 1) } else { d0 };
            if d0 < 0.2 && d1 < 0.2 {
                continue;
            }
            let e0 = c.edge_y(j) - w.vy as f32;
            let e1 = if j + 1 < n { c.edge_y(j + 1) - w.vy as f32 } else { e0 };
            for px in 0..CW {
                let x = left + j * CW + px;
                if x < 0 || x >= cv.w {
                    continue;
                }
                let t = (px as f32 + 0.5) / CW as f32;
                let h = d0 * (1.0 - t) + d1 * t;
                if h < 0.2 {
                    continue;
                }
                let edge = e0 * (1.0 - t) + e1 * t;
                let y_top = edge - h;
                let ys = y_top.floor() as i32;
                let ye = edge.ceil() as i32;
                let inv_h = 1.0 / h.max(1.0);
                let a_top = 1.0 - (y_top - ys as f32);
                cv.vspan(x, ys, ye, |y| {
                    let mut a = if y == ys { a_top } else { 1.0 };
                    if y == ye - 1 {
                        a = f32::min(a, edge - y as f32);
                    }
                    if a <= 0.0 {
                        return (0.0, 0.0, 0.0, 0.0);
                    }
                    let f = ((y as f32 - y_top) * inv_h).clamp(0.0, 1.0);
                    let k = f * f;
                    (253.0 - 32.0 * k, 254.0 - 24.0 * k, 255.0 - 10.0 * k, a * 0.98)
                });
                // тень по краю окна — поверх снега этого столбика, как раньше
                let sy = edge.floor() as i32;
                if h > 1.0 && sy >= 0 && sy < cv.h {
                    cv.blend(x, sy, 20.0, 30.0, 50.0, 0.12);
                }
            }
        }
    }

    fn draw_litter_cap(&self, cv: &mut Canvas, c: &Cap, w: &World) {
        let n = c.n();
        let left = c.r.l - w.vx;
        for j in 0..n {
            if c.vis[j as usize] == 0 {
                continue;
            }
            let d0 = c.smooth_d(j);
            let d1 = if j + 1 < n && c.vis[(j + 1) as usize] != 0 {
                c.smooth_d(j + 1)
            } else {
                d0
            };
            if d0 < 0.3 && d1 < 0.3 {
                continue;
            }
            let e0 = c.edge_y(j) - w.vy as f32;
            let e1 = if j + 1 < n {
                c.edge_y(j + 1) - w.vy as f32
            } else {
                e0
            };
            for px in 0..CW {
                let x = left + j * CW + px;
                if x < 0 || x >= cv.w {
                    continue;
                }
                let t = (px as f32 + 0.5) / CW as f32;
                let mut h = d0 * (1.0 - t) + d1 * t;
                if h < 0.3 {
                    continue;
                }
                h *= 0.85 + 0.3 * ((hash2((x + w.vx) / 3, 1) & 255) as f32 / 255.0);
                let edge = e0 * (1.0 - t) + e1 * t;
                let y_top = edge - h;
                let ys = y_top.floor() as i32;
                let ye = edge.ceil() as i32;
                for y in ys..ye {
                    let a = if y == ys {
                        1.0 - (y_top - ys as f32)
                    } else {
                        1.0
                    };
                    let cc = PAL[(hash2((x + w.vx) / 3, (y + w.vy) / 2) % 5) as usize];
                    let dark = 0.62 + 0.38 * ((ye - y) as f32 / h.max(1.0)).clamp(0.0, 1.0);
                    cv.blend(x, y, cc.0 * dark, cc.1 * dark, cc.2 * dark, a);
                }
                if h > 1.0 && ye >= 0 && ye < cv.h {
                    cv.blend(x, ye, 30.0, 20.0, 10.0, 0.15);
                }
            }
        }
        for d in &c.decor {
            let j = (d.rx / CW as f32) as i32;
            if j < 0 || j >= n || c.vis[j as usize] == 0 {
                continue;
            }
            let cc = PAL[(d.col % 5) as usize];
            cv.leaf(
                c.r.l as f32 + d.rx - w.vx as f32,
                c.surf_y(j) - w.vy as f32 - d.size * 0.3,
                d.size * 2.3,
                d.size * 1.25,
                d.ang,
                cc.0,
                cc.1,
                cc.2,
                1.0,
                true,
            );
        }
    }

    fn draw_flower(&self, cv: &mut Canvas, x: f32, y: f32, f: &Flower, sway: f32) {
        let g = f.grow;
        let c = PAL[(f.col as usize) % PAL.len()];
        let s = self.s * g;
        let x = x + sway;
        match f.kind {
            0 => {
                for i in 0..6 {
                    let a = i as f32 * PI / 3.0 + 0.3;
                    cv.disc(
                        x + a.cos() * 1.5 * s,
                        y + a.sin() * 1.5 * s,
                        1.1 * s,
                        c.0,
                        c.1,
                        c.2,
                        1.0,
                        1.0,
                        0.0,
                    );
                }
                cv.disc(x, y, 0.95 * s, 250.0, 200.0, 40.0, 1.0, 1.0, 0.0);
            }
            1 => {
                cv.ellipse(
                    x,
                    y,
                    1.7 * s,
                    2.2 * s,
                    c.0 * 0.85,
                    c.1 * 0.85,
                    c.2 * 0.85,
                    1.0,
                );
                cv.ellipse(
                    x - 0.9 * s,
                    y - 0.6 * s,
                    0.9 * s,
                    1.9 * s,
                    c.0,
                    c.1,
                    c.2,
                    1.0,
                );
                cv.ellipse(
                    x + 0.9 * s,
                    y - 0.6 * s,
                    0.9 * s,
                    1.9 * s,
                    c.0,
                    c.1,
                    c.2,
                    1.0,
                );
            }
            2 => {
                for i in 0..10 {
                    let a = i as f32 * PI / 5.0;
                    cv.leaf(
                        x + a.cos() * 2.6 * s,
                        y + a.sin() * 2.6 * s,
                        3.0 * s,
                        1.4 * s,
                        a,
                        255.0,
                        205.0,
                        30.0,
                        1.0,
                        false,
                    );
                }
                cv.disc(x, y, 1.9 * s, 110.0, 65.0, 25.0, 1.0, 1.0, 0.2);
            }
            _ => {
                for i in 0..5 {
                    let a = i as f32 * 2.0 * PI / 5.0 - 0.2;
                    cv.disc(
                        x + a.cos() * 1.3 * s,
                        y + a.sin() * 1.3 * s,
                        1.35 * s,
                        c.0,
                        c.1,
                        c.2,
                        1.0,
                        1.0,
                        0.0,
                    );
                }
                cv.disc(x, y, 0.75 * s, 40.0, 30.0, 40.0, 1.0, 1.0, 0.0);
            }
        }
    }

    fn draw_grass_cap(&self, cv: &mut Canvas, c: &Cap, w: &World) {
        let n = c.n();
        let left = c.r.l - w.vx;
        let summer = self.season == SEA_SUMMER;
        let wind = self.base_wind();
        let t = self.time as f32;
        for j in 0..n {
            if c.vis[j as usize] == 0 {
                continue;
            }
            let h = c.d[j as usize];
            if h < 0.4 {
                continue;
            }
            let edge = c.edge_y(j) - w.vy as f32;
            let hs = hash2(j + c.r.l / CW, 3);
            let bh = h * (0.5 + 0.5 * ((hs & 255) as f32 / 255.0));
            let bx = (left + j * CW) as f32 + ((hs >> 8) & 1) as f32;
            let sway =
                ((t * 1.6 + (bx + w.vx as f32) * 0.045).sin() * 0.22 + wind * 0.004 / self.s) * bh;
            let ey = edge.floor() as i32;
            cv.blend(bx as i32, ey - 1, 40.0, 90.0, 35.0, 0.9);
            cv.blend(bx as i32 + 1, ey - 1, 40.0, 90.0, 35.0, 0.9);
            let steps = (bh.ceil() as i32).max(1);
            for k in 0..steps {
                let tt = k as f32 / steps as f32;
                let x = bx + sway * tt * tt;
                let y = edge - 1.0 - k as f32;
                let (r, g, b) = if summer {
                    (70.0 + 90.0 * tt, 120.0 + 70.0 * tt, 40.0 + 20.0 * tt)
                } else {
                    (52.0 + 80.0 * tt, 130.0 + 80.0 * tt, 45.0 + 30.0 * tt)
                };
                let xi = x.floor() as i32;
                let f = x - xi as f32;
                cv.blend(xi, y as i32, r, g, b, 1.0 - f);
                cv.blend(xi + 1, y as i32, r, g, b, f);
            }
        }
        for f in &c.flowers {
            let j = (f.rx / CW as f32) as i32;
            if j < 0 || j >= n || c.vis[j as usize] == 0 {
                continue;
            }
            let edge = c.edge_y(j) - w.vy as f32;
            let stem = c.d[j as usize] + 3.5 * self.s * f.grow;
            let x = c.r.l as f32 + f.rx - w.vx as f32;
            let sway = (t * 1.6 + (x + w.vx as f32) * 0.045).sin() * 0.15 * stem;
            cv.thin_line(x, edge - 1.0, x + sway, edge - stem, 50.0, 110.0, 40.0, 1.0);
            self.draw_flower(cv, x, edge - stem, f, sway);
        }
        for d in &c.decor {
            let j = (d.rx / CW as f32) as i32;
            if j < 0 || j >= n || c.vis[j as usize] == 0 {
                continue;
            }
            let fade = ((d.life - d.age) / 4.0).clamp(0.0, 1.0);
            let cc = PAL[(d.col as usize) % PAL.len()];
            let x = c.r.l as f32 + d.rx - w.vx as f32;
            let y = c.edge_y(j) - w.vy as f32 - c.d[j as usize] * 0.7;
            if d.kind == 2 {
                cv.disc(
                    x,
                    y,
                    d.size * 0.7,
                    250.0,
                    250.0,
                    245.0,
                    0.8 * fade,
                    1.2,
                    0.0,
                );
            } else {
                cv.leaf(
                    x,
                    y,
                    d.size * 1.7,
                    d.size * 1.25,
                    d.ang,
                    cc.0,
                    cc.1,
                    cc.2,
                    fade,
                    false,
                );
            }
        }
    }

    fn over_window(&self, x: f32, y: f32) -> bool {
        self.wins.iter().any(|w| {
            !w.tb
                && !w.auto_hid
                && x >= w.r.l as f32
                && x < w.r.r as f32
                && y >= w.r.t as f32
                && y < w.r.b as f32
        })
    }

    fn draw_particles(&self, cv: &mut Canvas, w: &World) {
        let s = self.s;
        let wind = self.base_wind();
        for p in &self.parts {
            if self.set.bg_only && !p.clump && p.kind != T_BIT && self.over_window(p.x, p.y) {
                continue;
            }
            let x = p.x - w.vx as f32;
            let y = p.y - w.vy as f32;
            let c = PAL[(p.col as usize) % PAL.len()];
            match p.kind {
                T_SNOW | T_CLUMP => {
                    if p.clump {
                        cv.disc(x, y, p.r, 248.0, 250.0, 255.0, 1.0, 1.0, 0.25);
                    } else {
                        cv.disc(
                            x,
                            y,
                            p.r,
                            255.0,
                            255.0,
                            255.0,
                            p.a,
                            if p.r > 2.0 * s { 1.6 } else { 1.0 },
                            0.0,
                        );
                    }
                }
                T_LEAF => {
                    let flip = 0.35 + 0.65 * (p.ph * 0.5 + p.z * 3.0).cos().abs();
                    cv.leaf(
                        x,
                        y,
                        p.r * 2.3,
                        p.r * 1.25 * flip,
                        p.rot,
                        c.0,
                        c.1,
                        c.2,
                        p.a,
                        true,
                    );
                }
                T_PETAL => {
                    let flip = 0.3 + 0.7 * (p.ph * 0.8 + p.z * 3.0).cos().abs();
                    cv.leaf(
                        x,
                        y,
                        p.r * 1.7,
                        p.r * 1.25 * flip,
                        p.rot,
                        c.0,
                        c.1,
                        c.2,
                        p.a,
                        false,
                    );
                }
                T_FLUFF => {
                    let a = p.a * (p.life / 3.0).clamp(0.0, 1.0);
                    for i in 0..8 {
                        let ang = -PI * 0.5 + (i as f32 - 3.5) * 0.32 + p.ph.sin() * 0.1;
                        let ex = x + ang.cos() * p.r * 1.6;
                        let ey = y + ang.sin() * p.r * 1.6;
                        cv.thin_line(x, y, ex, ey, 245.0, 245.0, 240.0, a * 0.55);
                        cv.disc(ex, ey, 0.55 * s, 250.0, 250.0, 248.0, a * 0.7, 1.0, 0.0);
                    }
                    cv.thin_line(x, y, x, y + p.r * 1.3, 200.0, 190.0, 160.0, a * 0.8);
                    cv.disc(x, y + p.r * 1.3, 0.7 * s, 150.0, 120.0, 80.0, a, 1.0, 0.0);
                }
                T_RAIN => {
                    let wd = wind * 1.6;
                    let len = 12.0 * s;
                    let nx = wd / p.vy;
                    let n = (1.0 + nx * nx).sqrt();
                    cv.thin_line(
                        x,
                        y,
                        x - nx / n * len,
                        y - len / n,
                        200.0,
                        215.0,
                        238.0,
                        p.a,
                    );
                }
                T_DROP => {
                    cv.disc(
                        x,
                        y,
                        0.8 * s,
                        210.0,
                        225.0,
                        245.0,
                        p.a * (p.life / 0.45).clamp(0.0, 1.0),
                        1.0,
                        0.0,
                    );
                }
                _ => {
                    let ca = p.rot.cos() * 1.6 * s;
                    let sa = p.rot.sin() * 1.6 * s;
                    cv.thin_line(x - ca, y - sa, x + ca, y + sa, c.0, c.1, c.2, 0.9);
                }
            }
        }
    }

    fn draw_critters(&self, cv: &mut Canvas, w: &World) {
        const BCOL: [[Rgb; 2]; 4] = [
            [Rgb(245., 140., 30.), Rgb(40., 25., 15.)],
            [Rgb(248., 248., 240.), Rgb(90., 90., 90.)],
            [Rgb(80., 150., 245.), Rgb(25., 40., 90.)],
            [Rgb(250., 225., 70.), Rgb(120., 90., 20.)],
        ];
        let s = self.s;
        for c in &self.critters {
            let x = c.x - w.vx as f32;
            let y = c.y - w.vy as f32;
            if c.kind == CR_BUTTERFLY {
                let f = c.ph.sin().abs();
                let wsz = c.size;
                let wc = BCOL[c.col][0];
                let ec = BCOL[c.col][1];
                let span = 0.15 + 0.85 * f;
                for sd in [-1.0f32, 1.0] {
                    cv.ellipse(
                        x + sd * wsz * 0.55 * span,
                        y - wsz * 0.25,
                        wsz * 0.6 * span + 0.6,
                        wsz * 0.55 + 0.6,
                        ec.0,
                        ec.1,
                        ec.2,
                        0.9,
                    );
                    cv.ellipse(
                        x + sd * wsz * 0.55 * span,
                        y - wsz * 0.25,
                        wsz * 0.6 * span,
                        wsz * 0.55,
                        wc.0,
                        wc.1,
                        wc.2,
                        1.0,
                    );
                    cv.ellipse(
                        x + sd * wsz * 0.4 * span,
                        y + wsz * 0.35,
                        wsz * 0.4 * span + 0.5,
                        wsz * 0.38 + 0.5,
                        ec.0,
                        ec.1,
                        ec.2,
                        0.9,
                    );
                    cv.ellipse(
                        x + sd * wsz * 0.4 * span,
                        y + wsz * 0.35,
                        wsz * 0.4 * span,
                        wsz * 0.38,
                        wc.0,
                        wc.1,
                        wc.2,
                        1.0,
                    );
                }
                cv.ellipse(x, y, 0.55 * s, wsz * 0.6, 35.0, 30.0, 30.0, 1.0);
                cv.thin_line(
                    x,
                    y - wsz * 0.55,
                    x - wsz * 0.35,
                    y - wsz,
                    35.0,
                    30.0,
                    30.0,
                    0.8,
                );
                cv.thin_line(
                    x,
                    y - wsz * 0.55,
                    x + wsz * 0.35,
                    y - wsz,
                    35.0,
                    30.0,
                    30.0,
                    0.8,
                );
            } else if c.kind == CR_FIREFLY {
                let mut glow = 0.5 + 0.5 * (c.ph * 2.2 + c.size * 7.0).sin();
                glow *= glow;
                let a = c.alpha;
                cv.disc(
                    x,
                    y,
                    7.0 * s,
                    190.0,
                    255.0,
                    110.0,
                    0.10 * glow * a,
                    4.0,
                    0.0,
                );
                cv.disc(
                    x,
                    y,
                    3.0 * s,
                    210.0,
                    255.0,
                    140.0,
                    0.28 * glow * a,
                    2.0,
                    0.0,
                );
                cv.disc(
                    x,
                    y,
                    c.size,
                    245.0,
                    255.0,
                    190.0,
                    (0.4 + 0.6 * glow) * a,
                    1.0,
                    0.0,
                );
            } else {
                let wing = c.ph.sin() * 0.6;
                let sz = c.size;
                cv.thin_line(x, y, x - sz, y - sz * (0.5 + wing), 40.0, 40.0, 50.0, 0.9);
                cv.thin_line(x, y, x + sz, y - sz * (0.5 + wing), 40.0, 40.0, 50.0, 0.9);
                cv.disc(x, y, 0.7 * s, 40.0, 40.0, 50.0, 0.9, 1.0, 0.0);
            }
        }
    }
}

/// сезон по месяцу (декабрь–февраль — зима и т. д.)
pub fn auto_season(month: i32) -> i32 {
    match month {
        12 | 1 | 2 => SEA_WINTER,
        3..=5 => SEA_SPRING,
        6..=8 => SEA_SUMMER,
        _ => SEA_AUTUMN,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::Canvas;
    use crate::holidays::LocalTime;

    /// как сугроб рисовался до 6.1.4 — по пикселю, столбиками
    fn old_snow_cap(cv: &mut Canvas, c: &Cap, w: &World) {
        let n = c.n();
        let left = c.r.l - w.vx;
        for j in 0..n {
            if c.vis[j as usize] == 0 {
                continue;
            }
            let d0 = c.smooth_d(j);
            let d1 = if j + 1 < n && c.vis[(j + 1) as usize] != 0 { c.smooth_d(j + 1) } else { d0 };
            if d0 < 0.2 && d1 < 0.2 {
                continue;
            }
            let e0 = c.edge_y(j) - w.vy as f32;
            let e1 = if j + 1 < n { c.edge_y(j + 1) - w.vy as f32 } else { e0 };
            for px in 0..CW {
                let x = left + j * CW + px;
                if x < 0 || x >= cv.w {
                    continue;
                }
                let t = (px as f32 + 0.5) / CW as f32;
                let h = d0 * (1.0 - t) + d1 * t;
                if h < 0.2 {
                    continue;
                }
                let edge = e0 * (1.0 - t) + e1 * t;
                let y_top = edge - h;
                let ys = y_top.floor() as i32;
                let ye = edge.ceil() as i32;
                for y in ys..ye {
                    if y < 0 || y >= cv.h {
                        continue;
                    }
                    let mut a = 1.0;
                    if y == ys {
                        a = 1.0 - (y_top - ys as f32);
                    }
                    if y == ye - 1 {
                        a = f32::min(a, edge - y as f32);
                    }
                    if a <= 0.0 {
                        continue;
                    }
                    let f = ((y as f32 - y_top) / h.max(1.0)).clamp(0.0, 1.0);
                    let k = f * f;
                    cv.blend(x, y, 253.0 - 32.0 * k, 254.0 - 24.0 * k, 255.0 - 10.0 * k, a * 0.98);
                }
                let sy = edge.floor() as i32;
                if h > 1.0 && sy >= 0 && sy < cv.h {
                    cv.blend(x, sy, 20.0, 30.0, 50.0, 0.12);
                }
            }
        }
    }

    fn canvas(buf: &mut Vec<u32>, w: i32, h: i32) -> Canvas {
        let mut cv = Canvas::empty();
        cv.pix = buf.as_mut_ptr();
        cv.w = w;
        cv.h = h;
        cv.reset_tiles();
        cv
    }

    #[test]
    fn row_wise_drifts_look_the_same() {
        let (w, h) = (640, 480);
        let r = Rect { l: 0, t: 0, r: w, b: h };
        let wd = World {
            vx: 0,
            vy: 0,
            w,
            h,
            mons: vec![r],
            cursor: (0, 0),
            hour: 12,
            now: LocalTime { year: 2026, month: 12, day: 18, hour: 12, minute: 0, sec: 0.0 },
            work: r,
            works: vec![r],
        };
        let eng = Engine::new(1.0, 8.0, crate::FxSettings::default(), 3);
        let mut rng = 12345u32;
        let mut rnd = || {
            rng ^= rng << 13;
            rng ^= rng >> 17;
            rng ^= rng << 5;
            (rng % 10_000) as f32 / 10_000.0
        };
        for case in 0..6 {
            // окно частично за краем кадра, со скруглёнными углами, местами закрыто (vis = 0), с высоким холмом
            let mut c = Cap {
                h: 1,
                r: Rect { l: -40 + case * 30, t: 300 - case * 20, r: 560 + case * 20, b: 470 },
                round_r: if case % 2 == 0 { 8.0 } else { 0.0 },
                ..Default::default()
            };
            let n = (c.r.w() / CW) as usize;
            c.d = (0..n).map(|k| ((k.min(n - 1 - k)) as f32 * 0.9).min(30.0 + case as f32 * 60.0) + rnd() * 3.0).collect();
            c.vis = (0..n).map(|k| if (k / 37) % 5 == 3 { 0 } else { 1 }).collect();
            c.compute_base();
            let (mut a, mut b) = (vec![0u32; (w * h) as usize], vec![0u32; (w * h) as usize]);
            for (i, p) in a.iter_mut().enumerate() {
                *p = if i % 7 == 0 { 0x4020_3040 } else { 0 };
            }
            b.copy_from_slice(&a);
            let mut ca = canvas(&mut a, w, h);
            let mut cb = canvas(&mut b, w, h);
            if case >= 3 {
                // «только по рабочему столу» и «дыра» под игру
                for cv in [&mut ca, &mut cb] {
                    cv.under = Some(vec![(100, 0, 220, 400), (400, 250, 640, 300)]);
                    cv.hole = (500, 0, 560, 480);
                }
            }
            old_snow_cap(&mut ca, &c, &wd);
            eng.draw_snow_cap(&mut cb, &c, &wd);
            let diff = a.iter().zip(b.iter()).filter(|(x, y)| x != y).count();
            assert_eq!(diff, 0, "case {case}: {diff} pixels differ");
            // всё нарисованное попадает в отмеченные места (их стирают в следующем кадре); лишнего — не больше
            // пары пикселей по краю, где снег почти прозрачный
            for k in 0..ca.tile_now.len() {
                let (o, nw) = (ca.tile_box[k], cb.tile_box[k]);
                if o.x0 > o.x1 {
                    continue;
                }
                assert_eq!(cb.tile_now[k], 1, "case {case}: tile {k} not marked");
                assert!(nw.x0 <= o.x0 && nw.x1 >= o.x1 && nw.y0 <= o.y0 && nw.y1 >= o.y1, "case {case}: tile {k}");
                assert!(o.x0 - nw.x0 <= 2 && nw.x1 - o.x1 <= 2 && o.y0 - nw.y0 <= 2 && nw.y1 - o.y1 <= 2, "case {case}: tile {k} too wide");
            }
        }
    }
}

#[cfg(test)]
mod perf {
    use super::*;
    use crate::draw::Canvas;
    use crate::holidays::LocalTime;

    #[test]
    #[ignore]
    fn time_snow_cap_only() {
        let (w, h) = (1920, 1080);
        let r = Rect { l: 0, t: 0, r: w, b: h };
        let wd = World { vx: 0, vy: 0, w, h, mons: vec![r], cursor: (0, 0), hour: 12,
            now: LocalTime { year: 2026, month: 12, day: 18, hour: 12, minute: 0, sec: 0.0 }, work: r, works: vec![r] };
        let eng = Engine::new(1.0, 8.0, crate::FxSettings::default(), 3);
        let mut c = Cap { h: 1, r: Rect { l: 0, t: 1032, r: 1920, b: 1080 }, ..Default::default() };
        let n = (c.r.w() / CW) as usize;
        c.d = (0..n).map(|k| (k.min(n - 1 - k)) as f32 * 0.9 + 1.2).collect();
        c.vis = vec![1; n];
        c.compute_base();
        let mut buf = vec![0u32; (w * h) as usize];
        let mut cv = Canvas::empty();
        cv.pix = buf.as_mut_ptr();
        cv.w = w;
        cv.h = h;
        cv.reset_tiles();
        let t = std::time::Instant::now();
        for _ in 0..50 {
            cv.clear_dirty();
            eng.draw_snow_cap(&mut cv, &c, &wd);
        }
        let px: f32 = c.d.iter().sum::<f32>() * CW as f32;
        let ms = t.elapsed().as_secs_f64() / 50.0 * 1e3;
        println!("только сугроб панели: {ms:.3} мс, {:.0} тыс. пикселей, {:.2} нс/пиксель", px / 1000.0, ms * 1e6 / px as f64);
    }
}
