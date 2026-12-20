//! Подоконник 6.1.4: «желейные» окна — модель (как Wobbly Windows в Compiz и KWin, своя упрощённая): сетка 4×4
//! точек на пружинах. Точка под курсором едет вместе с окном, остальные догоняют её с запаздыванием — окно
//! колышется. Окно отпустили — все точки пружинами возвращаются на свои места, и окно успокаивается.
//! Картинка окна натягивается на сетку бикубическим лоскутом Безье (на ровной сетке — без искажений).

/// точек сетки по каждой стороне
pub const N: usize = 4;
/// кадров на долю секунды: шаг модели считается в кадрах 60 Гц
const FRAME: f32 = 1.0 / 60.0;
/// мельче шаг — устойчивее пружины
const SUBSTEP: f32 = 0.25;

/// сила пружин, трение и тяга «домой» после отпускания
#[derive(Debug, Clone, Copy)]
pub struct Params {
    pub k: f32,
    pub friction: f32,
    pub home: f32,
}

/// 1 — «Слегка», 2 — «Сильно»
pub fn params(strength: u32) -> Params {
    match strength {
        0 | 1 => Params { k: 1.5, friction: 0.5, home: 0.12 },
        _ => Params { k: 0.5, friction: 0.3, home: 0.06 },
    }
}

pub struct Model {
    /// места точек относительно левого верхнего угла картинки
    rest: [[f32; 2]; N * N],
    p: [[f32; 2]; N * N],
    v: [[f32; 2]; N * N],
    /// точка, за которую держат
    anchor: usize,
    held: bool,
    prm: Params,
    /// дальше этого точки от своих мест не уходят (картинка не вылезает за слой)
    limit: f32,
}

impl Model {
    /// w, h — картинка (окно с тенью), grab — где держат (от угла картинки), origin — угол картинки на экране
    pub fn new(w: f32, h: f32, grab: [f32; 2], origin: [f32; 2], strength: u32, limit: f32) -> Model {
        let mut rest = [[0.0; 2]; N * N];
        for (i, r) in rest.iter_mut().enumerate() {
            *r = [(i % N) as f32 / (N - 1) as f32 * w, (i / N) as f32 / (N - 1) as f32 * h];
        }
        let anchor = (0..N * N)
            .min_by(|&a, &b| {
                let da = (rest[a][0] - grab[0]).powi(2) + (rest[a][1] - grab[1]).powi(2);
                let db = (rest[b][0] - grab[0]).powi(2) + (rest[b][1] - grab[1]).powi(2);
                da.total_cmp(&db)
            })
            .unwrap_or(0);
        let p = rest.map(|r| [r[0] + origin[0], r[1] + origin[1]]);
        Model { rest, p, v: [[0.0; 2]; N * N], anchor, held: true, prm: params(strength), limit: limit.max(1.0) }
    }

    /// окно отпустили
    pub fn release(&mut self) {
        self.held = false;
    }

