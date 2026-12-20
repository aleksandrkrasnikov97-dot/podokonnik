//! Праздники (как в Подоконнике 5.x): Новый год (гирлянды, отсчёт над часами, большой отсчёт в полночь,
//! салют, подарки в сугробах), Рождество, Тет, День влюблённых, 8 Марта, Масленица, Пасха, Хэллоуин и свой
//! праздник (шарики, конфетти, цветы или салют). Включаются сами по датам или вручную.
//! 6.1.4: День святого Патрика (17 марта: клевер, золотые монетки, радуга с горшочком золота) и «Лето»
//! (1–3 июня: мороженое, арбузы и солнце).

use crate::caps::{CW, Cap, Rect, hash2};
use crate::dozer::fill_rect;
use crate::draw::{Canvas, Sprite};
use crate::engine::{Engine, World};

const PI: f32 = std::f32::consts::PI;

pub const H_NONE: i32 = 0;
pub const H_NY: i32 = 1;
pub const H_TET: i32 = 2;
pub const H_HAL: i32 = 3;
pub const H_VAL: i32 = 4;
pub const H_XMAS: i32 = 5;
pub const H_WOMEN: i32 = 6;
pub const H_MASL: i32 = 7;
pub const H_EASTER: i32 = 8;
pub const H_CUSTOM: i32 = 9;
pub const H_PAT: i32 = 10;
pub const H_SUMMER: i32 = 11;
const H_LAST: i32 = 11;

type Rgb = (f32, f32, f32);
const FESTIVE: [Rgb; 8] = [
    (255., 70., 90.),
    (255., 190., 50.),
    (80., 200., 120.),
    (80., 160., 255.),
    (200., 110., 255.),
    (255., 130., 200.),
    (60., 220., 230.),
    (255., 255., 255.),
];
const GAR_PAL: [[Rgb; 5]; 7] = [
    [(255., 60., 60.), (255., 200., 60.), (70., 220., 110.), (80., 150., 255.), (255., 110., 210.)],
    [(255., 214., 150.), (255., 196., 120.), (255., 222., 170.), (255., 205., 135.), (255., 190., 110.)],
    [(225., 238., 255.), (195., 220., 255.), (240., 246., 255.), (205., 228., 255.), (215., 232., 255.)],
    [(70., 140., 255.), (120., 190., 255.), (50., 100., 240.), (150., 210., 255.), (90., 160., 255.)],
    [(255., 55., 55.), (60., 220., 100.), (255., 70., 70.), (80., 230., 120.), (255., 60., 60.)],
    [(255., 200., 80.), (255., 170., 40.), (255., 225., 140.), (255., 185., 60.), (255., 210., 110.)],
    [(255., 110., 210.), (190., 110., 255.), (255., 150., 230.), (160., 120., 255.), (255., 90., 180.)],
];

/// местное время для праздников
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LocalTime {
    pub year: i32,
    pub month: i32,
    pub day: i32,
    pub hour: i32,
    pub minute: i32,
    /// секунды с долями
    pub sec: f64,
}

/// маска надписи (белый текст на прозрачном): ширина, высота, покрытие 0..255
pub struct TextMask {
    pub w: i32,
    pub h: i32,
    pub data: Vec<u8>,
}

/// как нарисовать надпись (на Windows — шрифтом Segoe UI через GDI); задаёт поток эффектов
pub type TextFn = fn(&str, i32, bool) -> Option<TextMask>;

#[derive(Clone, Copy)]
struct HFall {
    x: f32,
    y: f32,
    vy: f32,
    ph: f32,
    sz: f32,
    rot: f32,
    vr: f32,
    col: u8,
    kind: u8,
    seed: u32,
}

#[derive(Clone, Copy)]
struct Bat {
    x: f32,
    y: f32,
    vx: f32,
    ph: f32,
    sz: f32,
    base_y: f32,
}

#[derive(Clone, Copy, Default)]
struct Spark {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
    max: f32,
    sz: f32,
    c: Rgb,
    /// 0 искра, 1 ракета, 2 вспышка, 3 ива, 4 конфетти, 5 блёстка
    kind: u8,
    /// поворот и скорость вращения (конфетти, блёстки)
    rot: f32,
    vr: f32,
}

#[derive(Default)]
pub struct Holidays {
    pub current: i32,
    check: f32,
    falls: Vec<HFall>,
    fall_acc: f32,
    bats: Vec<Bat>,
    bat_timer: f32,
    sparks: Vec<Spark>,
    fw_next: f32,
    /// салют по кнопке: сколько секунд ещё
    pub fw_manual: f32,
    /// «проверить полночь»: секунды с начала (−1 — не идёт)
    pub ny_demo: f32,
    last_digit: i32,
    pub text_fn: Option<TextFn>,
    text_cache: std::cell::RefCell<Vec<(String, i32, bool, std::rc::Rc<TextMask>)>>,
    /// большой отсчёт: заранее нарисованные части (стекло с подписью, цифры, год, свечение) — пока идёт отсчёт
    ny_parts: std::cell::RefCell<Vec<(String, std::rc::Rc<NyPart>)>>,
    /// тающая дуга: где какие точки кольца (рисуется заново каждый кадр, но без корней и углов)
    ny_arc: std::cell::RefCell<Vec<NyArc>>,
    /// в этом кадре уже рисовали новую часть (больше одной за кадр не готовим — кадры ровные)
    ny_built: std::cell::Cell<bool>,
}

/// часть большого отсчёта: картинка, радиус свечения за ней (0 — без) и маска букв (для блика)
struct NyPart {
    sp: Sprite,
    glow_r: f32,
    mask: Option<(std::rc::Rc<TextMask>, f32, f32)>,
}

impl NyPart {
    /// тёплое свечение за надписью (как раньше — мягкий круг), масштаб sc
    fn glow(&self, cv: &mut Canvas, cx: f32, cy: f32, sc: f32, a: f32) {
        if self.glow_r > 0.0 {
            let r = self.glow_r * sc;
            cv.radial(cx, cy, r, r * 0.9, (255., 190., 90.), 0.10 * a);
        }
    }
}

/// кольцо отсчёта, разложенное по точкам: доля окружности, покрытие ядра и свечения
struct NyArc {
    key: i32,
    img: Sprite,
    idx: Vec<u32>,
    t: Vec<f32>,
    core: Vec<f32>,
    glow: Vec<f32>,
    circ: f32,
}

impl Holidays {
    pub fn new() -> Self {
        Self { ny_demo: -1.0, check: 99.0, bat_timer: 6.0, last_digit: -1, ..Default::default() }
    }
}

/// номер дня (для сравнения дат)
pub fn day_number(y: i32, m: i32, d: i32) -> i32 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe
}

/// Тет (Лунный Новый год)
fn tet_day(y: i32) -> i32 {
    const T: [(i32, i32, i32); 11] = [
        (2026, 2, 17),
        (2027, 2, 6),
        (2028, 1, 26),
        (2029, 2, 13),
        (2030, 2, 3),
        (2031, 1, 23),
        (2032, 2, 11),
        (2033, 1, 31),
        (2034, 2, 19),
        (2035, 2, 8),
        (2036, 1, 28),
    ];
    T.iter().find(|t| t.0 == y).map(|t| day_number(t.0, t.1, t.2)).unwrap_or_else(|| day_number(y, 2, 5))
}

/// православная Пасха (Меёс по юлианскому + 13 дней)
fn easter_day(y: i32) -> i32 {
    let (a, b, c) = (y % 4, y % 7, y % 19);
    let d = (19 * c + 15) % 30;
    let e = (2 * a + 4 * b - d + 34) % 7;
    let month = (d + e + 114) / 31;
    let day = (d + e + 114) % 31 + 1;
    day_number(y, month, day) + 13
}

pub fn holiday_by_date(t: &LocalTime, cust_day: i32, cust_mon: i32) -> i32 {
    let (m, d) = (t.month, t.day);
    let today = day_number(t.year, m, d);
    let tet = tet_day(t.year);
    let easter = easter_day(t.year);
    if cust_mon > 0 && m == cust_mon && d == cust_day {
        return H_CUSTOM;
    }
    if today >= tet - 7 && today <= tet + 7 {
        return H_TET;
    }
    if (m == 12 && (d == 24 || d == 25)) || (m == 1 && (6..=8).contains(&d)) {
        return H_XMAS;
    }
    if (m == 12 && d >= 15) || (m == 1 && d <= 10) {
        return H_NY;
    }
    if today >= easter && today <= easter + 7 {
        return H_EASTER;
    }
    if today >= easter - 55 && today <= easter - 49 {
        return H_MASL;
    }
    if m == 3 && (6..=8).contains(&d) {
        return H_WOMEN;
    }
    if m == 3 && d == 17 {
        return H_PAT;
    }
    if m == 6 && (1..=3).contains(&d) {
        return H_SUMMER;
    }
    if m == 2 && (10..=15).contains(&d) {
        return H_VAL;
    }
    if (m == 10 && d >= 24) || (m == 11 && d == 1) {
        return H_HAL;
    }
    H_NONE
}

/// секунды до Нового года (после полуночи — отрицательные)
fn ny_sec_left(t: &LocalTime) -> f64 {
    let today = day_number(t.year, t.month, t.day);
    let ny_year = if t.month == 1 && t.day == 1 { t.year } else { t.year + 1 };
    let ny = day_number(ny_year, 1, 1);
    let now_s = (t.hour * 3600 + t.minute * 60) as f64 + t.sec;
    (ny - today) as f64 * 86400.0 - now_s
}

fn plural_days(n: i64) -> &'static str {
    let (a, b) = (n % 10, n % 100);
    if a == 1 && b != 11 {
        "день"
    } else if (2..=4).contains(&a) && !(10..20).contains(&b) {
        "дня"
    } else {
        "дней"
    }
}

impl Engine {
    fn active_holiday(&self, t: &LocalTime) -> i32 {
        match self.set.holiday_mode {
            m if m <= 0 => H_NONE,
            1 => holiday_by_date(t, self.set.cust_day, self.set.cust_mon),
            m => (m - 1).min(H_LAST),
        }
    }
    fn ny_days(&self) -> bool {
        self.hol.current == H_NY || self.hol.current == H_XMAS
    }
    pub fn garland_on(&self) -> bool {
        self.set.garland == 2 || (self.set.garland == 1 && self.ny_days())
    }
    pub fn ny_dress_on(&self) -> bool {
        self.set.ny_dress && (self.ny_days() || self.hol.ny_demo >= 0.0)
    }
    fn sec_left(&self, t: &LocalTime) -> f64 {
        if self.hol.ny_demo >= 0.0 { 10.5 - self.hol.ny_demo as f64 } else { ny_sec_left(t) }
    }
    fn ny_big_now(&self, t: &LocalTime) -> bool {
        if self.hol.ny_demo >= 0.0 {
            return true;
        }
        if !self.set.ny_big || self.hol.current != H_NY {
            return false;
        }
        let l = ny_sec_left(t);
        l <= 10.5 && l > -60.0
    }
    fn fireworks_now(&self, t: &LocalTime) -> bool {
        if self.hol.fw_manual > 0.0 {
            return true;
        }
        if self.hol.ny_demo >= 0.0 {
            return self.hol.ny_demo > 10.5 && self.hol.ny_demo < 50.0;
        }
        if self.hol.current == H_CUSTOM && self.set.cust_fx == 3 {
            return true;
        }
        self.hol.current == H_NY && t.month == 1 && t.day == 1 && t.hour == 0 && t.minute < 10
    }
    /// праздник требует частых кадров
    pub fn holiday_busy(&self) -> bool {
        self.hol.current != H_NONE || !self.hol.sparks.is_empty() || self.hol.fw_manual > 0.0 || self.garland_on() || self.hol.ny_demo >= 0.0
    }
    /// нужны ли окна (гирлянды, тыквы, подарки)
    pub fn holiday_needs_windows(&self) -> bool {
        matches!(self.hol.current, H_NY | H_HAL | H_XMAS) || self.garland_on() || self.ny_dress_on()
    }

    fn launch_rocket(&mut self, w: &World) {
        if w.mons.is_empty() {
            return;
        }
        let s = self.s;
        let m = w.mons[(self.rng.next() as usize) % w.mons.len()];
        let (mw, mh) = (m.w() as f32, m.h() as f32);
        let g = 420.0 * s;
        let rise = mh * self.rng.range(0.45, 0.75);
        let c = FESTIVE[(self.rng.next() % 8) as usize];
        let x = m.l as f32 + mw * self.rng.range(0.12, 0.88);
        let vx = self.rng.range(-40.0, 40.0) * s;
        self.hol.sparks.push(Spark {
            kind: 1,
            x,
            y: m.b as f32 - 30.0 * s,
            vy: -(2.0 * g * rise).sqrt(),
            vx,
            life: 9.0,
            max: 9.0,
            c,
            sz: 2.2 * s,
            ..Default::default()
        });
    }

    fn explode(&mut self, r: Spark) {
        let s = self.s;
        let mut n = 75;
        let pick = self.rng.f();
        let kind = if pick < 0.34 {
            0
        } else if pick < 0.52 {
            1
        } else if pick < 0.68 {
            2
        } else if pick < 0.78 {
            3
        } else if pick < 0.9 {
            4
        } else {
            5
        };
        let two = self.rng.f() < 0.4;
        let c1 = FESTIVE[(self.rng.next() % 8) as usize];
        let c2 = FESTIVE[(self.rng.next() % 8) as usize];
        let gold = (255.0, 196.0, 90.0);
        let sp = self.rng.range(150.0, 250.0) * s;
        let tilt = self.rng.range(-0.4, 0.4);
        if kind == 2 {
            n = n * 4 / 5;
        }
        for i in 0..n {
            let a = self.rng.f() * 2.0 * PI;
            let mut v = sp * self.rng.f().sqrt();
            let (vx, vy);
            if kind == 1 || kind == 5 {
                v = sp * self.rng.range(0.92, 1.0) * if kind == 5 && i & 1 == 1 { 0.55 } else { 1.0 };
                vx = a.cos() * v;
                vy = a.sin() * v * 0.85;
            } else if kind == 3 {
                let t = i as f32 / n as f32 * 2.0 * PI;
                let hx = 16.0 * t.sin().powi(3);
                let hy = -(13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos());
                vx = hx / 17.0 * sp * 0.95;
                vy = hy / 17.0 * sp * 0.95;
            } else if kind == 4 {
                let t = i as f32 / n as f32 * 2.0 * PI;
                let k = 0.5 + 0.5 * (5.0 * t).cos();
                let rr = sp * (0.45 + 0.55 * k.powf(1.6));
                vx = (t - PI / 2.0).cos() * rr;
                vy = (t - PI / 2.0).sin() * rr;
            } else {
                vx = a.cos() * v;
                vy = a.sin() * v;
            }
            let (cs, sn) = (tilt.cos(), tilt.sin());
            let life = if kind == 2 { self.rng.range(2.4, 3.2) } else { self.rng.range(1.2, 2.1) };
            let c = if kind == 2 { gold } else if two && i & 1 == 1 { c2 } else { c1 };
            let sz = self.rng.range(1.1, 1.8) * s;
            self.hol.sparks.push(Spark {
                x: r.x,
                y: r.y,
                vx: vx * cs - vy * sn,
                vy: vx * sn + vy * cs,
                life,
                max: life,
                c,
                sz,
                kind: if kind == 2 { 3 } else { 0 },
                ..Default::default()
            });
        }
        self.hol.sparks.push(Spark { kind: 2, x: r.x, y: r.y, life: 0.25, max: 0.25, sz: sp * 0.45, c: c1, ..Default::default() });
    }

