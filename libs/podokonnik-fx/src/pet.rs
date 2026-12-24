//! Питомец на подоконнике (как в Подоконнике 5.x): зверёк или птичка живёт на верхних краях окон и на
//! панели задач. Зверёк гуляет, сидит, спит (в домике, если он есть), бежит за курсором и радуется, если его
//! погладить мышкой; птичка прыгает по краю, клюёт, улетает от курсора и возвращается.
//! Части нарисованы картинками (assets/petatlas.png) и перекрашиваются в цвета питомца.
//! 6.1.4: питомца можно взять мышкой (зажать на нём левую кнопку) и перенести: зверёк болтает лапками, а если
//! отпустить — падает (можно и подбросить) и приземляется на окно или панель; птичка вырывается и улетает.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::atlas::{ATLAS_BAND, ATLAS_KMAX, ATLAS_W, HOUSES, SNOW_SPR, SPRITES};
use crate::caps::{CW, Rect};
use crate::draw::Canvas;
use crate::engine::{Engine, World};

const PI: f32 = std::f32::consts::PI;

/// свой питомец: собирается из частей на странице «Питомец»
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PetCfg {
    /// 0 — зверёк, 1 — птичка
    pub kind: i32,
    /// 0 обычное, 1 пушистое, 2 стройное, 3 пухлое
    pub body: i32,
    /// 0 кошачья, 1 собачья, 2 лисья, 3 мишкина
    pub face: i32,
    /// 0 острые, 1 висячие, 2 большие, 3 длинные, 4 круглые
    pub ears: i32,
    /// 0 тонкий, 1 пушистый, 2 помпон, 3 колечком, 4 нет
    pub tail: i32,
    /// 0 обычные, 1 большие, 2 сонные, 3 пуговки
    pub eyes: i32,
    /// 0 однотонный, 1 полоски, 2 пятна, 3 носочки, 4 светлая грудка
    pub pattern: i32,
    /// 0 нет, 1 бантик, 2 ошейник, 3 шапка, 4 шарф, 5 корона
    pub acc: i32,
    /// 0 спокойный, 1 игривый, 2 соня
    pub mood: i32,
    /// размер, процентов
    pub size: i32,
    /// цвета 0xRRGGBB: основной, второй, глаза, аксессуар
    pub c1: u32,
    pub c2: u32,
    pub c3: u32,
    pub c4: u32,
    pub name: String,
}

impl Default for PetCfg {
    fn default() -> Self {
        Self {
            kind: 0,
            body: 0,
            face: 0,
            ears: 0,
            tail: 0,
            eyes: 0,
            pattern: 1,
            acc: 0,
            mood: 0,
            size: 100,
            c1: 0xE88E3E,
            c2: 0xC46224,
            c3: 0x282828,
            c4: 0xD63440,
            name: String::new(),
        }
    }
}

fn rgb(c: u32) -> (f32, f32, f32) {
    (((c >> 16) & 255) as f32, ((c >> 8) & 255) as f32, (c & 255) as f32)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum St {
    Walk,
    Sit,
    Sleep,
    Chase,
    Jump,
    Fall,
    Away,
    FlyIn,
    Home,
    HomeFly,
    /// 6.1.4: держат мышкой
    Held,
}

/// на чём стоит: окно (id сугроба) или нижний край рабочей области монитора
#[derive(Clone, Copy, PartialEq, Debug)]
enum On {
    Cap(isize),
    Mon(usize),
}

#[derive(Clone, Copy)]
struct Spot {
    on: On,
    rel: f32,
    x: f32,
    y: f32,
}

#[derive(Clone, Copy)]
struct Heart {
    x: f32,
    y: f32,
    age: f32,
    z: bool,
}

pub struct Pet {
    pub alive: bool,
    pub st: St,
    timer: f32,
    pub anim: f32,
    idle: f32,
    love: f32,
    heart_t: f32,
    look: f32,
    pub x: f32,
    pub y: f32,
    vx: f32,
    vy: f32,
    pub dir: i32,
    on: On,
    rel: f32,
    // прыжок / перелёт
    j0: (f32, f32),
    j1: (f32, f32),
    jt: f32,
    jdur: f32,
    jon: On,
    jrel: f32,
    last_c: (f32, f32),
    cursor_move_t: f32,
    home_bound: bool,
    /// 6.1.4: где держат — от курсора до лап
    held_off: (f32, f32),
    hearts: Vec<Heart>,
    baked: RefCell<HashMap<u64, Baked>>,
    baked_colors: RefCell<u64>,
    house_baked: RefCell<Option<(i64, Baked)>>,
    snow_baked: RefCell<HashMap<u64, Baked>>,
}

impl Default for Pet {
    fn default() -> Self {
        Self {
            alive: false,
            st: St::Fall,
            timer: 0.0,
            anim: 0.0,
            idle: 0.0,
            love: 0.0,
            heart_t: 0.0,
            look: 0.0,
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            dir: 1,
            on: On::Mon(0),
            rel: 0.0,
            j0: (0.0, 0.0),
            j1: (0.0, 0.0),
            jt: 0.0,
            jdur: 1.0,
            jon: On::Mon(0),
            jrel: 0.0,
            last_c: (0.0, 0.0),
            cursor_move_t: 99.0,
            home_bound: false,
            held_off: (0.0, 0.0),
            hearts: Vec::new(),
            baked: RefCell::new(HashMap::new()),
            baked_colors: RefCell::new(0),
            house_baked: RefCell::new(None),
            snow_baked: RefCell::new(HashMap::new()),
        }
    }
}

/// уже перекрашенная и уменьшенная часть: premultiplied RGBA
struct Baked {
    w: i32,
    h: i32,
    ox: f32,
    oy: f32,
    px: Vec<f32>,
}

// ------------------------------------------------------------------ картинки

fn decode_png(bytes: &[u8], want_rgba: bool) -> Option<(usize, usize, Vec<u8>)> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut r = dec.read_info().ok()?;
    let mut buf = vec![0; r.output_buffer_size()?];
    let info = r.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width as usize, info.height as usize);
    let ch = match info.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        png::ColorType::GrayscaleAlpha => 2,
        _ => 1,
    };
    let want = if want_rgba { 4 } else { 3 };
    let mut out = vec![0u8; w * h * want];
    for i in 0..w * h {
        let p = &buf[i * ch..i * ch + ch];
        let (r, g, b, a) = match ch {
            4 => (p[0], p[1], p[2], p[3]),
            3 => (p[0], p[1], p[2], 255),
            2 => (p[0], p[0], p[0], p[1]),
            _ => (p[0], p[0], p[0], 255),
        };
        out[i * want] = r;
        out[i * want + 1] = g;
        out[i * want + 2] = b;
        if want_rgba {
            out[i * want + 3] = a;
        }
    }
    Some((w, h, out))
}

fn pet_atlas() -> Option<&'static Vec<u8>> {
    static A: OnceLock<Option<Vec<u8>>> = OnceLock::new();
    A.get_or_init(|| {
        let (w, h, px) = decode_png(include_bytes!("../assets/petatlas.png"), false)?;
        (w == ATLAS_W && h >= 3 * ATLAS_BAND).then_some(px)
    })
    .as_ref()
}

fn house_atlas() -> Option<&'static (usize, Vec<u8>)> {
    static A: OnceLock<Option<(usize, Vec<u8>)>> = OnceLock::new();
    A.get_or_init(|| decode_png(include_bytes!("../assets/houseatlas.png"), true).map(|(w, _, px)| (w, px)))
        .as_ref()
}

pub fn snow_atlas() -> Option<&'static (usize, Vec<u8>)> {
    static A: OnceLock<Option<(usize, Vec<u8>)>> = OnceLock::new();
    A.get_or_init(|| decode_png(include_bytes!("../assets/snowatlas.png"), true).map(|(w, _, px)| (w, px)))
        .as_ref()
}

fn spr_index(name: &str) -> Option<usize> {
    SPRITES.iter().position(|s| s.name == name)
}

fn aspect(name: &str) -> f32 {
    spr_index(name).map(|i| SPRITES[i].h as f32 / SPRITES[i].w as f32).unwrap_or(1.0)
}

/// уменьшить RGBA-картинку из атласа до масштаба s (усреднение), premultiplied
fn bake_rgba(atlas: &(usize, Vec<u8>), x: i32, y: i32, w: i32, h: i32, s: f32) -> (i32, i32, Vec<f32>) {
    let (aw, px) = (atlas.0, &atlas.1);
    let bw = ((w as f32 * s).ceil() as i32).max(1);
    let bh = ((h as f32 * s).ceil() as i32).max(1);
    let foot = (1.0 / s).max(1.0);
    let mut out = vec![0.0f32; (bw * bh * 4) as usize];
    for yy in 0..bh {
        for xx in 0..bw {
            let x0 = (xx as f32 / s) as i32;
            let y0 = (yy as f32 / s) as i32;
            let x1 = ((x0 as f32 + foot).ceil() as i32).min(w).max(x0 + 1);
            let y1 = ((y0 as f32 + foot).ceil() as i32).min(h).max(y0 + 1);
            let mut acc = [0.0f32; 4];
            let mut n = 0;
            for sy in y0..y1.min(h) {
                for sx in x0..x1.min(w) {
                    let i = (((y + sy) as usize) * aw + (x + sx) as usize) * 4;
                    if i + 3 >= px.len() {
                        continue;
                    }
                    let a = px[i + 3] as f32 / 255.0;
                    acc[0] += px[i] as f32 * a;
                    acc[1] += px[i + 1] as f32 * a;
                    acc[2] += px[i + 2] as f32 * a;
                    acc[3] += a;
                    n += 1;
                }
            }
            if n > 0 {
                let o = ((yy * bw + xx) * 4) as usize;
                for c in 0..4 {
                    out[o + c] = acc[c] / n as f32;
                }
            }
        }
    }
    (bw, bh, out)
}

