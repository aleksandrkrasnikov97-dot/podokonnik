//! Игра со снегом мышкой и снеговики (как в Подоконнике 5.x):
//! - нажали на сугроб — в руке снежок, он налипает, пока катишь его по снегу; отпустили — летит;
//! - правая кнопка, пока держишь снежок, — бросок прямо в экран (снег размазывается по «стеклу»);
//! - снежок, мягко упавший на другой, встаёт сверху — так лепится снеговик (лицо, руки и шапка — свои);
//! - на толстых сугробах снеговики появляются сами.

use crate::caps::{CW, Cap, SEA_WINTER, hash2, max_depth, snow_depth};
use crate::draw::Canvas;
use crate::engine::{Engine, P, T_CLUMP, World};

const PI: f32 = std::f32::consts::PI;
const MAX_BALLS: usize = 80;
/// 6.1.4: снежок, скатанный по сугробу, вырастает до такого радиуса (был 30 — просили больше)
const BALL_MAX_R: f32 = 60.0;

#[derive(Clone, Copy, PartialEq)]
pub enum BallState {
    Fly,
    Held,
    Rest,
}

/// атлас снеговиков: шары 0..3, головы 3..12, руки 12..18, шапки 18..26
const SNOW_BALL0: usize = 0;
const SNOW_BALL_N: u32 = 3;
const SNOW_HEAD0: usize = 3;
const SNOW_HEAD_N: u32 = 9;
const SNOW_ARM0: usize = 12;
const SNOW_ARM_N: u32 = 6;
const SNOW_HAT0: usize = 18;
/// шапки (порядок как в art/src/snowhats.png): ширина и низ шапки в радиусах головы, сдвиг по взгляду
const HAT_FIT: [(f32, f32, f32); 8] = [
    (1.75, -0.62, 0.00), // ведро
    (2.10, -0.62, 0.00), // цилиндр
    (1.85, -0.36, 0.00), // вязаная красная
    (2.40, -0.40, 0.22), // колпак Деда Мороза
    (2.20, -0.02, 0.00), // ушанка
    (1.85, -0.36, 0.00), // вязаная синяя
    (1.25, -0.80, 0.00), // корона
    (2.55, -0.55, 0.10), // шляпа ведьмы
];

/// у каждого снеговика своя голова, руки и шапка — по «look» нижнего шара
fn snow_pick(id: u32, salt: u32, n: u32) -> usize {
    let mut h = id.wrapping_mul(2654435761) ^ salt;
    h ^= h >> 15;
    h = h.wrapping_mul(2246822519);
    h ^= h >> 13;
    (h % n.max(1)) as usize
}

#[derive(Clone)]
pub struct Ball {
    pub id: i32,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub r: f32,
    pub state: BallState,
    /// на каком окне лежит (если не на другом шаре)
    pub cap: isize,
    /// смещение по X от левого края окна или от нижнего шара
    pub rel_x: f32,
    /// на каком шаре лежит (-1 — на сугробе)
    pub below: i32,
    pub auto_man: bool,
    pub dead: bool,
    /// у нижнего шара: какое лицо, руки и шапка у снеговика
    pub look: u32,
}

#[derive(Clone, Copy)]
pub struct Splat {
    x: f32,
    y: f32,
    r: f32,
    age: f32,
    seed: u32,
}

#[derive(Default)]
pub struct Play {
    pub balls: Vec<Ball>,
    splats: Vec<Splat>,
    next_id: i32,
    held: Option<i32>,
    held_v: (f32, f32),
    held_prev: (i32, i32),
    swallow_l: bool,
    swallow_r: bool,
}

impl Play {
    /// в руке снежок
    pub fn holding(&self) -> bool {
        self.held.is_some()
    }

    fn ball(&self, id: i32) -> Option<&Ball> {
        self.balls.iter().find(|b| b.id == id && !b.dead)
    }
    fn ball_mut(&mut self, id: i32) -> Option<&mut Ball> {
        self.balls.iter_mut().find(|b| b.id == id && !b.dead)
    }
    fn above(&self, id: i32) -> Option<i32> {
        self.balls.iter().find(|b| !b.dead && b.state == BallState::Rest && b.below == id).map(|b| b.id)
    }
    fn new_ball(&mut self, x: f32, y: f32, r: f32, state: BallState) -> i32 {
        if self.balls.len() >= MAX_BALLS {
            // самый старый лежащий — растаял
            if let Some(i) = self.balls.iter().position(|b| b.state == BallState::Rest && b.below < 0) {
                let id = self.balls[i].id;
                self.balls.retain(|b| b.id != id && b.below != id);
            }
        }
        self.next_id += 1;
        let id = self.next_id;
        self.balls.push(Ball {
            id,
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            r,
            state,
            cap: 0,
            rel_x: 0.0,
            below: -1,
            auto_man: false,
            dead: false,
            look: (id as u32).wrapping_mul(2654435761),
        });
        id
    }
    fn add_splat(&mut self, x: f32, y: f32, r: f32, seed: u32) {
        if self.splats.len() >= 30 {
            self.splats.remove(0);
        }
        self.splats.push(Splat { x, y, r, age: 0.0, seed });
    }
    /// нужно ли кадры рисовать часто
    pub fn busy(&self) -> bool {
        self.held.is_some() || !self.splats.is_empty() || self.balls.iter().any(|b| b.state == BallState::Fly)
    }
    pub fn any(&self) -> bool {
        !self.balls.is_empty() || !self.splats.is_empty()
    }
    /// перестали играть (выключили) — снежок из руки падает
    pub fn release(&mut self) {
        if let Some(id) = self.held.take()
            && let Some(b) = self.ball_mut(id)
        {
            b.state = BallState::Fly;
            b.vx = 0.0;
            b.vy = 0.0;
        }
        self.swallow_l = false;
        self.swallow_r = false;
    }
}

