//! Подоконник 6.1.4: виджеты на рабочем столе — калькулятор, часы, заметка, календарь, плеер.
//!
//! Каждый виджет — отдельное окно `@seelen/podokonnik-desk` (экземпляр по своему id): его можно двигать,
//! менять размер, закрепить и перекрасить. Окна живут прямо над значками рабочего стола и под всеми
//! программами, поэтому не закрывают открытые окна. Что и где стоит, хранится в `podokonnik/desk.json`.

use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use seelen_core::handlers::SeelenEvent;
use seelen_core::resource::WidgetId;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::desk_files;
use crate::app::emit_to_webviews;
use crate::error::Result;
use crate::utils::constants::SEELEN_COMMON;
use crate::utils::lock_free::TracedMutex;
use crate::widgets::webview::WidgetWebviewLabel;
use crate::widgets::manager::{GAME_MODE_ACTIVE, WIDGET_MANAGER};

pub const DESK_WIDGET: &str = "@seelen/podokonnik-desk";
const KINDS: [&str; 9] = ["calc", "clock", "note", "calendar", "player", "folder", "weather", "system", "net"];

/// 6.1.4: поля, из которых состоит оформление, — их задаёт общий стиль; размер, место и содержимое у каждого свои
const STYLE_KEYS: [&str; 19] = [
    "style", "bg", "alpha", "border", "borderW", "radius", "text", "accent", "tint", "glow", "edge", "sheen", "shadow",
    "font", "fg", "opacity", "textScale", "weight", "blur",
];

static AUTO_SORT: AtomicBool = AtomicBool::new(false);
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
    /// размер: s, m, l (1×1, 2×1, 2×2 клетки) или пусто (другое число клеток — тогда по w и h)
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
    /// 6.1.4: папку сделала раскладка по папкам — «Вернуть как было» её уберёт
    pub sorted: bool,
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
            sorted: false,
            city: String::new(),
        }
    }
}