/// положить запечённую картинку: точка (ox, oy) картинки попадает в (x, y)
fn blit(cv: &mut Canvas, b: &Baked, x: f32, y: f32, flip: bool, alpha: f32) {
    let x0 = (if flip { x - (b.w as f32 - b.ox) } else { x - b.ox }).round() as i32;
    let y0 = (y - b.oy).round() as i32;
    for yy in 0..b.h {
        for xx in 0..b.w {
            let sx = if flip { b.w - 1 - xx } else { xx };
            let q = &b.px[((yy * b.w + sx) * 4) as usize..((yy * b.w + sx) * 4 + 4) as usize];
            if q[3] > 0.004 {
                cv.blend(x0 + xx, y0 + yy, q[0] / q[3], q[1] / q[3], q[2] / q[3], q[3] * alpha);
            }
        }
    }
}

impl Engine {
    fn pet_cfg(&self) -> &PetCfg {
        &self.set.pet_cfg
    }
    fn pet_scale(&self) -> f32 {
        self.set.pet_cfg.size.clamp(60, 160) as f32 / 100.0
    }
    fn pet_bird(&self) -> bool {
        self.set.pet_cfg.kind == 1
    }
    fn house_on(&self) -> bool {
        (1..=6).contains(&self.set.pet_house)
    }

    // -------------------------------------------------------------- где стоять

    fn surface_at(&self, on: On, rel: f32, w: &World) -> Option<(f32, f32)> {
        let s = self.s;
        match on {
            On::Cap(h) => {
                let c = self.caps.get(&h)?;
                let wi = self.wins.iter().find(|wi| wi.h == h)?;
                let x = c.r.l as f32 + rel;
                if x < c.r.l as f32 + 4.0 * s || x > c.r.r as f32 - 4.0 * s {
                    return None;
                }
                // автоскрываемая панель задач: когда она выезжает, снег с полоски убирается, но питомец
                // стоит дальше на краю экрана — иначе он падал, приземлялся и прыгал обратно без остановки
                if wi.auto_hid {
                    return Some((x, c.r.t as f32));
                }
                let j = (rel / CW as f32) as i32;
                if j < 0 || j >= c.n() || c.vis[j as usize] == 0 {
                    return None;
                }
                Some((x, c.surf_y(j)))
            }
            On::Mon(m) => {
                let wa = w.works.get(m)?;
                Some((rel.clamp(wa.l as f32 + 20.0 * s, wa.r as f32 - 20.0 * s), wa.b as f32))
            }
        }
    }

    fn spots(&mut self, from: (f32, f32), max_dx: f32, max_up: f32, max_down: f32, not: Option<isize>, w: &World) -> Vec<Spot> {
        let s = self.s;
        let mut out = Vec::new();
        let mut tb_spot = false;
        let hs: Vec<isize> = self.wins.iter().map(|wi| wi.h).collect();
        for h in hs {
            if Some(h) == not {
                continue;
            }
            let Some(c) = self.caps.get(&h) else { continue };
            if c.n() < 30 {
                continue;
            }
            let (l, width, taskbar) = (c.r.l as f32, c.r.w() as f32, c.taskbar);
            for _ in 0..6 {
                let x = l + width * (0.08 + 0.84 * self.rng.f());
                let c = &self.caps[&h];
                let j = ((x - l) / CW as f32) as i32;
                if j < 0 || j >= c.n() || c.vis[j as usize] == 0 {
                    continue;
                }
                let y = c.surf_y(j);
                if (x - from.0).abs() > max_dx || y < from.1 - max_up || y > from.1 + max_down {
                    continue;
                }
                out.push(Spot { on: On::Cap(h), rel: x - l, x, y });
                if taskbar {
                    tb_spot = true;
                }
                break;
            }
        }
        if out.is_empty() || self.rng.f() < 0.25 {
            // панели задач нет или на неё не встать — нижний край рабочей области
            let mut any_tb = tb_spot;
            if !any_tb {
                any_tb = self.caps.values().any(|c| {
                    c.taskbar && c.r.w() > 3 * c.r.h() && (c.vis.iter().map(|&v| v as i32).sum::<i32>() * CW) as f32 > 200.0 * s
                });
            }
            if !any_tb {
                for (m, wa) in w.works.iter().enumerate() {
                    if from.0 < wa.l as f32 - max_dx || from.0 > wa.r as f32 + max_dx {
                        continue;
                    }
                    let x = (from.0 + self.rng.range(-max_dx, max_dx) * 0.5).clamp(wa.l as f32 + 40.0 * s, wa.r as f32 - 40.0 * s);
                    let y = wa.b as f32;
                    if y < from.1 - max_up || y > from.1 + max_down {
                        continue;
                    }
                    out.push(Spot { on: On::Mon(m), rel: x, x, y });
                }
            }
        }
        out
    }

    fn jump_to(&mut self, sp: Spot, dur: f32) {
        let p = &mut self.pet;
        p.st = St::Jump;
        p.j0 = (p.x, p.y);
        p.j1 = (sp.x, sp.y);
        p.jt = 0.0;
        p.jdur = dur;
        p.jon = sp.on;
        p.jrel = sp.rel;
        p.dir = if sp.x >= p.x { 1 } else { -1 };
    }

    fn land(&mut self, on: On, rel: f32) {
        let t = self.rng.range(1.0, 3.0);
        let p = &mut self.pet;
        p.on = on;
        p.rel = rel;
        p.vx = 0.0;
        p.vy = 0.0;
        p.st = St::Sit;
        p.timer = t;
    }

    fn pet_spawn(&mut self, w: &World) {
        let keep = std::mem::take(&mut self.pet.hearts);
        let baked = std::mem::take(&mut self.pet.baked);
        let hb = std::mem::take(&mut self.pet.house_baked);
        let sb = std::mem::take(&mut self.pet.snow_baked);
        self.pet = Pet { hearts: keep, baked, house_baked: hb, snow_baked: sb, ..Default::default() };
        self.pet.alive = true;
        self.pet.dir = if self.rng.f() < 0.5 { 1 } else { -1 };
        let c = (w.cursor.0 as f32, w.cursor.1 as f32);
        let sp = self.spots(c, 1e6, 1e6, 1e6, None, w);
        let best = sp
            .iter()
            .find(|s| match s.on {
                On::Mon(_) => true,
                On::Cap(h) => self.caps.get(&h).is_some_and(|c| c.taskbar),
            })
            .copied()
            .or_else(|| (!sp.is_empty()).then(|| sp[(self.rng.next() as usize) % sp.len()]));
        let Some(best) = best else {
            self.pet.alive = false;
            return;
        };
        if self.pet_bird() {
            let s = self.s;
            self.pet.x = best.x - 400.0 * s * self.pet.dir as f32;
            self.pet.y = best.y - 300.0 * s;
            self.jump_to(best, 2.2);
            self.pet.st = St::FlyIn;
        } else {
            self.pet.x = best.x;
            self.pet.y = best.y;
            self.land(best.on, best.rel);
        }
    }

    /// 6.1.4: где питомца можно взять мышкой: (x, y, радиус) в экранных координатах — для хука мыши
    pub fn pet_spot(&self) -> Option<(f32, f32, f32)> {
        if !self.set.pet || !self.pet.alive || matches!(self.pet.st, St::Away | St::Home | St::HomeFly | St::FlyIn) {
            return None;
        }
        let sz = 15.0 * self.s * self.pet_scale();
        if self.pet_bird() {
            Some((self.pet.x, self.pet.y - sz * 0.6, sz * 0.95))
        } else if self.pet.st == St::Sleep {
            Some((self.pet.x, self.pet.y - sz * 0.6, sz * 1.5))
        } else {
            Some((self.pet.x, self.pet.y - sz * 1.0, sz * 1.5))
        }
    }

    /// нажали левую кнопку: попали в питомца — берём его в «руку»
    pub fn pet_grab(&mut self, x: i32, y: i32) -> bool {
        let Some((px, py, r)) = self.pet_spot() else { return false };
        let (dx, dy) = (x as f32 - px, y as f32 - py);
        if dx * dx + dy * dy > r * r {
            return false;
        }
        let p = &mut self.pet;
        p.st = St::Held;
        p.held_off = (p.x - x as f32, p.y - y as f32);
        p.vx = 0.0;
        p.vy = 0.0;
        p.idle = 0.0;
        p.love = 0.0;
        p.home_bound = false;
        true
    }

