use std::time::Duration;

use seelen_core::{Point, handlers::SeelenEvent};

use crate::{
    app::emit_to_webviews, error::Result, utils::spawn_named_thread, windows_api::input::Mouse,
};

pub fn position() -> Result<Point> {
    Mouse::get_cursor_pos()
}

pub fn start_tracking() {
    spawn_named_thread("MouseEventHook", || {
        let mut last_pos = Point::default();
        let mut last_near = false;
        let mut last_ping = std::time::Instant::now();
        let sleep_time = Duration::from_millis(100); // 10fps
        // Подоконник: позицию мыши раньше слали во все окна программы 10 раз в секунду, пока мышь двигается, —
        // и все веб-окна просыпались на каждое движение. Нужна она только у края экрана (док и панель
        // выезжают при автоскрытии), а обоям — лишь знать, что за компьютером кто-то есть (пауза через 3 минуты
        // простоя). Поэтому: у края экрана (и один раз при уходе от края) — как раньше, в остальное время —
        // не чаще раза в 5 секунд.
        let ping = Duration::from_secs(5);
        loop {
            // Pause when session is not interactive to reduce CPU usage
            if !crate::platform::session::is_interactive() {
                std::thread::sleep(Duration::from_secs(1));
                continue;
            }

            if let Ok(pos) = position()
                && last_pos != pos
            {
                let near = near_screen_edge(&pos);
                if near || last_near || last_ping.elapsed() >= ping {
                    emit_to_webviews(SeelenEvent::GlobalMouseMove, [pos.x, pos.y]);
                    last_ping = std::time::Instant::now();
                }
                last_near = near;
                last_pos = pos;
            }
            std::thread::sleep(sleep_time);
        }
    });
}

/// курсор у края своего монитора (в пределах нескольких пикселей)
fn near_screen_edge(pos: &Point) -> bool {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint};
    const EDGE: i32 = 8;
    unsafe {
        let mon = MonitorFromPoint(POINT { x: pos.x, y: pos.y }, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(mon, &mut mi).as_bool() {
            return true; // не знаем — шлём как раньше
        }
        let m = mi.rcMonitor;
        pos.x - m.left <= EDGE || m.right - 1 - pos.x <= EDGE || pos.y - m.top <= EDGE || m.bottom - 1 - pos.y <= EDGE
    }
}