fn cap_at_x<'a>(eng: &'a mut Engine, x: f32) -> Option<(&'a mut Cap, i32)> {
    let hs: Vec<isize> = eng.wins.iter().map(|w| w.h).collect();
    for h in hs {
        let Some(c) = eng.caps.get(&h) else { continue };
        if c.no_snow || x < c.r.l as f32 || x >= c.r.r as f32 {
            continue;
        }
        let j = ((x - c.r.l as f32) / CW as f32) as i32;
        if j < 0 || j >= c.n() || c.vis[j as usize] == 0 {
            continue;
        }
        return eng.caps.get_mut(&h).map(|c| (c, j));
    }
    None
}

impl Engine {
    /// где сейчас лежит снег, который можно взять мышкой: прямоугольники (лево, верх, право, низ) по экрану.
    /// Поток хука мыши по ним решает, забрать ли клик себе, — без Alt, как было до 6.0.7.
    pub fn snow_spots(&self) -> Vec<(f32, f32, f32, f32)> {
        let mut out = Vec::new();
        if !self.set.interact || self.season != SEA_WINTER {
            return out;
        }
        let s = self.s;
        for w in &self.wins {
            let Some(c) = self.caps.get(&w.h) else { continue };
            if c.no_snow {
                continue;
            }
            // соседние столбики со снегом — один прямоугольник (не длиннее 8 столбиков, чтобы точнее по высоте)
            let mut run: Option<(i32, f32, f32)> = None;
            let n = c.n();
            for j in 0..=n {
                let ok = j < n && c.vis[j as usize] != 0 && c.d[j as usize] >= 1.5 * s;
                if ok {
                    let (top, bot) = (c.surf_y(j) - 4.0 * s, c.edge_y(j) + 2.0 * s);
                    run = Some(match run {
                        Some((j0, t, b)) if j - j0 < 8 => (j0, t.min(top), b.max(bot)),
                        Some((j0, t, b)) => {
                            out.push((c.r.l as f32 + (j0 * CW) as f32, t, c.r.l as f32 + (j * CW) as f32, b));
                            (j, top, bot)
                        }
                        None => (j, top, bot),
                    });
                } else if let Some((j0, t, b)) = run.take() {
                    out.push((c.r.l as f32 + (j0 * CW) as f32, t, c.r.l as f32 + (j * CW) as f32, b));
                }
            }
        }
        out
    }

    fn snow_at(&mut self, x: f32, y: f32) -> bool {
        let s = self.s;
        cap_at_x(self, x).is_some_and(|(c, j)| {
            c.d[j as usize] >= 1.5 * s && y >= c.surf_y(j) - 4.0 * s && y <= c.edge_y(j) + 2.0 * s
        })
    }

    /// набрать снег из сугроба в точке — радиус снежка
    fn scoop_at(&mut self, x: f32, y: f32) -> f32 {
        let s = self.s;
        let season = self.season;
        let height = self.set.caps_height;
        let Some((c, j)) = cap_at_x(self, x) else { return 0.0 };
        let (surf, edge) = (c.surf_y(j), c.edge_y(j));
        if y < surf - 4.0 * s || y > edge + 2.0 * s || c.d[j as usize] < 1.5 * s {
            return 0.0;
        }
        let rr = (7.0 * s) as i32;
        let mut area = 0.0;
        for k in (j - rr)..=(j + rr) {
            if k < 0 || k >= c.n() || c.vis[k as usize] == 0 {
                continue;
            }
            let fall = 1.0 - (k - j).abs() as f32 / (rr + 1) as f32;
            let take = c.d[k as usize] * (fall * 1.6).clamp(0.0, 1.0);
            c.d[k as usize] -= take;
            area += take * CW as f32;
        }
        let md = snow_depth(season, c.taskbar, s, height);
        c.relax(j, md);
        if area < 12.0 * s * s {
            return 0.0;
        }
        (4.0 * s).max((area / PI).sqrt() * 1.15)
    }

    fn ball_at_point(&self, x: f32, y: f32) -> Option<i32> {
        let s = self.s;
        self.play
            .balls
            .iter()
            .filter(|b| !b.dead && b.state == BallState::Rest)
            .filter(|b| {
                let (dx, dy) = (x - b.x, y - b.y);
                dx * dx + dy * dy <= (b.r + 2.0 * s) * (b.r + 2.0 * s)
            })
            .min_by(|a, b| a.y.total_cmp(&b.y)) // верхний из стопки
            .map(|b| b.id)
    }

