//! Сугробы (и трава, листва) на верхних краях окон — перенос «физики сугробов» из sugrob.cpp.
//! Край окна поделён на ячейки шириной CW пикселей; в каждой — высота слоя. Снег ложится бугорком (deposit),
//! осыпается, если склон круче угла естественного откоса (relax); на скруглённых углах Windows 11 край опускается
//! (base), и снег там не держится.

pub const CW: i32 = 2;

pub const SEA_WINTER: i32 = 0;
pub const SEA_SPRING: i32 = 1;
pub const SEA_SUMMER: i32 = 2;
pub const SEA_AUTUMN: i32 = 3;

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Rect {
    pub l: i32,
    pub t: i32,
    pub r: i32,
    pub b: i32,
}

impl Rect {
    pub fn w(&self) -> i32 {
        self.r - self.l
    }
    pub fn h(&self) -> i32 {
        self.b - self.t
    }
}

/// лист/лепесток/пушинка, лежащие на окне
#[derive(Clone, Copy)]
pub struct Decor {
    pub rx: f32,
    pub ang: f32,
    pub size: f32,
    pub age: f32,
    pub life: f32,
    pub kind: u8,
    pub col: u8,
}

#[derive(Clone, Copy)]
pub struct Flower {
    pub rx: f32,
    pub grow: f32,
    pub kind: u8,
    pub col: u8,
}

/// подходящее окно (сверху вниз по Z)
#[derive(Clone, Copy, Default)]
pub struct Wi {
    pub h: isize,
    pub r: Rect,
    pub tb: bool,
    pub zoomed: bool,
    pub round: bool,
    pub topmost: bool,
    /// сугробы тут выключены: окно нужно только питомцу и украшениям
    pub no_snow: bool,
    /// низ экрана при автоскрываемой панели задач
    pub auto_hid: bool,
    pub tb_shown: bool,
    /// своё скругление (фигура дока); < 0 — как у окон Windows
    pub radius: f32,
}

#[derive(Clone, Default)]
pub struct Cap {
    pub h: isize,
    pub r: Rect,
    pub d: Vec<f32>,
    pub base: Vec<f32>,
    pub vis: Vec<u8>,
    pub round_r: f32,
    pub seen: bool,
    pub taskbar: bool,
    pub zoomed: bool,
    pub no_snow: bool,
    pub man_timer: f32,
    pub man_delay: f32,
    pub decor: Vec<Decor>,
    pub flowers: Vec<Flower>,
    pub flower_t: f32,
}

impl Cap {
    pub fn n(&self) -> i32 {
        self.d.len() as i32
    }
    pub fn edge_y(&self, j: i32) -> f32 {
        self.r.t as f32
            + if j >= 0 && (j as usize) < self.base.len() {
                self.base[j as usize]
            } else {
                0.0
            }
    }
    pub fn smooth_d(&self, j: i32) -> f32 {
        let nn = self.n();
        if nn == 0 {
            return 0.0;
        }
        let j = j.clamp(0, nn - 1);
        let a = self.d[(j - 1).max(0) as usize];
        let b = self.d[j as usize];
        let e = self.d[(j + 1).min(nn - 1) as usize];
        (a + 2.0 * b + e) * 0.25
    }
    pub fn surf_y(&self, j: i32) -> f32 {
        self.edge_y(j) - self.smooth_d(j)
    }

    /// опускание края у скруглённых углов
    pub fn compute_base(&mut self) {
        let n = self.n();
        self.base = vec![0.0; n as usize];
        let rr = self.round_r;
        if rr <= 0.0 {
            return;
        }
        let width = self.r.w() as f32;
        for j in 0..n {
            let xc = (j as f32 + 0.5) * CW as f32;
            let dx = xc.min(width - xc);
            if dx < rr {
                let t = rr - dx;
                self.base[j as usize] = rr - (rr * rr - t * t).max(0.0).sqrt();
            }
        }
    }

    /// слой осыпается, где склон круче угла откоса; толщина ограничена (у краёв окна и на скруглениях — тоньше)
    pub fn relax(&mut self, j: i32, md: f32) {
        let n = self.n();
        if n == 0 {
            return;
        }
        // высокие сугробы (настройка «Высота сугробов») осыпаются дальше и дольше, иначе на склонах остаются ступеньки
        let (reach, sweeps) = if md > 60.0 { (40, 20) } else { (18, 6) };
        let lo = (j - reach).max(0);
        let hi = (j + reach).min(n - 1);
        let repose = CW as f32 * 0.45;
        for _ in 0..sweeps {
            for k in lo..hi {
                let (k0, k1) = (k as usize, k as usize + 1);
                let diff = self.d[k0] - self.d[k1];
                if diff > repose {
                    let m = (diff - repose) * 0.5;
                    self.d[k0] -= m;
                    self.d[k1] += m;
                } else if -diff > repose {
                    let m = (-diff - repose) * 0.5;
                    self.d[k1] -= m;
                    self.d[k0] += m;
                }
            }
        }
        for k in lo..=hi {
            let edge = ((k.min(n - 1 - k)) as f32 + 0.6) * CW as f32 * 0.9 + 0.6;
            let mut lim = md.min(edge);
            if self.round_r > 0.0 && (k as usize) < self.base.len() && self.base[k as usize] > 0.0 {
                // на скруглённом углу снег не держится и у высоких сугробов: потолок — от радиуса угла
                let corner = md.min(self.round_r * 3.0);
                lim = lim.min(corner * (1.0 - self.base[k as usize] / self.round_r).max(0.0) * 0.8 + 0.4);
            }
            if self.d[k as usize] > lim {
                self.d[k as usize] = lim;
            }
        }
    }

