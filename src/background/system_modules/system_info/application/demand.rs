//! Подоконник 6.1.4: какие показатели сейчас кому-то нужны.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// Показатель спросили и не подписались — столько его ещё обновляем (виджеты спрашивают каждые 3 секунды).
const KEEP_AFTER_REQUEST: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Metric {
    Disks,
    Network,
    Memory,
    Cores,
    Gpus,
}

impl Metric {
    const ALL: [Metric; 5] = [Metric::Disks, Metric::Network, Metric::Memory, Metric::Cores, Metric::Gpus];
}

pub struct Demand {
    start: Instant,
    /// когда спрашивали в последний раз, мс от `start` + 1 (0 — ни разу)
    asked: [AtomicU64; 5],
    /// опрашивается сейчас: первое чтение после перерыва только начинает отсчёт
    running: [AtomicBool; 5],
    resumed: [AtomicBool; 5],
}

impl Demand {
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
            asked: Default::default(),
            running: Default::default(),
            resumed: Default::default(),
        }
    }

    pub fn asked(&self, metric: Metric) {
        self.asked[metric as usize].store(self.start.elapsed().as_millis() as u64 + 1, Ordering::Relaxed);
    }

    pub fn should_read(&self, metric: Metric) -> bool {
        self.decide(metric, self.start.elapsed(), has_subscribers(metric))
    }

    fn decide(&self, metric: Metric, now: Duration, subscribed: bool) -> bool {
        let i = metric as usize;
        let asked = self.asked[i].load(Ordering::Relaxed);
        let recent = asked != 0 && (now.as_millis() as u64 + 1).saturating_sub(asked) <= KEEP_AFTER_REQUEST.as_millis() as u64;
        let wanted = subscribed || recent;
        let was = self.running[i].swap(wanted, Ordering::Relaxed);
        if wanted && !was {
            self.resumed[i].store(true, Ordering::Relaxed);
        }
        wanted && was
    }

    /// показатели, которые снова понадобились: их нужно прочитать один раз вхолостую
    pub fn take_resumed(&self) -> Vec<Metric> {
        Metric::ALL.into_iter().filter(|m| self.resumed[*m as usize].swap(false, Ordering::Relaxed)).collect()
    }
}

#[cfg(not(test))]
fn has_subscribers(metric: Metric) -> bool {
    use seelen_core::handlers::SeelenEvent;
    let event = match metric {
        Metric::Disks => SeelenEvent::SystemDisksChanged,
        Metric::Network => SeelenEvent::SystemNetworkChanged,
        Metric::Memory => SeelenEvent::SystemMemoryChanged,
        Metric::Cores => SeelenEvent::SystemCoresChanged,
        Metric::Gpus => SeelenEvent::SystemGpusChanged,
    };
    crate::server::events::EVENTS_HUB.has_listeners(event)
}

#[cfg(test)]
fn has_subscribers(_: Metric) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_what_somebody_shows() {
        let d = Demand::new();
        let at = Duration::from_secs;
        assert!(!d.decide(Metric::Gpus, at(3), false));
        assert!(d.take_resumed().is_empty());

        // подписались: сначала чтение вхолостую, потом обычные
        assert!(!d.decide(Metric::Gpus, at(6), true));
        assert_eq!(d.take_resumed(), [Metric::Gpus]);
        assert!(d.decide(Metric::Gpus, at(9), true));
        assert!(d.take_resumed().is_empty());

        // отписались — перестали, снова понадобилось — опять вхолостую
        assert!(!d.decide(Metric::Gpus, at(12), false));
        assert!(!d.decide(Metric::Gpus, at(15), true));
        assert_eq!(d.take_resumed(), [Metric::Gpus]);

        // спрашивают командой, без подписки
        d.asked(Metric::Cores);
        assert!(!d.decide(Metric::Cores, at(3), false));
        assert!(d.decide(Metric::Cores, at(30), false));
        assert!(!d.decide(Metric::Cores, at(90), false));
        // соседние показатели это не включает
        assert!(!d.decide(Metric::Disks, at(30), false));
    }
}
