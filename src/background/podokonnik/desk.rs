//! Подоконник 6.1.4: виджеты на рабочем столе — калькулятор, часы, заметка, календарь, плеер.
//!
//! Каждый виджет — отдельное окно `@seelen/podokonnik-desk` (экземпляр по своему id): его можно двигать,
//! менять размер, закрепить и перекрасить. Окна живут прямо над значками рабочего стола и под всеми
//! программами, поэтому не закрывают открытые окна. Что и где стоит, хранится в `podokonnik/desk.json`.

use std::sync::LazyLock;
use std::sync::atomic::Ordering;
use std::time::Duration;

use seelen_core::handlers::SeelenEvent;
use seelen_core::resource::WidgetId;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::app::emit_to_webviews;
use crate::error::Result;
use crate::utils::constants::SEELEN_COMMON;
use crate::utils::lock_free::TracedMutex;
use crate::widgets::webview::WidgetWebviewLabel;
use crate::widgets::manager::{GAME_MODE_ACTIVE, WIDGET_MANAGER};

pub const DESK_WIDGET: &str = "@seelen/podokonnik-desk";
const KINDS: [&str; 9] = ["calc", "clock", "note", "calendar", "player", "folder", "weather", "system", "net"];

static DESK: LazyLock<TracedMutex<Vec<DeskItem>>> = LazyLock::new(|| TracedMutex::new(load()));
/// 6.1.4: виджеты в оформлении «Стекло» — настоящее размытие рабочего стола под ними; значение — скругление в пикселях
static GLASS: LazyLock<TracedMutex<std::collections::HashMap<Uuid, i32>>> =
    LazyLock::new(|| TracedMutex::new(std::collections::HashMap::new()));

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DeskItem {
    pub id: String,
    /// calc, clock, note, calendar, player, folder, weather, system (нагрузка), net (скорость интернета)
    pub kind: String,
    /// место и размер в пикселях экрана; ширина 0 — виджет ещё не ставили, он сам встанет у курсора
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// закреплён: не двигается и не меняет размер
    pub locked: bool,
    /// цвет фона и его непрозрачность (0–100)
    pub bg: String,
    pub alpha: u8,
    /// цвет и толщина обводки (0 — без обводки)
    pub border: String,
    pub border_w: u8,
    /// скругление углов
    pub radius: u8,
    /// цвет текста
    pub text: String,
    /// текст заметки
    pub note: String,
    /// 6.1.4: оформление — night, ocean, glass, light или custom (тогда цвета из bg/text/border)
    pub style: String,
    /// акцентный цвет: им окрашены текст, свечение и кнопки
    pub accent: String,
    /// вид: clock — digital/analog, calendar — month/date
    pub variant: String,
    /// размер: s, m, l или пусто (растянут вручную)
    pub size: String,
    /// заголовок заметки и когда её меняли (мс с 1970)
    pub title: String,
    pub edited: i64,
    /// тонкая настройка (−1 — как задумано оформлением): плотность фона, свечение, светящийся край
    pub tint: i32,
    pub glow: i32,
    pub edge: i32,
    /// отблеск на стекле и тень под текстом
    pub sheen: bool,
    pub shadow: bool,
    /// шрифт: "" системный, strict, mono, serif, hand
    pub font: String,
    /// свой цвет текста ("" — авто)
    pub fg: String,
    /// плеер: размытая обложка вместо фона
    pub cover_bg: bool,
    /// общая прозрачность виджета, %
    pub opacity: i32,
    /// масштаб виджета (размер окна), %
    pub zoom: i32,
    /// размер текста, %
    pub text_scale: i32,
    /// толщина шрифта: "" обычная, light, bold
    pub weight: String,
    /// «Стекло»: размытие рабочего стола под плиткой (выкл — прозрачное стекло)
    pub blur: bool,
    /// 6.1.4: папка — программы внутри (как папка на телефоне); название папки — в `title`
    pub apps: Vec<DeskApp>,
    /// 6.1.4: погода — свой город виджета ("" — город из «Как на улице»)
    pub city: String,
}