pub fn start() {
    // 6.1.4: ярлыки, лежащие в папках, и автосортировка новых
    std::thread::spawn(|| {
        desk_files::reapply();
        AUTO_SORT.store(load_sort().auto, Ordering::Release);
        std::thread::sleep(Duration::from_secs(20));
        loop {
            if AUTO_SORT.load(Ordering::Acquire)
                && crate::platform::session::is_interactive()
                && !GAME_MODE_ACTIVE.load(Ordering::Acquire)
                && let Err(e) = sort(false)
            {
                log::warn!("автосортировка: {e}");
            }
            std::thread::sleep(Duration::from_secs(20));
            desk_files::reapply();
        }
    });
    crate::utils::spawn_named_thread("pk-desk", || {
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
    let variant = match kind {
        "clock" => "digital",
        "calendar" => "month",
        _ => "",
    };
    let item = DeskItem {
        id: Uuid::new_v4().to_string(),
        kind: kind.into(),
        variant: variant.into(),
        // все виды появляются одного размера — в одну клетку
        size: "s".into(),
        ..with_patch(&DeskItem::default(), &common_style())?
    };
    let value = serde_json::to_value(&item)?;
    DESK.lock().push(item);
    changed()?;
    sync_pods();
    Ok(value)
}

/// общий стиль виджетов: в нём появляются новые
pub fn common_style() -> serde_json::Value {
    let saved = std::fs::read_to_string(style_path()).ok().and_then(|t| serde_json::from_str(&t).ok());
    style_of(&with_patch(&DeskItem::default(), &saved.unwrap_or_default()).unwrap_or_default())
}

/// поменять оформление сразу у всех (приходят только изменившиеся поля) и запомнить как общее
pub fn style_all(patch: serde_json::Value) -> Result<()> {
    let patch = only_style(&patch);
    let common = with_patch(&with_patch(&DeskItem::default(), &common_style())?, &patch)?;
    crate::utils::atomic_write_file(&style_path(), serde_json::to_string_pretty(&style_of(&common))?.as_bytes())?;
    {
        let mut list = DESK.lock();
        // сначала считаем всех: при ошибке не останется половины виджетов в новом стиле
        let next = list.iter().map(|i| with_patch(i, &patch)).collect::<Result<Vec<_>>>()?;
        *list = next;
    }
    changed()
}

fn style_path() -> std::path::PathBuf {
    SEELEN_COMMON.app_data_dir().join("podokonnik").join("desk-style.json")
}

fn style_of(item: &DeskItem) -> serde_json::Value {
    only_style(&serde_json::to_value(item).unwrap_or_default())
}

/// оставить только поля оформления
fn only_style(v: &serde_json::Value) -> serde_json::Value {
    let fields = v.as_object().into_iter().flatten().filter(|(k, _)| STYLE_KEYS.contains(&k.as_str()));
    serde_json::Value::Object(fields.map(|(k, v)| (k.clone(), v.clone())).collect())
}

/// виджет с изменёнными полями; id и вид поменять нельзя
fn with_patch(item: &DeskItem, patch: &serde_json::Value) -> Result<DeskItem> {
    let mut v = serde_json::to_value(item)?;
    if let (Some(obj), Some(p)) = (v.as_object_mut(), patch.as_object()) {
        for (k, val) in p {
            if k != "id" && k != "kind" {
                obj.insert(k.clone(), val.clone());
            }
        }
    }
    Ok(serde_json::from_value(v)?)
}

/// поменять поля одного виджета (приходит частичный объект: только то, что изменилось)
pub fn update(id: &str, patch: serde_json::Value) -> Result<()> {
    let gone;
    {
        let mut list = DESK.lock();
        let Some(item) = list.iter_mut().find(|i| i.id == id) else {
            return Err("виджет не найден".into());
        };
        let next = with_patch(item, &patch)?;
        gone = lost_apps(&item.apps, &next.apps);
        *item = next;
    }
    give_back(gone);
    changed()
}

/// какие ярлыки вынули из папки
fn lost_apps(before: &[DeskApp], after: &[DeskApp]) -> Vec<String> {
    before.iter().filter(|a| !after.iter().any(|b| b.path == a.path)).map(|a| a.path.clone()).collect()
}

/// вынутые из папки ярлыки снова появляются на столе (если не лежат ещё в какой-нибудь папке)
fn give_back(mut paths: Vec<String>) {
    let list = DESK.lock().clone();
    paths.retain(|p| !list.iter().any(|i| i.apps.iter().any(|a| &a.path == p)));
    if paths.is_empty() {
        return;
    }
    // человек вынул его сам — автосортировка не должна тут же убрать обратно
    let mut sort = load_sort();
    sort.keep.retain(|p| !paths.contains(p));
    sort.keep.extend(paths.iter().cloned());
    save_sort(&sort);
    desk_files::show(&paths);
}

/// 6.1.4: положить в папку то, что на неё перетащили; ярлыки со стола при этом исчезают
pub fn folder_add(id: &str, paths: Vec<String>) -> Result<()> {
    {
        let mut list = DESK.lock();
        let Some(item) = list.iter_mut().find(|i| i.id == id && i.kind == "folder") else {
            return Err("папка не найдена".into());
        };
        for path in &paths {
            put(item, path.clone(), desk_files::name_of(std::path::Path::new(path)));
        }
    }
    let mut sort = load_sort();
    sort.keep.retain(|p| !paths.contains(p));
    save_sort(&sort);
    desk_files::hide(&paths);
    changed()
}

fn put(folder: &mut DeskItem, path: String, name: String) {
    if !folder.apps.iter().any(|a| a.path.eq_ignore_ascii_case(&path)) {
        folder.apps.push(DeskApp { path, umid: None, name });
    }
}

// ------------------------------------------------------------------ раскладка по папкам

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
struct SortState {
    /// новые ярлыки раскладывать самим
    auto: bool,
    /// эти человек вернул на стол — автосортировка их не трогает
    keep: Vec<String>,
}

fn sort_path() -> std::path::PathBuf {
    SEELEN_COMMON.app_data_dir().join("podokonnik").join("desk-sort.json")
}

fn load_sort() -> SortState {
    std::fs::read_to_string(sort_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn save_sort(s: &SortState) {
    use crate::error::ResultLogExt;
    if let Ok(text) = serde_json::to_string_pretty(s) {
        crate::utils::atomic_write_file(&sort_path(), text.as_bytes()).log_error();
    }
}

/// для окна настроек: включена ли автосортировка и сколько папок уже разложено
pub fn sort_state() -> serde_json::Value {
    let folders = DESK.lock().iter().filter(|i| i.sorted).count();
    serde_json::json!({ "auto": load_sort().auto, "folders": folders })
}

pub fn set_auto_sort(on: bool) -> Result<serde_json::Value> {
    let mut s = load_sort();
    s.auto = on;
    save_sort(&s);
    AUTO_SORT.store(on, Ordering::Release);
    if on { sort(false) } else { Ok(sort_state()) }
}

/// Разложить ярлыки программ с рабочего стола по папкам. `all` — по кнопке: и те, что раньше вернули на стол.
/// Отдаёт, сколько ярлыков разложено, во сколько папок и сколько осталось на виду
pub fn sort(all: bool) -> Result<serde_json::Value> {
    // кнопка и автосортировка не должны работать одновременно
    static ONE: LazyLock<TracedMutex<bool>> = LazyLock::new(|| TracedMutex::new(false));
    if std::mem::replace(&mut *ONE.lock(), true) {
        return Err("раскладка уже идёт".into());
    }
    let result = sort_now(all);
    *ONE.lock() = false;
    result
}

fn sort_now(all: bool) -> Result<serde_json::Value> {
    let ru = {
        let lang = crate::state::FULL_STATE.load().settings.language.clone();
        lang.is_empty() || lang.starts_with("ru")
    };
    let mut state = load_sort();
    if all && !state.keep.is_empty() {
        state.keep.clear();
        save_sort(&state);
    }
    let before = DESK.lock().clone();
    let known = |path: &str| before.iter().any(|i| i.apps.iter().any(|a| a.path.eq_ignore_ascii_case(path)));
    let items: Vec<_> =
        desk_files::visible_shortcuts().into_iter().filter(|s| !known(&s.path) && !state.keep.contains(&s.path)).collect();

    use super::desk_sort::Group;
    const GROUPS: [Group; 8] = [
        Group::Games, Group::Internet, Group::Chat, Group::Media, Group::Create, Group::Office, Group::Dev, Group::Other,
    ];
    let is = |i: &DeskItem, g: Group| i.kind == "folder" && (i.title == g.title(true) || i.title == g.title(false));
    let have: Vec<Group> = GROUPS.into_iter().filter(|g| before.iter().any(|i| is(i, *g))).collect();

    let plan = super::desk_sort::plan(items, &have);
    if plan.is_empty() {
        return Ok(serde_json::json!({ "apps": 0, "folders": 0, "stayed": 0 }));
    }
    let blank = DeskItem {
        kind: "folder".into(),
        size: "s".into(),
        sorted: true,
        ..with_patch(&DeskItem::default(), &common_style())?
    };
    let folders = plan.len();
    let mut paths = Vec::new();
    {
        let mut list = DESK.lock();
        for (group, apps) in plan {
            let at = list.iter().position(|i| is(i, group)).unwrap_or_else(|| {
                list.push(DeskItem { id: Uuid::new_v4().to_string(), title: group.title(ru).into(), ..blank.clone() });
                list.len() - 1
            });
            for s in apps {
                paths.push(s.path.clone());
                put(&mut list[at], s.path, s.name);
            }
        }
    }
    // папки сначала записаны, ярлыки прячем потом: при сбое между шагами ничего не пропадёт
    changed()?;
    let stayed = desk_files::hide(&paths);
    // Проводник убирает значки не мгновенно, а новые папки встают на свободное от значков место
    std::thread::sleep(Duration::from_millis(600));
    sync_pods();
    log::info!("Подоконник: на столе разложено ярлыков: {}, папок: {folders}, осталось на виду: {stayed}", paths.len());
    Ok(serde_json::json!({ "apps": paths.len(), "folders": folders, "stayed": stayed }))
}

/// «Вернуть как было»: папки, которые сделала раскладка, убрать, ярлыки — на рабочий стол
pub fn unsort() -> Result<()> {
    let mut state = load_sort();
    state.auto = false;
    save_sort(&state);
    AUTO_SORT.store(false, Ordering::Release);
    let ids: Vec<String> = DESK.lock().iter().filter(|i| i.sorted).map(|i| i.id.clone()).collect();
    remove_many(&ids)
}

fn remove_many(ids: &[String]) -> Result<()> {
    let mut gone = Vec::new();
    DESK.lock().retain(|i| {
        let out = ids.contains(&i.id);
        if out {
            gone.extend(i.apps.iter().map(|a| a.path.clone()));
        }
        !out
    });
    give_back(gone);
    changed()?;
    sync_pods();
    Ok(())
}

pub fn remove(id: &str) -> Result<()> {
    remove_many(&[id.to_string()])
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
    crate::utils::atomic_write_file(&path(), serde_json::to_string_pretty(list)?.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_style_changes_only_the_look() {
        let note = DeskItem { id: "a".into(), kind: "note".into(), note: "молоко".into(), w: 168, ..Default::default() };
        let from = serde_json::json!({ "id": "b", "kind": "calc", "note": "", "w": 5, "zoom": 200, "style": "ocean", "radius": 8 });
        let r = with_patch(&note, &only_style(&from)).unwrap();
        assert_eq!((r.id.as_str(), r.kind.as_str(), r.note.as_str(), r.w, r.zoom), ("a", "note", "молоко", 168, 100));
        assert_eq!((r.style.as_str(), r.radius), ("ocean", 8));
        // имена полей совпадают с тем, что приходит из окна
        assert_eq!(style_of(&note).as_object().unwrap().len(), STYLE_KEYS.len());
    }

    #[test]
    fn only_taken_out_shortcuts_return_to_the_desktop() {
        let app = |p: &str| DeskApp { path: p.into(), umid: None, name: p.into() };
        let before = [app("a"), app("b"), app("c")];
        assert_eq!(lost_apps(&before, &[app("c"), app("a")]), ["b"]);
        assert!(lost_apps(&before, &[app("c"), app("b"), app("a")]).is_empty());
        let mut folder = DeskItem { kind: "folder".into(), ..Default::default() };
        put(&mut folder, "C:\\A.lnk".into(), "A".into());
        put(&mut folder, "c:\\a.lnk".into(), "A".into());
        assert_eq!(folder.apps.len(), 1);
    }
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