    fn spark_burst(&mut self, x: f32, y: f32, sp: f32, n: i32) {
        let s = self.s;
        let c1 = FESTIVE[(self.rng.next() % 8) as usize];
        for i in 0..n {
            let a = i as f32 / n as f32 * 2.0 * PI + self.rng.range(-0.05, 0.05);
            let v = sp * self.rng.range(0.85, 1.0);
            let life = self.rng.range(0.8, 1.3);
            let c = if i & 1 == 1 { c1 } else { FESTIVE[((i / 2) % 8) as usize] };
            let sz = self.rng.range(1.3, 2.0) * s;
            self.hol.sparks.push(Spark { x, y, vx: a.cos() * v, vy: a.sin() * v, life, max: life, c, sz, kind: 0, ..Default::default() });
        }
    }

    /// искры золота и белого — от погасшего огонька на кольце отсчёта
    fn gold_burst(&mut self, x: f32, y: f32, sp: f32, n: i32) {
        let s = self.s;
        for i in 0..n {
            let a = i as f32 / n as f32 * 2.0 * PI + self.rng.range(-0.2, 0.2);
            let v = sp * self.rng.range(0.5, 1.0);
            let life = self.rng.range(0.5, 0.9);
            let c = if i % 3 == 0 { (255., 255., 255.) } else { (255., 205., 110.) };
            self.hol.sparks.push(Spark { x, y, vx: a.cos() * v, vy: a.sin() * v, life, max: life, c, sz: self.rng.range(1.0, 1.6) * s, kind: 0, ..Default::default() });
        }
    }

    /// одна бумажка конфетти
    fn confetti_piece(&mut self, x: f32, y: f32, vx: f32, vy: f32) {
        let s = self.s;
        const CONF: [Rgb; 7] = [(255., 70., 90.), (255., 200., 60.), (80., 210., 130.), (80., 170., 255.), (200., 120., 255.), (255., 140., 200.), (255., 225., 150.)];
        let life = self.rng.range(7.0, 10.0);
        self.hol.sparks.push(Spark {
            x,
            y,
            vx,
            vy,
            life,
            max: life,
            sz: self.rng.range(3.2, 5.0) * s,
            c: CONF[(self.rng.next() % 7) as usize],
            kind: 4,
            rot: self.rng.f() * 2.0 * PI,
            vr: self.rng.range(3.0, 8.0) * if self.rng.f() < 0.5 { -1.0 } else { 1.0 },
        });
    }

    /// залп конфетти из центра экрана: веером вверх и в стороны
    fn confetti_cannon(&mut self, cx: f32, cy: f32, u: f32, n: i32) {
        for _ in 0..n {
            let a = -PI / 2.0 + self.rng.range(-1.35, 1.35);
            let v = u * self.rng.range(0.55, 1.35);
            self.confetti_piece(cx, cy, a.cos() * v, a.sin() * v);
        }
    }

    fn fall_kind(&mut self) -> i32 {
        match self.hol.current {
            H_VAL => 0,
            H_TET => 1,
            H_XMAS => 2,
            H_WOMEN => {
                if self.rng.f() < 0.6 { 3 } else { 4 }
            }
            H_MASL => 5,
            H_EASTER => 6,
            H_PAT => {
                if self.rng.f() < 0.8 { 10 } else { 11 }
            }
            H_SUMMER => {
                if self.rng.f() < 0.55 { 12 } else { 13 }
            }
            H_CUSTOM => match self.set.cust_fx {
                0 => 9,
                1 => 7,
                2 => 8,
                _ => -1,
            },
            _ => -1,
        }
    }

    pub fn update_holidays(&mut self, dt: f32, w: &World) {
        let s = self.s;
        let t = w.now;
        if self.hol.ny_demo >= 0.0 {
            self.hol.ny_demo += dt;
            if self.hol.ny_demo > 72.0 {
                self.hol.ny_demo = -1.0;
            }
        }
        if self.ny_big_now(&t) && !w.mons.is_empty() {
            let l = self.sec_left(&t);
            let dg = if l > 0.0 && l <= 10.0 { l.ceil() as i32 } else if l <= 0.0 { 0 } else { -1 };
            if dg != self.hol.last_digit {
                let was = self.hol.last_digit;
                self.hol.last_digit = dg;
                for m in w.mons.clone() {
                    let (cx, cy, u) = ny_geom(&m);
                    if dg == 0 {
                        // полночь: вспышка искр из центра и залп конфетти
                        self.spark_burst(cx, cy, 420.0 * s, 110);
                        self.confetti_cannon(cx, cy, u, 150);
                    } else if dg > 0 && was > dg {
                        // секунда прошла: погасший огонёк на кольце рассыпается искрами
                        let i = (10 - was).clamp(0, 9) as f32;
                        let ang = -PI / 2.0 + i * 2.0 * PI / 10.0;
                        let rr = NY_RING * u + NY_DOTS * u;
                        self.gold_burst(cx + ang.cos() * rr, cy + ang.sin() * rr, 120.0 * s, 14);
                    }
                }
            }
            for m in w.mons.clone() {
                let (cx, cy, u) = ny_geom(&m);
                if l > 0.0 {
                    // блёстки вокруг кольца
                    let n = (dt * 22.0 + self.rng.f()) as i32;
                    for _ in 0..n {
                        let ang = self.rng.f() * 2.0 * PI;
                        let rr = NY_RING * u * self.rng.range(1.05, 1.7);
                        let life = self.rng.range(1.2, 2.4);
                        self.hol.sparks.push(Spark {
                            x: cx + ang.cos() * rr,
                            y: cy + ang.sin() * rr,
                            vx: ang.cos() * self.rng.range(4.0, 18.0) * s,
                            vy: ang.sin() * self.rng.range(4.0, 18.0) * s - self.rng.range(6.0, 16.0) * s,
                            life,
                            max: life,
                            sz: self.rng.range(1.0, 2.0) * s,
                            c: if self.rng.f() < 0.7 { (255., 214., 130.) } else { (255., 255., 255.) },
                            kind: 5,
                            rot: self.rng.f() * 2.0 * PI,
                            vr: self.rng.range(2.0, 5.0),
                        });
                    }
                } else if (0.25..14.0).contains(&-l) && self.hol.sparks.len() < 1600 {
                    // конфетти сыплются сверху ещё секунд десять
                    let n = (dt * 26.0 + self.rng.f()) as i32;
                    for _ in 0..n {
                        let x = m.l as f32 + self.rng.f() * m.w() as f32;
                        let y = m.t as f32 - 20.0 * s;
                        let (vx, vy) = (self.rng.range(-30.0, 30.0) * s, self.rng.range(40.0, 120.0) * s);
                        self.confetti_piece(x, y, vx, vy);
                    }
                }
            }
        } else {
            self.hol.last_digit = -1;
            // отсчёт кончился — картинки больше не нужны (память)
            if !self.hol.ny_parts.borrow().is_empty() {
                self.hol.ny_parts.borrow_mut().clear();
            }
            if !self.hol.ny_arc.borrow().is_empty() {
                self.hol.ny_arc.borrow_mut().clear();
            }
        }
        self.hol.check += dt;
        if self.hol.check > 5.0 {
            self.hol.check = 0.0;
            let h = self.active_holiday(&t);
            if h != self.hol.current {
                self.hol.current = h;
                self.hol.falls.clear();
                self.hol.bats.clear();
            }
        }
        // салют
        if self.hol.fw_manual > 0.0 {
            self.hol.fw_manual = (self.hol.fw_manual - dt).max(0.0);
        }
        if self.fireworks_now(&t) {
            self.hol.fw_next -= dt;
            if self.hol.fw_next <= 0.0 {
                let burst = 1 + if self.rng.f() < 0.35 { 1 + (self.rng.next() % 2) as i32 } else { 0 };
                for _ in 0..burst {
                    if self.hol.sparks.len() < 1600 {
                        self.launch_rocket(w);
                    }
                }
                self.hol.fw_next = self.rng.range(0.45, 1.3) / (w.mons.len() as f32 * 0.7).max(1.0);
            }
        }
        let mut born = Vec::new();
        for sp in self.hol.sparks.iter_mut() {
            sp.life -= dt;
            match sp.kind {
                1 => {
                    sp.vy += 420.0 * s * dt;
                    sp.x += sp.vx * dt;
                    sp.y += sp.vy * dt;
                    if sp.vy > -40.0 * s {
                        sp.life = 0.0;
                        born.push(*sp);
                    }
                }
                0 => {
                    let drag = (-1.3 * dt).exp();
                    sp.vx *= drag;
                    sp.vy = sp.vy * drag + 110.0 * s * dt;
                    sp.x += sp.vx * dt;
                    sp.y += sp.vy * dt;
                }
                3 => {
                    let drag = (-2.2 * dt).exp();
                    sp.vx *= drag;
                    sp.vy = sp.vy * drag + 70.0 * s * dt;
                    sp.x += sp.vx * dt;
                    sp.y += sp.vy * dt;
                }
                4 => {
                    // конфетти: воздух тормозит, бумажка кувыркается и виляет
                    let drag = (-1.6 * dt).exp();
                    sp.vx *= drag;
                    sp.vy = sp.vy * drag + 250.0 * s * dt;
                    sp.rot += sp.vr * dt;
                    sp.x += sp.vx * dt + (sp.rot * 0.8).sin() * 26.0 * s * dt;
                    sp.y += sp.vy * dt;
                }
                5 => {
                    let drag = (-0.9 * dt).exp();
                    sp.vx *= drag;
                    sp.vy *= drag;
                    sp.rot += sp.vr * dt;
                    sp.x += sp.vx * dt;
                    sp.y += sp.vy * dt;
                }
                _ => {}
            }
        }
        self.hol.sparks.retain(|sp| sp.life > 0.0);
        for r in born {
            self.explode(r);
        }

        if self.hol.current == H_NONE {
            self.hol.falls.clear();
            return;
        }
        // что падает
        let width = w.w as f32 / 1000.0 / s;
        let k0 = self.fall_kind();
        if k0 >= 0 {
            let rate = match k0 {
                7 => 9.0,
                9 => 0.45,
                5 | 6 => 0.9,
                2 => 1.2,
                _ => 1.6,
            };
            let cap = match k0 {
                7 => 420,
                9 => 26,
                _ => 120,
            };
            self.hol.fall_acc += dt * rate * width;
            while self.hol.fall_acc >= 1.0 {
                self.hol.fall_acc -= 1.0;
                if self.hol.falls.len() >= cap {
                    continue;
                }
                let kind = if matches!(k0, 3 | 4 | 10..=13) { self.fall_kind() } else { k0 } as u8;
                let mut f = HFall {
                    x: 0.0,
                    y: 0.0,
                    vy: 0.0,
                    ph: self.rng.range(0.0, 6.28),
                    sz: 0.0,
                    rot: self.rng.range(-0.4, 0.4),
                    vr: self.rng.range(-0.8, 0.8),
                    col: (self.rng.next() % 8) as u8,
                    kind,
                    seed: self.rng.next(),
                };
                if kind == 9 {
                    if w.mons.is_empty() {
                        continue;
                    }
                    let m = w.mons[(self.rng.next() as usize) % w.mons.len()];
                    f.x = m.l as f32 + self.rng.f() * m.w() as f32;
                    f.y = m.b as f32 + 60.0 * s;
                    f.vy = -self.rng.range(45.0, 85.0) * s;
                    f.sz = self.rng.range(16.0, 24.0) * s;
                } else {
                    f.x = w.vx as f32 + self.rng.f() * w.w as f32;
                    f.y = w.vy as f32 - 30.0 * s;
                    f.vy = self.rng.range(28.0, 55.0) * s;
                    f.sz = self.rng.range(4.0, 8.0) * s;
                    match kind {
                        7 => {
                            f.vy = self.rng.range(60.0, 110.0) * s;
                            f.sz = self.rng.range(3.0, 5.0) * s;
                            f.vr = self.rng.range(-5.0, 5.0);
                        }
                        3 | 4 => f.sz = self.rng.range(7.0, 10.0) * s,
                        5 => {
                            f.sz = self.rng.range(9.0, 13.0) * s;
                            f.vr = self.rng.range(1.5, 3.5);
                        }
                        6 => f.sz = self.rng.range(9.0, 13.0) * s,
                        10 => f.sz = self.rng.range(7.0, 11.0) * s,
                        11 => {
                            f.sz = self.rng.range(5.0, 7.0) * s;
                            f.vr = self.rng.range(2.5, 5.0);
                        }
                        12 => f.sz = self.rng.range(8.0, 11.0) * s,
                        13 => f.sz = self.rng.range(9.0, 12.0) * s,
                        2 | 8 => f.sz = self.rng.range(5.0, 9.0) * s,
                        _ => {}
                    }
                }
                self.hol.falls.push(f);
            }
            let wind = self.base_wind();
            for f in self.hol.falls.iter_mut() {
                f.ph += dt * if f.kind == 7 { 6.0 } else { 1.3 };
                f.y += f.vy * dt;
                let (amp, wk) = if f.kind == 9 { (14.0, 0.15) } else { (30.0, 0.4) };
                f.x += (f.ph.sin() * amp * s + wind * wk) * dt;
                f.rot += f.vr * dt;
            }
            let (top, bottom) = (w.vy as f32 - 120.0 * s, (w.vy + w.h) as f32 + 30.0 * s);
            self.hol.falls.retain(|f| if f.kind == 9 { f.y >= top } else { f.y <= bottom });
        } else {
            self.hol.falls.clear();
        }
        // летучие мыши на Хэллоуин
        if self.hol.current == H_HAL {
            self.hol.bat_timer -= dt;
            if self.hol.bat_timer <= 0.0 {
                self.hol.bat_timer = self.rng.range(10.0, 22.0);
                let n = 2 + (self.rng.next() % 3) as i32;
                let dir = if self.rng.f() < 0.5 { 1.0 } else { -1.0 };
                let y0 = w.vy as f32 + self.rng.range(0.1, 0.5) * w.h as f32;
                for i in 0..n {
                    let gap = self.rng.range(30.0, 60.0) * s;
                    let start = if dir > 0.0 { w.vx as f32 - 40.0 * s } else { (w.vx + w.w) as f32 + 40.0 * s };
                    let by = y0 + self.rng.range(-40.0, 40.0) * s;
                    let b = Bat {
                        x: start - dir * i as f32 * gap,
                        base_y: by,
                        y: by,
                        vx: dir * self.rng.range(160.0, 230.0) * s,
                        ph: self.rng.range(0.0, 6.28),
                        sz: self.rng.range(9.0, 14.0) * s,
                    };
                    self.hol.bats.push(b);
                }
            }
            let (cx, cy) = (w.cursor.0 as f32, w.cursor.1 as f32);
            for b in self.hol.bats.iter_mut() {
                b.ph += dt * 14.0;
                b.x += b.vx * dt;
                b.y = b.base_y + (b.x * 0.01 / s + b.sz).sin() * 30.0 * s;
                let (dx, dy) = (b.x - cx, b.y - cy);
                let d = (dx * dx + dy * dy).sqrt() + 1.0;
                if d < 120.0 * s {
                    b.base_y += dy / d * 260.0 * s * dt;
                }
            }
            let (l, r) = (w.vx as f32 - 120.0 * s, (w.vx + w.w) as f32 + 120.0 * s);
            self.hol.bats.retain(|b| b.x >= l && b.x <= r);
        } else {
            self.hol.bats.clear();
        }
    }

    // ------------------------------------------------------------------ рисование