    /// шаг на dt секунд; origin — где сейчас угол картинки (окно двигает система)
    pub fn step(&mut self, origin: [f32; 2], dt: f32) {
        let frames = (dt / FRAME).clamp(0.0, 3.0);
        let n = (frames / SUBSTEP).ceil().max(1.0) as usize;
        let h = frames / n as f32;
        let Params { k, friction, home } = self.prm;
        for _ in 0..n {
            let mut f = [[0.0f32; 2]; N * N];
            for i in 0..N * N {
                let (x, y) = ((i % N) as i32, (i / N) as i32);
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1), (1, -1), (-1, 1)] {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= N as i32 || ny >= N as i32 {
                        continue;
                    }
                    let j = ny as usize * N + nx as usize;
                    let w = if dx == 0 || dy == 0 { 1.0 } else { 0.5 };
                    for c in 0..2 {
                        f[i][c] += w * k * ((self.p[j][c] - self.p[i][c]) - (self.rest[j][c] - self.rest[i][c]));
                    }
                }
                if !self.held {
                    for c in 0..2 {
                        f[i][c] += home * (self.rest[i][c] + origin[c] - self.p[i][c]);
                    }
                }
            }
            for i in 0..N * N {
                if self.held && i == self.anchor {
                    self.p[i] = [self.rest[i][0] + origin[0], self.rest[i][1] + origin[1]];
                    self.v[i] = [0.0, 0.0];
                    continue;
                }
                for c in 0..2 {
                    self.v[i][c] = (self.v[i][c] + f[i][c] * h) * (1.0 - friction * h).max(0.0);
                    self.p[i][c] += self.v[i][c] * h;
                }
                // не дальше limit от своего места
                let t = [self.rest[i][0] + origin[0], self.rest[i][1] + origin[1]];
                let (dx, dy) = (self.p[i][0] - t[0], self.p[i][1] - t[1]);
                let d = (dx * dx + dy * dy).sqrt();
                if d > self.limit {
                    let s = self.limit / d;
                    self.p[i] = [t[0] + dx * s, t[1] + dy * s];
                    self.v[i] = [self.v[i][0] * 0.5, self.v[i][1] * 0.5];
                }
                if !self.p[i][0].is_finite() || !self.p[i][1].is_finite() {
                    self.p[i] = t;
                    self.v[i] = [0.0, 0.0];
                }
            }
        }
    }

    /// отпустили и всё на местах (меньше полпикселя) — можно показывать настоящее окно
    pub fn settled(&self, origin: [f32; 2]) -> bool {
        !self.held && self.deviation(origin) < 0.5 && self.v.iter().all(|v| v[0].abs() < 0.3 && v[1].abs() < 0.3)
    }

    /// насколько сильнее всего точка отошла от своего места, px
    pub fn deviation(&self, origin: [f32; 2]) -> f32 {
        (0..N * N)
            .map(|i| {
                let (dx, dy) = (self.p[i][0] - self.rest[i][0] - origin[0], self.p[i][1] - self.rest[i][1] - origin[1]);
                (dx * dx + dy * dy).sqrt()
            })
            .fold(0.0, f32::max)
    }

    /// сетка (sub+1)×(sub+1) точек на экране по строкам — бикубический лоскут Безье по точкам модели
    pub fn mesh(&self, sub: usize, out: &mut Vec<[f32; 2]>) {
        out.clear();
        let b = |t: f32| {
            let u = 1.0 - t;
            [u * u * u, 3.0 * t * u * u, 3.0 * t * t * u, t * t * t]
        };
        for row in 0..=sub {
            let bv = b(row as f32 / sub as f32);
            for col in 0..=sub {
                let bu = b(col as f32 / sub as f32);
                let mut q = [0.0f32; 2];
                for j in 0..N {
                    for i in 0..N {
                        let w = bu[i] * bv[j];
                        q[0] += w * self.p[j * N + i][0];
                        q[1] += w * self.p[j * N + i][1];
                    }
                }
                out.push(q);
            }
        }
    }
}

/// индексы треугольников для сетки (sub+1)×(sub+1)
pub fn mesh_indices(sub: usize) -> Vec<u16> {
    let w = sub + 1;
    let mut v = Vec::with_capacity(sub * sub * 6);
    for r in 0..sub {
        for c in 0..sub {
            let a = (r * w + c) as u16;
            let b = a + 1;
            let d = a + w as u16;
            let e = d + 1;
            v.extend_from_slice(&[a, b, d, b, e, d]);
        }
    }
    v
}

