//! Подоконник 6.1.4: «потряси мышь — курсор вырастет» (как на Mac): распознаём быстрые качания мышью
//! из стороны в сторону. Чистая логика без Windows — её проверяют тесты.

use std::collections::VecDeque;

/// окно, в котором ищем качания, секунд
const WINDOW: f64 = 0.7;
/// сколько смен направления подряд нужно
const TURNS: usize = 4;
/// средняя скорость за окно, px/с (на 100% масштабе)
const SPEED: f32 = 1300.0;
/// короче этого отрезок не считается качанием, px (на 100% масштабе)
const MIN_SEG: f32 = 28.0;

pub struct Shake {
    pts: VecDeque<(f64, f32, f32)>,
    scale: f32,
}

impl Shake {
    pub fn new(scale: f32) -> Shake {
        Shake { pts: VecDeque::with_capacity(64), scale: scale.max(0.5) }
    }

    /// новая точка курсора (t — секунды); true — мышь трясут
    pub fn push(&mut self, t: f64, x: f32, y: f32) -> bool {
        // и когда мышь стоит: старые точки уходят из окна
        self.pts.push_back((t, x, y));
        while self.pts.front().is_some_and(|p| t - p.0 > WINDOW) {
            self.pts.pop_front();
        }
        self.shaking()
    }

    fn shaking(&self) -> bool {
        if self.pts.len() < 6 {
            return false;
        }
        let min_seg = MIN_SEG * self.scale;
        let mut path = 0.0f32;
        let mut turns = 0usize;
        // отрезок в одну сторону по X: знак и длина
        let mut dir = 0.0f32;
        let mut seg = 0.0f32;
        let mut prev = self.pts[0];
        for &p in self.pts.iter().skip(1) {
            let (dx, dy) = (p.1 - prev.1, p.2 - prev.2);
            path += (dx * dx + dy * dy).sqrt();
            if dx != 0.0 {
                let d = dx.signum();
                if d == dir {
                    seg += dx.abs();
                } else {
                    if dir != 0.0 && seg >= min_seg {
                        turns += 1;
                    }
                    dir = d;
                    seg = dx.abs();
                }
            }
            prev = p;
        }
        let dt = (self.pts.back().map(|p| p.0).unwrap_or(0.0) - self.pts[0].0).max(1e-3) as f32;
        turns >= TURNS && path / dt >= SPEED * self.scale
    }
}

/// размер курсора по ходу анимации: base — обычный, k — 0…1 (0 — обычный, 1 — самый большой, втрое)
pub fn grown_px(base: u32, k: f32) -> u32 {
    let k = k.clamp(0.0, 1.0);
    let e = k * k * (3.0 - 2.0 * k);
    ((base as f32) * (1.0 + 2.0 * e)).round().clamp(base as f32, 256.0) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shaking_left_right_is_noticed() {
        let mut s = Shake::new(1.0);
        let mut hit = false;
        for i in 0..60 {
            let t = i as f64 / 60.0;
            // 3 качания в секунду, размах 300 px
            let x = 500.0 + 150.0 * (t as f32 * 3.0 * std::f32::consts::TAU).sin();
            hit |= s.push(t, x, 400.0);
        }
        assert!(hit);
    }

    #[test]
    fn ordinary_moves_are_not_shaking() {
        // ровное движение через весь экран
        let mut s = Shake::new(1.0);
        for i in 0..60 {
            assert!(!s.push(i as f64 / 60.0, i as f32 * 40.0, 300.0));
        }
        // мелкое дрожание руки
        let mut s = Shake::new(1.0);
        for i in 0..60 {
            let x = 500.0 + if i % 2 == 0 { 3.0 } else { -3.0 };
            assert!(!s.push(i as f64 / 60.0, x, 300.0));
        }
        // медленно туда-сюда
        let mut s = Shake::new(1.0);
        for i in 0..120 {
            let t = i as f64 / 60.0;
            let x = 500.0 + 60.0 * (t as f32 * 1.0 * std::f32::consts::TAU).sin();
            assert!(!s.push(t, x, 300.0));
        }
    }

    #[test]
    fn size_grows_smoothly_and_stays_in_bounds() {
        assert_eq!(grown_px(32, 0.0), 32);
        assert_eq!(grown_px(32, 1.0), 96);
        assert_eq!(grown_px(128, 1.0), 256);
        assert!(grown_px(32, 0.5) > 32 && grown_px(32, 0.5) < 96);
    }
}