/// программа в папке на рабочем столе
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DeskApp {
    /// ярлык или exe
    pub path: String,
    /// id приложения из Microsoft Store (тогда запускается через shell:AppsFolder)
    pub umid: Option<String>,
    pub name: String,
}

impl Default for DeskItem {
    fn default() -> Self {
        Self {
            id: String::new(),
            kind: "calc".into(),
            x: 0,
            y: 0,
            w: 0,
            h: 0,
            locked: false,
            bg: "#14161c".into(),
            alpha: 78,
            border: "#ffffff".into(),
            border_w: 0,
            radius: 22,
            text: "#ffffff".into(),
            note: String::new(),
            style: "glass".into(),
            accent: "#7db3ff".into(),
            variant: String::new(),
            size: String::new(),
            title: String::new(),
            edited: 0,
            tint: -1,
            glow: -1,
            edge: -1,
            sheen: true,
            shadow: true,
            font: String::new(),
            fg: String::new(),
            cover_bg: true,
            opacity: 100,
            zoom: 100,
            text_scale: 100,
            weight: String::new(),
            blur: true,
            apps: Vec::new(),
            city: String::new(),
        }
    }
}

pub fn start() {
    std::thread::spawn(|| {
        // 6.1.4: было 6 с — виджеты на столе появлялись через 8 с после запуска, хотя док и обои готовы
        // уже через 2–3 с (по логам). Ждём только, пока встанут обои, чтобы виджеты легли поверх них
        std::thread::sleep(Duration::from_secs(2));
        let mut n = 0u32;
        #[cfg(windows)]
        let mut glass = win::GlassState::default();
        loop {
            // виджетов нет — проверяем редко и ничего не делаем
            if DESK.lock().is_empty() {
                if n % 12 == 0 {
                    sync_pods();
                }
                n = n.wrapping_add(1);
                std::thread::sleep(Duration::from_secs(2));
                continue;
            }
            if n % 12 == 0 {
                sync_pods();
            }
            // размытия под виджетами нет (Windows 11 24H2 и новее) — хватает раза в секунду вместо четырёх
            #[cfg(windows)]
            let slow = GLASS.lock().is_empty();
            #[cfg(not(windows))]
            let slow = true;
            #[cfg(windows)]
            {
                let pods = pods();
                if n % 4 == 0 {
                    win::keep_above_desktop(&pods.iter().map(|p| p.1).collect::<Vec<_>>());
                }
                let want = GLASS.lock().clone();
                glass.apply(&pods, &want, n % 8 == 0);
            }
            if slow {
                // счётчик остаётся кратным 4: по нему раз в 1, 2 и 3 секунды идёт остальная работа
                n = (n / 4).wrapping_add(1).wrapping_mul(4);
                std::thread::sleep(Duration::from_secs(1));
            } else {
                n = n.wrapping_add(1);
                std::thread::sleep(Duration::from_millis(250));
            }
        }
    });
}

pub fn list() -> serde_json::Value {
    serde_json::to_value(&*DESK.lock()).unwrap_or_default()
}

pub fn add(kind: &str) -> Result<serde_json::Value> {
    if !KINDS.contains(&kind) {
        return Err("неизвестный виджет".into());
    }
    let (variant, size) = match kind {
        "clock" => ("digital", "m"),
        "calendar" => ("month", "s"),
        "note" => ("", "s"),
        "player" => ("", "m"),
        "folder" => ("", "s"),
        "system" | "net" => ("", "s"),
        _ => ("", "m"),
    };
    let item = DeskItem {
        id: Uuid::new_v4().to_string(),
        kind: kind.into(),
        variant: variant.into(),
        size: size.into(),
        ..Default::default()
    };
    let value = serde_json::to_value(&item)?;
    DESK.lock().push(item);
    changed()?;
    sync_pods();
    Ok(value)
}

/// поменять поля одного виджета (приходит частичный объект: только то, что изменилось)
pub fn update(id: &str, patch: serde_json::Value) -> Result<()> {
    {
        let mut list = DESK.lock();
        let Some(item) = list.iter_mut().find(|i| i.id == id) else {
            return Err("виджет не найден".into());
        };
        let mut v = serde_json::to_value(&*item)?;
        if let (Some(obj), Some(p)) = (v.as_object_mut(), patch.as_object()) {
            for (k, val) in p {
                if k != "id" && k != "kind" {
                    obj.insert(k.clone(), val.clone());
                }
            }
        }
        *item = serde_json::from_value(v)?;
    }
    changed()
}