    /// левая кнопка нажата (экранные координаты); true — нажатие наше, дальше не пускать
    pub fn mouse_down(&mut self, x: i32, y: i32) -> bool {
        // 6.1.4: питомца можно взять мышкой (и без «Играть мышкой»)
        if self.play.held.is_none() && self.pet_grab(x, y) {
            self.play.swallow_l = true;
            return true;
        }
        if !self.set.interact || self.play.held.is_some() {
            return false;
        }
        if self.season != SEA_WINTER {
            let mine = self.season_mouse_down(x, y);
            self.play.swallow_l = mine;
            return mine;
        }
        let (fx, fy) = (x as f32, y as f32);
        let id = if let Some(id) = self.ball_at_point(fx, fy) {
            if let Some(b) = self.play.ball_mut(id) {
                b.state = BallState::Held;
                b.below = -1;
                b.cap = 0;
            }
            // кто лежал сверху — падает
            let mut up = self.play.above(id);
            while let Some(u) = up {
                if let Some(b) = self.play.ball_mut(u) {
                    b.state = BallState::Fly;
                    b.below = -1;
                }
                up = self.play.above(u);
            }
            id
        } else if self.snow_at(fx, fy) {
            let r = self.scoop_at(fx, fy);
            if r <= 0.0 {
                return false;
            }
            self.play.new_ball(fx, fy, r, BallState::Held)
        } else {
            return false;
        };
        self.play.held = Some(id);
        self.play.held_v = (0.0, 0.0);
        self.play.held_prev = (x, y);
        self.play.swallow_l = true;
        true
    }

    pub fn mouse_up(&mut self, x: i32, y: i32) -> bool {
        if !self.play.swallow_l {
            return false;
        }
        self.play.swallow_l = false;
        self.nature.raking = false;
        if self.pet_release() {
            return true;
        }
        let s = self.s;
        let v = self.play.held_v;
        if let Some(id) = self.play.held.take()
            && let Some(b) = self.play.ball_mut(id)
        {
            b.state = BallState::Fly;
            b.x = x as f32;
            b.y = y as f32;
            b.vx = v.0.clamp(-2600.0 * s, 2600.0 * s);
            b.vy = v.1.clamp(-2600.0 * s, 2600.0 * s);
        }
        true
    }

    /// правая кнопка со снежком в руке — бросок в экран
    pub fn right_down(&mut self, x: i32, y: i32) -> bool {
        let Some(id) = self.play.held else { return false };
        let s = self.s;
        let r = self.play.ball(id).map(|b| b.r).unwrap_or(6.0 * s);
        let seed = self.rng.next();
        self.play.add_splat(x as f32, y as f32, (14.0 * s).max(r * 1.8), seed);
        if let Some(b) = self.play.ball_mut(id) {
            b.dead = true;
        }
        self.play.held = None;
        self.play.swallow_r = true;
        true
    }

    pub fn right_up(&mut self) -> bool {
        std::mem::take(&mut self.play.swallow_r)
    }

    fn burst_ball(&mut self, b: &Ball) {
        let s = self.s;
        let n = ((b.r / s) * 1.6).clamp(4.0, 18.0) as i32;
        for _ in 0..n {
            if self.parts.len() >= 5000 {
                break;
            }
            let a = self.rng.range(PI * 1.05, PI * 1.95);
            let sp = self.rng.range(60.0, 220.0) * s;
            let r = self.rng.range(1.0, 2.6) * s;
            let p = P {
                x: b.x + self.rng.range(-b.r, b.r) * 0.6,
                y: b.y + self.rng.range(-b.r, b.r) * 0.6,
                r,
                vx: a.cos() * sp + b.vx * 0.2,
                vy: a.sin() * sp,
                a: 1.0,
                clump: true,
                kind: T_CLUMP,
                ..Default::default()
            };
            self.parts.push(p);
        }
    }