    /// отпустили: зверёк падает (с той скоростью, с какой его несли), птичка улетает и потом возвращается
    pub fn pet_release(&mut self) -> bool {
        if self.pet.st != St::Held {
            return false;
        }
        let s = self.s;
        let bird = self.pet_bird();
        let p = &mut self.pet;
        if bird {
            p.st = St::Away;
            p.timer = 2.5;
            p.vx = p.dir as f32 * 380.0 * s;
            p.vy = -260.0 * s;
        } else {
            p.st = St::Fall;
            p.vx = p.vx.clamp(-1800.0 * s, 1800.0 * s);
            p.vy = p.vy.clamp(-1400.0 * s, 1400.0 * s);
        }
        true
    }

    fn heart(&mut self, x: f32, y: f32, z: bool) {
        if self.pet.hearts.len() < 30 {
            self.pet.hearts.push(Heart { x, y, age: 0.0, z });
        }
    }

    /// домик: монитор, центр низа, ширина
    fn house_at(&self, w: &World) -> Option<(usize, f32, f32, f32)> {
        if !self.house_on() || w.works.is_empty() {
            return None;
        }
        let s = self.s;
        let mon = w.works.iter().position(|r| *r == w.work).unwrap_or(0);
        let wa = w.works[mon];
        let hw = 66.0 * s * self.pet_scale();
        let left = self.set.pet_house_side == 1;
        let x = if left { wa.l as f32 + hw * 0.5 + 28.0 * s } else { wa.r as f32 - hw * 0.5 - 28.0 * s };
        Some((mon, x, wa.b as f32, hw))
    }

    fn house_door(&self, w: &World) -> (f32, f32) {
        let Some((_, x, y, hw)) = self.house_at(w) else { return (self.pet.x, self.pet.y) };
        let d = &HOUSES[(self.set.pet_house - 1) as usize];
        let h = hw * d.aspect;
        (x - hw * 0.5 + d.door_x * hw, y - h + d.door_y * h)
    }

    // -------------------------------------------------------------- поведение

