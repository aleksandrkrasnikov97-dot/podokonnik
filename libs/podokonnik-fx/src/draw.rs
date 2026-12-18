//! Кадр эффектов: картинка в памяти (32 бита, премультиплированная альфа) и примитивы со сглаживанием.
//! Перенос «рисования» из sugrob.cpp (blendPx, drawDisc, drawLine, fillRect) и seasons.h (thinLine, drawLeaf,
//! drawEllipse). Чтобы на экран уходило только изменившееся, кадр поделён на плитки 64×64: в каждой помним,
//! где рисовали, — стираем и отправляем только эти места.

pub const TILE_SHIFT: i32 = 6;

#[derive(Clone, Copy)]
pub struct TileBox {
    pub x0: u8,
    pub y0: u8,
    pub x1: u8,
    pub y1: u8,
}
pub const BOX_EMPTY: TileBox = TileBox {
    x0: 255,
    y0: 255,
    x1: 0,
    y1: 0,
};

pub struct Canvas {
    pub pix: *mut u32,
    pub w: i32,
    pub h: i32,
    pub tw: i32,
    pub th: i32,
    pub tile_now: Vec<u8>,
    pub tile_prev: Vec<u8>,
    pub tile_box: Vec<TileBox>,
    /// рисовать только выше этой строки
    pub clip_y: i32,
    /// рисовать только между этими x (вход в домик)
    pub clip_x0: i32,
    pub clip_x1: i32,
    /// «дыра» — монитор, где открыта игра на весь экран: там не рисуем
    pub hole: (i32, i32, i32, i32),
    /// прямоугольники окон (в координатах кадра), под которыми рисовать нельзя — для «только по рабочему столу»
    pub under: Option<Vec<(i32, i32, i32, i32)>>,
}

impl Canvas {
    pub fn empty() -> Self {
        Self {
            pix: std::ptr::null_mut(),
            w: 0,
            h: 0,
            tw: 0,
            th: 0,
            tile_now: Vec::new(),
            tile_prev: Vec::new(),
            tile_box: Vec::new(),
            clip_y: i32::MAX,
            clip_x0: i32::MIN,
            clip_x1: i32::MAX,
            hole: (0, 0, 0, 0),
            under: None,
        }
    }

    pub fn reset_tiles(&mut self) {
        self.tw = (self.w + (1 << TILE_SHIFT) - 1) >> TILE_SHIFT;
        self.th = (self.h + (1 << TILE_SHIFT) - 1) >> TILE_SHIFT;
        let n = (self.tw * self.th) as usize;
        self.tile_now = vec![0; n];
        self.tile_prev = vec![0; n];
        self.tile_box = vec![BOX_EMPTY; n];
    }

    pub fn clear_all(&mut self) {
        if self.pix.is_null() {
            return;
        }
        unsafe { std::ptr::write_bytes(self.pix, 0, (self.w * self.h) as usize) };
        self.tile_prev.iter_mut().for_each(|t| *t = 0);
        self.tile_now.iter_mut().for_each(|t| *t = 0);
        self.tile_box.iter_mut().for_each(|b| *b = BOX_EMPTY);
    }

    /// стереть нарисованное в прошлом кадре: в каждой плитке — только место, где рисовали
    pub fn clear_dirty(&mut self) {
        let t = 1 << TILE_SHIFT;
        for ty in 0..self.th {
            for tx in 0..self.tw {
                let k = (ty * self.tw + tx) as usize;
                let bx = self.tile_box[k];
                if bx.x0 > bx.x1 {
                    continue;
                }
                let x0 = tx * t + bx.x0 as i32;
                let x1 = (tx * t + bx.x1 as i32 + 1).min(self.w);
                let y0 = ty * t + bx.y0 as i32;
                let y1 = (ty * t + bx.y1 as i32 + 1).min(self.h);
                for y in y0..y1 {
                    unsafe {
                        std::ptr::write_bytes(
                            self.pix.add((y * self.w + x0) as usize),
                            0,
                            (x1 - x0) as usize,
                        )
                    };
                }
                self.tile_box[k] = BOX_EMPTY;
            }
        }
        self.tile_now.iter_mut().for_each(|t| *t = 0);
    }