    pub fn update_play(&mut self, dt: f32, w: &World) {
        if !self.set.interact && self.play.held.is_some() {
            self.play.release();
        }
        let s = self.s;
        let season = self.season;
        let height = self.set.caps_height;
        if season != SEA_WINTER {
            if !self.play.balls.is_empty() {
                self.play.balls.clear();
                self.play.held = None;
            }
        }
        // в руке: следует за курсором и налипает
        if let Some(id) = self.play.held {
            let pt = w.cursor;
            let d = dt.max(0.001);
            let iv = ((pt.0 - self.play.held_prev.0) as f32 / d, (pt.1 - self.play.held_prev.1) as f32 / d);
            let hv = self.play.held_v;
            self.play.held_v = (hv.0 * 0.45 + iv.0 * 0.55, hv.1 * 0.45 + iv.1 * 0.55);
            self.play.held_prev = pt;
            let (hx, hy, hr) = match self.play.ball(id) {
                Some(b) => (pt.0 as f32, pt.1 as f32, b.r),
                None => {
                    self.play.held = None;
                    (0.0, 0.0, 0.0)
                }
            };
            if self.play.held.is_some() {
                let mut grow = 0.0;
                let hs: Vec<isize> = self.wins.iter().map(|w| w.h).collect();
                for h in hs {
                    let Some(c) = self.caps.get_mut(&h) else { continue };
                    if c.no_snow || hx + hr < c.r.l as f32 || hx - hr >= c.r.r as f32 {
                        continue;
                    }
                    let j0 = (((hx - hr - c.r.l as f32) / CW as f32) as i32).max(0);
                    let j1 = (((hx + hr - c.r.l as f32) / CW as f32) as i32).min(c.n() - 1);
                    for j in j0..=j1 {
                        if c.vis[j as usize] == 0 || c.d[j as usize] <= 0.3 {
                            continue;
                        }
                        let surf = c.edge_y(j) - c.d[j as usize];
                        let bottom = hy + hr;
                        if bottom > surf && hy < c.edge_y(j) {
                            let take = c.d[j as usize].min((bottom - surf) * 0.35);
                            c.d[j as usize] -= take;
                            grow += take * CW as f32;
                        }
                    }
                }
                if let Some(b) = self.play.ball_mut(id) {
                    b.x = hx;
                    b.y = hy;
                    if grow > 0.0 {
                        b.r = (BALL_MAX_R * s).min((b.r * b.r + grow / PI * 0.9).sqrt());
                    }
                }
            }
        }

        // лежащие: пересчитать позицию снизу вверх
        let mut balls = std::mem::take(&mut self.play.balls);
        for b in balls.iter_mut() {
            if b.dead || b.state != BallState::Rest || b.below >= 0 {
                continue;
            }
            let Some(c) = self.caps.get(&b.cap) else {
                b.state = BallState::Fly;
                b.vx = 0.0;
                b.vy = 0.0;
                continue;
            };
            b.x = c.r.l as f32 + b.rel_x;
            let j = (b.rel_x / CW as f32) as i32;
            if j < 0 || j >= c.n() {
                b.state = BallState::Fly;
                continue;
            }
            b.y = c.surf_y(j) - b.r * 0.8;
        }
        // 6.1.4: стопка любой высоты (снеговик выше трёх ярусов) — проходов столько, сколько нужно
        for _ in 0..balls.len().max(1) {
            let mut moved = false;
            for i in 0..balls.len() {
                if balls[i].dead || balls[i].state != BallState::Rest || balls[i].below < 0 {
                    continue;
                }
                let below = balls[i].below;
                match balls.iter().find(|d| d.id == below && !d.dead && d.state == BallState::Rest) {
                    Some(d) => {
                        let (dx, dy, dr) = (d.x, d.y, d.r);
                        let (nx, ny) = (dx + balls[i].rel_x, dy - dr - balls[i].r * 0.78);
                        if nx != balls[i].x || ny != balls[i].y {
                            moved = true;
                        }
                        balls[i].x = nx;
                        balls[i].y = ny;
                    }
                    None => {
                        balls[i].state = BallState::Fly;
                        balls[i].below = -1;
                        balls[i].vx = 0.0;
                        balls[i].vy = 0.0;
                        moved = true;
                    }
                }
            }
            if !moved {
                break;
            }
        }

        // тает, если снегопад выключен
        if !self.set.enabled {
            for b in balls.iter_mut() {
                if b.dead || b.state == BallState::Held {
                    continue;
                }
                b.r -= 0.3 * s * dt;
                if b.r < 1.5 * s {
                    b.dead = true;
                }
            }
        }

        // летящие
        let bottom = (w.vy + w.h) as f32;
        let mut bursts: Vec<Ball> = Vec::new();
        let mut splats: Vec<(f32, f32, f32)> = Vec::new();
        for bi in 0..balls.len() {
            if balls[bi].dead || balls[bi].state != BallState::Fly {
                continue;
            }
            let y0 = balls[bi].y;
            {
                let b = &mut balls[bi];
                b.vy += 950.0 * s * dt;
                b.vx *= 1.0 - 0.25 * dt;
                b.x += b.vx * dt;
                b.y += b.vy * dt;
            }
            let b = balls[bi].clone();
            let speed_ok = b.vy < 650.0 * s && b.vx.abs() < 380.0 * s;
            let (l, rr) = (w.vx as f32 + b.r, (w.vx + w.w) as f32 - b.r);
            if b.x < l || b.x > rr {
                if b.vx.abs() > 700.0 * s {
                    let sx = if b.x < l { w.vx as f32 + b.r * 0.6 } else { (w.vx + w.w) as f32 - b.r * 0.6 };
                    splats.push((sx, b.y, b.r * 1.5 + 4.0 * s));
                    balls[bi].dead = true;
                    continue;
                }
                balls[bi].x = b.x.clamp(l, rr);
                balls[bi].vx = -b.vx * 0.45;
            }
            if b.y - b.r > bottom {
                balls[bi].dead = true;
                continue;
            }
            // на другой лежащий шар
            if b.vy > 0.0 {
                let hit = balls.iter().find(|o| {
                    !o.dead && o.state == BallState::Rest && o.id != b.id && {
                        let (dx, dy) = (b.x - o.x, b.y - o.y);
                        let r2 = (b.r + o.r) * 0.92;
                        dx * dx + dy * dy < r2 * r2 && b.y < o.y
                    }
                });
                if let Some(o) = hit {
                    let oid = o.id;
                    if speed_ok {
                        // на верх стопки
                        let mut top = oid;
                        while let Some(a) = balls.iter().find(|x| !x.dead && x.state == BallState::Rest && x.below == top) {
                            top = a.id;
                        }
                        let (tx, tr) = balls.iter().find(|x| x.id == top).map(|t| (t.x, t.r)).unwrap_or((b.x, b.r));
                        let mut base = oid;
                        while let Some(d) = balls.iter().find(|x| x.id == base).map(|x| x.below).filter(|&d| d >= 0) {
                            base = d;
                        }
                        let look = self.rng.next() ^ (b.id as u32).wrapping_mul(40503);
                        let bm = &mut balls[bi];
                        bm.state = BallState::Rest;
                        bm.below = top;
                        bm.rel_x = (b.x - tx).clamp(-tr * 0.5, tr * 0.5) * 0.25;
                        bm.vx = 0.0;
                        bm.vy = 0.0;
                        // шар положили на стопку — получился новый снеговик
                        if let Some(bb) = balls.iter_mut().find(|x| x.id == base) {
                            bb.look = look;
                        }
                    } else {
                        bursts.push(b.clone());
                        balls[bi].dead = true;
                    }
                    continue;
                }
            }
            // на сугроб
            if b.vy > 0.0
                && let Some((c, j)) = cap_at_x(self, b.x)
            {
                let surf = c.surf_y(j);
                let (b0, b1) = (y0 + b.r * 0.8, b.y + b.r * 0.8);
                if b0 <= surf + 1.0 && b1 > surf {
                    if speed_ok {
                        let bm = &mut balls[bi];
                        bm.state = BallState::Rest;
                        bm.cap = c.h;
                        bm.rel_x = b.x - c.r.l as f32;
                        bm.below = -1;
                        bm.vx = 0.0;
                        bm.vy = 0.0;
                    } else {
                        let md = snow_depth(season, c.taskbar, s, height);
                        c.deposit(j, PI * b.r * b.r * 0.35 / CW as f32, md);
                        bursts.push(b.clone());
                        balls[bi].dead = true;
                    }
                }
            }
        }
        balls.retain(|b| !b.dead);
        self.play.balls = balls;
        for b in bursts {
            self.burst_ball(&b);
        }
        for (x, y, r) in splats {
            let seed = self.rng.next();
            self.play.add_splat(x, y, r, seed);
        }
        for sp in self.play.splats.iter_mut() {
            sp.age += dt;
        }
        self.play.splats.retain(|sp| sp.age <= 9.0);

        if season == SEA_WINTER && self.set.snowmen && self.set.enabled {
            self.auto_snowmen(dt);
        }
    }

