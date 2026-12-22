//! Подоконник 6.1.4: Windows часто присылает одно и то же событие десятками подряд (каждый шаг установки приложения
//! из Store). Работу по такому событию делаем один раз — когда события утихли, и не реже раза в `max_wait`.

use std::{
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
    time::{Duration, Instant},
};

pub struct Coalescer {
    /// номер последней просьбы
    requested: AtomicU64,
    running: AtomicBool,
}

impl Coalescer {
    pub const fn new() -> Self {
        Self {
            requested: AtomicU64::new(0),
            running: AtomicBool::new(false),
        }
    }

    /// `work` выполнится в отдельном потоке после `quiet` тишины. Просьба, пришедшая во время работы, не теряется:
    /// работа повторится.
    pub fn request(&'static self, quiet: Duration, max_wait: Duration, work: fn()) {
        self.requested.fetch_add(1, Ordering::SeqCst);
        if self.running.swap(true, Ordering::SeqCst) {
            return;
        }
        std::thread::spawn(move || {
            loop {
                let started = Instant::now();
                let mut seen = self.requested.load(Ordering::SeqCst);
                loop {
                    std::thread::sleep(quiet);
                    let now = self.requested.load(Ordering::SeqCst);
                    if now == seen || started.elapsed() >= max_wait {
                        seen = now;
                        break;
                    }
                    seen = now;
                }
                // паника в работе не должна навсегда выключить обновления
                let _ = std::panic::catch_unwind(work);
                if self.requested.load(Ordering::SeqCst) != seen {
                    continue;
                }
                self.running.store(false, Ordering::SeqCst);
                // просьба между проверкой и снятием флага: её поток увидел, что мы ещё работаем, и ушёл
                if self.requested.load(Ordering::SeqCst) == seen
                    || self.running.swap(true, Ordering::SeqCst)
                {
                    break;
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    const MS: fn(u64) -> Duration = Duration::from_millis;

    #[test]
    fn a_burst_runs_the_work_once_and_the_next_request_runs_it_again() {
        static C: Coalescer = Coalescer::new();
        static RUNS: AtomicUsize = AtomicUsize::new(0);
        let work: fn() = || {
            RUNS.fetch_add(1, Ordering::SeqCst);
        };
        for _ in 0..124 {
            C.request(MS(60), MS(5000), work);
            std::thread::sleep(MS(2));
        }
        std::thread::sleep(MS(250));
        assert_eq!(RUNS.load(Ordering::SeqCst), 1);
        C.request(MS(20), MS(5000), work);
        std::thread::sleep(MS(150));
        assert_eq!(RUNS.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn an_endless_stream_does_not_starve_the_work() {
        static C: Coalescer = Coalescer::new();
        static RUNS: AtomicUsize = AtomicUsize::new(0);
        for _ in 0..100 {
            C.request(MS(20), MS(100), || {
                RUNS.fetch_add(1, Ordering::SeqCst);
            });
            std::thread::sleep(MS(5));
        }
        assert!(RUNS.load(Ordering::SeqCst) >= 2);
    }

    #[test]
    fn a_request_during_the_work_is_not_lost() {
        static C: Coalescer = Coalescer::new();
        static RUNS: AtomicUsize = AtomicUsize::new(0);
        let work: fn() = || {
            RUNS.fetch_add(1, Ordering::SeqCst);
            std::thread::sleep(MS(100));
        };
        C.request(MS(10), MS(1000), work);
        std::thread::sleep(MS(60));
        C.request(MS(10), MS(1000), work);
        std::thread::sleep(MS(400));
        assert_eq!(RUNS.load(Ordering::SeqCst), 2);
    }
}