    #[inline]
    pub fn blend(&mut self, x: i32, y: i32, r: f32, g: f32, b: f32, mut a: f32) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h || y >= self.clip_y || x < self.clip_x0 || x >= self.clip_x1 || a <= 0.004 {
            return;
        }
        let (hx0, hy0, hx1, hy1) = self.hole;
        if x >= hx0 && x < hx1 && y >= hy0 && y < hy1 {
            return;
        }
        if let Some(u) = &self.under {
            for &(l, t, rr, bb) in u {
                if x >= l && x < rr && y >= t && y < bb {
                    return;
                }
            }
        }
        if a > 1.0 {
            a = 1.0;
        }
        let tk = ((y >> TILE_SHIFT) * self.tw + (x >> TILE_SHIFT)) as usize;
        self.tile_now[tk] = 1;
        {
            let bx = &mut self.tile_box[tk];
            let lx = (x & ((1 << TILE_SHIFT) - 1)) as u8;
            let ly = (y & ((1 << TILE_SHIFT) - 1)) as u8;
            if lx < bx.x0 {
                bx.x0 = lx;
            }
            if lx > bx.x1 {
                bx.x1 = lx;
            }
            if ly < bx.y0 {
                bx.y0 = ly;
            }
            if ly > bx.y1 {
                bx.y1 = ly;
            }
        }
        let p = unsafe { &mut *self.pix.add((y * self.w + x) as usize) };
        let inv = 1.0 - a;
        let bb = (b * a + (*p & 255) as f32 * inv + 0.5) as i32;
        let gg = (g * a + ((*p >> 8) & 255) as f32 * inv + 0.5) as i32;
        let rr = (r * a + ((*p >> 16) & 255) as f32 * inv + 0.5) as i32;
        let aa = (255.0 * a + ((*p >> 24) & 255) as f32 * inv + 0.5) as i32;
        *p = (bb.min(255) | (gg.min(255) << 8) | (rr.min(255) << 16) | (aa.min(255) << 24)) as u32;
    }

    /// 6.1.4: столбик пикселей x, y0..y1 — то же, что blend() по каждому, но проверки (края, «дыра», окна для
    /// «только по рабочему столу») и отметки плиток — один раз на столбик, а не на каждый пиксель.
    /// Нужно высоким сугробам: сотни тысяч пикселей за кадр. `col(y)` даёт (r, g, b, alpha) пикселя.
    #[inline]
    pub fn vspan<F: FnMut(i32) -> (f32, f32, f32, f32)>(&mut self, x: i32, y0: i32, y1: i32, mut col: F) {
        if x < 0 || x >= self.w || x < self.clip_x0 || x >= self.clip_x1 {
            return;
        }
        let top = y0.max(0);
        let bot = y1.min(self.h).min(self.clip_y);
        if top >= bot {
            return;
        }
        // куски столбика, где рисовать можно: вычитаем «дыру» и окна сверху
        let mut segs: [(i32, i32); 8] = [(0, 0); 8];
        let mut n = 1;
        segs[0] = (top, bot);
        let cut = |a: i32, b: i32, segs: &mut [(i32, i32); 8], n: &mut usize| {
            let mut out: [(i32, i32); 8] = [(0, 0); 8];
            let mut m = 0;
            for &(s0, s1) in segs.iter().take(*n) {
                if b <= s0 || a >= s1 {
                    if m < 8 {
                        out[m] = (s0, s1);
                        m += 1;
                    }
                    continue;
                }
                if a > s0 && m < 8 {
                    out[m] = (s0, a);
                    m += 1;
                }
                if b < s1 && m < 8 {
                    out[m] = (b, s1);
                    m += 1;
                }
            }
            *segs = out;
            *n = m;
        };
        let (hx0, hy0, hx1, hy1) = self.hole;
        if x >= hx0 && x < hx1 && hy1 > hy0 {
            cut(hy0, hy1, &mut segs, &mut n);
        }
        if let Some(u) = &self.under {
            for &(l, t, rr, bb) in u {
                if x >= l && x < rr && bb > t {
                    cut(t, bb, &mut segs, &mut n);
                    if n == 0 {
                        return;
                    }
                }
            }
        }
        let lx = (x & ((1 << TILE_SHIFT) - 1)) as u8;
        let tx = x >> TILE_SHIFT;
        let w = self.w as usize;
        for &(s0, s1) in segs.iter().take(n) {
            // отметки плиток — по одной на плитку, через которую идёт кусок (а не на каждый пиксель):
            // место для стирания в следующем кадре может выйти на пиксель-другой выше — это только стирание пустого
            let mut y = s0;
            while y < s1 {
                let ty = y >> TILE_SHIFT;
                let end = ((ty + 1) << TILE_SHIFT).min(s1);
                let tk = (ty * self.tw + tx) as usize;
                self.tile_now[tk] = 1;
                let bx = &mut self.tile_box[tk];
                bx.x0 = bx.x0.min(lx);
                bx.x1 = bx.x1.max(lx);
                bx.y0 = bx.y0.min((y & ((1 << TILE_SHIFT) - 1)) as u8);
                bx.y1 = bx.y1.max(((end - 1) & ((1 << TILE_SHIFT) - 1)) as u8);
                y = end;
            }
            let mut idx = s0 as usize * w + x as usize;
            for y in s0..s1 {
                let (r, g, b, a) = col(y);
                let p = unsafe { &mut *self.pix.add(idx) };
                idx += w;
                if a <= 0.004 {
                    continue;
                }
                let a = a.min(1.0);
                let inv = 1.0 - a;
                let bb = (b * a + (*p & 255) as f32 * inv + 0.5) as i32;
                let gg = (g * a + ((*p >> 8) & 255) as f32 * inv + 0.5) as i32;
                let rr = (r * a + ((*p >> 16) & 255) as f32 * inv + 0.5) as i32;
                let aa = (255.0 * a + ((*p >> 24) & 255) as f32 * inv + 0.5) as i32;
                *p = (bb.min(255) | (gg.min(255) << 8) | (rr.min(255) << 16) | (aa.min(255) << 24)) as u32;
            }
        }
    }

    /// круг со сглаживанием; shade>0 — объёмная заливка (снежки, комья)
    #[allow(clippy::too_many_arguments)]
    pub fn disc(
        &mut self,
        cx: f32,
        cy: f32,
        r: f32,
        rr: f32,
        gg: f32,
        bb: f32,
        alpha: f32,
        soft: f32,
        shade: f32,
    ) {
        let x0 = (cx - r - soft - 1.0).floor() as i32;
        let x1 = (cx + r + soft + 1.0).ceil() as i32;
        let y0 = (cy - r - soft - 1.0).floor() as i32;
        let y1 = (cy + r + soft + 1.0).ceil() as i32;
        if x1 < 0 || y1 < 0 || x0 >= self.w || y0 >= self.h {
            return;
        }
        let (x0, y0, x1, y1) = (x0.max(0), y0.max(0), x1.min(self.w - 1), y1.min(self.h - 1));
        for y in y0..=y1 {
            let dy = y as f32 + 0.5 - cy;
            for x in x0..=x1 {
                let dx = x as f32 + 0.5 - cx;
                let dist = (dx * dx + dy * dy).sqrt();
                let cov = ((r - dist) / soft + 0.5).clamp(0.0, 1.0);
                if cov <= 0.0 {
                    continue;
                }
                let mut l = 1.0;
                if shade > 0.0 && r > 0.5 {
                    let nx = dx / r;
                    let ny = dy / r;
                    l = 1.0 - shade * (0.45 + 0.45 * nx + 0.6 * ny).clamp(0.0, 1.0);
                    if dist > r - 1.1 {
                        l *= 0.86;
                    }
                }
                self.blend(x, y, rr * l, gg * l, bb * l, alpha * cov);
            }
        }
    }

    /// тонкая линия со сглаживанием
    #[allow(clippy::too_many_arguments)]
    pub fn thin_line(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        r: f32,
        g: f32,
        b: f32,
        a: f32,
    ) {
        let dx = x1 - x0;
        let dy = y1 - y0;
        let len = dx.abs().max(dy.abs());
        let n = (len.ceil() as i32).max(1);
        for i in 0..=n {
            let t = i as f32 / n as f32;
            let x = x0 + dx * t;
            let y = y0 + dy * t;
            if dx.abs() < dy.abs() {
                let xi = x.floor() as i32;
                let f = x - xi as f32;
                self.blend(xi, y as i32, r, g, b, a * (1.0 - f));
                self.blend(xi + 1, y as i32, r, g, b, a * f);
            } else {
                let yi = y.floor() as i32;
                let f = y - yi as f32;
                self.blend(x as i32, yi, r, g, b, a * (1.0 - f));
                self.blend(x as i32, yi + 1, r, g, b, a * f);
            }
        }
    }

    /// лист/лепесток: вытянутая форма с острыми концами и прожилкой
    #[allow(clippy::too_many_arguments)]
    pub fn leaf(
        &mut self,
        cx: f32,
        cy: f32,
        len: f32,
        wid: f32,
        ang: f32,
        r: f32,
        g: f32,
        b: f32,
        alpha: f32,
        vein: bool,
    ) {
        let ll = len * 0.5;
        let ww = (wid * 0.5).max(0.35);
        let rad = ll + 1.5;
        let x0 = (cx - rad).floor() as i32;
        let x1 = (cx + rad).ceil() as i32;
        let y0 = (cy - rad).floor() as i32;
        let y1 = (cy + rad).ceil() as i32;
        if x1 < 0 || y1 < 0 || x0 >= self.w || y0 >= self.h {
            return;
        }
        let (ca, sa) = (ang.cos(), ang.sin());
        for y in y0.max(0)..=y1.min(self.h - 1) {
            let dy = y as f32 + 0.5 - cy;
            for x in x0.max(0)..=x1.min(self.w - 1) {
                let dx = x as f32 + 0.5 - cx;
                let u = dx * ca + dy * sa;
                let v = -dx * sa + dy * ca;
                let t = u / ll;
                if t <= -1.05 || t >= 1.05 {
                    continue;
                }
                let tt = t.clamp(-1.0, 1.0);
                let prof = ww * (1.0 - tt * tt).max(0.0).sqrt() * (1.0 - 0.22 * tt);
                let edge = prof - v.abs();
                let cov = (edge + 0.5).clamp(0.0, 1.0) * ((ll - u.abs()) + 0.5).clamp(0.0, 1.0);
                if cov <= 0.0 {
                    continue;
                }
                let mut l = 0.82 + 0.18 * (edge / ww.max(0.5)).clamp(0.0, 1.0);
                if vein && prof > 1.2 && v.abs() < 0.45 {
                    l *= 0.78;
                }
                self.blend(x, y, r * l, g * l, b * l, alpha * cov);
            }
        }
    }

    /// эллипс по осям (крылья бабочек, тюльпаны)
    #[allow(clippy::too_many_arguments)]
    pub fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, r: f32, g: f32, b: f32, a: f32) {
        let rx = rx.max(0.3);
        let ry = ry.max(0.3);
        let x0 = (cx - rx - 1.0).floor() as i32;
        let x1 = (cx + rx + 1.0).ceil() as i32;
        let y0 = (cy - ry - 1.0).floor() as i32;
        let y1 = (cy + ry + 1.0).ceil() as i32;
        for y in y0.max(0)..=y1.min(self.h - 1) {
            for x in x0.max(0)..=x1.min(self.w - 1) {
                let nx = (x as f32 + 0.5 - cx) / rx;
                let ny = (y as f32 + 0.5 - cy) / ry;
                let d = (nx * nx + ny * ny).sqrt();
                let cov = ((1.0 - d) * rx.min(ry) + 0.5).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend(x, y, r, g, b, a * cov);
                }
            }
        }
    }
}