    /// на толстом сугробе снеговик появляется сам
    fn auto_snowmen(&mut self, dt: f32) {
        let s = self.s;
        let hs: Vec<isize> = self.wins.iter().map(|w| w.h).collect();
        for h in hs {
            let (visn, avg, md, n, left) = {
                let Some(c) = self.caps.get(&h) else { continue };
                if c.no_snow {
                    continue;
                }
                let md = max_depth(SEA_WINTER, c.taskbar, s);
                let mut sum = 0.0;
                let mut visn = 0;
                for j in 0..c.n() as usize {
                    if c.vis[j] != 0 {
                        sum += c.d[j];
                        visn += 1;
                    }
                }
                (visn, if visn > 0 { sum / visn as f32 } else { 0.0 }, md, c.n(), c.r.l)
            };
            let width = visn as f32 * CW as f32;
            let max_men = if width > 900.0 * s { 2 } else { 1 };
            let men = self.play.balls.iter().filter(|b| !b.dead && b.state == BallState::Rest && b.below < 0 && b.cap == h && b.auto_man).count();
            if !(width > 170.0 * s && avg > 0.72 * md && men < max_men) {
                continue;
            }
            let ready = {
                let Some(c) = self.caps.get_mut(&h) else { continue };
                if c.man_delay <= 0.0 {
                    c.man_delay = 15.0;
                }
                c.man_timer += dt;
                if c.man_timer < c.man_delay {
                    false
                } else {
                    c.man_timer = 0.0;
                    true
                }
            };
            if !ready {
                continue;
            }
            let delay = self.rng.range(10.0, 30.0);
            if let Some(c) = self.caps.get_mut(&h) {
                c.man_delay = delay;
            }
            let margin = (14.0 * s / CW as f32) as i32 + 2;
            for _ in 0..12 {
                let j = margin + (self.rng.f() * (n - 2 * margin).max(1) as f32) as i32;
                if j - margin < 0 || j + margin >= n {
                    continue;
                }
                let Some(c) = self.caps.get(&h) else { break };
                let ok_snow = ((j - margin)..=(j + margin)).all(|k| c.vis[k as usize] != 0 && c.d[k as usize] >= 0.6 * md);
                let mx = left as f32 + (j as f32 + 0.5) * CW as f32;
                let free = !self.play.balls.iter().any(|b| {
                    !b.dead && b.state == BallState::Rest && b.below < 0 && b.cap == h && (b.x - mx).abs() < 60.0 * s
                });
                if ok_snow && free {
                    let sc = self.rng.range(0.85, 1.15) * 1.5 * s; // крупнее, чтобы были видны лица и шапки
                    let id1 = self.play.new_ball(mx, 0.0, 5.6 * sc, BallState::Rest);
                    let id2 = self.play.new_ball(mx, 0.0, 4.1 * sc, BallState::Rest);
                    let id3 = self.play.new_ball(mx, 0.0, 3.0 * sc, BallState::Rest);
                    let look = self.rng.next();
                    for (id, below) in [(id1, -1), (id2, id1), (id3, id2)] {
                        if let Some(b) = self.play.ball_mut(id) {
                            b.auto_man = true;
                            b.below = below;
                            b.cap = if below < 0 { h } else { 0 };
                            b.rel_x = if below < 0 { mx - left as f32 } else { 0.0 };
                            if below < 0 {
                                b.look = look;
                            }
                        }
                    }
                    break;
                }
            }
        }
    }