    pub fn update_pet(&mut self, dt: f32, w: &World) {
        let s = self.s;
        for h in self.pet.hearts.iter_mut() {
            h.age += dt;
            h.y -= 22.0 * s * dt;
            h.x += (h.age * 4.0 + h.y).sin() * 8.0 * s * dt;
        }
        self.pet.hearts.retain(|h| h.age <= 1.6);
        if !self.set.pet {
            self.pet.alive = false;
            return;
        }
        if !self.pet.alive {
            self.pet_spawn(w);
            if !self.pet.alive {
                return;
            }
        }
        let bird = self.pet_bird();
        let k = self.pet_scale();
        let mood = self.pet_cfg().mood;
        let (cx, cy) = (w.cursor.0 as f32, w.cursor.1 as f32);
        {
            let p = &mut self.pet;
            let cmove = (cx - p.last_c.0).hypot(cy - p.last_c.1);
            if cmove > 1.5 {
                p.cursor_move_t = 0.0;
            } else {
                p.cursor_move_t += dt;
            }
            p.last_c = (cx, cy);
            p.anim += dt;
            p.idle += dt;
            p.look = ((cx - p.x) / (200.0 * s)).clamp(-1.0, 1.0);
        }
        // 6.1.4: держат мышкой — едет за курсором, скорость запоминаем для броска
        if self.pet.st == St::Held {
            let p = &mut self.pet;
            let (tx, ty) = (cx + p.held_off.0, cy + p.held_off.1);
            if dt > 0.0 {
                let (vx, vy) = ((tx - p.x) / dt, (ty - p.y) / dt);
                p.vx = p.vx * 0.6 + vx * 0.4;
                p.vy = p.vy * 0.6 + vy * 0.4;
            }
            p.x = tx;
            p.y = ty;
            if p.vx.abs() > 40.0 * s {
                p.dir = if p.vx > 0.0 { 1 } else { -1 };
            }
            return;
        }
        let (dxc, dyc) = (cx - self.pet.x, cy - self.pet.y);
        let dc = dxc.hypot(dyc);

        // прыжок / перелёт
        if matches!(self.pet.st, St::Jump | St::FlyIn) {
            self.pet.jt += dt / self.pet.jdur;
            let t = self.pet.jt.min(1.0);
            if let Some((tx, ty)) = self.surface_at(self.pet.jon, self.pet.jrel, w) {
                self.pet.j1 = (tx, ty);
            }
            let p = &mut self.pet;
            let fly = p.st == St::FlyIn;
            let arc = if fly { 60.0 * s } else { (25.0 * s).max((p.j1.0 - p.j0.0).abs() * 0.25 + (p.j0.1 - p.j1.1).max(0.0) * 0.4) };
            let e = if fly { 1.0 - (1.0 - t) * (1.0 - t) } else { t };
            p.x = p.j0.0 + (p.j1.0 - p.j0.0) * e;
            p.y = p.j0.1 + (p.j1.1 - p.j0.1) * e - arc * 4.0 * t * (1.0 - t);
            if t >= 1.0 {
                let (jon, jrel) = (p.jon, p.jrel);
                if let Some((tx, ty)) = self.surface_at(jon, jrel, w) {
                    self.pet.x = tx;
                    self.pet.y = ty;
                    self.land(jon, jrel);
                } else {
                    self.pet.st = St::Fall;
                    self.pet.vy = 0.0;
                }
            }
            return;
        }
        if self.pet.st == St::Away {
            let p = &mut self.pet;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.vy -= 60.0 * s * dt;
            p.timer -= dt;
            if p.timer <= 0.0 {
                let from = (p.x, p.y);
                let sp = self.spots(from, 1e6, 1e6, 1e6, None, w);
                if sp.is_empty() {
                    self.pet.timer = 3.0;
                    return;
                }
                let target = sp[(self.rng.next() as usize) % sp.len()];
                self.pet.dir = if self.rng.f() < 0.5 { 1 } else { -1 };
                self.pet.x = target.x - self.pet.dir as f32 * 500.0 * s;
                self.pet.y = target.y - 350.0 * s;
                self.jump_to(target, 2.4);
                self.pet.st = St::FlyIn;
            }
            return;
        }
        // в домике
        if matches!(self.pet.st, St::Home | St::HomeFly) {
            let Some((hm, hx, _hy, hw)) = self.house_at(w) else {
                self.pet.st = St::Fall;
                self.pet.vy = 0.0;
                self.pet.home_bound = false;
                return;
            };
            let (dx, dy) = self.house_door(w);
            if self.pet.st == St::HomeFly {
                let p = &mut self.pet;
                p.jt += dt / p.jdur;
                let t = p.jt.min(1.0);
                let e = 1.0 - (1.0 - t) * (1.0 - t);
                p.x = p.j0.0 + (dx - p.j0.0) * e;
                p.y = p.j0.1 + (dy + 6.0 * s * k - p.j0.1) * e - 50.0 * s * 4.0 * t * (1.0 - t);
                p.dir = if dx >= p.j0.0 { 1 } else { -1 };
                if t >= 1.0 {
                    let tm = self.rng.range(40.0, 110.0);
                    self.pet.st = St::Home;
                    self.pet.timer = tm;
                    self.pet.heart_t = 1.0;
                }
                return;
            }
            self.pet.x = dx;
            self.pet.y = dy;
            self.pet.heart_t -= dt;
            if self.pet.heart_t <= 0.0 {
                self.pet.heart_t = 1.3;
                self.heart(dx + 8.0 * s * k, dy - hw * 0.3, true);
            }
            self.pet.timer -= dt;
            let wake = (cx - dx).hypot(cy - dy) < hw * 0.9 && self.pet.cursor_move_t < 0.2;
            if wake || self.pet.timer <= 0.0 {
                let t = self.rng.range(2.0, 4.0);
                let side = if self.set.pet_house_side == 1 { 1 } else { -1 };
                let p = &mut self.pet;
                p.st = St::Sit;
                p.timer = t;
                p.idle = 0.0;
                p.home_bound = false;
                p.on = On::Mon(hm);
                p.dir = side;
                p.rel = hx + side as f32 * hw * 0.75;
                if let Some((tx, ty)) = self.surface_at(self.pet.on, self.pet.rel, w) {
                    self.pet.x = tx;
                    self.pet.y = ty;
                }
            }
            return;
        }
        if self.pet.st == St::Fall {
            let y0 = self.pet.y;
            self.pet.vy += 900.0 * s * dt;
            self.pet.y += self.pet.vy * dt;
            // 6.1.4: подбросили мышкой — летит и вбок, от краёв экрана отскакивает
            if self.pet.vx != 0.0 {
                self.pet.x += self.pet.vx * dt;
                self.pet.vx *= (-1.2 * dt).exp();
                let (l, r) = (w.vx as f32 + 16.0 * s, (w.vx + w.w) as f32 - 16.0 * s);
                if self.pet.x < l || self.pet.x > r {
                    self.pet.x = self.pet.x.clamp(l, r);
                    self.pet.vx = -self.pet.vx * 0.4;
                }
                if self.pet.vx.abs() < 5.0 * s {
                    self.pet.vx = 0.0;
                }
            }
            let (px, py) = (self.pet.x, self.pet.y);
            for wi in &self.wins {
                let Some(c) = self.caps.get(&wi.h) else { continue };
                if px < c.r.l as f32 + 6.0 * s || px > c.r.r as f32 - 6.0 * s {
                    continue;
                }
                let j = ((px - c.r.l as f32) / CW as f32) as i32;
                if j < 0 || j >= c.n() || c.vis[j as usize] == 0 {
                    continue;
                }
                let sy = c.surf_y(j);
                if y0 <= sy + 2.0 && py >= sy {
                    let (h, rel) = (c.h, px - c.r.l as f32);
                    self.pet.y = sy;
                    self.land(On::Cap(h), rel);
                    return;
                }
            }
            for (m, wa) in w.works.iter().enumerate() {
                if px >= wa.l as f32 && px < wa.r as f32 && py >= wa.b as f32 {
                    self.pet.y = wa.b as f32;
                    self.land(On::Mon(m), px);
                    return;
                }
            }
            if py > (w.vy + w.h) as f32 + 200.0 * s {
                self.pet.alive = false; // упал за экран — появится заново
            }
            return;
        }

        // стоит на поверхности
        let Some((sx, sy)) = self.surface_at(self.pet.on, self.pet.rel, w) else {
            if bird {
                let t = self.rng.range(3.0, 8.0);
                self.pet.st = St::Away;
                self.pet.timer = t;
                self.pet.vx = self.pet.dir as f32 * 380.0 * s;
                self.pet.vy = -260.0 * s;
            } else {
                self.pet.st = St::Fall;
                self.pet.vy = 0.0;
            }
            return;
        };
        self.pet.x = sx;
        self.pet.y = sy;
        let (left, right) = match self.pet.on {
            On::Cap(h) => self.caps.get(&h).map(|c| (c.r.l as f32 + 14.0 * s, c.r.r as f32 - 14.0 * s)).unwrap_or((sx, sx)),
            On::Mon(m) => w.works.get(m).map(|wa| (wa.l as f32 + 20.0 * s, wa.r as f32 - 20.0 * s)).unwrap_or((sx, sx)),
        };
        let base = match self.pet.on {
            On::Cap(h) => self.caps.get(&h).map(|c| c.r.l as f32).unwrap_or(0.0),
            On::Mon(_) => 0.0,
        };
        let move_by = |eng: &mut Engine, d: f32| -> bool {
            let nx = (eng.pet.x + d).clamp(left, right);
            if let Some((tx, ty)) = eng.surface_at(eng.pet.on, nx - base, w) {
                eng.pet.rel = nx - base;
                eng.pet.x = tx;
                eng.pet.y = ty;
                true
            } else {
                false
            }
        };

        // гладят: курсор медленно водят по питомцу
        let over = dxc.abs() < 30.0 * s * k && dyc > -42.0 * s * k && dyc < 4.0 * s;
        if !bird && over && self.pet.cursor_move_t < 0.15 {
            self.pet.love = (self.pet.love + dt * 2.0).min(3.0);
            self.pet.idle = 0.0;
            if self.pet.st != St::Sit {
                self.pet.st = St::Sit;
                self.pet.timer = 3.0;
            }
        } else {
            self.pet.love = (self.pet.love - dt * 0.7).max(0.0);
        }
        if self.pet.love > 0.6 {
            self.pet.heart_t -= dt;
            if self.pet.heart_t <= 0.0 {
                self.pet.heart_t = 0.35;
                let (x, y) = (self.pet.x + self.pet.dir as f32 * 16.0 * s * k, self.pet.y - 40.0 * s * k);
                self.heart(x, y, false);
            }
            return;
        }

        if bird {
            if dc < 110.0 * s && self.pet.cursor_move_t < 0.3 {
                let t = self.rng.range(12.0, 25.0);
                let p = &mut self.pet;
                p.st = St::Away;
                p.timer = t;
                p.dir = if dxc > 0.0 { -1 } else { 1 };
                p.vx = p.dir as f32 * 380.0 * s;
                p.vy = -260.0 * s;
                return;
            }
            self.pet.timer -= dt;
            if self.pet.st == St::Walk {
                let hop = self.pet.anim.rem_euclid(0.45);
                if hop < dt {
                    let d = self.pet.dir as f32 * 9.0 * s;
                    if !move_by(self, d) || self.rng.f() < 0.12 {
                        self.pet.dir = -self.pet.dir;
                    }
                }
                if self.pet.timer <= 0.0 {
                    self.pet.st = St::Sit;
                    self.pet.timer = self.rng.range(1.5, 5.0);
                }
            } else if self.pet.timer <= 0.0 {
                if self.house_on() && self.pet.idle > 35.0 && self.rng.f() < 0.3 {
                    let (dx, dy) = self.house_door(w);
                    let p = &mut self.pet;
                    p.st = St::HomeFly;
                    p.j0 = (p.x, p.y);
                    p.jt = 0.0;
                    p.jdur = 0.8 + (dx - p.x).hypot(dy - p.y) / (700.0 * s);
                    return;
                }
                if self.rng.f() < 0.25 {
                    let not = match self.pet.on {
                        On::Cap(h) => Some(h),
                        _ => None,
                    };
                    let sp = self.spots((self.pet.x, self.pet.y), 700.0 * s, 500.0 * s, 500.0 * s, not, w);
                    if !sp.is_empty() {
                        let t = sp[(self.rng.next() as usize) % sp.len()];
                        self.jump_to(t, 1.1);
                        self.pet.st = St::FlyIn;
                        return;
                    }
                }
                self.pet.st = St::Walk;
                self.pet.timer = self.rng.range(2.0, 5.0);
                if self.rng.f() < 0.5 {
                    self.pet.dir = -self.pet.dir;
                }
            }
            return;
        }

        // зверёк: курсор рядом и двигается — бежит к нему
        let chase_r = match mood {
            1 => 520.0,
            2 => 200.0,
            _ => 320.0,
        };
        let near = dxc.abs() < chase_r * s && dyc > -180.0 * s && dyc < 60.0 * s;
        if near && self.pet.cursor_move_t < 0.4 && self.pet.st != St::Sleep {
            self.pet.idle = 0.0;
            if dxc.abs() > 26.0 * s {
                self.pet.st = St::Chase;
                self.pet.dir = if dxc > 0.0 { 1 } else { -1 };
                let d = self.pet.dir as f32 * if mood == 1 { 160.0 } else { 120.0 } * s * dt;
                if !move_by(self, d) || self.pet.x <= left + 1.0 || self.pet.x >= right - 1.0 {
                    self.pet.st = St::Sit;
                    self.pet.timer = 1.0;
                }
            } else if self.pet.st == St::Chase {
                self.pet.st = St::Sit;
                self.pet.timer = self.rng.range(1.5, 3.0);
            }
            return;
        }
        // идёт спать в домик
        if self.pet.home_bound {
            match self.house_at(w) {
                None => self.pet.home_bound = false,
                Some((hm, hx, _, _)) => {
                    if let On::Cap(_) = self.pet.on {
                        // на окне: соскользнуть вниз — упадёт на окно ниже или на панель
                        self.pet.on = On::Mon(usize::MAX);
                        self.pet.y += 4.0 * s;
                        self.pet.st = St::Fall;
                        self.pet.vy = 0.0;
                        return;
                    }
                    if self.pet.on != On::Mon(hm) {
                        let t = if mood == 2 { self.rng.range(60.0, 150.0) } else { self.rng.range(25.0, 70.0) };
                        self.pet.home_bound = false;
                        self.pet.st = St::Sleep;
                        self.pet.timer = t;
                        self.pet.heart_t = 1.0;
                        return;
                    }
                    let dist = (hx - self.pet.x).abs();
                    self.pet.st = if dist > 160.0 * s { St::Chase } else { St::Walk };
                    self.pet.dir = if hx > self.pet.x { 1 } else { -1 };
                    let sp = if dist > 160.0 * s { 130.0 } else { 40.0 } * s;
                    let d = self.pet.dir as f32 * dist.min(sp * dt);
                    if dist < 5.0 * s || !move_by(self, d) {
                        let t = if mood == 2 { self.rng.range(60.0, 150.0) } else { self.rng.range(30.0, 80.0) };
                        self.pet.st = St::Home;
                        self.pet.timer = t;
                        self.pet.heart_t = 1.2;
                        self.pet.home_bound = false;
                    }
                    return;
                }
            }
        }
        if self.pet.st == St::Sleep {
            if dc < 90.0 * s && self.pet.cursor_move_t < 0.2 {
                self.pet.st = St::Sit;
                self.pet.timer = 2.0;
                self.pet.idle = 0.0;
                return;
            }
            self.pet.heart_t -= dt;
            if self.pet.heart_t <= 0.0 {
                self.pet.heart_t = 1.1;
                let (x, y) = (self.pet.x + self.pet.dir as f32 * 10.0 * s * k, self.pet.y - 22.0 * s * k);
                self.heart(x, y, true);
            }
            self.pet.timer -= dt;
            if self.pet.timer <= 0.0 {
                self.pet.st = St::Sit;
                self.pet.timer = 2.0;
                self.pet.idle = 0.0;
            }
            return;
        }
        if self.pet.st == St::Chase {
            self.pet.st = St::Sit;
            self.pet.timer = self.rng.range(2.0, 4.0);
        }
        self.pet.timer -= dt;
        if self.pet.st == St::Walk {
            let sp = match mood {
                1 => 52.0,
                2 => 26.0,
                _ => 36.0,
            };
            let d = self.pet.dir as f32 * sp * s * dt;
            if !move_by(self, d) || self.pet.x <= left + 1.0 || self.pet.x >= right - 1.0 {
                self.pet.dir = -self.pet.dir;
            }
            if self.pet.timer <= 0.0 {
                self.pet.st = St::Sit;
                self.pet.timer = self.rng.range(3.0, 8.0);
            }
        } else if self.pet.st == St::Sit && self.pet.timer <= 0.0 {
            let sleep_after = match mood {
                2 => 12.0,
                1 => 90.0,
                _ => 40.0,
            };
            let sleepy = self.pet.idle > sleep_after && self.rng.f() < if mood == 2 { 0.75 } else { 0.4 };
            if sleepy && self.house_on() {
                self.pet.home_bound = true;
                self.pet.st = St::Walk;
                self.pet.timer = 30.0;
            } else if sleepy {
                let t = if mood == 2 { self.rng.range(60.0, 150.0) } else { self.rng.range(25.0, 70.0) };
                self.pet.st = St::Sleep;
                self.pet.timer = t;
                self.pet.heart_t = 1.0;
            } else {
                self.pet.st = St::Walk;
                self.pet.timer = self.rng.range(3.0, 9.0);
                if self.rng.f() < 0.5 {
                    self.pet.dir = -self.pet.dir;
                }
            }
        }
    }