    /// подарки в сугробах на панели задач — до снега (нижняя часть уходит в сугроб)
    pub fn draw_holiday_under(&self, cv: &mut Canvas, w: &World) {
        if !self.ny_dress_on() {
            return;
        }
        let s = self.s;
        const BOXES: [Rgb; 5] = [(205., 40., 50.), (40., 120., 200.), (60., 160., 80.), (150., 70., 190.), (235., 175., 40.)];
        const RIBS: [Rgb; 5] = [(255., 215., 90.), (255., 240., 240.), (230., 40., 50.), (255., 215., 90.), (200., 40., 50.)];
        for wi in &self.wins {
            let Some(c) = self.caps.get(&wi.h) else { continue };
            if !c.taskbar || c.n() < 4 {
                continue;
            }
            let width = c.r.w() as f32;
            let cnt = ((width / (520.0 * s)) as i32).max(1);
            let h = hash2(c.r.l / 7, 913);
            for k in 0..cnt {
                let fx = (k as f32 + 0.2 + 0.6 * ((h >> ((k * 4 % 24) as u32)) & 15) as f32 / 15.0) / cnt as f32;
                let x = c.r.l as f32 + width * fx;
                let bw = (13 + ((h >> ((k * 3 % 27) as u32)) & 7)) as f32 * s;
                let bh = bw * (0.75 + 0.1 * (k & 1) as f32);
                let j0 = ((x - bw / 2.0 - c.r.l as f32) / CW as f32) as i32;
                let j1 = ((x + bw / 2.0 - c.r.l as f32) / CW as f32) as i32;
                if j0 < 0 || j1 >= c.n() {
                    continue;
                }
                let mut depth: f32 = 0.0;
                let mut ok = true;
                for j in j0..=j1 {
                    if c.vis[j as usize] == 0 {
                        ok = false;
                    }
                    depth = depth.max(c.smooth_d(j));
                }
                if !ok || depth < 3.0 * s {
                    continue; // подарок появляется, когда намело снега
                }
                let jm = (j0 + j1) / 2;
                let sink = (depth * 0.55).min(bh * 0.55);
                let i = ((h as usize) + k as usize) % 5;
                gift_box(cv, s, x - w.vx as f32, c.edge_y(jm) - w.vy as f32 - depth + sink, bw, bh, BOXES[i], RIBS[i]);
            }
        }
    }

    /// гирлянды и тыквы на окнах — после сугробов
    pub fn draw_holiday_windows(&self, cv: &mut Canvas, w: &World) {
        let gar = self.garland_on();
        if self.hol.current == H_NONE && !gar {
            return;
        }
        let s = self.s;
        let t = self.time as f32;
        for wi in &self.wins {
            let Some(c) = self.caps.get(&wi.h) else { continue };
            if c.n() < 2 {
                continue;
            }
            if gar {
                self.draw_garland(cv, c, w);
            } else if self.hol.current == H_HAL && !c.taskbar {
                let h = hash2(c.h as i32, 77);
                let width = c.r.w() as f32;
                let cnt = ((width / (450.0 * s)) as i32).clamp(1, 3);
                for k in 0..cnt {
                    let fx = (k as f32 + 0.3 + 0.4 * ((h >> (k * 5) as u32) & 31) as f32 / 31.0) / cnt as f32;
                    let x = c.r.l as f32 + width * fx;
                    let j = ((x - c.r.l as f32) / CW as f32) as i32;
                    if j < 0 || j >= c.n() || c.vis[j as usize] == 0 {
                        continue;
                    }
                    let sz = (15 + ((h >> (k * 3) as u32) & 7)) as f32 * s;
                    let flick = 0.5 + 0.5 * (t * 9.0 + k as f32 * 3.0 + h as f32).sin() * (t * 3.7 + k as f32).sin();
                    pumpkin(cv, x - w.vx as f32, c.surf_y(j) - w.vy as f32 - sz * 0.75, sz, flick);
                }
            }
        }
    }

    fn garland_bright(&self, i: i32, t: f32, seed: u32) -> f32 {
        match self.set.garland_mode {
            1 => {
                let k = (t * 5.0 - i as f32 + 400.0).rem_euclid(4.0);
                let d = k.min(4.0 - k);
                0.22 + 0.78 * (-d * d * 2.5).exp()
            }
            2 => {
                let h = hash2(seed as i32 + i * 7, 131);
                let f = 1.2 + (h & 255) as f32 / 255.0 * 2.5;
                let p = ((h >> 8) & 255) as f32 / 40.0;
                0.3 + 0.7 * ((t * f + p).sin() * 2.5 - 0.6).clamp(0.0, 1.0)
            }
            3 => 0.95,
            4 => {
                let k = t.rem_euclid(1.4) / 1.4;
                0.25 + 0.75 * ((k * PI).sin() * 1.6).clamp(0.0, 1.0)
            }
            5 => 0.9,
            _ => 0.35 + 0.65 * (0.5 + 0.5 * (t * 2.4 - i as f32 * 0.9).sin() + 0.25 * (t * 5.3 + i as f32 * 2.1).sin()).clamp(0.0, 1.0),
        }
    }

    fn draw_garland(&self, cv: &mut Canvas, c: &Cap, w: &World) {
        if self.set.garland_where == 1 && !c.taskbar {
            return;
        }
        let s = self.s;
        let (vx, vy) = (w.vx as f32, w.vy as f32);
        let x0 = c.r.l as f32 + 10.0 * s;
        let x1 = c.r.r as f32 - 10.0 * s;
        if x1 - x0 < 60.0 * s {
            return;
        }
        let segs = ((x1 - x0) / (120.0 * s)).round().max(1.0);
        let span = (x1 - x0) / segs;
        let sag = 7.0 * s;
        let wire_y = |x: f32| {
            let j = ((x - c.r.l as f32) / CW as f32) as i32;
            let t = (x - x0).rem_euclid(span) / span;
            c.edge_y(j) - c.smooth_d(j) * 0.6 - 4.0 * s + sag * (PI * t).sin() * 0.6 - sag * 0.6
        };
        let vis_at = |x: f32| {
            let j = ((x - c.r.l as f32) / CW as f32) as i32;
            j >= 0 && j < c.n() && c.vis[j as usize] != 0
        };
        // провод
        let step = 3.0 * s;
        let (mut px, mut py) = (x0, wire_y(x0));
        let mut x = x0 + step;
        while x <= x1 {
            let y = wire_y(x);
            if vis_at(x) {
                cv.thin_line(px - vx, py - vy, x - vx, y - vy, 30.0, 60.0, 30.0, 0.85);
            }
            px = x;
            py = y;
            x += step;
        }
        let pal = &GAR_PAL[self.set.garland_color.clamp(0, 6) as usize];
        let t = self.time as f32;
        let seed = c.h as u32;
        let bulb = self.set.garland_bulb;
        let gap = if bulb == 3 { 14.0 } else { 30.0 } * s;
        let mut i = 0i32;
        let mut x = x0 + 15.0 * s;
        while x < x1 {
            if vis_at(x) {
                let mut ci = ((i as u32).wrapping_add(seed) % 5) as usize;
                if self.set.garland_mode == 5 {
                    ci = ((i + (t * 1.5) as i32) % 5) as usize;
                }
                let col = pal[ci];
                let br = self.garland_bright(i, t, seed);
                let wy = wire_y(x);
                let xx = x - vx;
                if bulb == 3 {
                    // бахрома
                    let len = (8 + hash2(seed as i32, i) % 15) as f32 * s;
                    let y0 = wy - vy;
                    cv.thin_line(xx, y0, xx, y0 + len, 40.0, 70.0, 40.0, 0.6);
                    for k in 0..3 {
                        let yy = y0 + len * (0.35 + 0.32 * k as f32);
                        if yy > y0 + len + 0.5 {
                            break;
                        }
                        let b2 = self.garland_bright(i * 3 + k, t, seed);
                        let m = 0.6 + 0.4 * b2;
                        cv.disc(xx, yy, 5.0 * s * b2, col.0, col.1, col.2, 0.18 * b2, 3.0 * s, 0.0);
                        cv.disc(xx, yy, 1.5 * s, col.0 * m, col.1 * m, col.2 * m, 1.0, 1.0, 0.0);
                    }
                } else {
                    let yy = wy + 5.5 * s - vy;
                    cv.disc(xx, yy, 9.0 * s * br, col.0, col.1, col.2, 0.22 * br, 5.0 * s, 0.0);
                    let m = 0.55 + 0.45 * br;
                    match bulb {
                        1 => {
                            cv.disc(xx, yy, 3.6 * s, col.0 * m, col.1 * m, col.2 * m, 1.0, 1.0, 0.0);
                            cv.disc(xx - 1.1 * s, yy - 1.1 * s, 1.0 * s, 255.0, 255.0, 255.0, 0.6 * br, 1.0, 0.0);
                        }
                        2 => {
                            star(cv, xx, yy, 5.2 * s, (t * 0.7 + i as f32).sin() * 0.15, (col.0 * m, col.1 * m, col.2 * m), 1.0);
                            cv.disc(xx, yy, 1.0 * s, 255.0, 255.0, 255.0, 0.6 * br, 1.0, 0.0);
                        }
                        _ => {
                            cv.ellipse(xx, yy, 3.3 * s, 4.6 * s, col.0 * m, col.1 * m, col.2 * m, 1.0);
                            cv.disc(xx - 0.8 * s, yy - 1.2 * s, 0.9 * s, 255.0, 255.0, 255.0, 0.55 * br, 1.0, 0.0);
                            fill_rect(cv, xx - 1.8 * s, yy - 6.0 * s, xx + 1.8 * s, yy - 3.8 * s, 70.0, 70.0, 60.0);
                        }
                    }
                }
            }
            x += gap;
            i += 1;
        }
    }

    /// падающее, фонарики, звезда, солнышко, мыши, салют, большой отсчёт, надпись над часами
    pub fn draw_holiday_over(&self, cv: &mut Canvas, w: &World) {
        let s = self.s;
        let t = self.time as f32;
        let (vx, vy) = (w.vx as f32, w.vy as f32);
        if self.hol.current != H_NONE {
            const HC: [Rgb; 4] = [(235., 50., 80.), (255., 120., 160.), (255., 190., 210.), (200., 30., 60.)];
            const TUL: [Rgb; 4] = [(230., 40., 60.), (250., 110., 170.), (250., 210., 50.), (250., 240., 235.)];
            const EGG1: [Rgb; 6] = [(240., 90., 90.), (90., 160., 240.), (250., 200., 70.), (120., 200., 120.), (190., 120., 230.), (250., 150., 190.)];
            const EGG2: [Rgb; 6] = [(255., 240., 200.), (255., 255., 255.), (200., 60., 60.), (255., 245., 160.), (255., 220., 250.), (255., 255., 255.)];
            const FL: [Rgb; 6] = [(255., 120., 160.), (255., 255., 255.), (255., 200., 60.), (160., 120., 255.), (255., 90., 90.), (120., 190., 255.)];
            for f in &self.hol.falls {
                let (x, y) = (f.x - vx, f.y - vy);
                match f.kind {
                    0 => heart(cv, x, y, f.sz, HC[(f.col & 3) as usize], 0.9, f.rot),
                    1 => flower5(cv, x, y, f.sz * 0.8, 0.92, f.rot, (255., 214., 40.), (230., 120., 20.)),
                    2 => {
                        let gold = f.col & 1 == 1;
                        cv.disc(x, y, f.sz * 1.6, 255.0, 230.0, 150.0, 0.08, f.sz, 0.0);
                        let c = if gold { (255., 215., 90.) } else { (230., 235., 245.) };
                        star(cv, x, y, f.sz, f.rot, c, 0.95);
                    }
                    3 => tulip(cv, x, y, f.sz, f.rot, TUL[(f.col & 3) as usize]),
                    4 => mimosa(cv, x, y, f.sz, f.rot),
                    5 => pancake(cv, x, y, f.sz, f.rot, f.seed),
                    6 => egg(cv, x, y, f.sz, f.rot * 0.5, EGG1[(f.col % 6) as usize], EGG2[(f.col % 6) as usize], (f.seed % 3) as i32),
                    7 => {
                        let c = FESTIVE[(f.col & 7) as usize];
                        let fl = f.ph.cos();
                        let k = 0.75 + 0.25 * fl;
                        rect_rot(cv, x, y, f.sz * (0.25 + 0.75 * fl.abs()), f.sz * 0.5, f.rot, (c.0 * k, c.1 * k, c.2 * k), 1.0);
                    }
                    8 => flower5(cv, x, y, f.sz, 0.95, f.rot, FL[(f.col % 6) as usize], (250., 210., 60.)),
                    10 => shamrock(cv, x, y, f.sz, f.rot, f.col),
                    11 => coin(cv, x, y, f.sz, f.rot),
                    12 => ice_cream(cv, x, y, f.sz, f.rot * 0.6, f.col),
                    13 => watermelon(cv, x, y, f.sz, f.rot, f.seed),
                    _ => balloon(cv, x, y, f.sz, f.ph, FESTIVE[(f.col % 7) as usize]),
                }
            }
        }
        match self.hol.current {
            H_TET => {
                for (mi, m) in w.mons.iter().enumerate() {
                    let sz = 13.0 * s;
                    for k in 0..2 {
                        let kf = k as f32;
                        let x1 = m.l as f32 + (60.0 + kf * 55.0) * s;
                        let x2 = m.r as f32 - (60.0 + kf * 55.0) * s;
                        let y = m.t as f32 + (48.0 + kf * 26.0) * s;
                        lantern(cv, x1 - vx, y - vy, sz, t * 1.1 + kf + mi as f32);
                        lantern(cv, x2 - vx, y - vy, sz, t + kf * 1.7 + mi as f32);
                    }
                }
            }
            H_XMAS => {
                for m in &w.mons {
                    let (x, y, sz) = ((m.l + m.r) as f32 * 0.5 - vx, m.t as f32 + 46.0 * s - vy, 24.0 * s);
                    let p = 0.8 + 0.2 * (t * 1.7).sin();
                    cv.disc(x, y, sz * 2.4 * p, 255.0, 220.0, 120.0, 0.10, sz * 1.5, 0.0);
                    for k in 0..8 {
                        let a = k as f32 * PI / 4.0 + t * 0.15;
                        let l = if k & 1 == 1 { 2.0 } else { 2.8 } * sz * p;
                        cv.thin_line(x, y, x + a.cos() * l, y + a.sin() * l, 255.0, 235.0, 170.0, 0.35);
                    }
                    star(cv, x, y, sz, (t * 0.5).sin() * 0.08, (255., 215., 80.), 1.0);
                    star(cv, x, y, sz * 0.5, (t * 0.5).sin() * 0.08, (255., 245., 190.), 0.9);
                }
            }
            H_MASL | H_SUMMER => {
                for m in &w.mons {
                    sun(cv, m.r as f32 - 70.0 * s - vx, m.t as f32 + 70.0 * s - vy, 26.0 * s, t);
                }
            }
            H_PAT => {
                for m in &w.mons {
                    rainbow(cv, m.l as f32 + 92.0 * s - vx, m.t as f32 + 118.0 * s - vy, 62.0 * s, s, t);
                }
            }
            H_HAL => {
                for b in &self.hol.bats {
                    let (x, y, sz) = (b.x - vx, b.y - vy, b.sz);
                    let wv = b.ph.sin() * 0.7;
                    let dir = if b.vx > 0.0 { 1.0 } else { -1.0 };
                    for sd in [-1.0f32, 1.0] {
                        let (ex, ey) = (x + sd * sz, y - sz * wv);
                        cv.thin_line(x, y, x + sd * sz * 0.5, y - sz * (wv + 0.35), 30.0, 25.0, 35.0, 1.0);
                        cv.thin_line(x + sd * sz * 0.5, y - sz * (wv + 0.35), ex, ey, 30.0, 25.0, 35.0, 1.0);
                        let mut q = 0.2;
                        while q <= 1.0 {
                            cv.thin_line(x, y + sz * 0.1, x + (ex - x) * q, y + (ey - y) * q + sz * 0.15 * (q * 9.0).sin(), 30.0, 25.0, 35.0, 0.9);
                            q += 0.2;
                        }
                    }
                    cv.ellipse(x, y, sz * 0.22, sz * 0.32, 30.0, 25.0, 35.0, 1.0);
                    cv.disc(x + dir * sz * 0.08, y - sz * 0.12, 0.9 * s, 255.0, 200.0, 60.0, 1.0, 1.0, 0.0);
                }
            }
            _ => {}
        }
        // салют
        for sp in &self.hol.sparks {
            let (x, y) = (sp.x - vx, sp.y - vy);
            let c = sp.c;
            match sp.kind {
                1 => {
                    cv.thin_line(x, y, x - sp.vx * 0.06, y - sp.vy * 0.06, 255.0, 220.0, 160.0, 0.7);
                    cv.disc(x, y, sp.sz, 255.0, 240.0, 200.0, 1.0, 1.0, 0.0);
                }
                2 => {
                    let k = sp.life / sp.max;
                    cv.disc(x, y, sp.sz * (1.2 - k * 0.5), c.0, c.1, c.2, 0.10 * k, sp.sz * 0.8, 0.0);
                }
                3 => {
                    let k = (sp.life / sp.max).clamp(0.0, 1.0);
                    let a = if k < 0.4 { k / 0.4 } else { 1.0 };
                    cv.thin_line(x, y, x - sp.vx * 0.16, y - sp.vy * 0.16 - 6.0 * s, c.0, c.1, c.2, 0.35 * a);
                    cv.disc(x, y, sp.sz * 0.9, 255.0, 230.0, 170.0, a, 1.0, 0.0);
                }
                4 | 5 => {}
                _ => {
                    let k = (sp.life / sp.max).clamp(0.0, 1.0);
                    let mut a = if k < 0.3 { k / 0.3 } else { 1.0 };
                    if k < 0.25 && ((sp.life * 30.0 + sp.x) as i32) & 1 == 1 {
                        a *= 0.3;
                    }
                    cv.thin_line(x, y, x - sp.vx * 0.05, y - sp.vy * 0.05, c.0, c.1, c.2, 0.45 * a);
                    cv.disc(x, y, sp.sz, 255.0 - (255.0 - c.0) * 0.6, 255.0 - (255.0 - c.1) * 0.6, 255.0 - (255.0 - c.2) * 0.6, a, 1.0, 0.0);
                }
            }
        }
        let tnow = w.now;
        let ny_big = self.ny_big_now(&tnow);
        if ny_big {
            self.draw_ny_big(cv, w);
        }
        // конфетти и блёстки — поверх цифр и надписей
        for sp in &self.hol.sparks {
            let (x, y) = (sp.x - vx, sp.y - vy);
            match sp.kind {
                4 => {
                    let a = (sp.life / 0.8).min(1.0);
                    let flip = (sp.rot * 1.3).cos();
                    let l = 0.62 + 0.38 * flip.abs();
                    confetti(cv, x, y, sp.sz * 1.5 * flip.abs() + 0.4 * s, sp.sz * 0.62, sp.rot, (sp.c.0 * l, sp.c.1 * l, sp.c.2 * l), a);
                }
                5 => {
                    let age = 1.0 - sp.life / sp.max;
                    let a = (age * PI).sin() * (0.55 + 0.45 * (sp.rot * 2.0).sin()).max(0.0);
                    let r = sp.sz * 2.6 * (0.6 + 0.4 * a);
                    cv.disc(x, y, sp.sz * 0.6, sp.c.0, sp.c.1, sp.c.2, a, 1.0, 0.0);
                    cv.thin_line(x - r, y, x + r, y, sp.c.0, sp.c.1, sp.c.2, a * 0.55);
                    cv.thin_line(x, y - r, x, y + r, sp.c.0, sp.c.1, sp.c.2, a * 0.55);
                }
                _ => {}
            }
        }
        if ny_big {
        } else if self.hol.current != H_NONE && self.set.countdown {
            let txt = self.holiday_text(&tnow);
            if !txt.is_empty()
                && let Some(m) = self.text_mask(&txt, (18.0 * s) as i32, false)
            {
                let wa = w.work;
                let pulse = 0.85 + 0.15 * (t * 2.0).sin();
                const TC: [Rgb; 12] = [
                    (255., 215., 120.),
                    (255., 215., 120.),
                    (255., 200., 90.),
                    (255., 170., 70.),
                    (255., 150., 180.),
                    (255., 225., 140.),
                    (255., 170., 200.),
                    (255., 205., 90.),
                    (255., 220., 170.),
                    (255., 225., 150.),
                    (160., 235., 130.),
                    (255., 214., 100.),
                ];
                let c = TC[(self.hol.current.max(0) as usize).min(TC.len() - 1)];
                let x = wa.r - w.vx - m.w - (18.0 * s) as i32;
                let y = wa.b - w.vy - m.h - (6.0 * s) as i32;
                blit_text(cv, &m, x, y, c, pulse);
            }
        }
    }