    pub fn draw_play(&self, cv: &mut Canvas, w: &World) {
        let s = self.s;
        let (vx, vy) = (w.vx as f32, w.vy as f32);
        // снег на «стекле»
        for sp in &self.play.splats {
            let fade = if sp.age > 6.0 { 1.0 - (sp.age - 6.0) / 3.0 } else { 1.0 };
            let (x, y) = (sp.x - vx, sp.y - vy);
            cv.disc(x, y, sp.r, 250.0, 252.0, 255.0, 0.85 * fade, 2.0, 0.0);
            for k in 0..9u32 {
                let hsh = hash2(sp.seed as i32, k as i32);
                let a = (hsh & 1023) as f32 / 1023.0 * 2.0 * PI;
                let d = sp.r * (0.8 + ((hsh >> 10) & 255) as f32 / 255.0 * 0.7);
                let rr = sp.r * (0.18 + ((hsh >> 18) & 255) as f32 / 255.0 * 0.25);
                cv.disc(x + a.cos() * d, y + a.sin() * d, rr, 250.0, 252.0, 255.0, 0.8 * fade, 1.2, 0.0);
            }
            // потёки вниз
            for k in 0..3u32 {
                let hsh = hash2(sp.seed as i32 + 7, k as i32);
                let dx = ((hsh & 255) as f32 / 255.0 - 0.5) * sp.r * 1.2;
                let len = sp.r * (0.4 + ((hsh >> 8) & 255) as f32 / 255.0) * (sp.age / 9.0 * 2.0).min(1.0) * 1.5;
                let n = (len / (1.5 * s)).max(1.0) as i32;
                for i in 0..n {
                    let t = i as f32 / n as f32;
                    cv.disc(x + dx, y + sp.r * 0.6 + t * len, sp.r * 0.12 * (1.0 - t * 0.6), 245.0, 248.0, 255.0, 0.7 * fade, 1.0, 0.0);
                }
            }
        }
        // снежки и снеговики — картинками из атласа (art/snowatlas.png, как в 5.x)
        self.draw_balls(cv, vx, vy);
    }

    /// снеговики: стопка из 2 и больше шаров, каждый следующий меньше → шары снизу вверх (последний — голова).
    /// 6.1.4: ярусов сколько угодно (раньше — не больше трёх: четвёртый шар делал из снеговика просто стопку)
    fn find_men(&self) -> Vec<Vec<usize>> {
        let balls = &self.play.balls;
        let above = |id: i32| balls.iter().position(|x| !x.dead && x.state == BallState::Rest && x.below == id);
        let mut men = Vec::new();
        for (i, b) in balls.iter().enumerate() {
            if b.dead || b.state != BallState::Rest || b.below >= 0 {
                continue;
            }
            let mut chain = vec![i];
            let mut ok = true;
            while let Some(a) = above(balls[*chain.last().unwrap()].id) {
                if balls[a].r >= balls[*chain.last().unwrap()].r * 0.97 || chain.len() > MAX_BALLS {
                    ok = false;
                    break;
                }
                chain.push(a);
            }
            if ok && chain.len() >= 2 {
                men.push(chain);
            }
        }
        men
    }

    fn draw_balls(&self, cv: &mut Canvas, vx: f32, vy: f32) {
        let s = self.s;
        let balls = &self.play.balls;
        let men = self.find_men();
        let face_of = |base: usize| if balls[base].look & 1 == 0 { 1.0f32 } else { -1.0 };

        // руки — за шарами (у шара под головой)
        for man in &men {
            let base = man[0];
            let body = &balls[man[man.len() - 2]];
            let (cx, cy, r) = (body.x - vx, body.y - vy, body.r);
            let arm = SNOW_ARM0 + snow_pick(balls[base].look, 0x51ed27, SNOW_ARM_N);
            if self.snow_spr(cv, arm, cx + r * 0.68, cy - r * 0.05, r * 1.4, false)
                && self.snow_spr(cv, arm, cx - r * 0.68, cy - r * 0.05, r * 1.4, true)
            {
                continue;
            }
            cv.thin_line(cx - r * 0.75, cy - r * 0.1, cx - r * 1.9, cy - r * 0.75, 95.0, 62.0, 35.0, 1.0);
            cv.thin_line(cx + r * 0.75, cy - r * 0.1, cx + r * 1.9, cy - r * 0.65, 95.0, 62.0, 35.0, 1.0);
        }

        // шары снизу вверх: голова снеговика — с лицом, остальные — снежные шары
        let mut order: Vec<usize> = (0..balls.len()).filter(|&i| !balls[i].dead).collect();
        order.sort_by(|&a, &b| balls[b].y.total_cmp(&balls[a].y));
        let mut head_ok: Vec<(usize, bool)> = Vec::new();
        for i in order {
            let b = &balls[i];
            let (x, y) = (b.x - vx, b.y - vy);
            let man = men.iter().find(|m| *m.last().unwrap() == i);
            let ok = match man.map(|m| m[0]) {
                Some(base) => {
                    let si = SNOW_HEAD0 + snow_pick(balls[base].look, 0x9e3779b9, SNOW_HEAD_N);
                    self.snow_spr(cv, si, x, y, b.r, face_of(base) < 0.0)
                }
                None => {
                    let si = SNOW_BALL0 + snow_pick(b.id as u32, 0x2545f491, SNOW_BALL_N);
                    self.snow_spr(cv, si, x, y, b.r, false)
                }
            };
            if man.is_some() {
                head_ok.push((i, ok));
            }
            if !ok {
                cv.disc(x, y, b.r, 248.0, 250.0, 255.0, 1.0, 1.0, 0.28);
            }
        }

        // пуговицы и шапки (картинок нет — лицо и шапка рисуются, как раньше)
        for man in &men {
            let (base, top) = (man[0], *man.last().unwrap());
            let f = face_of(base);
            // пуговицы — на шаре под головой и на всех средних ярусах высокого снеговика
            let tiers = if man.len() > 2 { &man[1..man.len() - 1] } else { &man[..1] };
            for &bi in tiers {
                let body = &balls[bi];
                let br = body.r;
                let bs = (br * 0.11).max(0.45 * s);
                cv.disc(body.x - vx, body.y - vy - br * 0.35, bs, 40.0, 40.0, 50.0, 1.0, 1.0, 0.0);
                cv.disc(body.x - vx, body.y - vy + br * 0.15, bs, 40.0, 40.0, 50.0, 1.0, 1.0, 0.0);
            }
            let sprite_head = head_ok.iter().any(|&(i, ok)| i == top && ok);
            if sprite_head {
                let t = &balls[top];
                let (cx, cy, r) = (t.x - vx, t.y - vy, t.r);
                // без ушанки (4)
                const HATS: [usize; 7] = [0, 1, 2, 3, 5, 6, 7];
                let hi = HATS[snow_pick(balls[base].look, 0x7f4a7c15, HATS.len() as u32)];
                let (w, bottom, dx) = HAT_FIT[hi];
                if self.snow_spr(cv, SNOW_HAT0 + hi, cx + f * dx * r, cy + bottom * r, w * r, f < 0.0) {
                    continue;
                }
            }
            let stack: Vec<&Ball> = man.iter().map(|&i| &balls[i]).collect();
            self.draw_snowman(cv, &stack, balls[base].look, vx, vy);
        }
    }