    // -------------------------------------------------------------- рисование

    fn bake(&self, si: usize, sc: f32, k: f32) -> Option<std::cell::Ref<'_, Baked>> {
        let atlas = pet_atlas()?;
        let g = self.pet_cfg();
        let colors = ((g.c1 as u64) << 32 | g.c2 as u64) ^ ((g.c3 as u64) << 16) ^ ((g.c4 as u64) << 40);
        {
            let mut bc = self.pet.baked_colors.borrow_mut();
            let mut cache = self.pet.baked.borrow_mut();
            if *bc != colors || cache.len() > 400 {
                cache.clear();
                *bc = colors;
            }
        }
        let qs = ((sc * 128.0).round() as u64).max(1);
        let qk = (k * 100.0).round() as u64;
        let key = ((si as u64) << 40) | (qk << 24) | qs;
        if !self.pet.baked.borrow().contains_key(&key) {
            let d = &SPRITES[si];
            let s = qs as f32 / 128.0;
            let bw = ((d.w as f32 * s).ceil() as i32).max(1);
            let bh = ((d.h as f32 * s).ceil() as i32).max(1);
            let mut px = vec![0.0f32; (bw * bh * 4) as usize];
            let kk = ATLAS_KMAX / 255.0;
            let cols = [rgb(g.c1), rgb(g.c2), rgb(g.c3), rgb(g.c4)];
            let band = ATLAS_BAND * ATLAS_W * 3;
            let foot = (1.0 / s).max(1.0);
            for y in 0..bh {
                for x in 0..bw {
                    let (sx0, sy0) = (x as f32 / s, y as f32 / s);
                    let (x0, y0) = (sx0 as i32, sy0 as i32);
                    let x1 = ((sx0 + foot).ceil() as i32).min(d.w).max(x0 + 1);
                    let y1 = ((sy0 + foot).ceil() as i32).min(d.h).max(y0 + 1);
                    let mut acc = [0.0f32; 4];
                    let mut n = 0;
                    for yy in y0..y1.min(d.h) {
                        for xx in x0..x1.min(d.w) {
                            let i0 = (((d.y + yy) as usize) * ATLAS_W + (d.x + xx) as usize) * 3;
                            let (p0, p1, p2) = (i0, i0 + band, i0 + 2 * band);
                            if p2 + 2 >= atlas.len() {
                                continue;
                            }
                            let w4 = [atlas[p0] as f32 * kk, atlas[p0 + 1] as f32 * kk, atlas[p0 + 2] as f32 * kk, atlas[p1] as f32 * kk];
                            let a = atlas[p1 + 1] as f32 / 255.0;
                            let mut c = [atlas[p2] as f32, atlas[p2 + 1] as f32, atlas[p2 + 2] as f32];
                            for (ci, col) in cols.iter().enumerate() {
                                c[0] += w4[ci] * col.0;
                                c[1] += w4[ci] * col.1;
                                c[2] += w4[ci] * col.2;
                            }
                            acc[0] += c[0] * k;
                            acc[1] += c[1] * k;
                            acc[2] += c[2] * k;
                            acc[3] += a;
                            n += 1;
                        }
                    }
                    if n > 0 {
                        let o = ((y * bw + x) * 4) as usize;
                        for c in 0..4 {
                            px[o + c] = acc[c] / n as f32;
                        }
                    }
                }
            }
            self.pet.baked.borrow_mut().insert(key, Baked { w: bw, h: bh, ox: 0.0, oy: 0.0, px });
        }
        Some(std::cell::Ref::map(self.pet.baked.borrow(), |m| &m[&key]))
    }

    /// нарисовать часть: точка крепления (piv 'c' или 'n' — шея) попадает в (x, y);
    /// size — высота (или ширина при by_w), rot — поворот вокруг точки, flip — отражение
    #[allow(clippy::too_many_arguments)]
    fn spr(&self, cv: &mut Canvas, name: &str, x: f32, y: f32, size: f32, by_w: bool, rot: f32, flip: bool, k: f32, piv: char) {
        let Some(si) = spr_index(name) else { return };
        let d = &SPRITES[si];
        let sc = if by_w { size / d.w as f32 } else { size / d.h as f32 };
        if sc <= 0.01 {
            return;
        }
        let Some(b) = self.bake(si, sc, k) else { return };
        let bs = b.w as f32 / d.w as f32;
        let (pvx, pvy) = if piv == 'n' { (d.nx * d.w as f32 * bs, d.ny * d.h as f32 * bs) } else { (d.px * d.w as f32 * bs, d.py * d.h as f32 * bs) };
        let fix = sc / bs;
        let (cs, sn) = (rot.cos(), rot.sin());
        let (mut minx, mut miny, mut maxx, mut maxy) = (1e9f32, 1e9f32, -1e9f32, -1e9f32);
        for c in 0..4 {
            let mut u = (if c & 1 == 1 { b.w as f32 } else { 0.0 }) - pvx;
            let v = ((if c & 2 == 2 { b.h as f32 } else { 0.0 }) - pvy) * fix;
            u *= fix * if flip { -1.0 } else { 1.0 };
            let (xx, yy) = (x + u * cs - v * sn, y + u * sn + v * cs);
            minx = minx.min(xx);
            maxx = maxx.max(xx);
            miny = miny.min(yy);
            maxy = maxy.max(yy);
        }
        let (ix0, ix1) = ((minx.floor() as i32).max(0), (maxx.ceil() as i32).min(cv.w - 1));
        let (iy0, iy1) = ((miny.floor() as i32).max(0), (maxy.ceil() as i32).min(cv.h - 1));
        let inv = 1.0 / fix;
        for py in iy0..=iy1 {
            for px in ix0..=ix1 {
                let (rx, ry) = (px as f32 + 0.5 - x, py as f32 + 0.5 - y);
                let mut u = (rx * cs + ry * sn) * inv;
                let v = (-rx * sn + ry * cs) * inv;
                if flip {
                    u = -u;
                }
                let (bx, by) = (u + pvx - 0.5, v + pvy - 0.5);
                let (x0, y0) = (bx.floor() as i32, by.floor() as i32);
                if x0 < -1 || y0 < -1 || x0 >= b.w || y0 >= b.h {
                    continue;
                }
                let (fx, fy) = (bx - x0 as f32, by - y0 as f32);
                let mut acc = [0.0f32; 4];
                for j in 0..4 {
                    let (sx, sy) = (x0 + (j & 1), y0 + (j >> 1));
                    if sx < 0 || sy < 0 || sx >= b.w || sy >= b.h {
                        continue;
                    }
                    let wgt = (if j & 1 == 1 { fx } else { 1.0 - fx }) * (if j >> 1 == 1 { fy } else { 1.0 - fy });
                    let o = ((sy * b.w + sx) * 4) as usize;
                    for c in 0..4 {
                        acc[c] += b.px[o + c] * wgt;
                    }
                }
                if acc[3] > 0.004 {
                    cv.blend(px, py, acc[0] / acc[3], acc[1] / acc[3], acc[2] / acc[3], acc[3]);
                }
            }
        }
    }

    /// картинка из атласа снеговиков (шапка Деда Мороза): (ax, ay) — точка крепления, size — размер
    pub fn snow_spr(&self, cv: &mut Canvas, si: usize, ax: f32, ay: f32, size: f32, flip: bool) -> bool {
        let Some(atlas) = snow_atlas() else { return false };
        if size < 1.0 || si >= SNOW_SPR.len() {
            return false;
        }
        let d = &SNOW_SPR[si];
        let key = ((si as u64) << 32) | (size * 4.0).round() as u64;
        if !self.pet.snow_baked.borrow().contains_key(&key) {
            let s = (size * 4.0).round() / 4.0 / d.size;
            let (w, h, px) = bake_rgba(atlas, d.x, d.y, d.w, d.h, s);
            let mut cache = self.pet.snow_baked.borrow_mut();
            if cache.len() > 120 {
                cache.clear();
            }
            cache.insert(key, Baked { w, h, ox: d.ax * s, oy: d.ay * s, px });
        }
        let cache = self.pet.snow_baked.borrow();
        blit(cv, &cache[&key], ax, ay, flip, 1.0);
        true
    }

    fn ears(&self, cv: &mut Canvas, hx: f32, hy: f32, hr: f32, dir: f32, front: bool) {
        let e = self.pet_cfg().ears;
        if e == 1 {
            if front {
                self.spr(cv, "ear1", hx - dir * hr * 0.12, hy - hr * 0.7, hr * 1.55, false, 0.0, dir < 0.0, 0.82, 'c');
            }
            return;
        }
        if front {
            return;
        }
        const HK: [f32; 5] = [1.0, 0.0, 1.5, 2.0, 0.62];
        let n = format!("ear{e}");
        let h = hr * HK[e.clamp(0, 4) as usize];
        let by = hy - hr * if e == 4 { 0.62 } else { 0.55 };
        self.spr(cv, &n, hx - dir * hr * 0.42, by, h, false, -dir * 0.32, dir < 0.0, 0.8, 'c');
        self.spr(cv, &n, hx + dir * hr * 0.18, by - hr * 0.08, h, false, dir * 0.12, dir < 0.0, 1.0, 'c');
    }

    #[allow(clippy::too_many_arguments)]
    fn eyes(&self, cv: &mut Canvas, hx: f32, hy: f32, hr: f32, dir: f32, look: f32, closed: bool) {
        let g = self.pet_cfg();
        let n = if closed { "eyeC".to_string() } else { format!("eye{}", g.eyes) };
        const EW: [f32; 4] = [0.36, 0.46, 0.4, 0.24];
        let ww = if closed { hr * 0.42 } else { hr * EW[g.eyes.clamp(0, 3) as usize] };
        let lx = look * hr * 0.05;
        if g.face == 1 || g.face == 2 {
            self.spr(cv, &n, hx + dir * hr * 0.42 + lx, hy - hr * 0.22, ww, true, 0.0, dir < 0.0, 1.0, 'c');
        } else {
            let ey = hy - hr * if g.face == 3 { 0.18 } else { 0.12 };
            self.spr(cv, &n, hx + dir * hr * 0.08 + lx, ey, ww * 0.9, true, 0.0, dir < 0.0, 1.0, 'c');
            self.spr(cv, &n, hx + dir * hr * 0.58 + lx, ey, ww, true, 0.0, dir < 0.0, 1.0, 'c');
        }
    }

    fn head_acc(&self, cv: &mut Canvas, hx: f32, hy: f32, hr: f32, dir: f32) {
        if self.ny_dress_on() && self.snow_spr(cv, 21, hx + dir * hr * 0.12, hy - hr * 0.5, hr * 2.25, dir < 0.0) {
            return; // в новогодние дни — колпак Деда Мороза
        }
        match self.pet_cfg().acc {
            1 => self.spr(cv, "acc1", hx - dir * hr * 0.45, hy - hr * 0.78, hr * 0.85, true, -dir * 0.35, dir < 0.0, 1.0, 'c'),
            3 => self.spr(cv, "acc3", hx + dir * hr * 0.05, hy - hr * 0.38, hr * 1.75, true, dir * 0.08, dir < 0.0, 1.0, 'c'),
            5 => self.spr(cv, "acc5", hx, hy - hr * 0.82, hr, true, dir * 0.1, dir < 0.0, 1.0, 'c'),
            _ => {}
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn neck_acc(&self, cv: &mut Canvas, nx: f32, ny: f32, hr: f32, dir: f32, rot: f32) {
        match self.pet_cfg().acc {
            2 => self.spr(cv, "acc2", nx, ny, hr * 1.25, true, rot, dir < 0.0, 1.0, 'c'),
            4 => self.spr(cv, "acc4", nx, ny, hr * 1.4, true, rot, dir < 0.0, 1.0, 'c'),
            _ => {}
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn head(&self, cv: &mut Canvas, hx: f32, hy: f32, hr: f32, dir: f32, look: f32, closed: bool) {
        let g = self.pet_cfg();
        const PAT: [i32; 5] = [0, 1, 2, 0, 4];
        self.ears(cv, hx, hy, hr, dir, false);
        let n = format!("head{}_{}", g.face, PAT[g.pattern.clamp(0, 4) as usize]);
        self.spr(cv, &n, hx, hy, hr * 2.0, false, 0.0, dir < 0.0, 1.0, 'c');
        self.eyes(cv, hx, hy, hr, dir, look, closed);
        self.ears(cv, hx, hy, hr, dir, true);
        self.head_acc(cv, hx, hy, hr, dir);
    }

    #[allow(clippy::too_many_arguments)]
    fn tail(&self, cv: &mut Canvas, x: f32, y: f32, s: f32, dir: f32, wag: f32, rot0: f32) {
        let t = self.pet_cfg().tail;
        if t == 4 {
            return;
        }
        if t == 2 {
            self.spr(cv, "tail2", x - dir * s * 0.1, y, s * 0.62, false, 0.0, dir < 0.0, 1.0, 'c');
            return;
        }
        const TH: [f32; 4] = [1.3, 1.5, 0.0, 0.95];
        let n = format!("tail{t}");
        self.spr(cv, &n, x, y, s * TH[t.clamp(0, 3) as usize], false, -dir * (rot0 + wag), dir > 0.0, 1.0, 'c');
    }

    fn draw_beast(&self, cv: &mut Canvas, w: &World) {
        const PAT: [i32; 5] = [0, 1, 2, 0, 4];
        const SITPAT: [i32; 5] = [0, 1, 2, 3, 4];
        const TW: [f32; 4] = [2.5, 2.6, 2.9, 2.3];
        const LEG: [f32; 4] = [1.0, 0.95, 1.15, 0.72];
        const SITH: [f32; 4] = [2.15, 2.2, 2.4, 2.05];
        const LW: [f32; 4] = [2.6, 2.7, 2.95, 2.4];
        let p = &self.pet;
        let g = self.pet_cfg();
        let s = 15.0 * self.s * self.pet_scale();
        let x = p.x - w.vx as f32;
        let y = p.y - w.vy as f32 + s * 0.22;
        let dir = p.dir as f32;
        let hr = s * 0.62;
        let b = g.body.clamp(0, 3) as usize;
        let pat = g.pattern.clamp(0, 4) as usize;
        let love = p.love > 0.6;
        if p.st == St::Sleep {
            let n = format!("sleep{}_{}", b, PAT[pat]);
            let ww = s * LW[b];
            let hh = ww * aspect(&n);
            let br = 1.0 + 0.03 * (p.anim * 2.2).sin();
            if g.tail == 2 {
                self.spr(cv, "tail2", x - dir * ww * 0.46, y - hh * 0.35, s * 0.55, false, 0.0, false, 1.0, 'c');
            }
            self.spr(cv, &n, x, y - hh * br / 2.0, ww, true, 0.0, dir < 0.0, 1.0, 'c');
            if g.tail == 0 || g.tail == 1 {
                let (tn, ts, tr) = if g.tail == 1 { ("tail1", 1.25, 0.85) } else { ("tail0", 1.15, 1.0) };
                self.spr(cv, tn, x - dir * ww * 0.42, y - hh * 0.06, s * ts, false, dir * tr, dir < 0.0, 1.0, 'c');
            }
            self.head(cv, x + dir * ww * 0.36, y - hh * 0.55, hr * 0.92, dir, 0.0, true);
            return;
        }
        if p.st == St::Sit || love {
            let n = format!("sit{}_{}", b, SITPAT[pat]);
            let hh = s * SITH[b];
            let ww = hh / aspect(&n);
            let (nkx, nky) = spr_index(&n).map(|i| (SPRITES[i].nx, SPRITES[i].ny)).unwrap_or((0.75, 0.0));
            let (nx, ny) = (x + dir * (nkx - 0.5) * ww, y - hh + nky * hh);
            let tw = (p.anim * if love { 1.0 } else { 2.0 }).sin() * 0.12;
            self.tail(cv, x - dir * ww * 0.32, y - hh * 0.12, s, dir, tw, 0.35);
            self.spr(cv, &n, x, y, hh, false, 0.0, dir < 0.0, 1.0, 'c');
            let (hx, hy) = (nx + dir * hr * 0.05, ny - hr * 0.6);
            self.head(cv, hx, hy, hr, dir, p.look, love && g.face != 1);
            self.neck_acc(cv, hx - dir * hr * 0.1, hy + hr * 0.82, hr, dir, 0.0);
            return;
        }
        // идёт или бежит
        let n = format!("torso{}_{}", b, PAT[pat]);
        let ww = s * TW[b];
        let hh = ww * aspect(&n);
        let run = if p.st == St::Chase { 1.6 } else { 1.0 };
        let ph = p.anim * 9.0 * run;
        let bob = ph.sin().abs() * s * 0.05;
        let leg_vis = s * 0.62 * LEG[b];
        let body_bot = y - leg_vis - bob;
        let cy = body_bot - hh / 2.0;
        let leg_top = body_bot - hh * 0.32;
        let leg_len = y - leg_top;
        let leg = if g.pattern == 3 { "leg3" } else { "leg0" };
        let lx = [ww * 0.3, ww * 0.3 - s * 0.32, -ww * 0.3 + s * 0.3, -ww * 0.3];
        for is_far in [true, false] {
            for (i, l) in lx.iter().enumerate() {
                if (i % 2 == 0) != is_far {
                    continue;
                }
                let sw = (ph + if i % 2 == 1 { PI } else { 0.0 } + if i < 2 { 0.0 } else { PI * 0.5 }).sin() * 0.32 * run.min(1.3);
                self.spr(cv, leg, x + dir * l, leg_top, leg_len, false, -dir * sw, dir < 0.0, if is_far { 0.78 } else { 1.0 }, 'c');
            }
        }
        self.tail(cv, x - dir * ww * 0.42, cy - hh * 0.05, s, dir, (p.anim * 3.0).sin() * 0.12, 0.2);
        self.spr(cv, &n, x, cy, ww, true, 0.0, dir < 0.0, 1.0, 'c');
        let (hx, hy) = (x + dir * ww * 0.4, cy - hh * 0.42 - hr * 0.2);
        self.head(cv, hx, hy, hr, dir, p.look, false);
        self.neck_acc(cv, hx - dir * hr * 0.35, hy + hr * 0.78, hr, dir, dir * 0.45);
    }

    fn draw_bird(&self, cv: &mut Canvas, w: &World) {
        let p = &self.pet;
        let g = self.pet_cfg();
        let sb = 9.0 * self.s * self.pet_scale();
        let x = p.x - w.vx as f32;
        let y = p.y - w.vy as f32 + sb * 0.2;
        let dir = p.dir as f32;
        let ww = sb * 2.7;
        if matches!(p.st, St::FlyIn | St::Jump | St::Away | St::HomeFly) {
            self.spr(cv, "bird_fly", x, y - sb * 1.2 + (p.anim * 10.0).sin() * sb * 0.2, ww, true, 0.0, dir < 0.0, 1.0, 'c');
            return;
        }
        let hop = if p.st == St::Walk { ((p.anim.rem_euclid(0.45) / 0.45) * PI).sin().abs() * sb * 0.8 } else { 0.0 };
        let peck = p.st == St::Sit && (p.anim * 3.0).sin() > 0.2;
        self.spr(cv, if peck { "bird_peck" } else { "bird_stand" }, x, y - hop, ww, true, 0.0, dir < 0.0, 1.0, 'c');
        if !peck && ((g.acc != 0 && g.acc != 2 && g.acc != 4) || self.ny_dress_on()) {
            let hh = ww * aspect("bird_stand");
            self.head_acc(cv, x + dir * ww * 0.2, y - hop - hh * 0.8, ww * 0.17, dir);
        }
    }

    /// домик на панели задач (и ёлочка у него в новогодние дни)
    fn draw_house(&self, cv: &mut Canvas, w: &World) {
        let Some((_, x, y, hw)) = self.house_at(w) else { return };
        let Some(atlas) = house_atlas() else { return };
        let si = (self.set.pet_house - 1) as usize;
        let d = &HOUSES[si];
        let key = si as i64 * 100000 + (hw * 2.0).round() as i64;
        let need = self.pet.house_baked.borrow().as_ref().is_none_or(|(k, _)| *k != key);
        if need {
            let s = ((hw * 2.0).round() * 0.5) / d.size;
            let (bw, bh, px) = bake_rgba(atlas, d.x, d.y, d.w, d.h, s);
            *self.pet.house_baked.borrow_mut() = Some((key, Baked { w: bw, h: bh, ox: d.ax * s, oy: d.ay * s, px }));
        }
        if let Some((_, b)) = self.pet.house_baked.borrow().as_ref() {
            blit(cv, b, x - w.vx as f32, y - w.vy as f32, false, 1.0);
        }
        if self.ny_dress_on() {
            let tx = if self.set.pet_house_side == 1 { x + hw * 0.5 + hw * 0.42 } else { x - hw * 0.5 - hw * 0.42 };
            self.ny_tree(cv, tx - w.vx as f32, y - w.vy as f32, hw * 1.25);
        }
    }

    fn ny_tree(&self, cv: &mut Canvas, x: f32, y: f32, h: f32) {
        let t = self.time as f32;
        let ww = h * 0.62;
        crate::dozer::fill_rect(cv, x - h * 0.05, y - h * 0.14, x + h * 0.05, y, 110.0, 70.0, 40.0);
        for k in 0..3 {
            let kf = k as f32;
            let top = y - h * (0.98 - kf * 0.26);
            let bot = y - h * (0.48 - kf * 0.17) + if k == 2 { h * 0.04 } else { 0.0 };
            let half = ww * (0.30 + kf * 0.11);
            crate::holidays::poly(cv, &[x, x - half, x + half], &[top, bot, bot], (34.0 + kf * 6.0, 110.0 + kf * 10.0, 62.0 + kf * 4.0), 1.0);
            let mid = top + (bot - top) * 0.5;
            crate::holidays::poly(cv, &[x, x - half * 0.5, x + half * 0.08], &[top, mid, mid], (60.0, 140.0, 80.0), 0.35);
            let mut u = -half;
            while u <= half {
                cv.disc(x + u, bot - h * 0.012 + (u * 0.7).sin() * h * 0.01, h * 0.028, 245.0, 250.0, 255.0, 0.95, 1.0, 0.0);
                u += (h * 0.035).max(1.5);
            }
        }
        for i in 0..14 {
            let f = (i as f32 + 0.5) / 14.0;
            let yy = y - h * (0.9 - f * 0.72);
            let half = ww * (0.12 + f * 0.36);
            let xx = x + (f * 13.0).sin() * half * 0.8;
            let br = 0.35 + 0.65 * (0.5 + 0.5 * (t * 2.4 - i as f32 * 0.9).sin()).clamp(0.0, 1.0);
            let c = crate::holidays::garland_color(self.set.garland_color, i as usize);
            let m = 0.6 + 0.4 * br;
            cv.disc(xx, yy, h * 0.05 * br, c.0, c.1, c.2, 0.25 * br, h * 0.03, 0.0);
            cv.disc(xx, yy, (h * 0.018).max(1.0), c.0 * m, c.1 * m, c.2 * m, 1.0, 1.0, 0.0);
        }
        let sy = y - h;
        let p = 0.85 + 0.15 * (t * 2.0).sin();
        cv.disc(x, sy, h * 0.12 * p, 255.0, 220.0, 120.0, 0.15, h * 0.08, 0.0);
        crate::holidays::star(cv, x, sy, h * 0.075, 0.0, (255., 210., 70.), 1.0);
    }

    /// спит в домике — из входа выглядывает голова
    fn draw_peek(&self, cv: &mut Canvas, w: &World) {
        let Some((_, hx, hy, hw)) = self.house_at(w) else { return };
        let d = &HOUSES[(self.set.pet_house - 1) as usize];
        let p = &self.pet;
        let s = self.s;
        let hh = hw * d.aspect;
        let top = hy - hh;
        let dx = hx - hw * 0.5 + d.door_x * hw - w.vx as f32;
        let d_top = top + d.door_top * hh - w.vy as f32;
        let d_bot = top + d.door_bottom * hh - w.vy as f32;
        let d_half = d.door_w * hw * 0.5;
        let cdx = w.cursor.0 as f32 - (dx + w.vx as f32);
        let cdy = w.cursor.1 as f32 - (d_bot + w.vy as f32);
        let awake = cdx.hypot(cdy) < hw * 3.0;
        let look = (cdx / (200.0 * s)).clamp(-1.0, 1.0);
        let mut dir = if self.set.pet_house_side == 1 { 1.0 } else { -1.0 };
        if awake {
            dir = if cdx >= 0.0 { 1.0 } else { -1.0 };
        }
        let breath = (p.anim * 2.2).sin() * 0.6 * s;
        let saved = (cv.clip_y, cv.clip_x0, cv.clip_x1);
        cv.clip_y = d_bot.ceil() as i32;
        if self.pet_bird() {
            let sb = 9.0 * s * self.pet_scale();
            let ww = sb * 2.7;
            let hb = ww * aspect("bird_stand");
            let ccy = (d_top + d_bot) * 0.5;
            cv.clip_x0 = (dx - d_half).floor() as i32;
            cv.clip_x1 = (dx + d_half).ceil() as i32;
            self.spr(cv, "bird_stand", dx - dir * ww * 0.2, ccy + hb * 0.62 + breath, ww, true, 0.0, dir < 0.0, 1.0, 'c');
        } else {
            let sz = 15.0 * s * self.pet_scale();
            let hr = (sz * 0.62).min(d_half * 0.95);
            cv.clip_x0 = (dx - d_half * 1.35).floor() as i32;
            cv.clip_x1 = (dx + d_half * 1.35).ceil() as i32;
            let (hcx, hcy) = (dx + dir * hr * 0.12, d_bot - hr * 0.88 + breath);
            self.head(cv, hcx, hcy, hr, dir, if awake { look } else { 0.0 }, !awake);
            cv.clip_y = saved.0;
            let pw = hr * 0.42;
            let c = rgb(self.pet_cfg().c1);
            cv.disc(hcx - hr * 0.42, d_bot - pw * 0.35, pw * 0.55, c.0, c.1, c.2, 1.0, 1.0, 0.18);
            cv.disc(hcx + hr * 0.42, d_bot - pw * 0.35, pw * 0.55, c.0, c.1, c.2, 1.0, 1.0, 0.18);
        }
        cv.clip_y = saved.0;
        cv.clip_x0 = saved.1;
        cv.clip_x1 = saved.2;
    }

    pub fn draw_pet(&self, cv: &mut Canvas, w: &World) {
        if self.set.pet {
            self.draw_house(cv, w);
        }
        let s = self.s;
        for h in &self.pet.hearts {
            let a = (1.6 - h.age).clamp(0.0, 1.0) * (h.age * 4.0).clamp(0.0, 1.0);
            let (x, y) = (h.x - w.vx as f32, h.y - w.vy as f32);
            if h.z {
                let sz = (5.0 + h.age * 4.0) * s;
                cv.thin_line(x, y, x + sz, y, 230.0, 235.0, 255.0, a);
                cv.thin_line(x + sz, y, x, y + sz, 230.0, 235.0, 255.0, a);
                cv.thin_line(x, y + sz, x + sz, y + sz, 230.0, 235.0, 255.0, a);
            } else {
                crate::holidays::heart_pub(cv, x, y, 4.5 * s, (255., 90., 120.), a, 0.0);
            }
        }
        if !self.pet.alive || !self.set.pet {
            return;
        }
        if self.pet.st == St::Home {
            self.draw_peek(cv, w);
            return;
        }
        if self.pet_bird() {
            self.draw_bird(cv, w);
        } else {
            self.draw_beast(cv, w);
        }
    }

    /// спокойный питомец: во сне и дома меняется только дыхание, сидя — хвост и взгляд
    pub fn pet_calm_fps(&self) -> Option<u32> {
        if !self.pet.alive || !self.pet.hearts.is_empty() {
            return None;
        }
        match self.pet.st {
            St::Sleep | St::Home => Some(12),
            St::Sit => Some(20),
            _ => None,
        }
    }

    /// питомцу нужны частые кадры
    pub fn pet_busy(&self) -> bool {
        self.set.pet || !self.pet.hearts.is_empty()
    }
}

/// для тестов
pub fn work_rects(mons: &[Rect]) -> Vec<Rect> {
    mons.to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atlases_decode() {
        assert!(pet_atlas().is_some(), "petatlas.png");
        assert!(house_atlas().is_some(), "houseatlas.png");
        assert!(snow_atlas().is_some(), "snowatlas.png");
        for n in ["torso0_0", "sit0_0", "sleep0_0", "head0_0", "ear0", "eye0", "eyeC", "tail0", "leg0", "bird_fly", "bird_stand", "bird_peck"] {
            assert!(spr_index(n).is_some(), "{n}");
        }
    }

    #[test]
    fn pet_lives_and_draws_without_panics() {
        let r = Rect { l: 0, t: 0, r: 800, b: 600 };
        let wa = Rect { l: 0, t: 0, r: 800, b: 560 };
        let w = World {
            vx: 0,
            vy: 0,
            w: 800,
            h: 600,
            mons: vec![r],
            cursor: (300, 540),
            hour: 12,
            now: crate::holidays::LocalTime { year: 2026, month: 12, day: 20, hour: 12, ..Default::default() },
            work: wa,
            works: vec![wa],
        };
        for kind in 0..2 {
            let set = crate::FxSettings {
                pet: true,
                pet_house: 1,
                pet_cfg: PetCfg { kind, acc: 2, ..Default::default() },
                ..Default::default()
            };
            let mut eng = Engine::new(1.0, 8.0, set, 7);
            let mut buf = vec![0u32; 800 * 600];
            let mut cv = Canvas::empty();
            cv.pix = buf.as_mut_ptr();
            cv.w = 800;
            cv.h = 600;
            cv.reset_tiles();
            for i in 0..600 {
                let mut ww = w.clone();
                ww.cursor = (200 + (i % 300), 540);
                eng.update(1.0 / 30.0, &ww);
                if i % 20 == 0 {
                    eng.draw(&mut cv, &ww);
                }
            }
            assert!(eng.pet.alive);
            assert!(buf.iter().any(|&p| p != 0), "что-то нарисовано");
        }
    }

    #[test]
    fn pet_can_be_grabbed_and_thrown() {
        let r = Rect { l: 0, t: 0, r: 1920, b: 1080 };
        let wd = World {
            vx: 0,
            vy: 0,
            w: 1920,
            h: 1080,
            mons: vec![r],
            cursor: (300, 540),
            hour: 12,
            now: crate::holidays::LocalTime { year: 2026, month: 12, day: 18, hour: 12, minute: 0, sec: 0.0 },
            work: Rect { b: 1040, ..r },
            works: vec![Rect { b: 1040, ..r }],
        };
        let set = crate::FxSettings { pet: true, ..Default::default() };
        let mut eng = Engine::new(1.0, 8.0, set, 5);
        for _ in 0..240 {
            eng.update_pet(1.0 / 60.0, &wd);
        }
        assert!(eng.pet.alive);
        let (px, py, _) = eng.pet_spot().expect("питомца видно");
        assert!(!eng.pet_grab(px as i32 + 400, py as i32), "мимо — не берём");
        assert!(eng.pet_grab(px as i32, py as i32));
        // несём вправо-вверх и отпускаем
        let mut ww = wd.clone();
        for i in 0..20 {
            ww.cursor = (px as i32 + i * 20, py as i32 - 300 - i * 4);
            eng.update_pet(1.0 / 60.0, &ww);
        }
        assert_eq!(eng.pet.st, St::Held);
        assert!(eng.pet.vx > 100.0, "скорость для броска: {}", eng.pet.vx);
        assert!(eng.pet_release());
        assert_eq!(eng.pet.st, St::Fall);
        for _ in 0..600 {
            eng.update_pet(1.0 / 60.0, &ww);
        }
        assert!(eng.pet.alive && eng.pet.st != St::Fall && eng.pet.st != St::Held, "приземлился: {:?}", eng.pet.st);
        assert!((eng.pet.y - 1040.0).abs() < 1.0, "на панели: {}", eng.pet.y);
    }

    #[test]
    fn calm_pet_needs_fewer_frames() {
        let r = Rect { l: 0, t: 0, r: 1920, b: 1080 };
        let w = World {
            vx: 0,
            vy: 0,
            w: 1920,
            h: 1080,
            mons: vec![r],
            cursor: (300, 540),
            hour: 12,
            now: crate::holidays::LocalTime { year: 2026, month: 12, day: 18, hour: 12, ..Default::default() },
            work: r,
            works: vec![r],
        };
        let set = crate::FxSettings { enabled: false, pet: true, holiday_mode: 0, garland: 0, ny_big: false, cursor_trail: 0, ..Default::default() };
        let mut eng = Engine::new(1.0, 8.0, set.clone(), 5);
        eng.update(1.0 / 30.0, &w);
        eng.pet.hearts.clear();
        for (st, want) in [(St::Sleep, Some(12)), (St::Sit, Some(20)), (St::Walk, None), (St::Held, None)] {
            eng.pet.st = st;
            assert_eq!(eng.calm_fps(&w), want, "{st:?}");
        }
        // идёт снег — кадры прежние
        eng.pet.st = St::Sleep;
        eng.set.enabled = true;
        assert_eq!(eng.calm_fps(&w), None);
    }

    #[test]
    fn cfg_defaults_from_json() {
        let c: PetCfg = serde_json::from_str(r#"{"kind":1,"c1":255}"#).unwrap();
        assert_eq!(c.kind, 1);
        assert_eq!(c.c1, 255);
        assert_eq!(c.size, 100);
    }
}
