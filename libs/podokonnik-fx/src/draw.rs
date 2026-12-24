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
/// что на экране — неизвестно: плитку надо показать
const SUM_UNKNOWN: u64 = u64::MAX;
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
    /// 6.1.4: отпечаток того, что в плитке сейчас на экране (0 — пусто)
    pub tile_sum: Vec<u64>,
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
            tile_sum: Vec::new(),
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
        self.tile_sum = vec![SUM_UNKNOWN; n];
    }

    pub fn clear_all(&mut self) {
        if self.pix.is_null() {
            return;
        }
        unsafe { std::ptr::write_bytes(self.pix, 0, (self.w * self.h) as usize) };
        self.tile_prev.iter_mut().for_each(|t| *t = 0);
        self.tile_now.iter_mut().for_each(|t| *t = 0);
        self.tile_box.iter_mut().for_each(|b| *b = BOX_EMPTY);
        self.tile_sum.iter_mut().for_each(|t| *t = SUM_UNKNOWN);
    }

    /// 6.1.4: кадр закончен. Отдаёт: рисовали ли что-нибудь сейчас или в прошлом кадре, и прямоугольник, который
    /// и правда изменился (l, t, r, b). Питомец с домиком — это десяток плиток, и почти всегда меняется одна-две:
    /// домик неподвижен, а раньше на экран каждый раз уходила вся полоса от домика до питомца.
    pub fn finish_frame(&mut self) -> (bool, Option<(i32, i32, i32, i32)>) {
        let t = 1 << TILE_SHIFT;
        let used = (0..self.tile_now.len()).filter(|&k| self.tile_now[k] != 0 || self.tile_prev[k] != 0).count();
        // снегопад занимает весь экран и меняется целиком — сверять незачем
        let compare = used * 8 <= self.tile_now.len();
        let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, -1, -1);
        for ty in 0..self.th {
            for tx in 0..self.tw {
                let k = (ty * self.tw + tx) as usize;
                if self.tile_now[k] == 0 && self.tile_prev[k] == 0 {
                    continue;
                }
                if compare {
                    let sum = self.sum_of(tx, ty);
                    if sum == self.tile_sum[k] {
                        continue;
                    }
                    self.tile_sum[k] = sum;
                } else {
                    self.tile_sum[k] = SUM_UNKNOWN;
                }
                x0 = x0.min(tx);
                y0 = y0.min(ty);
                x1 = x1.max(tx);
                y1 = y1.max(ty);
            }
        }
        std::mem::swap(&mut self.tile_prev, &mut self.tile_now);
        let r = (x1 >= 0).then(|| (x0 * t, y0 * t, ((x1 + 1) * t).min(self.w), ((y1 + 1) * t).min(self.h)));
        (used > 0, r)
    }

    /// отпечаток плитки: место и цвет каждой закрашенной точки
    fn sum_of(&self, tx: i32, ty: i32) -> u64 {
        let t = 1 << TILE_SHIFT;
        let bx = self.tile_box[(ty * self.tw + tx) as usize];
        if bx.x0 > bx.x1 || self.pix.is_null() {
            return 0;
        }
        let x0 = tx * t + bx.x0 as i32;
        let x1 = (tx * t + bx.x1 as i32 + 1).min(self.w);
        let y1 = (ty * t + bx.y1 as i32 + 1).min(self.h);
        let mut h = 0xcbf2_9ce4_8422_2325u64 ^ u32::from_le_bytes([bx.x0, bx.y0, bx.x1, bx.y1]) as u64;
        for y in ty * t + bx.y0 as i32..y1 {
            let row = unsafe { std::slice::from_raw_parts(self.pix.add((y * self.w + x0) as usize), (x1 - x0) as usize) };
            for &p in row {
                h = (h.rotate_left(5) ^ p as u64).wrapping_mul(0x517c_c1b7_2722_0a95);
            }
        }
        h.max(1).min(SUM_UNKNOWN - 1)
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

    /// строка готовых пикселей (BGRA, цвет уже умножен на прозрачность) с общей прозрачностью k (0..=256):
    /// быстрый вывод заранее нарисованных картинок (спрайтов) — целочисленно, проверки и плитки раз на строку
    pub fn row_premul(&mut self, y: i32, x0: i32, src: &[u32], k: u32) {
        if k == 0 || src.is_empty() || y < 0 || y >= self.h || y >= self.clip_y {
            return;
        }
        let a = x0.max(0).max(self.clip_x0);
        let b = (x0 + src.len() as i32).min(self.w).min(self.clip_x1);
        if a >= b {
            return;
        }
        // куски строки, где рисовать можно: вычитаем «дыру» и окна сверху
        let mut segs: [(i32, i32); 8] = [(0, 0); 8];
        let mut n = 1;
        segs[0] = (a, b);
        let cut = |c0: i32, c1: i32, segs: &mut [(i32, i32); 8], n: &mut usize| {
            let mut out: [(i32, i32); 8] = [(0, 0); 8];
            let mut m = 0;
            for &(s0, s1) in segs.iter().take(*n) {
                if c1 <= s0 || c0 >= s1 {
                    if m < 8 {
                        out[m] = (s0, s1);
                        m += 1;
                    }
                    continue;
                }
                if c0 > s0 && m < 8 {
                    out[m] = (s0, c0);
                    m += 1;
                }
                if c1 < s1 && m < 8 {
                    out[m] = (c1, s1);
                    m += 1;
                }
            }
            *segs = out;
            *n = m;
        };
        let (hx0, hy0, hx1, hy1) = self.hole;
        if y >= hy0 && y < hy1 && hx1 > hx0 {
            cut(hx0, hx1, &mut segs, &mut n);
        }
        if let Some(u) = &self.under {
            for &(l, t, rr, bb) in u {
                if y >= t && y < bb && rr > l {
                    cut(l, rr, &mut segs, &mut n);
                    if n == 0 {
                        return;
                    }
                }
            }
        }
        let k = k.min(256);
        let ly = (y & ((1 << TILE_SHIFT) - 1)) as u8;
        let ty = y >> TILE_SHIFT;
        let row = (y * self.w) as usize;
        #[inline(always)]
        fn div255(x: u32) -> u32 {
            (x + 128 + ((x + 128) >> 8)) >> 8
        }
        for &(s0, s1) in segs.iter().take(n) {
            // только непрозрачная часть куска — меньше места на экран в следующем кадре
            let (mut f0, mut f1) = (s1, s0);
            for x in s0..s1 {
                if src[(x - x0) as usize] != 0 {
                    f0 = x;
                    break;
                }
            }
            if f0 >= s1 {
                continue;
            }
            for x in (f0..s1).rev() {
                if src[(x - x0) as usize] != 0 {
                    f1 = x + 1;
                    break;
                }
            }
            let mut x = f0;
            while x < f1 {
                let tx = x >> TILE_SHIFT;
                let end = ((tx + 1) << TILE_SHIFT).min(f1);
                let tk = (ty * self.tw + tx) as usize;
                self.tile_now[tk] = 1;
                let bx = &mut self.tile_box[tk];
                bx.x0 = bx.x0.min((x & ((1 << TILE_SHIFT) - 1)) as u8);
                bx.x1 = bx.x1.max(((end - 1) & ((1 << TILE_SHIFT) - 1)) as u8);
                bx.y0 = bx.y0.min(ly);
                bx.y1 = bx.y1.max(ly);
                x = end;
            }
            let dst = unsafe { std::slice::from_raw_parts_mut(self.pix.add(row + f0 as usize), (f1 - f0) as usize) };
            let src = &src[(f0 - x0) as usize..(f1 - x0) as usize];
            for (d, &sp) in dst.iter_mut().zip(src) {
                if sp == 0 {
                    continue;
                }
                let sa = ((sp >> 24) * k) >> 8;
                let inv = 255 - sa.min(255);
                let dv = *d;
                let ch = |sh: u32| -> u32 { ((((sp >> sh) & 255) * k) >> 8) + div255(((dv >> sh) & 255) * inv) };
                let (b0, g0, r0, a0) = (ch(0).min(255), ch(8).min(255), ch(16).min(255), ch(24).min(255));
                *d = b0 | (g0 << 8) | (r0 << 16) | (a0 << 24);
            }
        }
    }

    /// мягкий круг (как `disc` без тени): прозрачность по таблице от квадрата расстояния и вывод строками —
    /// для больших свечений (сотни тысяч точек) во много раз быстрее
    #[allow(clippy::too_many_arguments)]
    pub fn radial(&mut self, cx: f32, cy: f32, r: f32, soft: f32, c: (f32, f32, f32), alpha: f32) {
        if alpha <= 0.004 || r + soft <= 0.0 {
            return;
        }
        const N: usize = 2048;
        let soft = soft.max(0.5);
        let ro = r + soft * 0.5 + 1.0;
        let ro2 = ro * ro;
        let mut lut = [0u32; N + 1];
        for (i, v) in lut.iter_mut().enumerate() {
            let d = (i as f32 / N as f32 * ro2).sqrt();
            let a = (((r - d) / soft + 0.5).clamp(0.0, 1.0) * alpha).min(1.0);
            let ch = |x: f32| ((x * a + 0.5) as u32).min(255);
            *v = ch(c.2) | (ch(c.1) << 8) | (ch(c.0) << 16) | (((a * 255.0 + 0.5) as u32).min(255) << 24);
        }
        let scale = N as f32 / ro2;
        let y0 = ((cy - ro).floor() as i32).max(0);
        let y1 = ((cy + ro).ceil() as i32).min(self.h);
        let mut row: Vec<u32> = Vec::new();
        for y in y0..y1 {
            let dy = y as f32 + 0.5 - cy;
            let rem = ro2 - dy * dy;
            if rem <= 0.0 {
                continue;
            }
            let hw = rem.sqrt();
            let x0 = ((cx - hw).floor() as i32).max(0);
            let x1 = ((cx + hw).ceil() as i32).min(self.w);
            if x0 >= x1 {
                continue;
            }
            row.clear();
            let dy2 = dy * dy;
            for x in x0..x1 {
                let dx = x as f32 + 0.5 - cx;
                row.push(lut[(((dx * dx + dy2) * scale) as usize).min(N)]);
            }
            self.row_premul(y, x0, &row, 256);
        }
    }

    /// кольцо радиуса r, полутолщина half, край мягкий на soft (> 1 — свечение: покрытие в квадрате), как `ring`
    /// у праздников, но по таблице от квадрата расстояния и строками — для больших волн во много раз быстрее
    #[allow(clippy::too_many_arguments)]
    pub fn annulus(&mut self, cx: f32, cy: f32, r: f32, half: f32, soft: f32, c: (f32, f32, f32), alpha: f32) {
        if alpha <= 0.004 || r <= 0.0 {
            return;
        }
        const N: usize = 4096;
        let soft = soft.max(1.0);
        let ro = r + half + soft;
        let ri = (r - half - soft).max(0.0);
        let (ro2, ri2) = (ro * ro, ri * ri);
        let span = (ro2 - ri2).max(1e-3);
        let mut lut = [0u32; N + 1];
        for (i, v) in lut.iter_mut().enumerate() {
            let d = (ri2 + i as f32 / N as f32 * span).sqrt();
            let mut cov = ((half - (d - r).abs()) / soft + 0.5).clamp(0.0, 1.0);
            if soft > 1.0 {
                cov *= cov;
            }
            let a = (cov * alpha).min(1.0);
            let ch = |x: f32| ((x * a + 0.5) as u32).min(255);
            *v = ch(c.2) | (ch(c.1) << 8) | (ch(c.0) << 16) | (((a * 255.0 + 0.5) as u32).min(255) << 24);
        }
        let scale = N as f32 / span;
        let y0 = ((cy - ro).floor() as i32).max(0);
        let y1 = ((cy + ro).ceil() as i32).min(self.h);
        let mut row: Vec<u32> = Vec::new();
        for y in y0..y1 {
            let dy = y as f32 + 0.5 - cy;
            let dy2 = dy * dy;
            if dy2 >= ro2 {
                continue;
            }
            let xo = (ro2 - dy2).sqrt();
            let xi = if dy2 < ri2 { (ri2 - dy2).sqrt() } else { -1.0 };
            let spans: [(f32, f32); 2] = if xi > 0.0 { [(cx - xo, cx - xi), (cx + xi, cx + xo)] } else { [(cx - xo, cx + xo), (1.0, 0.0)] };
            for (s0, s1) in spans {
                if s1 < s0 {
                    continue;
                }
                let x0 = (s0.floor() as i32).max(0);
                let x1 = (s1.ceil() as i32 + 1).min(self.w);
                if x0 >= x1 {
                    continue;
                }
                row.clear();
                for x in x0..x1 {
                    let dx = x as f32 + 0.5 - cx;
                    let q = dx * dx + dy2 - ri2;
                    row.push(if q < 0.0 || q > span { 0 } else { lut[((q * scale) as usize).min(N)] });
                }
                self.row_premul(y, x0, &row, 256);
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

/// заранее нарисованная картинка (цвет умножен на прозрачность) и где в ней «середина» — чтобы тяжёлое
/// (мягкие круги, буквы с обводкой) рисовать один раз, а в кадре только быстро выводить
pub struct Sprite {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
    /// у каждой строки — где непрозрачное: [l, r)
    rows: Vec<(i32, i32)>,
    pub ox: f32,
    pub oy: f32,
}

impl Sprite {
    /// нарисовать картинку w×h обычными средствами холста; (ox, oy) — её «середина»
    pub fn render(w: i32, h: i32, ox: f32, oy: f32, f: impl FnOnce(&mut Canvas)) -> Sprite {
        let (w, h) = (w.max(1), h.max(1));
        let mut px = vec![0u32; (w * h) as usize];
        {
            let mut cv = Canvas::empty();
            cv.pix = px.as_mut_ptr();
            cv.w = w;
            cv.h = h;
            cv.reset_tiles();
            f(&mut cv);
        }
        let rows = (0..h)
            .map(|y| {
                let r = &px[(y * w) as usize..((y + 1) * w) as usize];
                match r.iter().position(|&p| p != 0) {
                    Some(l) => (l as i32, r.iter().rposition(|&p| p != 0).unwrap_or(l) as i32 + 1),
                    None => (0, 0),
                }
            })
            .collect();
        Sprite { w, h, px, rows, ox, oy }
    }

    /// вывести так, чтобы «середина» попала в (cx, cy); a — прозрачность 0..1
    pub fn blit(&self, cv: &mut Canvas, cx: f32, cy: f32, a: f32) {
        let k = (a.clamp(0.0, 1.0) * 256.0 + 0.5) as u32;
        if k == 0 {
            return;
        }
        let (x0, y0) = ((cx - self.ox).round() as i32, (cy - self.oy).round() as i32);
        for (j, &(l, r)) in self.rows.iter().enumerate() {
            if r > l {
                let off = j * self.w as usize;
                cv.row_premul(y0 + j as i32, x0 + l, &self.px[off + l as usize..off + r as usize], k);
            }
        }
    }

    /// вывести с масштабом sc (сглаженно, по четырём соседним точкам); почти 1 — как есть
    pub fn blit_scaled(&self, cv: &mut Canvas, cx: f32, cy: f32, sc: f32, a: f32) {
        if (sc - 1.0).abs() < 0.002 {
            return self.blit(cv, cx, cy, a);
        }
        let k = (a.clamp(0.0, 1.0) * 256.0 + 0.5) as u32;
        if k == 0 || sc <= 0.01 {
            return;
        }
        let inv = 1.0 / sc;
        let x0 = ((cx - self.ox * sc).floor() as i32).max(0);
        let x1 = ((cx + (self.w as f32 - self.ox) * sc).ceil() as i32).min(cv.w);
        let y0 = ((cy - self.oy * sc).floor() as i32).max(0);
        let y1 = ((cy + (self.h as f32 - self.oy) * sc).ceil() as i32).min(cv.h);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        // для каждого столбца — один раз: из какой точки картинки и с каким весом
        let cols: Vec<(i32, u32)> = (x0..x1)
            .map(|x| {
                let u = (x as f32 + 0.5 - cx) * inv + self.ox - 0.5;
                let ux = u.floor();
                (ux as i32, ((u - ux) * 256.0) as u32)
            })
            .collect();
        // две точки упакованы: красный и синий — в одном числе, альфа и зелёный — в другом
        #[inline(always)]
        fn lerp(p: u32, q: u32, f: u32) -> u32 {
            let g = 256 - f;
            let rb = (((p & 0x00FF_00FF) * g + (q & 0x00FF_00FF) * f) >> 8) & 0x00FF_00FF;
            let ag = (((p >> 8) & 0x00FF_00FF) * g + ((q >> 8) & 0x00FF_00FF) * f) & 0xFF00_FF00;
            rb | ag
        }
        let mut row = vec![0u32; (x1 - x0) as usize];
        let w = self.w;
        let src_row = |sy: i32| -> Option<(&[u32], i32, i32)> {
            if sy < 0 || sy >= self.h {
                return None;
            }
            let (l, r) = self.rows[sy as usize];
            if r <= l {
                return None;
            }
            Some((&self.px[(sy * w) as usize..((sy + 1) * w) as usize], l, r))
        };
        for y in y0..y1 {
            let v = (y as f32 + 0.5 - cy) * inv + self.oy - 0.5;
            let vy = v.floor();
            let fy = ((v - vy) * 256.0) as u32;
            let sy = vy as i32;
            let (ra, rb) = (src_row(sy), src_row(sy + 1));
            if ra.is_none() && rb.is_none() {
                continue;
            }
            // где в строках картинки есть точки — только там и считаем
            let (lo, hi) = match (ra, rb) {
                (Some((_, l0, r0)), Some((_, l1, r1))) => (l0.min(l1), r0.max(r1)),
                (Some((_, l, r)), None) | (None, Some((_, l, r))) => (l, r),
                _ => continue,
            };
            let get = |rw: Option<(&[u32], i32, i32)>, x: i32| -> u32 {
                match rw {
                    Some((px, l, r)) if x >= l && x < r => px[x as usize],
                    _ => 0,
                }
            };
            let mut first = usize::MAX;
            let mut last = 0usize;
            for (i, &(sx, fx)) in cols.iter().enumerate() {
                if sx + 1 < lo || sx >= hi {
                    row[i] = 0;
                    continue;
                }
                let (p00, p10, p01, p11) = (get(ra, sx), get(ra, sx + 1), get(rb, sx), get(rb, sx + 1));
                let px = if (p00 | p10 | p01 | p11) == 0 { 0 } else { lerp(lerp(p00, p10, fx), lerp(p01, p11, fx), fy) };
                row[i] = px;
                if px != 0 {
                    first = first.min(i);
                    last = i;
                }
            }
            if first != usize::MAX {
                cv.row_premul(y, x0 + first as i32, &row[first..=last], k);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn canvas(buf: &mut [u32], w: i32, h: i32) -> Canvas {
        let mut cv = Canvas::empty();
        cv.pix = buf.as_mut_ptr();
        cv.w = w;
        cv.h = h;
        cv.reset_tiles();
        cv
    }

    /// картинка через спрайт — та же, что нарисованная прямо (до округления), и с «дырой», и под окнами
    #[test]
    fn sprite_blit_matches_direct_drawing() {
        let (w, h) = (160, 120);
        let draw = |cv: &mut Canvas, dx: f32, dy: f32| {
            cv.disc(40.0 + dx, 40.0 + dy, 25.0, 250., 180., 60., 0.8, 10.0, 0.0);
            cv.disc(55.0 + dx, 45.0 + dy, 12.0, 30., 60., 220., 0.6, 2.0, 0.0);
        };
        for clip in 0..3 {
            let setup = |cv: &mut Canvas| {
                if clip == 1 {
                    cv.hole = (50, 0, 70, 120);
                }
                if clip == 2 {
                    cv.under = Some(vec![(30, 30, 90, 50)]);
                }
                // фон под картинкой
                for y in 0..120 {
                    for x in 0..160 {
                        if (x + y) % 3 == 0 {
                            cv.blend(x, y, 90., 120., 140., 0.5);
                        }
                    }
                }
            };
            let mut a = vec![0u32; (w * h) as usize];
            let mut ca = canvas(&mut a, w, h);
            setup(&mut ca);
            draw(&mut ca, 20.0, 10.0);
            drop(ca);
            let sp = Sprite::render(100, 100, 0.0, 0.0, |c| draw(c, 0.0, 0.0));
            let mut b = vec![0u32; (w * h) as usize];
            let mut cb = canvas(&mut b, w, h);
            setup(&mut cb);
            sp.blit(&mut cb, 20.0, 10.0, 1.0);
            drop(cb);
            let worst = a
                .iter()
                .zip(&b)
                .map(|(p, q)| (0..4).map(|i| (((p >> (i * 8)) & 255) as i32 - ((q >> (i * 8)) & 255) as i32).abs()).max().unwrap())
                .max()
                .unwrap();
            assert!(worst <= 3, "вариант {clip}: расхождение {worst}");
        }
    }

    #[test]
    fn sprite_scaled_blit_stays_in_bounds_and_covers() {
        let sp = Sprite::render(40, 40, 20.0, 20.0, |c| c.disc(20.0, 20.0, 15.0, 255., 255., 255., 1.0, 1.0, 0.0));
        let (w, h) = (50, 50);
        let mut buf = vec![0u32; (w * h) as usize];
        let mut cv = canvas(&mut buf, w, h);
        // у самого края и с увеличением — без выхода за буфер
        sp.blit_scaled(&mut cv, 2.0, 48.0, 1.7, 1.0);
        sp.blit_scaled(&mut cv, 25.0, 25.0, 0.5, 1.0);
        drop(cv);
        // середина маленького круга закрашена полностью
        assert_eq!(buf[(25 * w + 25) as usize] >> 24, 255);
    }
}

#[cfg(test)]
mod frame_tests {
    use super::*;

    /// неподвижное не показываем заново, исчезнувшее — стираем
    #[test]
    fn only_changed_tiles_are_presented() {
        let mut buf = vec![0u32; 1920 * 1080];
        let mut cv = Canvas::empty();
        cv.pix = buf.as_mut_ptr();
        cv.w = 1920;
        cv.h = 1080;
        cv.reset_tiles();
        cv.clear_all();
        let dot = |cv: &mut Canvas, x: i32| cv.blend(x, 1000, 255.0, 0.0, 0.0, 1.0);
        cv.clear_dirty();
        dot(&mut cv, 10);
        dot(&mut cv, 1800);
        assert_eq!(cv.finish_frame(), (true, Some((0, 960, 1856, 1024))));
        // то же самое — показывать нечего
        cv.clear_dirty();
        dot(&mut cv, 10);
        dot(&mut cv, 1800);
        assert_eq!(cv.finish_frame(), (true, None));
        // правая точка сдвинулась внутри плитки
        cv.clear_dirty();
        dot(&mut cv, 10);
        dot(&mut cv, 1801);
        assert_eq!(cv.finish_frame(), (true, Some((1792, 960, 1856, 1024))));
        // и пропала
        cv.clear_dirty();
        dot(&mut cv, 10);
        assert_eq!(cv.finish_frame(), (true, Some((1792, 960, 1856, 1024))));
        cv.clear_dirty();
        assert_eq!(cv.finish_frame(), (true, Some((0, 960, 64, 1024))));
        cv.clear_dirty();
        assert_eq!(cv.finish_frame(), (false, None));
    }
}
