//! Подоконник 6.1.4: видно ли обои — чистый расчёт для wall_park.rs (без Windows, проверяется тестами).

/// левый, верхний, правый, нижний край
pub type Area = (i32, i32, i32, i32);

/// Обои закрыты столько подряд, секунд, — их движок можно выгрузить
pub const PARK_AFTER_S: f32 = 60.0;
/// Закрытой считаем рабочую область, где открыто не больше 7 %: у оконного менеджера между окнами зазоры
const COVERED: f64 = 0.93;

/// какую долю `area` закрывают прямоугольники (вместе, без двойного счёта)
pub fn coverage(area: Area, windows: &[Area]) -> f64 {
    let (l, t, r, b) = area;
    let total = (r - l) as f64 * (b - t) as f64;
    if r <= l || b <= t {
        return 0.0;
    }
    let clipped: Vec<Area> = windows
        .iter()
        .map(|w| (w.0.max(l), w.1.max(t), w.2.min(r), w.3.min(b)))
        .filter(|w| w.0 < w.2 && w.1 < w.3)
        .collect();
    let mut xs: Vec<i32> = clipped.iter().flat_map(|w| [w.0, w.2]).collect();
    xs.sort_unstable();
    xs.dedup();
    let mut sum = 0.0;
    for x in xs.windows(2) {
        let mut spans: Vec<(i32, i32)> = clipped
            .iter()
            .filter(|w| w.0 <= x[0] && w.2 >= x[1])
            .map(|w| (w.1, w.3))
            .collect();
        spans.sort_unstable();
        let (mut height, mut end) = (0, i32::MIN);
        for (top, bottom) in spans {
            height += (bottom - top.max(end)).max(0);
            end = end.max(bottom);
        }
        sum += (x[1] - x[0]) as f64 * height as f64;
    }
    sum / total
}

/// закрыты ли все мониторы. `pause_at` — при какой доле обои встают на паузу по настройке: пока они играют в
/// оставшейся щели, выгружать нельзя
pub fn all_covered(monitors: &[Area], windows: &[Area], pause_at: f64) -> bool {
    let need = COVERED.max(pause_at);
    !monitors.is_empty() && monitors.iter().all(|m| coverage(*m, windows) > need)
}

/// Когда выгружать и возвращать обои
#[derive(Debug, Default)]
pub struct Parking {
    covered_for: f32,
    pub parked: bool,
}

impl Parking {
    /// `idle` — обоям ничего не надо рисовать самим: их не видно (`covered`) или картинку и так покажет Windows
    /// (`still`). Отдаёт новое состояние, если оно поменялось
    pub fn step(&mut self, dt: f32, covered: bool, still: bool) -> Option<bool> {
        if covered || still {
            self.covered_for += dt;
        } else {
            self.covered_for = 0.0;
        }
        let want = if self.parked { covered || still } else { self.covered_for >= PARK_AFTER_S };
        if want == self.parked {
            return None;
        }
        self.parked = want;
        self.covered_for = 0.0;
        Some(want)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Area = (0, 32, 1920, 1080);

    #[test]
    fn union_is_not_counted_twice() {
        assert_eq!(coverage(SCREEN, &[]), 0.0);
        assert_eq!(coverage(SCREEN, &[SCREEN, SCREEN]), 1.0);
        let half = (0, 0, 960, 1080);
        assert!((coverage(SCREEN, &[half, (0, 32, 960, 500)]) - 0.5).abs() < 1e-9);
        assert!((coverage(SCREEN, &[half, (900, 0, 1920, 2000)]) - 1.0).abs() < 1e-9);
        assert_eq!(coverage(SCREEN, &[(3000, 0, 4000, 500)]), 0.0);
        assert_eq!(coverage((0, 0, 0, 0), &[SCREEN]), 0.0);
    }

    #[test]
    fn maximized_and_tiled_windows_cover_the_desktop() {
        assert!(all_covered(&[SCREEN], &[(-8, 24, 1928, 1088)], 0.8));
        // два окна оконного менеджера с зазорами по 10 px
        assert!(all_covered(&[SCREEN], &[(10, 42, 955, 1070), (965, 42, 1910, 1070)], 0.8));
        assert!(!all_covered(&[SCREEN], &[(200, 200, 1700, 1000)], 0.8));
        // второй монитор открыт
        assert!(!all_covered(&[SCREEN, (1920, 0, 3840, 1080)], &[SCREEN], 0.8));
        // «не ставить на паузу» — обои играют и в щели
        assert!(!all_covered(&[SCREEN], &[(10, 42, 1910, 1070)], 1.0));
        assert!(!all_covered(&[], &[SCREEN], 0.8));
    }

    #[test]
    fn parks_after_a_minute_and_returns_at_once() {
        let mut p = Parking::default();
        for _ in 0..11 {
            assert_eq!(p.step(5.0, true, false), None);
        }
        // окно свернули на секунду — отсчёт заново
        assert_eq!(p.step(1.0, false, false), None);
        for _ in 0..11 {
            assert_eq!(p.step(5.0, true, false), None);
        }
        assert_eq!(p.step(5.0, true, false), Some(true));
        assert_eq!(p.step(5.0, true, false), None);
        assert_eq!(p.step(0.1, false, false), Some(false));
        assert_eq!(p.step(0.1, false, false), None);
        // неподвижная картинка: движок не нужен и на виду
        for _ in 0..11 {
            assert_eq!(p.step(5.0, false, true), None);
        }
        assert_eq!(p.step(5.0, false, true), Some(true));
        assert_eq!(p.step(5.0, true, true), None);
    }
}
