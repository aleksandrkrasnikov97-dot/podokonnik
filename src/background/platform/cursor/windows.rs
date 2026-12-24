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
        // Подоконник 6.1.4: клик по рабочему столу — веб-обоям (Wallpaper Engine «web»): обои лежат под
        // значками, и мышь до них не доходит. Нажатие отдаём, только если оно было над рабочим столом.
        let mut button_down = false;
        let mut right_down = false;
        let mut sent_down = false;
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
            let (left, right) = (left_button_down(), right_button_down());
            if (left && !button_down) || (right && !right_down) {
                report_mouse_down();
            }
            right_down = right;
            let down = left;
            if down != button_down {
                button_down = down;
                if let Ok(pos) = position() {
                    if down && over_desktop(&pos) {
                        sent_down = true;
                        emit_to_webviews(SeelenEvent::PodokonnikDesktopClick, [pos.x, pos.y, 1]);
                    } else if !down && sent_down {
                        sent_down = false;
                        emit_to_webviews(SeelenEvent::PodokonnikDesktopClick, [pos.x, pos.y, 0]);
                    }
                }
            }
            std::thread::sleep(poll);
        }
    });
}

/// Подоконник 6.1.4: клик мимо меню «Пуск» и всплывающих окон закрывает их, даже если Windows не дала им фокус.
/// Шлём, в какое окно пришёлся клик; решает само всплывающее окно.
fn report_mouse_down() {
    use crate::{platform::window::Window, server::events::EVENTS_HUB, windows_api::WindowsApi};
    use windows::Win32::{
        Foundation::POINT,
        UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, WindowFromPoint},
    };

    if !EVENTS_HUB.has_listeners(SeelenEvent::PodokonnikMouseDown) {
        return;
    }
    let Ok(pos) = position() else { return };
    let hwnd = unsafe { GetAncestor(WindowFromPoint(POINT { x: pos.x, y: pos.y }), GA_ROOT) };
    if hwnd.is_invalid() {
        return;
    }
    let window = Window::from(hwnd);
    // выпадающий список внутри нашей страницы — отдельное окно процесса WebView2, это не клик мимо
    let exe = window.process().exe_path().unwrap_or_default();
    if exe.file_name().is_some_and(|n| n.eq_ignore_ascii_case("msedgewebview2.exe")) {
        return;
    }

    let own = window.process_id() == WindowsApi::current_process_id();
    let mut ids = vec![window.id()];
    let mut owner = window.owner();
    while let Some(w) = owner
        && ids.len() < 5
    {
        ids.push(w.id());
        owner = w.owner();
    }
    emit_to_webviews(
        SeelenEvent::PodokonnikMouseDown,
        serde_json::json!({ "ids": ids, "own": own, "x": pos.x, "y": pos.y }),
    );
}

fn right_button_down() -> bool {
    button_pressed(false)
}

fn left_button_down() -> bool {
    button_pressed(true)
}

/// основная (`main`) или вторая кнопка мыши
fn button_pressed(main: bool) -> bool {
    use windows::Win32::UI::{
        Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON},
        WindowsAndMessaging::{GetSystemMetrics, SM_SWAPBUTTON},
    };
    // GetAsyncKeyState смотрит на физические кнопки: у левшей основная — правая
    let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
    let vk = if swapped == main { VK_RBUTTON } else { VK_LBUTTON };
    (unsafe { GetAsyncKeyState(vk.0 as i32) } as u16 & 0x8000) != 0
}

/// под курсором — сам рабочий стол (значки или пустое место), а не окно
fn over_desktop(pos: &Point) -> bool {
    use crate::windows_api::WindowsApi;
    use windows::Win32::{Foundation::POINT, UI::WindowsAndMessaging::WindowFromPoint};
    let hwnd = unsafe { WindowFromPoint(POINT { x: pos.x, y: pos.y }) };
    if hwnd.is_invalid() {
        return false;
    }
    WindowsApi::get_class(hwnd).is_ok_and(|c| matches!(c.as_str(), "SysListView32" | "SHELLDLL_DefView" | "WorkerW" | "Progman"))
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