/// картинка окна для слоя: тень вокруг, скруглённые углы, цвета с учётом прозрачности (premultiplied BGRA).
/// src — снимок окна (BGRA, альфа не задана), fw×fh; m — ширина тени; r — радиус углов
pub fn build_texture(src: &[u32], fw: usize, fh: usize, m: usize, r: f32) -> Vec<u32> {
    let (tw, th) = (fw + 2 * m, fh + 2 * m);
    let mut out = vec![0u32; tw * th];
    let (hw, hh) = (fw as f32 / 2.0, fh as f32 / 2.0);
    let r = r.min(hw).min(hh).max(0.0);
    let soft = (m as f32).max(1.0);
    for y in 0..th {
        for x in 0..tw {
            // расстояние до скруглённого прямоугольника окна (отрицательное — внутри)
            let px = x as f32 + 0.5 - m as f32 - hw;
            let py = y as f32 + 0.5 - m as f32 - hh;
            let qx = px.abs() - (hw - r);
            let qy = py.abs() - (hh - r);
            let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
            let d = outside + qx.max(qy).min(0.0) - r;
            let cover = (0.5 - d).clamp(0.0, 1.0);
            // тень: мягкая, чуть сдвинута вниз
            let sd = d - 2.0 * (py.signum().max(0.0)) + 1.0;
            let t = (1.0 - (sd.max(0.0) / soft)).clamp(0.0, 1.0);
            let shadow = 0.28 * t * t;
            let mut a = cover;
            let (mut cr, mut cg, mut cb) = (0.0f32, 0.0f32, 0.0f32);
            if cover > 0.0 {
                let sx = (x as isize - m as isize).clamp(0, fw as isize - 1) as usize;
                let sy = (y as isize - m as isize).clamp(0, fh as isize - 1) as usize;
                let c = src[sy * fw + sx];
                cr = ((c >> 16) & 255) as f32 / 255.0 * cover;
                cg = ((c >> 8) & 255) as f32 / 255.0 * cover;
                cb = (c & 255) as f32 / 255.0 * cover;
            }
            // тень под окном (premultiplied: чёрный — только альфа)
            a += shadow * (1.0 - cover);
            let to8 = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
            out[y * tw + x] = to8(a) << 24 | to8(cr) << 16 | to8(cg) << 8 | to8(cb);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drag(m: &mut Model, origin: &mut [f32; 2], frames: usize, speed: f32) {
        for _ in 0..frames {
            origin[0] += speed;
            m.step(*origin, FRAME);
        }
    }

    #[test]
    fn at_rest_mesh_is_flat() {
        let m = Model::new(800.0, 500.0, [400.0, 10.0], [100.0, 50.0], 1, 200.0);
        let mut out = Vec::new();
        m.mesh(16, &mut out);
        assert_eq!(out.len(), 17 * 17);
        for (k, q) in out.iter().enumerate() {
            let (c, r) = ((k % 17) as f32 / 16.0, (k / 17) as f32 / 16.0);
            assert!((q[0] - (100.0 + c * 800.0)).abs() < 0.01 && (q[1] - (50.0 + r * 500.0)).abs() < 0.01, "{k} {q:?}");
        }
        assert_eq!(mesh_indices(16).len(), 16 * 16 * 6);
        assert_eq!(*mesh_indices(16).iter().max().unwrap() as usize, 17 * 17 - 1);
    }

    #[test]
    fn wobbles_while_dragged_and_settles_after() {
        for strength in [1, 2] {
            let mut origin = [0.0f32, 0.0];
            let mut m = Model::new(800.0, 500.0, [300.0, 15.0], origin, strength, 240.0);
            drag(&mut m, &mut origin, 30, 15.0); // 900 px/с
            let dev = m.deviation(origin);
            assert!(dev > 15.0 && dev < 200.0, "сила {strength}: отклонение {dev}");
            m.release();
            let mut n = 0;
            while !m.settled(origin) {
                m.step(origin, FRAME);
                n += 1;
                assert!(n < 90, "сила {strength}: не успокоилось за 1,5 с");
            }
        }
    }

    #[test]
    fn stays_stable_with_slow_frames_and_limit() {
        let mut origin = [0.0f32, 0.0];
        let mut m = Model::new(1200.0, 800.0, [600.0, 10.0], origin, 2, 120.0);
        for _ in 0..40 {
            origin[0] += 80.0;
            origin[1] -= 40.0;
            m.step(origin, 0.1); // 10 кадров в секунду
            assert!(m.deviation(origin) <= 120.5);
        }
        m.release();
        for _ in 0..200 {
            m.step(origin, 0.05);
        }
        assert!(m.settled(origin), "{}", m.deviation(origin));
    }

    #[test]
    fn texture_has_round_corners_and_shadow() {
        let src = vec![0x00FF_0000u32; 100 * 60];
        let t = build_texture(&src, 100, 60, 10, 8.0);
        let tw = 120;
        // середина окна — непрозрачная красная
        assert_eq!(t[40 * tw + 60], 0xFFFF_0000);
        // самый угол окна срезан скруглением: там только тень
        let corner = t[10 * tw + 10];
        assert!(corner >> 24 < 0x60 && (corner >> 16) & 255 < 0x40, "{corner:08x}");
        // под окном — тень, дальше — пусто
        let under = t[71 * tw + 60];
        assert!(under >> 24 > 0x10 && under & 0x00FF_FFFF == 0, "{under:08x}");
        assert_eq!(t[0], 0);
    }
}