    fn draw_snowman(&self, cv: &mut Canvas, stack: &[&Ball], look: u32, vx: f32, vy: f32) {
        let s = self.s;
        let head = stack[stack.len() - 1];
        let body = stack[stack.len() - 2];
        let (hx, hy, hr) = (head.x - vx, head.y - vy, head.r);
        let face = if look & 1 == 0 { 1.0 } else { -1.0 };
        // глаза
        let ey = hy - hr * 0.18;
        for side in [-1.0f32, 1.0] {
            let ex = hx + face * hr * 0.12 + side * hr * 0.3;
            cv.disc(ex, ey, (hr * 0.11).max(0.8 * s), 30.0, 30.0, 36.0, 1.0, 0.8, 0.0);
        }
        // морковка
        let nl = hr * (0.55 + ((look >> 3) & 3) as f32 * 0.12);
        let (nx, ny) = (hx + face * hr * 0.15, hy + hr * 0.08);
        let steps = (nl / (0.6 * s)).max(2.0) as i32;
        for i in 0..steps {
            let t = i as f32 / steps as f32;
            cv.disc(nx + face * t * nl, ny + t * hr * 0.05, (hr * 0.13) * (1.0 - t) + 0.4 * s, 245.0, 128.0, 30.0, 1.0, 0.8, 0.0);
        }
        // рот — точки дугой
        if (look >> 5) & 1 == 0 {
            for i in 0..5 {
                let a = PI * (0.25 + 0.125 * i as f32);
                cv.disc(hx + face * hr * 0.1 + a.cos() * hr * 0.45, hy + a.sin() * hr * 0.45 + hr * 0.05, (hr * 0.06).max(0.6 * s), 40.0, 40.0, 46.0, 1.0, 0.8, 0.0);
            }
        }
        // руки-веточки
        let (bx, by, br) = (body.x - vx, body.y - vy, body.r);
        for side in [-1.0f32, 1.0] {
            let up = if (look >> (7 + side.max(0.0) as u32)) & 1 == 0 { -0.55 } else { 0.2 };
            let (x0, y0) = (bx + side * br * 0.85, by - br * 0.2);
            let (x1, y1) = (x0 + side * br * 1.1, y0 + up * br);
            cv.thin_line(x0, y0, x1, y1, 110.0, 72.0, 40.0, 1.0);
            cv.thin_line(x0 + 0.5, y0, x1 + 0.5, y1, 110.0, 72.0, 40.0, 0.8);
            let (mx, my) = (x0 + (x1 - x0) * 0.7, y0 + (y1 - y0) * 0.7);
            cv.thin_line(mx, my, mx + side * br * 0.25, my - br * 0.3, 110.0, 72.0, 40.0, 1.0);
        }
        // пуговицы
        for i in 0..2 {
            cv.disc(bx + face * br * 0.1, by - br * 0.25 + i as f32 * br * 0.45, (br * 0.09).max(0.7 * s), 40.0, 40.0, 46.0, 1.0, 0.8, 0.0);
        }
        // шапка: ведро, цилиндр или вязаная
        let (hat_r, hat_g, hat_b) = match (look >> 11) % 4 {
            0 => (200.0, 48.0, 48.0),
            1 => (60.0, 90.0, 170.0),
            2 => (40.0, 40.0, 48.0),
            _ => (70.0, 140.0, 80.0),
        };
        let top = hy - hr * 0.8;
        match (look >> 14) % 3 {
            0 => {
                // ведро
                for i in 0..((hr * 0.9 / (0.5 * s)).max(2.0) as i32) {
                    let t = i as f32 / ((hr * 0.9 / (0.5 * s)).max(2.0));
                    let half = hr * (0.55 + 0.2 * (1.0 - t));
                    cv.thin_line(hx - half, top - t * hr * 0.9, hx + half, top - t * hr * 0.9, 150.0, 155.0, 165.0, 1.0);
                }
            }
            1 => {
                // цилиндр
                cv.thin_line(hx - hr * 0.95, top, hx + hr * 0.95, top, hat_r * 0.4, hat_g * 0.4, hat_b * 0.4, 1.0);
                cv.thin_line(hx - hr * 0.95, top + 0.8, hx + hr * 0.95, top + 0.8, hat_r * 0.4, hat_g * 0.4, hat_b * 0.4, 1.0);
                let n = (hr * 1.1 / (0.5 * s)).max(2.0) as i32;
                for i in 0..n {
                    let y = top - i as f32 * 0.5 * s;
                    cv.thin_line(hx - hr * 0.6, y, hx + hr * 0.6, y, 34.0, 34.0, 40.0, 1.0);
                }
            }
            _ => {
                // вязаная шапка с помпоном
                cv.ellipse(hx, top + hr * 0.05, hr * 0.85, hr * 0.5, hat_r, hat_g, hat_b, 1.0);
                cv.disc(hx, top - hr * 0.5, hr * 0.22, 250.0, 250.0, 250.0, 1.0, 1.0, 0.2);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stacked_ball_follows_the_one_below() {
        let mut p = Play::default();
        let a = p.new_ball(100.0, 100.0, 6.0, BallState::Rest);
        let b = p.new_ball(100.0, 80.0, 4.0, BallState::Rest);
        p.ball_mut(b).unwrap().below = a;
        assert_eq!(p.above(a), Some(b));
        p.held = Some(b);
        p.release();
        assert!(p.ball(b).is_some_and(|x| x.state == BallState::Fly));
    }

    #[test]
    fn tall_snowmen_and_big_balls() {
        let mut eng = Engine::new(1.0, 8.0, crate::FxSettings::default(), 5);
        eng.apply_season(SEA_WINTER);
        // пять ярусов, каждый меньше нижнего — один снеговик
        let rs = [30.0, 24.0, 19.0, 15.0, 11.0];
        let mut prev = -1;
        let mut ids = Vec::new();
        for r in rs {
            let id = eng.play.new_ball(200.0, 300.0, r, BallState::Rest);
            eng.play.ball_mut(id).unwrap().below = prev;
            prev = id;
            ids.push(id);
        }
        let men = eng.find_men();
        assert_eq!(men.len(), 1);
        assert_eq!(men[0].len(), 5);
        // шар больше нижнего посередине — это уже не снеговик, а просто стопка
        eng.play.ball_mut(ids[2]).unwrap().r = 40.0;
        assert!(eng.find_men().is_empty());
        // снежок можно скатать крупнее прежнего
        assert!(BALL_MAX_R > 30.0);
    }
}

#[cfg(test)]
mod look {
    use super::*;
    use crate::caps::{Rect, Wi};
    use crate::holidays::LocalTime;

    /// картинка для глаз: высокий снеговик и большой снежок на окне (сырые пиксели в /tmp/pk_snowman.raw)
    #[test]
    #[ignore]
    fn render_tall_snowman() {
        let (w, h) = (520, 420);
        let r = Rect { l: 0, t: 0, r: w, b: h };
        let wd = World { vx: 0, vy: 0, w, h, mons: vec![r], cursor: (-500, -500), hour: 12,
            now: LocalTime { year: 2026, month: 12, day: 18, hour: 12, minute: 0, sec: 0.0 }, work: r, works: vec![r] };
        let mut set = crate::FxSettings::default();
        set.enabled = false;
        set.pet = false;
        set.caps_windows = true;
        set.snowmen = false;
        let mut eng = Engine::new(1.0, 8.0, set, 9);
        eng.apply_season(SEA_WINTER);
        let wins = vec![Wi { h: 7, r: Rect { l: 20, t: 360, r: 500, b: 420 }, radius: -1.0, ..Default::default() }];
        eng.set_windows(wins, &wd);
        if let Some(c) = eng.caps.get_mut(&7) {
            let n = c.d.len();
            for k in 0..n {
                c.d[k] = ((k.min(n - 1 - k)) as f32 * 0.9).min(13.0);
            }
        }
        let mut prev = -1;
        for (i, r) in [34.0, 27.0, 21.0, 16.0, 12.0].into_iter().enumerate() {
            let id = eng.play.new_ball(170.0, 200.0, r, BallState::Rest);
            let b = eng.play.ball_mut(id).unwrap();
            b.below = prev;
            if i == 0 {
                b.cap = 7;
                b.rel_x = 150.0;
            }
            prev = id;
        }
        let big = eng.play.new_ball(380.0, 300.0, BALL_MAX_R, BallState::Rest);
        let b = eng.play.ball_mut(big).unwrap();
        b.cap = 7;
        b.rel_x = 370.0;
        eng.update_play(0.016, &wd);
        let mut buf = vec![0u32; (w * h) as usize];
        let mut cv = crate::draw::Canvas::empty();
        cv.pix = buf.as_mut_ptr();
        cv.w = w;
        cv.h = h;
        cv.reset_tiles();
        eng.draw(&mut cv, &wd);
        let bytes: Vec<u8> = buf.iter().flat_map(|p| p.to_le_bytes()).collect();
        std::fs::write("/tmp/pk_snowman.raw", bytes).unwrap();
    }
}