pub fn remove(id: &str) -> Result<()> {
    DESK.lock().retain(|i| i.id != id);
    changed()?;
    sync_pods();
    Ok(())
}

/// окна виджетов: запустить недостающие, закрыть удалённые
fn sync_pods() {
    if GAME_MODE_ACTIVE.load(Ordering::Acquire) {
        return;
    }
    let ids: Vec<Uuid> = DESK.lock().iter().filter_map(|i| Uuid::parse_str(&i.id).ok()).collect();
    let wid = WidgetId::from(DESK_WIDGET);
    WIDGET_MANAGER.deployments.get(&wid, |deploy| {
        let mut extra = Vec::new();
        let mut have = Vec::new();
        deploy.pods.for_each(|(label, _)| match label.instance_id {
            Some(i) if ids.contains(&i) => have.push(i),
            _ => extra.push(label.clone()),
        });
        for label in extra {
            deploy.kill_pod(&label);
        }
        for id in ids.iter().filter(|i| !have.contains(i)) {
            deploy.create_runtime_instance(id, None);
            deploy.start_webview(&WidgetWebviewLabel::new(&wid, None, Some(id)));
        }
    });
}

/// окна виджетов: (id виджета, окно)
fn pods() -> Vec<(Uuid, isize)> {
    let mut out = Vec::new();
    WIDGET_MANAGER.deployments.get(&WidgetId::from(DESK_WIDGET), |deploy| {
        deploy.pods.for_each(|(label, pod)| {
            if let (Some(id), Some(h)) = (label.instance_id, pod.hwnd()) {
                out.push((id, h));
            }
        });
    });
    out
}

/// виджет просит стекло (скругление в пикселях экрана) или обычный фон (None)
pub fn set_glass(id: &str, radius: Option<i32>) -> Result<()> {
    let id = Uuid::parse_str(id).map_err(|e| e.to_string())?;
    let mut g = GLASS.lock();
    match radius {
        Some(r) => {
            g.insert(id, r.clamp(0, 200));
        }
        None => {
            g.remove(&id);
        }
    }
    Ok(())
}

fn changed() -> Result<()> {
    let list = DESK.lock().clone();
    save(&list)?;
    emit_to_webviews(SeelenEvent::PodokonnikDesk, serde_json::to_value(&list)?);
    Ok(())
}

fn path() -> std::path::PathBuf {
    SEELEN_COMMON.app_data_dir().join("podokonnik").join("desk.json")
}

fn load() -> Vec<DeskItem> {
    std::fs::read_to_string(path())
        .ok()
        .and_then(|t| serde_json::from_str::<Vec<DeskItem>>(&t).ok())
        .unwrap_or_default()
        .into_iter()
        .filter(|i| KINDS.contains(&i.kind.as_str()) && Uuid::parse_str(&i.id).is_ok())
        .collect()
}

fn save(list: &[DeskItem]) -> Result<()> {
    let p = path();
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(list)?)?;
    std::fs::rename(tmp, p)?;
    Ok(())
}

