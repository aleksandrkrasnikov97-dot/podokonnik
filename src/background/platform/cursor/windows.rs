use std::time::Duration;

use seelen_core::{Point, handlers::SeelenEvent};

use crate::{
    app::emit_to_webviews, error::Result, utils::spawn_named_thread, windows_api::input::Mouse,
};

pub fn position() -> Result<Point> {
    Mouse::get_cursor_pos()
}

pub fn start_tracking() {
    // Позицию мыши шлём во все окна 10 раз в секунду, пока она двигается: на ней держатся «сквозные» клики
    // дока и панели (прозрачные места пропускают мышь) и закрытие превью/всплывающих окон по уходу мыши.
    // (В 6.0.2 рассылку урезали до краёв экрана — превью перестали закрываться, а клики теряться; вернули.)
    //
    // Подоконник 6.1.4: док появлялся с опозданием — мышь у края экрана замечали только при следующей
    // рассылке, до 100 мс. Теперь курсор проверяем каждые 16 мс (это почти ничего не стоит), и как только он
    // упёрся в край монитора или ушёл с него — сообщаем сразу. Обычная рассылка осталась 10 раз в секунду.
    spawn_named_thread("MouseEventHook", || {
        let mut last_pos = Point::default();
        let mut last_sent = Point::default();
        let mut last_emit = std::time::Instant::now();
        let mut last_edge = false;
        let poll = Duration::from_millis(16);
        let broadcast = Duration::from_millis(100);
        loop {
            // Pause when session is not interactive to reduce CPU usage
            if !crate::platform::session::is_interactive() {
                std::thread::sleep(Duration::from_secs(1));
                continue;
            }

            if let Ok(pos) = position()
                && last_pos != pos
            {
                let edge = at_monitor_edge(&pos);
                let due = last_emit.elapsed() >= broadcast;
                if (edge != last_edge || due) && last_sent != pos {
                    emit_to_webviews(SeelenEvent::GlobalMouseMove, [pos.x, pos.y]);
                    last_sent = pos.clone();
                    last_emit = std::time::Instant::now();
                }
                last_edge = edge;
                last_pos = pos;
            } else if last_sent != last_pos && last_emit.elapsed() >= broadcast {
                // мышь остановилась между рассылками — отправить последнюю точку
                emit_to_webviews(SeelenEvent::GlobalMouseMove, [last_pos.x, last_pos.y]);
                last_sent = last_pos.clone();
                last_emit = std::time::Instant::now();
            }
            std::thread::sleep(poll);
        }
    });
}

/// курсор упёрся в край своего монитора (там, где выезжают док и панель)
fn at_monitor_edge(pos: &Point) -> bool {
    use crate::windows_api::WindowsApi;
    let Ok(r) = WindowsApi::monitor_rect(WindowsApi::monitor_from_point(pos)) else {
        return false;
    };
    const T: i32 = 2;
    pos.x <= r.left + T || pos.x >= r.right - 1 - T || pos.y <= r.top + T || pos.y >= r.bottom - 1 - T
}