    /// большой отсчёт и поздравление (6.1.4 — новый вид): тёмный «циферблат» со стеклом, золотое кольцо, которое
    /// тает каждую секунду, десять огоньков-секунд, цифра с «выпрыгом» и волной, подпись и год. В полночь — волна
    /// света, огромный золотой год с бликом, «С Новым годом!», залп конфетти и салют.
    fn draw_ny_big(&self, cv: &mut Canvas, w: &World) {
        self.hol.ny_built.set(false);
        let t = self.time as f32;
        let l = self.sec_left(&w.now) as f32;
        let n = w.now;
        let yr = if self.hol.ny_demo >= 0.0 { n.year + 1 } else if n.month == 1 { n.year } else { n.year + 1 };
        for m in &w.mons {
            let (cx, cy, u) = ny_geom(m);
            let (cx, cy) = (cx - w.vx as f32, cy - w.vy as f32);
            if l > 0.0 && l <= 10.5 {
                self.draw_ny_count(cv, cx, cy, u, l, t, yr);
            } else if l <= 0.0 {
                self.draw_ny_hello(cv, cx, cy, u, -l, t, yr);
            }
        }
    }

    /// последние 10 секунд
    #[allow(clippy::too_many_arguments)]
    fn draw_ny_count(&self, cv: &mut Canvas, cx: f32, cy: f32, u: f32, l: f32, t: f32, yr: i32) {
        let s = self.s;
        let en = self.set.lang == 1;
        let a0 = ease_out_cubic(((10.5 - l) / 0.5).clamp(0.0, 1.0));
        let dg = (l.min(10.0).ceil() as i32).clamp(1, 10);
        // эта цифра на экране с ts до te (десятка — с самого начала, полторы секунды)
        let ts = if dg == 10 { 10.5 } else { dg as f32 };
        let (e, rem) = (ts - l, l - (dg - 1) as f32);
        let r = NY_RING * u;
        let th = (0.0105 * u).max(3.0 * s);

        let en = en as i32;
        // первые кадры (ещё почти прозрачные): тяжёлые части готовим по одной за кадр
        if a0 < 0.3 && !self.ny_has(&format!("face:{}:{en}:", u as i32)) {
            let _ = self.ny_face(u, r, th, en);
            return;
        }
        if a0 < 0.3 && !self.hol.ny_arc.borrow().iter().any(|x| x.key == ny_arc_key(r, th)) {
            self.ny_arc_build(r, th);
            return;
        }
        let face = self.ny_face(u, r, th, en);
        if let Some(f) = &face {
            f.sp.blit(cv, cx, cy, a0);
        }
        // тающая дуга: в начале — наполняется, потом каждую секунду тает от полной до нуля
        let frac = (rem.min(1.0) * a0).clamp(0.0, 1.0);
        self.draw_ny_arc(cv, cx, cy, r, th, frac, a0);
        if frac > 0.01 {
            let ang = frac * 2.0 * PI - PI / 2.0;
            let (hx, hy) = (cx + r * ang.cos(), cy + r * ang.sin());
            cv.disc(hx, hy, th * 1.2, 255., 230., 170., 0.35 * a0, th * 2.0, 0.0);
            cv.disc(hx, hy, th * 0.62, 255., 255., 245., a0, 1.0, 0.0);
        }
        // десять огоньков — сколько секунд осталось; гаснут по часовой стрелке
        let rd = r + NY_DOTS * u;
        for i in 0..10 {
            let ang = -PI / 2.0 + i as f32 * 2.0 * PI / 10.0;
            let (x, y) = (cx + rd * ang.cos(), cy + rd * ang.sin());
            let lit = i >= 10 - dg;
            if lit {
                // следующий гаснущий — мерцает
                let pulse = if i == 10 - dg { 0.65 + 0.35 * (t * 9.0).sin() } else { 1.0 };
                cv.disc(x, y, 0.010 * u, 255., 205., 110., 0.30 * a0 * pulse, 0.012 * u, 0.0);
                cv.disc(x, y, 0.0062 * u, 255., 238., 190., a0 * pulse, 1.0, 0.0);
            } else {
                cv.disc(x, y, 0.0042 * u, 255., 255., 255., 0.22 * a0, 1.0, 0.0);
            }
        }
        // волна от кольца в начале каждой секунды
        if dg < 10 && e < 0.7 {
            let q = e / 0.7;
            let rr = r * (1.0 + 0.55 * ease_out_cubic(q));
            cv.annulus(cx, cy, rr, th * (0.5 - 0.3 * q), 1.0, (255., 236., 190.), 0.55 * (1.0 - q) * (1.0 - q) * a0);
        }
        // цифра: «выпрыгивает» с перелётом, перед сменой — чуть растёт и тает
        let px = (0.30 * u) as i32;
        // заранее, по одной за кадр: цифры — в первые полторы секунды, поздравление — в последнюю (иначе
        // кадр, где картинка рисуется впервые, вдвое дольше обычного)
        if self.hol.ny_built.get() {
            // в этом кадре уже готовили — следующую часть в следующем
        } else if l > 9.0 {
            if let Some(d) = (1..10).find(|d| !self.ny_has(&format!("t:{d}:{px}:true:"))) {
                let _ = self.ny_text(&d.to_string(), px, true, NY_GOLD_TOP, NY_GOLD_BOT, true);
            }
        } else if l < 0.9 {
            let txt = if en == 1 { "Happy New Year!" } else { "С Новым годом!" };
            let (ypx, tpx) = ((0.25 * u) as i32, (0.078 * u) as i32);
            if !self.ny_has(&format!("t:{}:{ypx}:", yr)) {
                let _ = self.ny_text(&yr.to_string(), ypx, true, NY_GOLD_TOP, NY_GOLD_BOT, true);
            } else if !self.ny_has(&format!("t:{txt}:{tpx}:")) {
                let _ = self.ny_text(txt, tpx, true, (255., 255., 255.), (255., 226., 170.), false);
            }
        }
        if let Some(part) = self.ny_text(&dg.to_string(), px, true, NY_GOLD_TOP, NY_GOLD_BOT, true) {
            let mut sc = 0.62 + 0.38 * ease_out_back((e / 0.34).clamp(0.0, 1.0));
            let mut a = (e / 0.10).clamp(0.0, 1.0) * a0;
            if rem < 0.16 {
                let q = 1.0 - rem / 0.16;
                sc *= 1.0 + 0.16 * q;
                a *= 1.0 - q;
            }
            let glow = 0.55 + 0.45 * (1.0 - (e / 0.5).clamp(0.0, 1.0));
            part.glow(cv, cx, cy, sc, glow * a);
            part.sp.blit_scaled(cv, cx, cy, sc, a);
        }
        // год под кольцом (с бегущим бликом — рисуется прямо, он небольшой)
        if let Some(m) = self.text_mask(&yr.to_string(), (0.060 * u) as i32, true) {
            let y = cy + r + 0.125 * u;
            big_text(cv, &m, cx, y, a0, 1.0, s, NY_GOLD_TOP, NY_GOLD_BOT, ((t * 0.45) % 1.6) - 0.3, 0.0);
            let half = m.w as f32 * 0.5;
            for side in [-1.0f32, 1.0] {
                star(cv, cx + side * (half + 0.035 * u), y, 0.013 * u, t * 0.9 * side, (255., 214., 120.), 0.9 * a0);
            }
        }
    }

    /// полночь и минута после: волна света, золотой год с бликом, поздравление
    #[allow(clippy::too_many_arguments)]
    fn draw_ny_hello(&self, cv: &mut Canvas, cx: f32, cy: f32, u: f32, k: f32, t: f32, yr: i32) {
        let s = self.s;
        let en = self.set.lang == 1;
        let out = ((60.0 - k) / 5.0).clamp(0.0, 1.0);
        // две волны света — от кольца на весь экран
        for (delay, wid, alpha) in [(0.0f32, 0.030f32, 0.85f32), (0.16, 0.012, 0.6)] {
            let q = (k - delay) / 1.3;
            if (0.0..1.0).contains(&q) {
                let rr = NY_RING * u + (1.55 * u) * ease_out_cubic(q);
                let a = alpha * (1.0 - q).powf(1.6);
                cv.annulus(cx, cy, rr, (wid * u * (1.0 - 0.7 * q)).max(1.5 * s), wid * u * 0.8, (255., 222., 150.), a);
            }
        }
        let txt = if en { "Happy New Year!".to_string() } else { "С Новым годом!".to_string() };
        // год — огромный, с «выпрыгом» и бегущим бликом
        if let Some(part) = self.ny_text(&yr.to_string(), (0.25 * u) as i32, true, NY_GOLD_TOP, NY_GOLD_BOT, true) {
            let sc = 0.35 + 0.65 * ease_out_back((k / 0.75).clamp(0.0, 1.0)) + 0.012 * (t * 1.8).sin();
            let a = (k / 0.25).clamp(0.0, 1.0) * out;
            let shine = if k > 0.9 { ((k - 0.9) % 3.2) / 1.1 * 1.6 - 0.3 } else { -9.0 };
            let glow = 0.5 + 0.5 * (1.0 - (k / 1.5).clamp(0.0, 1.0));
            let y = cy + 0.05 * u;
            part.glow(cv, cx, y, sc, glow * a);
            part.sp.blit_scaled(cv, cx, y, sc, a);
            if let Some((m, ix, iy)) = &part.mask {
                shine_pass(cv, m, *ix, *iy, cx, y, sc, shine, a);
            }
        }
        if let Some(part) = self.ny_text(&txt, (0.078 * u) as i32, true, (255., 255., 255.), (255., 226., 170.), false) {
            let q = ((k - 0.35) / 0.6).clamp(0.0, 1.0);
            let a = q * out;
            let y = cy - 0.185 * u + (1.0 - ease_out_cubic(q)) * 0.035 * u;
            part.sp.blit(cv, cx, y, a);
        }
    }

    /// стекло-циферблат (тёмный круг с мягким краем — цифры читаются на любых обоях), дорожка кольца и подпись
    /// над ним: всё это не меняется — рисуется один раз, в кадре только выводится готовой картинкой
    fn ny_face(&self, u: f32, r: f32, th: f32, en: i32) -> Option<std::rc::Rc<NyPart>> {
        self.ny_part(format!("face:{}:{en}:", u as i32), || {
            let cap: String = if en == 1 { "NEW YEAR IN".into() } else { "ДО НОВОГО ГОДА".into() };
            // разрядка: между буквами — волосяная шпация, между словами — полукруглая
            let cap: String = cap.chars().map(|c| if c == ' ' { "\u{2002}".to_string() } else { format!("{c}\u{200A}") }).collect();
            let m = self.text_mask(cap.trim_end_matches('\u{200A}'), (0.030 * u) as i32, false);
            let ro = r * 1.04 + 0.08 * u + 2.0;
            let cap_w = m.as_ref().map_or(0.0, |m| m.w as f32);
            let w = (ro * 2.0).max(cap_w + 8.0).ceil();
            let oy = (r + 0.17 * u).round();
            let (ox, h) = ((w * 0.5).floor(), oy + ro);
            let sp = Sprite::render(w.ceil() as i32, h.ceil() as i32, ox, oy, |c| {
                glass_disc(c, ox, oy, r * 1.04, 0.08 * u, (14., 12., 30.), 0.50);
                ring(c, ox, oy, r, th * 0.5, 1.0, 1.0, 0.16, &|_| (255., 255., 255.));
                if let Some(m) = &m {
                    let (ix, iy) = ink_center(m);
                    blit_text(c, m, (ox - ix) as i32, (oy - r - 0.098 * u - iy) as i32, (255., 228., 180.), 0.95);
                }
            });
            Some(NyPart { sp, glow_r: 0.0, mask: None })
        })
    }