    /// снег ложится мягким бугорком на несколько ячеек
    pub fn deposit(&mut self, j: i32, amt: f32, md: f32) {
        const W: [f32; 9] = [0.03, 0.07, 0.12, 0.17, 0.22, 0.17, 0.12, 0.07, 0.03];
        let n = self.n();
        for k in -4..=4 {
            let t = j + k;
            if t >= 0 && t < n {
                self.d[t as usize] += amt * W[(k + 4) as usize];
            }
        }
        self.relax(j, md);
    }

    pub fn add_decor(&mut self, s: f32, kind: u8, x: f32, ang: f32, size: f32, col: u8, life: f32) {
        let max_n = ((self.r.w() as f32) / (4.5 * s)).max(8.0) as usize;
        if self.decor.len() >= max_n {
            self.decor.remove(0);
        }
        self.decor.push(Decor {
            rx: x - self.r.l as f32,
            ang,
            size,
            age: 0.0,
            life,
            kind,
            col,
        });
    }
}

/// предельная толщина слоя
pub fn max_depth(season: i32, taskbar: bool, s: f32) -> f32 {
    s * match season {
        SEA_SPRING => {
            if taskbar {
                10.0
            } else {
                9.0
            }
        }
        SEA_SUMMER => {
            if taskbar {
                13.0
            } else {
                12.0
            }
        }
        SEA_AUTUMN => {
            if taskbar {
                11.0
            } else {
                9.0
            }
        }
        _ => {
            if taskbar {
                16.0
            } else {
                13.0
            }
        }
    }
}

/// 6.1.4: потолок сугроба с учётом настройки «Высота сугробов» (только зимой: трава и листва — как были).
/// «Без ограничения» — потолка нет, форму держит только склон (угол откоса) и края окна.
pub fn snow_depth(season: i32, taskbar: bool, s: f32, height: i32) -> f32 {
    let md = max_depth(season, taskbar, s);
    if season != SEA_WINTER {
        return md;
    }
    match height {
        1 => md * 3.0,
        2 => 100_000.0 * s,
        _ => md,
    }
}

#[inline]
pub fn hash2(x: i32, y: i32) -> u32 {
    let mut h = (x as u32)
        .wrapping_mul(374761393)
        .wrapping_add((y as u32).wrapping_mul(668265263));
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^ (h >> 16)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cap(w: i32) -> Cap {
        let mut c = Cap {
            r: Rect {
                l: 0,
                t: 100,
                r: w,
                b: 300,
            },
            ..Default::default()
        };
        let n = (w / CW) as usize;
        c.d = vec![0.0; n];
        c.vis = vec![1; n];
        c.compute_base();
        c
    }

    #[test]
    fn deposit_is_limited_and_smooth() {
        let mut c = cap(400);
        for _ in 0..500 {
            c.deposit(100, 3.0, 13.0);
        }
        assert!(c.d.iter().all(|&v| v <= 13.0 + 1e-3));
        for k in 0..c.d.len() - 1 {
            assert!((c.d[k] - c.d[k + 1]).abs() <= CW as f32 * 0.45 + 1e-3);
        }
    }

    /// засыпаем окно снегом по всей ширине и смотрим, какой вышел сугроб
    fn heap(height: i32, round: f32) -> Cap {
        let mut c = cap(400);
        c.round_r = round;
        c.compute_base();
        let md = snow_depth(SEA_WINTER, false, 1.0, height);
        for i in 0..40_000 {
            c.deposit((i * 37 % c.n()) as i32, 2.0, md);
        }
        c
    }

    #[test]
    fn drift_height_setting() {
        let top = |c: &Cap| c.d.iter().cloned().fold(0.0, f32::max);
        let normal = top(&heap(0, 0.0));
        let high = top(&heap(1, 0.0));
        let free = top(&heap(2, 0.0));
        assert!(normal <= 13.0 + 1e-3);
        assert!(high > 13.0 && high <= 39.0 + 1e-3, "{high}");
        assert!(free > 39.0, "{free}");
        let c = heap(2, 0.0);
        let n = c.d.len();
        let slope = (0..n - 1).map(|k| (c.d[k] - c.d[k + 1]).abs()).fold(0.0, f32::max);
        let bump = (1..n - 1).map(|k| (c.d[k - 1] - 2.0 * c.d[k] + c.d[k + 1]).abs()).fold(0.0, f32::max);
        // ровный холм без ступенек: не круче, чем у краёв обычных сугробов, и без резких изломов
        assert!(slope <= CW as f32 * 0.9 + 1e-3, "{slope}");
        assert!(bump <= 1.2, "{bump}");
        // трава и листва — как были
        assert_eq!(snow_depth(SEA_SUMMER, false, 1.0, 2), max_depth(SEA_SUMMER, false, 1.0));
        // на скруглённых углах снег не держится и у высоких сугробов
        let r = heap(2, 8.0);
        assert!(r.d[0] <= 8.0 * 3.0 * 0.8 + 0.4 + 1e-3 && r.d[0] < 3.0, "{}", r.d[0]);
    }

    #[test]
    fn rounded_corners_drop_the_edge() {
        let mut c = cap(200);
        c.round_r = 8.0;
        c.compute_base();
        assert!(c.base[0] > 0.0);
        assert_eq!(c.base[50], 0.0);
    }
}