#[cfg(windows)]
mod win {
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, FindWindowExW, GW_HWNDNEXT, GW_HWNDPREV, GetWindow, HWND_TOP, IsWindowVisible,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SetWindowPos,
    };
    use windows::core::{BOOL, PCWSTR, w};

    /// окно со значками рабочего стола (Progman или WorkerW)
    fn desktop_host() -> Option<HWND> {
        unsafe extern "system" fn cb(h: HWND, lp: LPARAM) -> BOOL {
            let found = unsafe { FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), PCWSTR::null()) };
            if found.is_ok_and(|f| !f.0.is_null()) {
                unsafe { *(lp.0 as *mut HWND) = h };
                return BOOL(0);
            }
            BOOL(1)
        }
        let mut host = HWND(std::ptr::null_mut());
        unsafe {
            let _ = EnumWindows(Some(cb), LPARAM(&mut host as *mut HWND as isize));
        }
        (!host.0.is_null()).then_some(host)
    }

    /// стекло под виджетами: размытие Windows (как под «Пуском») и скруглённая форма окна по углам плитки
    #[derive(Default)]
    pub struct GlassState {
        /// окно → (ширина, высота, скругление) уже применённой формы
        applied: std::collections::HashMap<isize, (i32, i32, i32)>,
        blur_ok: bool,
    }

    impl GlassState {
        pub fn apply(
            &mut self,
            pods: &[(uuid::Uuid, isize)],
            want: &std::collections::HashMap<uuid::Uuid, i32>,
            recheck: bool,
        ) {
            use windows::Win32::Foundation::RECT;
            use windows::Win32::Graphics::Gdi::{CreateRoundRectRgn, SetWindowRgn};
            use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;

            if recheck {
                let ok = crate::podokonnik::glass::dwm_blur_ok();
                if ok != self.blur_ok {
                    // включили или выключили «Эффекты прозрачности» — всё заново
                    self.blur_ok = ok;
                    for (&h, _) in self.applied.iter() {
                        let w = HWND(h as *mut _);
                        crate::podokonnik::glass::set_accent(w, 0, 0);
                        unsafe {
                            let _ = SetWindowRgn(w, None, true);
                        }
                    }
                    self.applied.clear();
                }
            }

            let alive: Vec<isize> = pods.iter().map(|p| p.1).collect();
            self.applied.retain(|h, _| alive.contains(h));

            for &(id, h) in pods {
                let w = HWND(h as *mut _);
                let radius = if self.blur_ok { want.get(&id).copied() } else { None };
                match radius {
                    Some(r) => {
                        let mut rc = RECT::default();
                        if unsafe { GetWindowRect(w, &mut rc) }.is_err() {
                            continue;
                        }
                        let (ww, wh) = (rc.right - rc.left, rc.bottom - rc.top);
                        if self.applied.get(&h) == Some(&(ww, wh, r)) {
                            continue;
                        }
                        if !self.applied.contains_key(&h) {
                            crate::podokonnik::glass::set_accent(w, 3, 0);
                        }
                        unsafe {
                            let rgn = CreateRoundRectRgn(0, 0, ww + 1, wh + 1, r * 2, r * 2);
                            let _ = SetWindowRgn(w, Some(rgn), true);
                        }
                        self.applied.insert(h, (ww, wh, r));
                    }
                    None => {
                        if self.applied.remove(&h).is_some() {
                            crate::podokonnik::glass::set_accent(w, 0, 0);
                            unsafe {
                                let _ = SetWindowRgn(w, None, true);
                            }
                        }
                    }
                }
            }
        }
    }

    /// виджеты держим прямо над значками рабочего стола: под любыми программами, но поверх обоев и значков
    pub fn keep_above_desktop(widgets: &[isize]) {
        if widgets.is_empty() {
            return;
        }
        let Some(host) = desktop_host() else {
            return;
        };
        let ours = |h: HWND| widgets.contains(&(h.0 as isize));
        unsafe {
            // первое «чужое» окно над рабочим столом
            let mut above = GetWindow(host, GW_HWNDPREV).ok();
            while let Some(a) = above {
                if !ours(a) {
                    break;
                }
                above = GetWindow(a, GW_HWNDPREV).ok();
            }
            // все ли виджеты уже стоят между ним и рабочим столом
            let mut between = Vec::new();
            let mut cur = match above {
                Some(a) => GetWindow(a, GW_HWNDNEXT).ok(),
                None => None,
            };
            while let Some(c) = cur {
                if c == host {
                    break;
                }
                between.push(c.0 as isize);
                cur = GetWindow(c, GW_HWNDNEXT).ok();
            }
            for &w in widgets {
                let hw = HWND(w as *mut _);
                if between.contains(&w) || !IsWindowVisible(hw).as_bool() {
                    continue;
                }
                let after = above.unwrap_or(HWND_TOP);
                let _ = SetWindowPos(
                    hw,
                    Some(after),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
                );
            }
        }
    }
}