    /// разложить кольцо по точкам (один раз на размер)
    fn ny_arc_build(&self, r: f32, th: f32) {
        let key = ny_arc_key(r, th);
        let mut slot = self.hol.ny_arc.borrow_mut();
        if !slot.iter().any(|x| x.key == key) {
            let (gh, gs) = (th * 1.6, th * 2.2);
            let half = (r + gh + gs + 2.0).ceil();
            let size = (half * 2.0).ceil() as i32;
            let img = Sprite::render(size, size, half, half, |c| {
                ring(c, half, half, r, gh, gs, 1.0, 1.0, &|_| (255., 255., 255.));
            });
            let (mut idx, mut tt, mut core, mut glow) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
            for (i, &p) in img.px.iter().enumerate() {
                if p == 0 {
                    continue;
                }
                let (x, y) = ((i as i32 % size) as f32 + 0.5 - half, (i as i32 / size) as f32 + 0.5 - half);
                let d = (x * x + y * y).sqrt();
                let gc = ((gh - (d - r).abs()) / gs + 0.5).clamp(0.0, 1.0);
                idx.push(i as u32);
                tt.push((fast_atan2(x, -y) / (2.0 * PI)).rem_euclid(1.0));
                core.push((th * 0.5 - (d - r).abs() + 0.5).clamp(0.0, 1.0));
                glow.push(gc * gc);
            }
            // мониторы разного размера — у каждого своё кольцо
            if slot.len() >= 4 {
                slot.remove(0);
            }
            slot.push(NyArc { key, img, idx, t: tt, core, glow, circ: 2.0 * PI * r });
            self.hol.ny_built.set(true);
        }
    }

    /// тающая золотая дуга со свечением: точки кольца разложены заранее (доля окружности, покрытие), в кадре —
    /// только цвет и прозрачность каждой точки и быстрый вывод картинкой
    #[allow(clippy::too_many_arguments)]
    fn draw_ny_arc(&self, cv: &mut Canvas, cx: f32, cy: f32, r: f32, th: f32, frac: f32, a: f32) {
        if frac <= 0.0 || a <= 0.004 {
            return;
        }
        self.ny_arc_build(r, th);
        let key = ny_arc_key(r, th);
        let mut slot = self.hol.ny_arc.borrow_mut();
        let Some(arc) = slot.iter_mut().find(|x| x.key == key) else { return };
        let kf = 1.0 / frac.max(0.001);
        let full = frac >= 1.0;
        let circ = arc.circ;
        for j in 0..arc.idx.len() {
            let t = arc.t[j];
            let mut aa = 1.0;
            if !full {
                aa = ((frac - t) * circ + 0.5).clamp(0.0, 1.0) * (t * circ + 0.5).clamp(0.0, 1.0);
            }
            let p = &mut arc.img.px[arc.idx[j] as usize];
            if aa <= 0.0 {
                *p = 0;
                continue;
            }
            let ac = 0.96 * arc.core[j] * aa;
            let ag = 0.20 * arc.glow[j] * aa;
            let al = ac + ag * (1.0 - ac);
            let k = (t * kf).min(1.0);
            let (rr, gg, bb) = (255.0 * al, (150.0 + 90.0 * k) * al, (55.0 + 125.0 * k) * al);
            *p = (bb as u32).min(255) | ((gg as u32).min(255) << 8) | ((rr as u32).min(255) << 16) | (((al * 255.0) as u32).min(255) << 24);
        }
        arc.img.blit(cv, cx, cy, a);
    }

    fn countdown_text(&self, t: &LocalTime) -> String {
        let en = self.set.lang == 1;
        if t.month == 1 && t.day <= 2 {
            return if en { "Happy New Year!".into() } else { "С Новым годом!".into() };
        }
        let sec = ny_sec_left(t).max(0.0) as i64;
        let (days, rest) = (sec / 86400, sec % 86400);
        let hms = format!("{:02}:{:02}:{:02}", rest / 3600, rest / 60 % 60, rest % 60);
        let pre = if en { "New Year in" } else { "До Нового года" };
        if days > 0 {
            let word = if en { if days == 1 { "day" } else { "days" } } else { plural_days(days) };
            format!("{pre} {days} {word} {hms}")
        } else {
            format!("{pre} {hms}")
        }
    }

    fn holiday_text(&self, t: &LocalTime) -> String {
        let en = self.set.lang == 1;
        let pick = |ru: &str, e: &str| if en { e.to_string() } else { ru.to_string() };
        match self.hol.current {
            H_NY => self.countdown_text(t),
            H_XMAS => pick("С Рождеством!", "Merry Christmas!"),
            H_TET => "Chúc Mừng Năm Mới!".into(),
            H_VAL => pick("С Днём святого Валентина!", "Happy Valentine's Day!"),
            H_WOMEN => pick("С 8 Марта!", "Happy Women's Day!"),
            H_MASL => pick("Широкая Масленица!", "Happy Maslenitsa!"),
            H_EASTER => pick("Светлой Пасхи!", "Happy Easter!"),
            H_PAT => pick("С Днём святого Патрика!", "Happy St. Patrick's Day!"),
            H_SUMMER => pick("Здравствуй, лето!", "Hello, summer!"),
            H_HAL => pick("Счастливого Хэллоуина!", "Happy Halloween!"),
            H_CUSTOM => self.set.cust_text.clone(),
            _ => String::new(),
        }
    }

    /// есть ли уже готовая часть (по началу ключа)
    fn ny_has(&self, prefix: &str) -> bool {
        self.hol.ny_parts.borrow().iter().any(|e| e.0.starts_with(prefix))
    }

    /// часть отсчёта из кэша (или нарисовать её один раз)
    fn ny_part(&self, key: String, make: impl FnOnce() -> Option<NyPart>) -> Option<std::rc::Rc<NyPart>> {
        if let Some(e) = self.hol.ny_parts.borrow().iter().find(|e| e.0 == key) {
            return Some(e.1.clone());
        }
        let part = std::rc::Rc::new(make()?);
        self.hol.ny_built.set(true);
        let mut c = self.hol.ny_parts.borrow_mut();
        if c.len() >= 40 {
            c.remove(0);
        }
        c.push((key, part.clone()));
        Some(part)
    }

    /// надпись золотом с обводкой — готовой картинкой; (ox, oy) картинки — середина букв; glow — со свечением
    #[allow(clippy::too_many_arguments)]
    fn ny_text(&self, txt: &str, px: i32, bold: bool, top: Rgb, bot: Rgb, glow: bool) -> Option<std::rc::Rc<NyPart>> {
        let key = format!("t:{txt}:{px}:{bold}:{}:{}:{glow}", top.1 as i32, bot.2 as i32);
        self.ny_part(key, || {
            let m = self.text_mask(txt, px, bold)?;
            let (x0, y0, x1, y1) = ink_box(&m);
            let pad = (3.0 * self.s).max(2.0) * 1.7 + 3.0;
            // середина — в целой точке: части отсчёта, выведенные в одну точку экрана, совпадают до пикселя
            let (w, h) = (((x1 - x0) as f32 + pad * 2.0).ceil(), ((y1 - y0) as f32 + pad * 2.0).ceil());
            let (ox, oy) = ((w * 0.5).floor(), (h * 0.5).floor());
            let s = self.s;
            let sp = Sprite::render(w.ceil() as i32, h.ceil() as i32, ox, oy, |cv| {
                big_text(cv, &m, ox, oy, 1.0, 1.0, s, top, bot, -9.0, 0.0);
            });
            let glow_r = if glow { ((m.w as f32).min(m.h as f32) * 0.42).max(1.0) } else { 0.0 };
            let (ix, iy) = ((x0 + x1) as f32 * 0.5, (y0 + y1) as f32 * 0.5);
            Some(NyPart { sp, glow_r, mask: Some((m, ix, iy)) })
        })
    }

    fn text_mask(&self, txt: &str, px: i32, bold: bool) -> Option<std::rc::Rc<TextMask>> {
        let f = self.hol.text_fn?;
        let mut cache = self.hol.text_cache.borrow_mut();
        if let Some(e) = cache.iter().find(|e| e.0 == txt && e.1 == px && e.2 == bold) {
            return Some(e.3.clone());
        }
        let m = std::rc::Rc::new(f(txt, px, bold)?);
        if cache.len() >= 12 {
            cache.remove(0);
        }
        cache.push((txt.to_string(), px, bold, m.clone()));
        Some(m)
    }
}

// ------------------------------------------------------------------ фигуры

/// многоугольник со сглаженными краями (для ёлочки у домика питомца)
pub fn poly(cv: &mut Canvas, px: &[f32], py: &[f32], c: Rgb, a: f32) {
    fill_poly(cv, px, py, c, a);
}

/// сердечко (питомцу радостно)
pub fn heart_pub(cv: &mut Canvas, cx: f32, cy: f32, sz: f32, c: Rgb, a: f32, rot: f32) {
    heart(cv, cx, cy, sz, c, a, rot);
}

/// цвет огонька гирлянды
pub fn garland_color(color: i32, i: usize) -> Rgb {
    GAR_PAL[color.clamp(0, 6) as usize][i % 5]
}

/// многоугольник со сглаженными краями
fn fill_poly(cv: &mut Canvas, px: &[f32], py: &[f32], c: Rgb, a: f32) {
    let n = px.len();
    let (mut x0, mut x1, mut y0, mut y1) = (px[0], px[0], py[0], py[0]);
    for i in 1..n {
        x0 = x0.min(px[i]);
        x1 = x1.max(px[i]);
        y0 = y0.min(py[i]);
        y1 = y1.max(py[i]);
    }
    let (xi0, xi1) = ((x0.floor() as i32 - 1).max(0), (x1.ceil() as i32 + 1).min(cv.w - 1));
    let (yi0, yi1) = ((y0.floor() as i32 - 1).max(0), (y1.ceil() as i32 + 1).min(cv.h - 1));
    for yy in yi0..=yi1 {
        for xx in xi0..=xi1 {
            let (x, y) = (xx as f32 + 0.5, yy as f32 + 0.5);
            let mut md = 1e9f32;
            let mut inside = false;
            let mut j = n - 1;
            for i in 0..n {
                let (ax, ay, bx, by) = (px[j], py[j], px[i], py[i]);
                if (ay > y) != (by > y) && x < (bx - ax) * (y - ay) / (by - ay) + ax {
                    inside = !inside;
                }
                let (ex, ey) = (bx - ax, by - ay);
                let l2 = ex * ex + ey * ey;
                let t = if l2 > 0.0 { (((x - ax) * ex + (y - ay) * ey) / l2).clamp(0.0, 1.0) } else { 0.0 };
                let (dx, dy) = (x - ax - ex * t, y - ay - ey * t);
                md = md.min(dx * dx + dy * dy);
                j = i;
            }
            let sd = md.sqrt() * if inside { 1.0 } else { -1.0 };
            let cov = (sd + 0.5).clamp(0.0, 1.0);
            if cov > 0.0 {
                cv.blend(xx, yy, c.0, c.1, c.2, a * cov);
            }
        }
    }
}

pub fn star(cv: &mut Canvas, cx: f32, cy: f32, r: f32, rot: f32, c: Rgb, a: f32) {
    let mut xs = [0.0; 10];
    let mut ys = [0.0; 10];
    for i in 0..10 {
        let an = rot - PI / 2.0 + i as f32 * PI / 5.0;
        let rr = if i & 1 == 1 { r * 0.45 } else { r };
        xs[i] = cx + an.cos() * rr;
        ys[i] = cy + an.sin() * rr;
    }
    fill_poly(cv, &xs, &ys, c, a);
}

fn rect_rot(cv: &mut Canvas, cx: f32, cy: f32, hw: f32, hh: f32, ang: f32, c: Rgb, a: f32) {
    let (co, si) = (ang.cos(), ang.sin());
    let pts = [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)];
    let xs: Vec<f32> = pts.iter().map(|p| cx + p.0 * co - p.1 * si).collect();
    let ys: Vec<f32> = pts.iter().map(|p| cy + p.0 * si + p.1 * co).collect();
    fill_poly(cv, &xs, &ys, c, a);
}

fn heart(cv: &mut Canvas, cx: f32, cy: f32, sz: f32, c: Rgb, a: f32, rot: f32) {
    let r = (sz * 1.4).ceil() as i32 + 1;
    let (ca, sa) = (rot.cos(), rot.sin());
    for yy in (cy as i32 - r)..=(cy as i32 + r) {
        for xx in (cx as i32 - r)..=(cx as i32 + r) {
            let dx = (xx as f32 + 0.5 - cx) / sz;
            let dy = (yy as f32 + 0.5 - cy) / sz;
            let x = dx * ca + dy * sa;
            let y = -(-dx * sa + dy * ca) + 0.15;
            let q = x * x + y * y - 1.0;
            let f = q * q * q - x * x * y * y * y;
            let cov = (-f * 6.0 + 0.5).clamp(0.0, 1.0);
            if cov > 0.0 {
                cv.blend(xx, yy, c.0, c.1, c.2, a * cov * (0.85 + 0.15 * y.clamp(-1.0, 1.0)));
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn flower5(cv: &mut Canvas, cx: f32, cy: f32, sz: f32, a: f32, rot: f32, petal: Rgb, mid: Rgb) {
    for i in 0..5 {
        let an = rot + i as f32 * 2.0 * PI / 5.0;
        cv.disc(cx + an.cos() * sz * 0.6, cy + an.sin() * sz * 0.6, sz * 0.55, petal.0, petal.1, petal.2, a, 1.0, 0.0);
    }
    cv.disc(cx, cy, sz * 0.32, mid.0, mid.1, mid.2, a, 1.0, 0.0);
}

fn tulip(cv: &mut Canvas, x: f32, y: f32, s: f32, rot: f32, c: Rgb) {
    let (ux, uy) = (rot.sin(), -rot.cos());
    let (vx, vy) = (-uy, ux);
    cv.thin_line(x - ux * s * 0.4, y - uy * s * 0.4, x - ux * s * 2.0, y - uy * s * 2.0, 70.0, 140.0, 50.0, 1.0);
    cv.thin_line(x - ux * s * 0.4 + vx * 0.8, y - uy * s * 0.4 + vy * 0.8, x - ux * s * 2.0 + vx * 0.8, y - uy * s * 2.0 + vy * 0.8, 70.0, 140.0, 50.0, 0.8);
    let (lx, ly) = (x - ux * s * 1.5, y - uy * s * 1.5);
    cv.leaf(lx + vx * s * 0.35, ly + vy * s * 0.35, s * 1.3, s * 0.38, (uy + vy * 0.9).atan2(ux + vx * 0.9), 80.0, 160.0, 60.0, 1.0, false);
    let up = uy.atan2(ux);
    cv.leaf(x - vx * s * 0.28, y - vy * s * 0.28, s * 1.45, s * 0.75, up - 0.32, c.0 * 0.85, c.1 * 0.85, c.2 * 0.85, 1.0, false);
    cv.leaf(x + vx * s * 0.28, y + vy * s * 0.28, s * 1.45, s * 0.75, up + 0.32, c.0 * 0.85, c.1 * 0.85, c.2 * 0.85, 1.0, false);
    cv.leaf(x + ux * s * 0.05, y + uy * s * 0.05, s * 1.5, s * 0.95, up, c.0, c.1, c.2, 1.0, false);
}

fn mimosa(cv: &mut Canvas, x: f32, y: f32, s: f32, rot: f32) {
    let (ca, sa) = (rot.cos(), rot.sin());
    cv.thin_line(x - ca * s * 1.4, y - sa * s * 1.4, x + ca * s * 1.4, y + sa * s * 1.4, 90.0, 140.0, 60.0, 1.0);
    cv.leaf(x - sa * s * 0.6, y + ca * s * 0.6, s * 1.4, s * 0.35, rot + 0.5, 110.0, 160.0, 90.0, 0.9, true);
    const O: [(f32, f32); 7] = [(0.0, 0.0), (0.9, -0.3), (-0.9, -0.2), (0.4, -0.8), (-0.4, -0.75), (1.3, 0.3), (-1.3, 0.35)];
    for p in O {
        let px = x + (p.0 * ca - p.1 * sa) * s * 0.7;
        let py = y + (p.0 * sa + p.1 * ca) * s * 0.7;
        cv.disc(px, py, s * 0.33, 250.0, 215.0, 40.0, 1.0, 1.4, 0.0);
        cv.disc(px - s * 0.08, py - s * 0.08, s * 0.14, 255.0, 245.0, 140.0, 0.8, 1.0, 0.0);
    }
}

fn pancake(cv: &mut Canvas, x: f32, y: f32, s: f32, flip: f32, seed: u32) {
    let ry = s * (0.25 + 0.75 * flip.cos().abs());
    cv.ellipse(x, y, s, ry, 230.0, 170.0, 70.0, 1.0);
    cv.ellipse(x, y, s * 0.86, ry * 0.86, 245.0, 196.0, 100.0, 1.0);
    for k in 0..6 {
        let h = hash2(seed as i32, k);
        let a = (h & 1023) as f32 / 1023.0 * 6.28;
        let d = ((h >> 10) & 1023) as f32 / 1023.0 * 0.7;
        cv.ellipse(x + a.cos() * d * s, y + a.sin() * d * ry, s * 0.13, (ry * 0.13).max(0.6), 200.0, 130.0, 50.0, 0.7);
    }
}

#[allow(clippy::too_many_arguments)]
fn egg(cv: &mut Canvas, cx: f32, cy: f32, s: f32, rot: f32, c1: Rgb, c2: Rgb, pat: i32) {
    let (rx, ry) = (s * 0.72, s);
    let r = (s * 1.2).ceil() as i32 + 2;
    let (ca, sa) = (rot.cos(), rot.sin());
    for yy in (cy as i32 - r)..=(cy as i32 + r) {
        for xx in (cx as i32 - r)..=(cx as i32 + r) {
            let (dx, dy) = (xx as f32 + 0.5 - cx, yy as f32 + 0.5 - cy);
            let (u, v) = (dx * ca + dy * sa, -dx * sa + dy * ca);
            let rxv = rx * (1.0 + 0.16 * v / ry);
            let d = ((u / rxv).powi(2) + (v / ry).powi(2)).sqrt();
            let cov = ((1.0 - d) * rxv.min(ry) + 0.5).clamp(0.0, 1.0);
            if cov <= 0.0 {
                continue;
            }
            let t = (v / ry + 1.0) * 0.5;
            let alt = match pat {
                0 => ((t * 6.0) as i32) & 1 == 1,
                1 => ((t * 5.0 + 10.0).rem_euclid(1.0) - 0.5).abs() < 0.12 + 0.1 * (u / rx * 9.0).sin(),
                _ => {
                    let gx = (u / rx * 3.0 + 10.0).rem_euclid(1.0) - 0.5;
                    let gy = (t * 5.0 + 10.0).rem_euclid(1.0) - 0.5;
                    gx * gx + gy * gy < 0.07
                }
            };
            let c = if alt { c2 } else { c1 };
            let l = 1.0 - 0.25 * (0.5 + 0.5 * u / rx + 0.3 * v / ry).clamp(0.0, 1.0);
            cv.blend(xx, yy, c.0 * l, c.1 * l, c.2 * l, cov);
        }
    }
    cv.ellipse(cx - s * 0.25, cy - s * 0.35, s * 0.12, s * 0.2, 255.0, 255.0, 255.0, 0.35);
}

fn balloon(cv: &mut Canvas, x: f32, y: f32, s: f32, sway: f32, c: Rgb) {
    for k in 0..14 {
        let (t0, t1) = (k as f32 / 14.0, (k + 1) as f32 / 14.0);
        let (y0, y1) = (y + s * 1.05 + t0 * s * 2.6, y + s * 1.05 + t1 * s * 2.6);
        let x0 = x + (sway + t0 * 4.0).sin() * s * 0.18 * t0;
        let x1 = x + (sway + t1 * 4.0).sin() * s * 0.18 * t1;
        cv.thin_line(x0, y0, x1, y1, 120.0, 120.0, 130.0, 0.8);
    }
    fill_poly(cv, &[x - s * 0.16, x + s * 0.16, x], &[y + s * 1.08, y + s * 1.08, y + s * 0.88], (c.0 * 0.8, c.1 * 0.8, c.2 * 0.8), 1.0);
    cv.ellipse(x, y, s * 0.78, s * 0.95, c.0, c.1, c.2, 0.96);
    cv.ellipse(x - s * 0.28, y - s * 0.38, s * 0.16, s * 0.26, 255.0, 255.0, 255.0, 0.45);
}

#[allow(clippy::too_many_arguments)]
fn gift_box(cv: &mut Canvas, s: f32, x: f32, y: f32, w: f32, h: f32, bx: Rgb, rib: Rgb) {
    fill_rect(cv, x - w / 2.0, y - h, x + w / 2.0, y, bx.0, bx.1, bx.2);
    fill_rect(cv, x - w * 0.09, y - h, x + w * 0.09, y, rib.0, rib.1, rib.2);
    fill_rect(cv, x - w / 2.0, y - h * 0.62, x + w / 2.0, y - h * 0.62 + h * 0.16, rib.0, rib.1, rib.2);
    fill_rect(cv, x - w / 2.0 - 1.5 * s, y - h - 2.2 * s, x + w / 2.0 + 1.5 * s, y - h + 1.2 * s, bx.0 * 0.85, bx.1 * 0.85, bx.2 * 0.85);
    fill_rect(cv, x - w * 0.09, y - h - 2.2 * s, x + w * 0.09, y - h + 1.2 * s, rib.0, rib.1, rib.2);
    cv.ellipse(x - w * 0.17, y - h - 4.2 * s, w * 0.17, 2.6 * s, rib.0, rib.1, rib.2, 1.0);
    cv.ellipse(x + w * 0.17, y - h - 4.2 * s, w * 0.17, 2.6 * s, rib.0, rib.1, rib.2, 1.0);
    cv.disc(x, y - h - 3.6 * s, 2.0 * s, rib.0 * 0.85, rib.1 * 0.85, rib.2 * 0.85, 1.0, 1.0, 0.0);
}

fn pumpkin(cv: &mut Canvas, x: f32, y: f32, s: f32, flick: f32) {
    cv.ellipse(x - s * 0.55, y, s * 0.6, s * 0.75, 200.0, 95.0, 20.0, 1.0);
    cv.ellipse(x + s * 0.55, y, s * 0.6, s * 0.75, 200.0, 95.0, 20.0, 1.0);
    cv.ellipse(x, y, s * 0.7, s * 0.8, 235.0, 125.0, 30.0, 1.0);
    fill_rect(cv, x - s * 0.08, y - s * 1.05, x + s * 0.1, y - s * 0.7, 70.0, 110.0, 40.0);
    let g = 0.75 + 0.25 * flick;
    let (r, gg, b) = (255.0, 210.0 * g + 30.0, 60.0);
    for sd in [-1.0f32, 1.0] {
        let (ex, ey) = (x + sd * s * 0.3, y - s * 0.2);
        for k in 0..4 {
            let kf = k as f32;
            let half = s * (0.04 + kf * 0.045);
            fill_rect_a(cv, ex - half, ey + kf * s * 0.05, ex + half, ey + (kf + 1.0) * s * 0.05, (r, gg, b), g);
        }
    }
    for k in -3..=3 {
        let mx = x + k as f32 * s * 0.09;
        let top = y + s * 0.22 + if k & 1 == 1 { 0.0 } else { s * 0.06 };
        fill_rect_a(cv, mx - s * 0.045, top, mx + s * 0.045, y + s * 0.38, (r, gg, b), g);
    }
    cv.disc(x, y + s * 0.05, s * 1.4, 255.0, 160.0, 40.0, 0.06 * g, s, 0.0);
}

fn fill_rect_a(cv: &mut Canvas, x0: f32, y0: f32, x1: f32, y1: f32, c: Rgb, a: f32) {
    let (xi0, xi1) = (x0.min(x1).round() as i32, x0.max(x1).round() as i32);
    let (yi0, yi1) = (y0.min(y1).round() as i32, y0.max(y1).round() as i32);
    for yy in yi0..yi1.max(yi0 + 1) {
        for xx in xi0..xi1.max(xi0 + 1) {
            cv.blend(xx, yy, c.0, c.1, c.2, a);
        }
    }
}

fn lantern(cv: &mut Canvas, x0: f32, y: f32, s: f32, sway: f32) {
    let x = x0 + sway.sin() * s * 0.4;
    cv.thin_line(x0, y - s * 3.5, x, y - s * 0.9, 120.0, 80.0, 30.0, 0.9);
    cv.ellipse(x, y, s * 0.95, s * 0.8, 215.0, 30.0, 35.0, 1.0);
    cv.ellipse(x, y, s * 0.55, s * 0.75, 245.0, 70.0, 55.0, 0.6);
    fill_rect(cv, x - s * 0.45, y - s * 0.95, x + s * 0.45, y - s * 0.75, 230.0, 180.0, 50.0);
    fill_rect(cv, x - s * 0.45, y + s * 0.75, x + s * 0.45, y + s * 0.95, 230.0, 180.0, 50.0);
    for k in -1..=1 {
        let kf = k as f32;
        cv.thin_line(x + kf * s * 0.12, y + s * 0.95, x + kf * s * 0.18 + sway.sin() * s * 0.2, y + s * 1.7, 240.0, 190.0, 60.0, 0.9);
    }
    cv.disc(x, y, s * 1.6, 255.0, 120.0, 60.0, 0.07, s, 0.0);
}

/// трилистник клевера: три листика-сердечка остриём к середине и стебелёк
fn shamrock(cv: &mut Canvas, x: f32, y: f32, sz: f32, rot: f32, col: u8) {
    const G: [Rgb; 3] = [(60., 170., 70.), (95., 200., 85.), (40., 140., 60.)];
    let c = G[(col % 3) as usize];
    let (sx, sy) = ((rot + 1.75).cos(), (rot + 1.75).sin());
    cv.thin_line(x, y, x + sx * sz * 1.25, y + sy * sz * 1.25, 45.0, 120.0, 50.0, 1.0);
    cv.thin_line(x + 0.7, y, x + sx * sz * 1.25 + 0.7, y + sy * sz * 1.25, 45.0, 120.0, 50.0, 0.6);
    for k in 0..3 {
        let a = rot - PI / 2.0 + k as f32 * 2.0 * PI / 3.0;
        heart(cv, x + a.cos() * sz * 0.52, y + a.sin() * sz * 0.52, sz * 0.5, c, 0.95, a + PI / 2.0);
    }
    cv.disc(x, y, sz * 0.16, 50.0, 130.0, 55.0, 1.0, 1.0, 0.0);
}

/// золотая монетка, крутится (flip — поворот вокруг вертикали)
fn coin(cv: &mut Canvas, x: f32, y: f32, sz: f32, flip: f32) {
    let k = flip.cos();
    let rx = sz * (0.2 + 0.8 * k.abs());
    cv.ellipse(x, y, rx, sz, 196.0, 140.0, 20.0, 1.0);
    cv.ellipse(x, y, rx * 0.8, sz * 0.8, 250.0, 205.0, 60.0, 1.0);
    if k.abs() > 0.4 {
        cv.ellipse(x - rx * 0.25, y - sz * 0.3, rx * 0.22, sz * 0.18, 255.0, 245.0, 190.0, 0.85);
    }
}

/// мороженое в вафельном рожке
fn ice_cream(cv: &mut Canvas, x: f32, y: f32, sz: f32, rot: f32, col: u8) {
    const SC: [Rgb; 4] = [(255., 160., 195.), (160., 230., 195.), (255., 240., 205.), (155., 100., 65.)];
    let (ca, sa) = (rot.cos(), rot.sin());
    let p = |lx: f32, ly: f32| (x + lx * ca - ly * sa, y + lx * sa + ly * ca);
    let (a, b, c) = (p(-sz * 0.55, 0.0), p(sz * 0.55, 0.0), p(0.0, sz * 1.5));
    fill_poly(cv, &[a.0, b.0, c.0], &[a.1, b.1, c.1], (222., 165., 85.), 1.0);
    // клеточки на вафле
    for i in 1..3 {
        let f = i as f32 / 3.0;
        let (l, r) = (p(-sz * 0.55 * (1.0 - f), sz * 1.5 * f), p(sz * 0.55 * (1.0 - f), sz * 1.5 * f));
        cv.thin_line(l.0, l.1, r.0, r.1, 180.0, 120.0, 55.0, 0.7);
    }
    let sc = SC[(col % 4) as usize];
    let top = p(0.0, -sz * 0.25);
    cv.disc(top.0, top.1, sz * 0.66, sc.0, sc.1, sc.2, 1.0, 1.0, 0.15);
    let hl = p(-sz * 0.22, -sz * 0.5);
    cv.disc(hl.0, hl.1, sz * 0.18, 255.0, 255.0, 255.0, 0.55, 1.0, 0.0);
    let ch = p(sz * 0.05, -sz * 0.95);
    cv.disc(ch.0, ch.1, sz * 0.17, 220.0, 40.0, 60.0, 1.0, 1.0, 0.0);
}

/// долька арбуза: корка, белая полоска, мякоть и косточки
fn watermelon(cv: &mut Canvas, x: f32, y: f32, sz: f32, rot: f32, seed: u32) {
    let arc = |r: f32| -> (Vec<f32>, Vec<f32>) {
        let mut xs = Vec::with_capacity(14);
        let mut ys = Vec::with_capacity(14);
        for i in 0..=12 {
            let a = rot + i as f32 * PI / 12.0;
            xs.push(x + a.cos() * r);
            ys.push(y + a.sin() * r);
        }
        (xs, ys)
    };
    let (xs, ys) = arc(sz);
    fill_poly(cv, &xs, &ys, (60., 150., 65.), 1.0);
    let (xs, ys) = arc(sz * 0.86);
    fill_poly(cv, &xs, &ys, (225., 245., 205.), 1.0);
    let (xs, ys) = arc(sz * 0.76);
    fill_poly(cv, &xs, &ys, (240., 70., 85.), 1.0);
    for k in 0..4 {
        let h = hash2(seed as i32, k);
        let a = rot + 0.45 + (h & 1023) as f32 / 1023.0 * (PI - 0.9);
        let d = sz * (0.3 + ((h >> 10) & 1023) as f32 / 1023.0 * 0.3);
        cv.ellipse(x + a.cos() * d, y + a.sin() * d, sz * 0.07, sz * 0.11, 40.0, 30.0, 30.0, 1.0);
    }
}

/// радуга в углу экрана и горшочек с золотом у её края: шесть ровных полос, к земле чуть бледнее
fn rainbow(cv: &mut Canvas, cx: f32, cy: f32, r: f32, s: f32, t: f32) {
    const RB: [Rgb; 6] = [(235., 70., 70.), (245., 150., 50.), (245., 215., 60.), (80., 190., 90.), (70., 140., 230.), (140., 90., 200.)];
    let band = 4.2 * s;
    let inner = r - 6.0 * band;
    let a0 = 0.62 + 0.06 * (t * 1.3).sin();
    for yy in (cy - r - 1.0) as i32..=cy as i32 {
        for xx in (cx - r - 1.0) as i32..=(cx + r + 1.0) as i32 {
            let (dx, dy) = (xx as f32 + 0.5 - cx, yy as f32 + 0.5 - cy);
            if dy > 0.0 {
                continue;
            }
            let d = (dx * dx + dy * dy).sqrt();
            if d > r + 0.5 || d < inner - 0.5 {
                continue;
            }
            let c = RB[((r - d) / band).floor().clamp(0.0, 5.0) as usize];
            let edge = (r + 0.5 - d).min(d - inner + 0.5).clamp(0.0, 1.0);
            let fade = 0.45 + 0.55 * (-dy / (r * 0.3)).clamp(0.0, 1.0);
            cv.blend(xx, yy, c.0, c.1, c.2, a0 * edge * fade);
        }
    }
    // горшочек у правого края радуги
    let (px, py) = (cx + r - 2.5 * band, cy + 4.0 * s);
    for k in 0..5 {
        let a = PI + 0.4 + k as f32 * 0.55;
        cv.disc(px + a.cos() * 7.0 * s, py - 6.0 * s + a.sin() * 3.0 * s, 3.2 * s, 250.0, 205.0, 60.0, 1.0, 1.0, 0.2);
    }
    cv.ellipse(px, py, 10.0 * s, 8.0 * s, 35.0, 35.0, 40.0, 1.0);
    cv.ellipse(px, py - 6.0 * s, 10.5 * s, 2.2 * s, 60.0, 60.0, 66.0, 1.0);
}

fn sun(cv: &mut Canvas, x: f32, y: f32, s: f32, t: f32) {
    cv.disc(x, y, s * 2.2, 255.0, 200.0, 60.0, 0.08, s, 0.0);
    for i in 0..12 {
        let a = t * 0.3 + i as f32 * PI / 6.0;
        let l = if i & 1 == 1 { 1.55 } else { 1.8 };
        let px = [x + (a - 0.12).cos() * s * 1.05, x + (a + 0.12).cos() * s * 1.05, x + a.cos() * s * l];
        let py = [y + (a - 0.12).sin() * s * 1.05, y + (a + 0.12).sin() * s * 1.05, y + a.sin() * s * l];
        fill_poly(cv, &px, &py, (255., 190., 40.), 1.0);
    }
    cv.disc(x, y, s, 255.0, 210.0, 60.0, 1.0, 1.0, 0.15);
    cv.disc(x - s * 0.35, y - s * 0.2, s * 0.1, 120.0, 60.0, 20.0, 1.0, 1.0, 0.0);
    cv.disc(x + s * 0.35, y - s * 0.2, s * 0.1, 120.0, 60.0, 20.0, 1.0, 1.0, 0.0);
    cv.disc(x - s * 0.55, y + s * 0.15, s * 0.16, 255.0, 120.0, 90.0, 0.5, 1.0, 0.0);
    cv.disc(x + s * 0.55, y + s * 0.15, s * 0.16, 255.0, 120.0, 90.0, 0.5, 1.0, 0.0);
    for k in 0..10 {
        let a0 = 0.35 + k as f32 * 0.24;
        let a1 = a0 + 0.24;
        cv.thin_line(x + a0.cos() * s * 0.5, y + a0.sin() * s * 0.45, x + a1.cos() * s * 0.5, y + a1.sin() * s * 0.45, 120.0, 60.0, 20.0, 1.0);
    }
}

/// надпись над часами: цвет, тень
fn blit_text(cv: &mut Canvas, m: &TextMask, x: i32, y: i32, c: Rgb, a: f32) {
    for yy in 0..m.h {
        for xx in 0..m.w {
            let k = m.data[(yy * m.w + xx) as usize] as f32 / 255.0;
            if k > 0.01 {
                cv.blend(x + xx + 1, y + yy + 1, 0.0, 0.0, 0.0, a * k * 0.55);
                cv.blend(x + xx, y + yy, c.0, c.1, c.2, a * k);
            }
        }
    }
}

/// большой отсчёт: доля высоты монитора — радиус кольца и отступ огоньков от него
const NY_RING: f32 = 0.235;
const NY_DOTS: f32 = 0.058;
const NY_GOLD_TOP: Rgb = (255., 240., 175.);
const NY_GOLD_BOT: Rgb = (255., 165., 55.);

fn ny_arc_key(r: f32, th: f32) -> i32 {
    (r * 16.0) as i32 ^ (((th * 64.0) as i32) << 20)
}

/// центр большого отсчёта на мониторе и «единица» размера (высота экрана; у вертикальных — по ширине)
fn ny_geom(m: &Rect) -> (f32, f32, f32) {
    let (mw, mh) = (m.w() as f32, m.h() as f32);
    ((m.l + m.r) as f32 * 0.5, m.t as f32 + mh * 0.46, mh.min(mw * 0.5625))
}

fn ease_out_cubic(x: f32) -> f32 {
    let x = 1.0 - x.clamp(0.0, 1.0);
    1.0 - x * x * x
}

/// с перелётом — цифра «выпрыгивает»
fn ease_out_back(x: f32) -> f32 {
    let (c1, c3) = (1.70158f32, 2.70158f32);
    let x = x.clamp(0.0, 1.0) - 1.0;
    1.0 + c3 * x * x * x + c1 * x * x
}

/// середина букв в маске (сама маска выше букв: место под ударения и хвосты)
fn ink_center(m: &TextMask) -> (f32, f32) {
    let (x0, y0, x1, y1) = ink_box(m);
    ((x0 + x1) as f32 * 0.5, (y0 + y1) as f32 * 0.5)
}

/// где в маске буквы: [x0, x1) × [y0, y1); пусто — вся маска
fn ink_box(m: &TextMask) -> (i32, i32, i32, i32) {
    let (mut x0, mut y0, mut x1, mut y1) = (m.w, m.h, -1, -1);
    for y in 0..m.h {
        let row = &m.data[(y * m.w) as usize..((y + 1) * m.w) as usize];
        if let Some(a) = row.iter().position(|&v| v > 40) {
            let b = row.iter().rposition(|&v| v > 40).unwrap_or(a) as i32;
            x0 = x0.min(a as i32);
            x1 = x1.max(b);
            y0 = y0.min(y);
            y1 = y1.max(y);
        }
    }
    if x1 < 0 {
        return (0, 0, m.w, m.h);
    }
    (x0, y0, x1 + 1, y1 + 1)
}

/// atan2 с точностью ~0,1° — вчетверо быстрее (кольца отсчёта: сотни тысяч точек за кадр)
#[inline]
fn fast_atan2(y: f32, x: f32) -> f32 {
    let (ax, ay) = (x.abs(), y.abs());
    if ax < 1e-9 && ay < 1e-9 {
        return 0.0;
    }
    let (a, swap) = if ay > ax { (ax / ay, true) } else { (ay / ax, false) };
    let s2 = a * a;
    let mut r = ((-0.046_496_47 * s2 + 0.159_314_22) * s2 - 0.327_622_76) * s2 * a + a;
    if swap {
        r = PI / 2.0 - r;
    }
    if x < 0.0 {
        r = PI - r;
    }
    if y < 0.0 { -r } else { r }
}

/// кольцо (или дуга от «12 часов» по часовой на долю frac) со сглаженными краями; col(t) — цвет вдоль дуги (t 0..frac).
/// soft > 1 — размытый край (свечение)
#[allow(clippy::too_many_arguments)]
fn ring(cv: &mut Canvas, cx: f32, cy: f32, r: f32, half: f32, soft: f32, frac: f32, a: f32, col: &dyn Fn(f32) -> Rgb) {
    if a <= 0.004 || frac <= 0.0 || r <= 0.0 {
        return;
    }
    let soft = soft.max(1.0);
    let ro = r + half + soft;
    let ri = (r - half - soft).max(0.0);
    let full = frac >= 1.0;
    let circ = 2.0 * PI * r;
    let y_top = ((cy - ro).floor() as i32).max(0);
    let y_bot = ((cy + ro).ceil() as i32).min(cv.h - 1);
    for yy in y_top..=y_bot {
        let dy = yy as f32 + 0.5 - cy;
        if dy.abs() > ro {
            continue;
        }
        let xo = (ro * ro - dy * dy).sqrt();
        let xi = if dy.abs() < ri { (ri * ri - dy * dy).sqrt() } else { -1.0 };
        let spans: [(f32, f32); 2] = if xi > 0.0 { [(cx - xo, cx - xi), (cx + xi, cx + xo)] } else { [(cx - xo, cx + xo), (1.0, 0.0)] };
        for (s0, s1) in spans {
            if s1 < s0 {
                continue;
            }
            for xx in ((s0.floor() as i32).max(0))..=((s1.ceil() as i32).min(cv.w - 1)) {
                let dx = xx as f32 + 0.5 - cx;
                let d = (dx * dx + dy * dy).sqrt();
                let mut cov = ((half - (d - r).abs()) / soft + 0.5).clamp(0.0, 1.0);
                if soft > 1.0 {
                    cov *= cov;
                }
                if cov <= 0.0 {
                    continue;
                }
                let tt = if full { 0.0 } else { (fast_atan2(dx, -dy) / (2.0 * PI)).rem_euclid(1.0) };
                if !full {
                    // края дуги — тоже сглаженные (в пикселях вдоль окружности)
                    cov *= ((frac - tt) * circ + 0.5).clamp(0.0, 1.0) * (tt * circ + 0.5).clamp(0.0, 1.0);
                    if cov <= 0.0 {
                        continue;
                    }
                }
                let c = col(tt);
                cv.blend(xx, yy, c.0, c.1, c.2, a * cov);
            }
        }
    }
}

/// тёмный полупрозрачный круг с мягким краем (столбиками — быстро даже на 4K)
fn glass_disc(cv: &mut Canvas, cx: f32, cy: f32, r: f32, soft: f32, c: Rgb, a: f32) {
    if a <= 0.004 {
        return;
    }
    let rr = r + soft;
    let r_in = (rr - soft).max(0.0);
    let inv_soft = 1.0 / soft.max(1.0);
    let inv_r = 0.5 / r.max(1.0);
    for x in ((cx - rr).floor() as i32).max(0)..=((cx + rr).ceil() as i32).min(cv.w - 1) {
        let dx = x as f32 + 0.5 - cx;
        if dx.abs() >= rr {
            continue;
        }
        let dx2 = dx * dx;
        let hh = (rr * rr - dx2).sqrt();
        // внутри мягкого края — без корней
        let hi = if dx.abs() < r_in { (r_in * r_in - dx2).sqrt() } else { -1.0 };
        let (y0, y1) = ((cy - hh).floor() as i32, (cy + hh).ceil() as i32 + 1);
        cv.vspan(x, y0, y1, |y| {
            let dy = y as f32 + 0.5 - cy;
            // чуть светлее сверху — как стекло
            let lift = 1.0 + (-dy * inv_r).clamp(0.0, 0.5);
            let k = if dy.abs() < hi {
                1.0
            } else {
                let k = ((rr - (dx2 + dy * dy).sqrt()) * inv_soft).clamp(0.0, 1.0);
                k * k * (3.0 - 2.0 * k)
            };
            (c.0 * lift, c.1 * lift, c.2 * lift, a * k)
        });
    }
}

/// бумажка конфетти: прямоугольник под углом
#[allow(clippy::too_many_arguments)]
fn confetti(cv: &mut Canvas, cx: f32, cy: f32, hw: f32, hh: f32, ang: f32, c: Rgb, a: f32) {
    let (co, si) = (ang.cos(), ang.sin());
    let pts = [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)];
    let mut xs = [0.0f32; 4];
    let mut ys = [0.0f32; 4];
    for (i, p) in pts.iter().enumerate() {
        xs[i] = cx + p.0 * co - p.1 * si;
        ys[i] = cy + p.0 * si + p.1 * co;
    }
    fill_poly(cv, &xs, &ys, c, a);
}

/// бегущий блик по готовой надписи: только полоса блика, по маске букв (m — маска, (ix, iy) — середина букв
/// в ней, (cx, cy) — где середина на экране, sc — масштаб)
#[allow(clippy::too_many_arguments)]
fn shine_pass(cv: &mut Canvas, m: &TextMask, ix: f32, iy: f32, cx: f32, cy: f32, sc: f32, shine: f32, a: f32) {
    if shine <= -1.0 || a <= 0.01 || m.w == 0 {
        return;
    }
    let inv = 1.0 / sc;
    let (mw, mh) = (m.w as f32, m.h as f32);
    // полоса: u/mw + (v/mh − 0,5)·0,35 = shine ± 0,07
    let y0 = ((cy + (0.0 - iy) * sc).floor() as i32).max(0);
    let y1 = ((cy + (mh - iy) * sc).ceil() as i32).min(cv.h);
    for y in y0..y1 {
        let v = (y as f32 + 0.5 - cy) * inv + iy;
        if v < 0.0 || v >= mh {
            continue;
        }
        let tilt = (v / mh - 0.5) * 0.35;
        let u0 = (shine - 0.07 - tilt) * mw;
        let u1 = (shine + 0.07 - tilt) * mw;
        let x0 = ((cx + (u0 - ix) * sc).floor() as i32).max(0);
        let x1 = ((cx + (u1 - ix) * sc).ceil() as i32).min(cv.w);
        for x in x0..x1 {
            let u = (x as f32 + 0.5 - cx) * inv + ix;
            if u < 0.0 || u >= mw {
                continue;
            }
            let k = m.data[(v as i32 * m.w + u as i32) as usize] as f32 / 255.0;
            if k <= 0.02 {
                continue;
            }
            let pos = u / mw + tilt;
            let band = (1.0 - ((pos - shine) / 0.07).abs()).clamp(0.0, 1.0);
            if band > 0.0 {
                cv.blend(x, y, 255.0, 252.0, 240.0, a * k * band * band);
            }
        }
    }
}

/// большая надпись: градиент сверху вниз (top → bot), тёмная обводка, мягкое свечение (glow 0..1) и бегущий
/// наискосок блик (shine — где он по ширине надписи, 0..1; вне — нет). (cx, cy) — середина букв, sc — масштаб
#[allow(clippy::too_many_arguments)]
fn big_text(cv: &mut Canvas, m: &TextMask, cx: f32, cy: f32, a: f32, sc: f32, s: f32, top: Rgb, bot: Rgb, shine: f32, glow: f32) {
    if a <= 0.01 || m.w == 0 {
        return;
    }
    let (bx0, by0, bx1, by1) = ink_box(m);
    let (ix, iy) = ((bx0 + bx1) as f32 * 0.5, (by0 + by1) as f32 * 0.5);
    // середина букв — в (cx, cy)
    let (cx, cy) = (cx - (ix - m.w as f32 * 0.5) * sc, cy - (iy - m.h as f32 * 0.5) * sc);
    let (ww, hh) = (m.w as f32 * sc, m.h as f32 * sc);
    if glow > 0.0 {
        // свечение — тёплое пятно за буквами
        let r = ww.min(hh) * 0.42;
        cv.disc(cx, cy, r, 255., 190., 90., 0.10 * glow * a, r * 0.9, 0.0);
    }
    let inv = 1.0 / sc;
    let mask = |u: f32, v: f32| -> f32 {
        let (x, y) = (u as i32, v as i32);
        if u < 0.0 || v < 0.0 || x >= m.w || y >= m.h {
            0.0
        } else {
            m.data[(y * m.w + x) as usize] as f32 / 255.0
        }
    };
    let o = (3.0 * s).max(2.0) * inv;
    // только там, где буквы и обводка (маска выше и шире букв)
    let (left, topy) = (cx - ww / 2.0, cy - hh / 2.0);
    let pad = (o * 1.7 + 1.0) * sc;
    let (x0, y0) = ((left + bx0 as f32 * sc - pad).floor() as i32, (topy + by0 as f32 * sc - pad).floor() as i32);
    let (x1, y1) = ((left + bx1 as f32 * sc + pad).ceil() as i32, (topy + by1 as f32 * sc + pad).ceil() as i32);
    for yy in y0.max(0)..=y1.min(cv.h - 1) {
        let v = (yy as f32 + 0.5 - (cy - hh / 2.0)) * inv;
        let gy = (v / m.h as f32).clamp(0.0, 1.0);
        let (r0, g0, b0) = (top.0 + (bot.0 - top.0) * gy, top.1 + (bot.1 - top.1) * gy, top.2 + (bot.2 - top.2) * gy);
        for xx in x0.max(0)..=x1.min(cv.w - 1) {
            let u = (xx as f32 + 0.5 - (cx - ww / 2.0)) * inv;
            let k = mask(u, v);
            if k > 0.02 {
                let (mut r, mut g, mut b) = (r0, g0, b0);
                if shine > -1.0 {
                    // блик: полоса под наклоном бежит слева направо
                    let pos = u / m.w as f32 + (v / m.h as f32 - 0.5) * 0.35;
                    let band = (1.0 - ((pos - shine) / 0.07).abs()).clamp(0.0, 1.0);
                    let band = band * band;
                    r += (255.0 - r) * band;
                    g += (255.0 - g) * band;
                    b += (250.0 - b) * band;
                }
                cv.blend(xx, yy, r, g, b, a * k);
                if k > 0.98 {
                    continue;
                }
            }
            let sh = mask(u - o, v).max(mask(u + o, v)).max(mask(u, v - o)).max(mask(u, v + o)).max(mask(u + o * 0.7, v + o * 1.4));
            if sh > 0.02 {
                cv.blend(xx, yy, 40.0, 12.0, 20.0, a * sh * 0.75 * (1.0 - k));
            }
        }
    }
}

/// для тестов и не-Windows: рамка рабочей области по умолчанию
pub fn no_rect() -> Rect {
    Rect { l: 0, t: 0, r: 0, b: 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lt(year: i32, month: i32, day: i32) -> LocalTime {
        LocalTime { year, month, day, ..Default::default() }
    }

    #[test]
    fn holidays_by_date() {
        assert_eq!(holiday_by_date(&lt(2026, 12, 20), 0, 0), H_NY);
        assert_eq!(holiday_by_date(&lt(2026, 12, 25), 0, 0), H_XMAS);
        assert_eq!(holiday_by_date(&lt(2027, 1, 7), 0, 0), H_XMAS);
        assert_eq!(holiday_by_date(&lt(2027, 2, 6), 0, 0), H_TET);
        assert_eq!(holiday_by_date(&lt(2026, 3, 8), 0, 0), H_WOMEN);
        assert_eq!(holiday_by_date(&lt(2026, 10, 31), 0, 0), H_HAL);
        assert_eq!(holiday_by_date(&lt(2026, 7, 1), 1, 7), H_CUSTOM);
        assert_eq!(holiday_by_date(&lt(2026, 7, 2), 1, 7), H_NONE);
        // Пасха 2027 — 2 мая
        assert_eq!(holiday_by_date(&lt(2027, 5, 2), 0, 0), H_EASTER);
        // 6.1.4
        assert_eq!(holiday_by_date(&lt(2027, 3, 17), 0, 0), H_PAT);
        assert_eq!(holiday_by_date(&lt(2027, 3, 18), 0, 0), H_NONE);
        assert_eq!(holiday_by_date(&lt(2027, 6, 2), 0, 0), H_SUMMER);
        assert_eq!(holiday_by_date(&lt(2027, 6, 4), 0, 0), H_NONE);
    }

    /// картинка для глаз (6.1.4): клевер, монетка, радуга, мороженое, арбуз, солнце и роторный снегоочиститель
    /// (сырые пиксели в /tmp/pk_q44.raw, 640×300)
    #[test]
    #[ignore]
    fn render_new_looks() {
        let (w, h) = (640, 300);
        let mut buf = vec![0u32; (w * h) as usize];
        let mut cv = crate::draw::Canvas::empty();
        cv.pix = buf.as_mut_ptr();
        cv.w = w;
        cv.h = h;
        cv.reset_tiles();
        let s = 1.5;
        rainbow(&mut cv, 110.0, 120.0, 62.0 * s, s, 0.0);
        for (i, rot) in [0.0f32, 0.7, -0.5].into_iter().enumerate() {
            shamrock(&mut cv, 260.0 + i as f32 * 45.0, 50.0 + i as f32 * 25.0, 10.0 * s, rot, i as u8);
        }
        coin(&mut cv, 400.0, 60.0, 6.0 * s, 0.3);
        coin(&mut cv, 430.0, 90.0, 6.0 * s, 1.2);
        for (i, c) in [0u8, 1, 2, 3].into_iter().enumerate() {
            ice_cream(&mut cv, 60.0 + i as f32 * 40.0, 200.0, 10.0 * s, (i as f32 - 1.5) * 0.25, c);
        }
        watermelon(&mut cv, 250.0, 210.0, 12.0 * s, 0.2, 7);
        watermelon(&mut cv, 300.0, 230.0, 12.0 * s, -0.6, 11);
        sun(&mut cv, 580.0, 60.0, 26.0 * s * 0.8, 0.0);
        let eng = Engine::new(1.0, 8.0, crate::FxSettings::default(), 1);
        eng.rotary_paint(&mut cv, 470.0, 285.0, 1.25 * 2.2, 1.0, false);
        let bytes: Vec<u8> = buf.iter().flat_map(|p| p.to_le_bytes()).collect();
        std::fs::write("/tmp/pk_q44.raw", bytes).unwrap();
    }

    /// для картинок в тестах: надпись шрифтом Inter через Python (на Windows — Segoe UI через GDI)
    fn test_text(txt: &str, px: i32, bold: bool) -> Option<TextMask> {
        let out = std::process::Command::new("python3")
            .args(["/tmp/nyprev/mask.py", txt, &px.to_string(), if bold { "1" } else { "0" }])
            .output()
            .ok()?;
        let b = out.stdout;
        let w = i32::from_le_bytes(b.get(0..4)?.try_into().ok()?);
        let h = i32::from_le_bytes(b.get(4..8)?.try_into().ok()?);
        Some(TextMask { w, h, data: b.get(8..)?.to_vec() })
    }

    /// кадры большого отсчёта (6.1.4) для глаз: /tmp/nyprev/f_<секунда>.raw, 1920×1080 BGRA (премультиплир.)
    #[test]
    #[ignore]
    fn render_ny_countdown() {
        let (w, h) = (1920, 1080);
        let set = crate::FxSettings { ny_big: true, lang: std::env::var("NY_LANG").ok().and_then(|v| v.parse().ok()).unwrap_or(0), ..Default::default() };
        let mut eng = Engine::new(1.0, 8.0, set, 7);
        eng.hol.text_fn = Some(test_text);
        eng.hol.ny_demo = 0.0;
        let world = World {
            vx: 0,
            vy: 0,
            w,
            h,
            mons: vec![Rect { l: 0, t: 0, r: w, b: h }],
            cursor: (0, 0),
            hour: 23,
            now: LocalTime { year: 2026, month: 12, day: 31, hour: 23, minute: 59, sec: 0.0 },
            work: Rect { l: 0, t: 0, r: w, b: h - 48 },
            works: vec![Rect { l: 0, t: 0, r: w, b: h - 48 }],
        };
        let shots: Vec<f32> = std::env::var("NY_SHOTS")
            .unwrap_or("0.3 0.8 2.1 2.45 6.6 10.05 10.75 11.6 13.5".into())
            .split_whitespace()
            .filter_map(|v| v.parse().ok())
            .collect();
        let dt = 1.0 / 60.0;
        let mut buf = vec![0u32; (w * h) as usize];
        for target in shots {
            while eng.hol.ny_demo >= 0.0 && eng.hol.ny_demo < target {
                eng.time += dt as f64;
                eng.update_holidays(dt, &world);
            }
            buf.iter_mut().for_each(|p| *p = 0);
            let mut cv = crate::draw::Canvas::empty();
            cv.pix = buf.as_mut_ptr();
            cv.w = w;
            cv.h = h;
            cv.reset_tiles();
            let t0 = std::time::Instant::now();
            eng.draw_holiday_over(&mut cv, &world);
            eprintln!("кадр {target:.2} с: {:.1} мс, искр {}", t0.elapsed().as_secs_f64() * 1000.0, eng.hol.sparks.len());
            let bytes: Vec<u8> = buf.iter().flat_map(|p| p.to_le_bytes()).collect();
            std::fs::write(format!("/tmp/nyprev/f_{target:.2}.raw"), bytes).unwrap();
        }
    }

    /// быстрое кольцо — то же, что обычное (до округления)
    #[test]
    fn annulus_matches_ring() {
        let (w, h) = (220, 220);
        for (half, soft) in [(3.0f32, 1.0f32), (12.0, 9.0)] {
            let mut a = vec![0u32; (w * h) as usize];
            let mut b = vec![0u32; (w * h) as usize];
            for (buf, fast) in [(&mut a, false), (&mut b, true)] {
                let mut cv = crate::draw::Canvas::empty();
                cv.pix = buf.as_mut_ptr();
                cv.w = w;
                cv.h = h;
                cv.reset_tiles();
                if fast {
                    cv.annulus(100.3, 110.6, 80.0, half, soft, (255., 220., 150.), 0.7);
                } else {
                    ring(&mut cv, 100.3, 110.6, 80.0, half, soft, 1.0, 0.7, &|_| (255., 220., 150.));
                }
            }
            let worst = a
                .iter()
                .zip(&b)
                .map(|(p, q)| (0..4).map(|i| (((p >> (i * 8)) & 255) as i32 - ((q >> (i * 8)) & 255) as i32).abs()).max().unwrap())
                .max()
                .unwrap();
            assert!(worst <= 3, "расхождение {worst}");
        }
    }

    #[test]
    fn fast_atan2_is_close() {
        let mut worst = 0.0f32;
        for i in -60..=60 {
            for j in -60..=60 {
                let (y, x) = (i as f32 * 0.37, j as f32 * 0.41);
                if i == 0 && j == 0 {
                    continue;
                }
                worst = worst.max((fast_atan2(y, x) - y.atan2(x)).abs());
            }
        }
        assert!(worst < 0.002, "погрешность {worst}");
    }

    #[test]
    fn ny_ring_and_text_draw_in_bounds() {
        // кольцо, стекло и надпись у самого края кадра — без выхода за буфер
        let (w, h) = (300, 200);
        let mut buf = vec![0u32; (w * h) as usize];
        let mut cv = crate::draw::Canvas::empty();
        cv.pix = buf.as_mut_ptr();
        cv.w = w;
        cv.h = h;
        cv.reset_tiles();
        glass_disc(&mut cv, 5.0, 5.0, 80.0, 20.0, (10., 10., 20.), 0.5);
        ring(&mut cv, 295.0, 195.0, 60.0, 3.0, 5.0, 0.7, 0.9, &|_| (255., 200., 100.));
        let m = TextMask { w: 40, h: 30, data: vec![255; 1200] };
        big_text(&mut cv, &m, 299.0, 1.0, 1.0, 1.4, 1.0, NY_GOLD_TOP, NY_GOLD_BOT, 0.5, 1.0);
        assert!(buf.iter().any(|&p| p != 0));
    }

    /// ролик большого отсчёта для глаз: кадры подряд в /tmp/nyprev/video.raw (960×540, 30 к/с, BGRA премультиплир.)
    #[test]
    #[ignore]
    fn render_ny_video() {
        let (w, h) = (960, 540);
        let mut eng = Engine::new(0.5, 4.0, crate::FxSettings { ny_big: true, ..Default::default() }, 11);
        eng.hol.text_fn = Some(test_text);
        eng.hol.ny_demo = 0.0;
        let world = World {
            vx: 0,
            vy: 0,
            w,
            h,
            mons: vec![Rect { l: 0, t: 0, r: w, b: h }],
            cursor: (0, 0),
            hour: 23,
            now: LocalTime { year: 2026, month: 12, day: 31, hour: 23, minute: 59, sec: 0.0 },
            work: Rect { l: 0, t: 0, r: w, b: h - 24 },
            works: vec![Rect { l: 0, t: 0, r: w, b: h - 24 }],
        };
        let mut buf = vec![0u32; (w * h) as usize];
        let mut out = std::io::BufWriter::new(std::fs::File::create("/tmp/nyprev/video.raw").unwrap());
        let dt = 1.0 / 30.0;
        use std::io::Write;
        while eng.hol.ny_demo >= 0.0 && eng.hol.ny_demo < 17.0 {
            eng.time += dt as f64;
            eng.update_holidays(dt, &world);
            buf.iter_mut().for_each(|p| *p = 0);
            let mut cv = crate::draw::Canvas::empty();
            cv.pix = buf.as_mut_ptr();
            cv.w = w;
            cv.h = h;
            cv.reset_tiles();
            eng.draw_holiday_over(&mut cv, &world);
            for p in &buf {
                out.write_all(&p.to_le_bytes()).unwrap();
            }
        }
    }

    /// для замеров: «буквы» — сплошные прямоугольники примерно размера настоящих (без Python)
    fn fake_text(txt: &str, px: i32, _bold: bool) -> Option<TextMask> {
        let n = txt.chars().count() as i32;
        let (w, h) = ((px as f32 * 0.6 * n as f32) as i32 + 4, (px as f32 * 1.3) as i32 + 4);
        let mut data = vec![0u8; (w * h) as usize];
        for y in (h / 4)..(h * 3 / 4) {
            for x in 2..w - 2 {
                if (x / (px / 2 + 1)) % 2 == 0 {
                    data[(y * w + x) as usize] = 255;
                }
            }
        }
        Some(TextMask { w, h, data })
    }

    /// сколько стоит кадр большого отсчёта (средние по фазам), 1920×1080
    /// cargo +stable test --release -p podokonnik-fx bench_ny -- --ignored --nocapture
    #[test]
    #[ignore]
    fn bench_ny() {
        let (w, h) = (1920, 1080);
        let mut eng = Engine::new(1.0, 8.0, crate::FxSettings { ny_big: true, ..Default::default() }, 3);
        eng.hol.text_fn = Some(fake_text);
        eng.hol.ny_demo = 0.0;
        let world = World {
            vx: 0,
            vy: 0,
            w,
            h,
            mons: vec![Rect { l: 0, t: 0, r: w, b: h }],
            cursor: (0, 0),
            hour: 23,
            now: LocalTime { year: 2026, month: 12, day: 31, hour: 23, minute: 59, sec: 0.0 },
            work: Rect { l: 0, t: 0, r: w, b: h - 48 },
            works: vec![Rect { l: 0, t: 0, r: w, b: h - 48 }],
        };
        let mut buf = vec![0u32; (w * h) as usize];
        let mut cv = crate::draw::Canvas::empty();
        cv.pix = buf.as_mut_ptr();
        cv.w = w;
        cv.h = h;
        cv.reset_tiles();
        let dt = 1.0 / 60.0;
        let (mut sums, mut cnts, mut worst) = ([0f64; 2], [0u32; 2], [0f64; 2]);
        while eng.hol.ny_demo >= 0.0 && eng.hol.ny_demo < 25.0 {
            eng.time += dt as f64;
            eng.update_holidays(dt, &world);
            cv.clear_dirty();
            let t0 = std::time::Instant::now();
            eng.draw_holiday_over(&mut cv, &world);
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            std::mem::swap(&mut cv.tile_prev, &mut cv.tile_now);
            let ph = if eng.hol.ny_demo < 10.5 { 0 } else { 1 };
            sums[ph] += ms;
            cnts[ph] += 1;
            worst[ph] = f64::max(worst[ph], ms);
            if ms > 7.0 {
                eprintln!("  долгий кадр: {:.2} с — {ms:.1} мс", eng.hol.ny_demo);
            }
        }
        for (i, name) in ["отсчёт", "поздравление"].iter().enumerate() {
            eprintln!("{name}: в среднем {:.2} мс, худший кадр {:.1} мс ({} кадров)", sums[i] / cnts[i] as f64, worst[i], cnts[i]);
        }
    }

    #[test]
    fn countdown_to_new_year() {
        let t = LocalTime { year: 2026, month: 12, day: 31, hour: 23, minute: 59, sec: 50.0 };
        assert!((ny_sec_left(&t) - 10.0).abs() < 1e-6);
        let t = LocalTime { year: 2027, month: 1, day: 1, hour: 0, minute: 0, sec: 5.0 };
        assert!((ny_sec_left(&t) + 5.0).abs() < 1e-6);
        assert_eq!(plural_days(1), "день");
        assert_eq!(plural_days(3), "дня");
        assert_eq!(plural_days(11), "дней");
        assert_eq!(plural_days(22), "дня");
    }
}
