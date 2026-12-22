//! Подоконник 6.1.4: «Панель задач как в Подоконнике 5» — штатная панель задач Windows 11 доком со стеклом и
//! «Пуск» Windows в том же стиле, как было в 5.x. Моды Windows 11 Taskbar Styler и Start Menu Styler (third_party/xstyle,
//! GPL-3.0) со своим «хозяином» вместо движка Windhawk внедряем в explorer.exe и StartMenuExperienceHost.exe.
//! DLL лежат в программе, при запуске выкладываются в <данные>\podokonnik\xstyle (имя с хешем: новую версию можно
//! положить, пока старая загружена). Настройки — <id мода>.txt рядом с DLL: мод сам следит за файлом и перечитывает
//! стили, строка «unload<TAB>1» — выгружается. Вид — из «Оформления» (xstyle_body.rs). Только Windows 11: на 10 этих
//! панели и «Пуска» нет, моды там могли ронять Проводник.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, HMODULE, HWND, RECT, WAIT_OBJECT_0};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
use windows::Win32::System::Diagnostics::Debug::WriteProcessMemory;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Memory::{MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAllocEx, VirtualFreeEx};
use windows::Win32::System::ProcessStatus::{EnumProcessModulesEx, EnumProcesses, GetModuleFileNameExW, LIST_MODULES_ALL};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::{
    CreateRemoteThread, GetCurrentProcessId, GetProcessTimes, OpenProcess, PROCESS_CREATE_THREAD, PROCESS_NAME_WIN32,
    PROCESS_QUERY_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_OPERATION, PROCESS_VM_READ,
    PROCESS_VM_WRITE, QueryFullProcessImageNameW, WaitForSingleObject,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, TreeScope_Descendants, UIA_AutomationIdPropertyId, UIA_BoundingRectanglePropertyId,
    UIA_ButtonControlTypeId, UIA_ClassNamePropertyId, UIA_ControlTypePropertyId,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, GetWindowRect, GetWindowThreadProcessId, SMTO_ABORTIFHUNG, SendMessageTimeoutW,
    WM_SETTINGCHANGE,
};
use windows::core::{PCWSTR, PWSTR, s, w};
use winreg::RegKey;
use winreg::enums::HKEY_CURRENT_USER;

use super::xstyle_body::{Inputs, Look, classic_body, start_body, taskbar_body};
use crate::state::AppSettings;
use crate::utils::constants::SEELEN_COMMON;
use crate::utils::lock_free::TracedMutex;

const TASKBAR_DLL: &[u8] = include_bytes!("third_party/xstyle/xstyle-taskbar.dll");
const START_DLL: &[u8] = include_bytes!("third_party/xstyle/xstyle-start.dll");
const LICENSE: &[u8] = include_bytes!("third_party/xstyle/COPYING");
const SOURCE: &[u8] = include_bytes!("third_party/xstyle/SOURCE.txt");
const BACKUP_KEY: &str = r"Software\Podokonnik\XStyle";

const MODS: [Mod; 3] = [
    Mod { id: "windows-11-taskbar-styler", base: "xstyle-taskbar", exe: "explorer.exe", data: TASKBAR_DLL },
    Mod { id: "windows-11-start-menu-styler", base: "xstyle-start", exe: "startmenuexperiencehost.exe", data: START_DLL },
    // 6.1.4: поиск в «Пуске» (то, что открывается, когда начинаешь печатать) живёт в своём процессе — тот же мод
    // и те же настройки, иначе панель поиска оставалась непрозрачной
    Mod { id: "windows-11-start-menu-styler", base: "xstyle-start", exe: "searchhost.exe", data: START_DLL },
];

/// что знаем о внедрении в каждый процесс
static STATE: LazyLock<TracedMutex<[ModState; 3]>> = LazyLock::new(|| TracedMutex::new(Default::default()));
/// выложенные DLL этой версии
static DLLS: LazyLock<[Option<PathBuf>; 3]> = LazyLock::new(prepare);
/// когда Подоконник сам перезапускал Проводник (мс от старта программы) — это не падение
static OWN_RESTART: AtomicU64 = AtomicU64::new(0);
static STARTED: AtomicBool = AtomicBool::new(false);
static SHAPES_WANTED: AtomicBool = AtomicBool::new(false);
static SHAPES_RUNNING: AtomicBool = AtomicBool::new(false);
/// скругление дока для снега (px без масштаба) и есть ли у дока видимый фон
static SHAPE_LOOK: TracedMutex<(f32, bool)> = TracedMutex::new((10.0, true));
static CLOCK: LazyLock<std::time::Instant> = LazyLock::new(std::time::Instant::now);

struct Mod {
    /// id мода — по нему DLL ищет свой файл настроек
    id: &'static str,
    base: &'static str,
    /// куда внедрять (имя .exe в нижнем регистре)
    exe: &'static str,
    data: &'static [u8],
}

#[derive(Default)]
struct ModState {
    /// процесс, в который уже внедрили, и время его создания (pid могут переиспользовать)
    pid: u32,
    created: u64,
    /// когда внедрили (мс от старта программы)
    injected_at: u64,
    /// прошлая «быстрая смерть» после внедрения (мс)
    quick_death: u64,
}

/// при запуске программы: применить и раз в 2 с проверять, что DLL на месте (перезапуск Проводника, «Пуска», вход)
pub fn start() {
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    LazyLock::force(&CLOCK);
    std::thread::spawn(|| {
        // при обновлении с 5.x там могла остаться своя тема в папке 5.x — она нам не мешает: DLL 5.x выгрузятся сами,
        // когда 5.x удалят; наши лежат в своей папке
        refresh();
        loop {
            if STARTED.load(Ordering::SeqCst) {
                tick();
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}

/// выход из программы: панель и «Пуск» — снова обычные (как и док с верхней панелью, они уходят вместе с программой)
pub fn stop() {
    STARTED.store(false, Ordering::SeqCst);
    restore();
}

/// удаление программы и выход: снять оформление и вернуть поиск на панели
pub fn restore() {
    for m in &MODS {
        if dir().join(format!("{}.txt", m.id)).exists() {
            write_settings(m, "");
        }
    }
    search_fix(false);
    SHAPES_WANTED.store(false, Ordering::SeqCst);
}

/// Подоконник сам перезапускает Проводник — защита от петли этот перезапуск не считает
pub fn own_restart() {
    OWN_RESTART.store(now_ms().max(1), Ordering::SeqCst);
}

/// настройки поменялись (док, «Пуск», «Оформление», выбор панели): пересобрать стили. Дёшево — файлы
/// переписываются, только если стили изменились
pub fn refresh() {
    refresh_with(&crate::state::FULL_STATE.load());
}

/// то же, с новыми настройками программы, которые ещё не стали текущими (SeelenUI::on_settings_change)
pub fn refresh_with(state: &AppSettings) {
    if !STARTED.load(Ordering::SeqCst) {
        return;
    }
    let (tb, sm, mut look) = wanted(state);
    // готовая тема (Windows 7, XP, Vista) — панель во всю ширину, наши стили не нужны
    let classic = classic_body(&super::glass::get().old_taskbar_theme);
    if classic.is_some() {
        look.dock = false;
    }
    let tb_body = match (tb, classic) {
        (false, _) => String::new(),
        (true, Some(c)) => c,
        (true, None) => taskbar_body(&look),
    };
    write_settings(&MODS[0], &tb_body);
    write_settings(&MODS[1], &if sm { start_body(&look) } else { String::new() });
    if !tb {
        STATE.lock()[0].pid = 0;
    }
    if !sm {
        STATE.lock()[1].pid = 0;
        STATE.lock()[2].pid = 0;
    }
    // на доке поиск — значком (широкое поле не помещается); без дока — как было
    search_fix(tb && look.dock);
    *SHAPE_LOOK.lock() = (look.radius as f32, look.visible());
    shapes_want(tb && look.dock);
}

/// для настроек: Windows 11 ли (на 10 выбор недоступен)
pub fn supported() -> bool {
    super::glass::build() >= 22000
}

// ------------------------------------------------------------------ что включено и как выглядит

/// вид плашек из «Оформления» — для стекла Проводника
pub fn panel_look(state: &AppSettings) -> Look {
    wanted(state).2
}

/// (панель, «Пуск», вид)
fn wanted(state: &AppSettings) -> (bool, bool, Look) {
    let win = super::glass::get();
    let start_id: seelen_core::resource::WidgetId = "@seelen/apps-menu".into();
    let ok = supported();
    let tb = ok && win.old_taskbar && !state.is_weg_enabled();
    let sm = ok && win.old_start && !state.is_widget_enabled(&start_id);
    let weg = &state.settings.by_widget.weg;
    let vars: std::collections::HashMap<String, String> = serde_json::to_value(&state.settings.by_theme)
        .ok()
        .and_then(|v| v.get("@default/theme").cloned())
        .and_then(|v| serde_json::from_value::<std::collections::HashMap<String, serde_json::Value>>(v).ok())
        .map(|m| {
            m.into_iter()
                .map(|(k, v)| {
                    let s = match v {
                        serde_json::Value::String(s) => s,
                        other => other.to_string(),
                    };
                    (k, s)
                })
                .collect()
        })
        .unwrap_or_default();
    let look = Look::from_inputs(&Inputs {
        vars: &vars,
        weg_size: weg.size,
        weg_margin: weg.margin,
        full_width: matches!(weg.mode, seelen_core::state::SeelenWegMode::FullWidth),
        light: light_theme(),
    });
    (tb, sm, look)
}

fn light_theme() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|k| k.get_value::<u32, _>("SystemUsesLightTheme"))
        .map(|v| v != 0)
        .unwrap_or(false)
}

// ------------------------------------------------------------------ файлы

fn dir() -> PathBuf {
    SEELEN_COMMON.app_data_dir().join("podokonnik").join("xstyle")
}

/// выложить DLL (с хешем в имени) и дать «Пуску» (он работает в AppContainer) право их читать — один раз за запуск
fn prepare() -> [Option<PathBuf>; 3] {
    let d = dir();
    let storage = d.join("storage");
    if let Err(e) = std::fs::create_dir_all(&storage) {
        log::error!("оформление панели: папка {d:?}: {e}");
        return [None, None, None];
    }
    let _ = std::fs::write(d.join("COPYING.txt"), LICENSE);
    let _ = std::fs::write(d.join("SOURCE.txt"), SOURCE);
    // ALL APPLICATION PACKAGES и ALL RESTRICTED APPLICATION PACKAGES: папка — чтение, storage — ещё и запись
    grant(&d, "RX");
    grant(&storage, "M");
    let mut out: [Option<PathBuf>; 3] = [None, None, None];
    for (i, m) in MODS.iter().enumerate() {
        let p = d.join(format!("{}-{:08x}.dll", m.base, fnv(m.data)));
        let same = std::fs::metadata(&p).map(|md| md.len() == m.data.len() as u64).unwrap_or(false);
        if same || std::fs::write(&p, m.data).is_ok() {
            out[i] = Some(p);
        } else {
            log::error!("оформление панели: не записалась {p:?}");
        }
    }
    out
}

fn grant(path: &Path, rights: &str) {
    use std::os::windows::process::CommandExt;
    let p = path.to_string_lossy().to_string();
    let mut cmd = std::process::Command::new("icacls");
    cmd.arg(&p)
        .arg("/grant")
        .arg(format!("*S-1-15-2-1:(OI)(CI)({rights})"))
        .arg(format!("*S-1-15-2-2:(OI)(CI)({rights})"))
        .arg("/Q")
        .creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    match cmd.status() {
        Ok(s) if s.success() => {}
        other => log::warn!("оформление панели: icacls {p}: {other:?}"),
    }
}

fn settings_path(m: &Mod) -> PathBuf {
    dir().join(format!("{}.txt", m.id))
}

/// body — стили от «Оформления»; пусто — мод выгружается
fn write_settings(m: &Mod, body: &str) {
    let mut s = if body.is_empty() { "theme\t\nunload\t1\n".to_string() } else { format!("{body}xsName\tmy\n") };
    // без окон-вопросов: стекло Проводника (ExplorerBlurMica) тоже пользуется XAML-диагностикой
    s += "xamlDiagnosticsHandling\tallow\n";
    let p = settings_path(m);
    if std::fs::read_to_string(&p).is_ok_and(|cur| cur == s) {
        return; // без изменений — мод не перезагружает стили зря
    }
    if body.is_empty() && !p.exists() {
        return; // и не было ничего
    }
    let _ = std::fs::create_dir_all(dir());
    if let Err(e) = std::fs::write(&p, s) {
        log::warn!("оформление панели: настройки {p:?}: {e}");
    }
}

/// своя тема стоит (не выгружена)
fn active(m: &Mod) -> bool {
    std::fs::read_to_string(settings_path(m)).is_ok_and(|t| t.contains("xsName\tmy") && !t.contains("unload\t1"))
}

// ------------------------------------------------------------------ внедрение

/// раз в 2 с: если тема выбрана, а в процессе нет нашей DLL — внедрить. Защита от петли: если процесс падает
/// вскоре после внедрения (меньше 25 с) два раза за 2 минуты — тему снимаем
fn tick() {
    for (i, m) in MODS.iter().enumerate() {
        if !active(m) {
            STATE.lock()[i].pid = 0;
            continue;
        }
        let pid = find_pid(i, m);
        if pid == 0 {
            continue;
        }
        let created = process_created(pid);
        {
            let st = STATE.lock();
            if st[i].pid == pid && st[i].created == created {
                continue;
            }
        }
        let Some(dll) = DLLS[i].clone() else { continue };
        let loaded = loaded_in(pid);
        if let Some(l) = &loaded
            && !l.eq_ignore_ascii_case(&dll.to_string_lossy())
        {
            // там старая версия — пусть выгрузится, новую внедрим на следующем тике
            let body = std::fs::read_to_string(settings_path(m)).unwrap_or_default();
            let _ = std::fs::write(settings_path(m), "theme\t\nunload\t1\n");
            std::thread::sleep(Duration::from_millis(1200));
            let _ = std::fs::write(settings_path(m), body);
            continue;
        }
        if loaded.is_none() {
            let now = now_ms();
            let own = OWN_RESTART.load(Ordering::SeqCst);
            let own = own != 0 && now.saturating_sub(own) < 30_000;
            if own && i == 0 {
                OWN_RESTART.store(0, Ordering::SeqCst);
            }
            let trip = {
                let mut st = STATE.lock();
                let s = &mut st[i];
                let quick = !own && s.pid != 0 && s.injected_at != 0 && now.saturating_sub(s.injected_at) < 25_000;
                let trip = quick && s.quick_death != 0 && now.saturating_sub(s.quick_death) < 120_000;
                if quick && !trip {
                    log::warn!("оформление панели: {} упал через {} мс после внедрения", m.id, now - s.injected_at);
                    s.quick_death = now;
                }
                trip
            };
            if trip {
                log::error!("оформление панели: {} падает снова и снова — выключаем", m.id);
                write_settings(m, "");
                guard_off(i);
                continue;
            }
            if !inject(pid, &dll) {
                continue;
            }
            STATE.lock()[i].injected_at = now;
        }
        log::info!("оформление панели: {} работает в процессе {pid}", m.id);
        let mut st = STATE.lock();
        st[i].pid = pid;
        st[i].created = created;
    }
}

/// защита от петли сняла тему — выключаем и в настройках, чтобы переключатель был честным
fn guard_off(i: usize) {
    let mut s = super::glass::get();
    if i == 0 {
        s.old_taskbar = false;
    } else {
        s.old_start = false;
    }
    if let Err(e) = super::glass::set(s) {
        log::error!("оформление панели: настройки: {e:?}");
    }
}

fn find_pid(i: usize, m: &Mod) -> u32 {
    unsafe {
        if i == 0 {
            // Проводник — тот, что держит панель задач
            let Ok(tb) = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) else { return 0 };
            let mut pid = 0u32;
            GetWindowThreadProcessId(tb, Some(&mut pid));
            return pid;
        }
        let mut my_sess = 0u32;
        let _ = ProcessIdToSessionId(GetCurrentProcessId(), &mut my_sess);
        let mut pids = vec![0u32; 4096];
        let mut need = 0u32;
        if EnumProcesses(pids.as_mut_ptr(), (pids.len() * 4) as u32, &mut need).is_err() {
            return 0;
        }
        for &pid in &pids[..(need as usize / 4).min(pids.len())] {
            if pid == 0 {
                continue;
            }
            let mut sess = 0u32;
            if ProcessIdToSessionId(pid, &mut sess).is_err() || sess != my_sess {
                continue;
            }
            let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { continue };
            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
            let _ = CloseHandle(h);
            if ok {
                let path = String::from_utf16_lossy(&buf[..len as usize]).to_lowercase();
                if path.rsplit('\\').next() == Some(m.exe) {
                    return pid;
                }
            }
        }
        0
    }
}

fn process_created(pid: u32) -> u64 {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return 0 };
        let (mut c, mut e, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        let r = if GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u).is_ok() {
            (c.dwHighDateTime as u64) << 32 | c.dwLowDateTime as u64
        } else {
            0
        };
        let _ = CloseHandle(h);
        r
    }
}

/// какая из наших DLL уже загружена в процесс (путь) — None, если ни одной
fn loaded_in(pid: u32) -> Option<String> {
    let d = dir().to_string_lossy().to_lowercase();
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, pid).ok()?;
        let mut mods = vec![HMODULE::default(); 2048];
        let mut need = 0u32;
        let size = (mods.len() * std::mem::size_of::<HMODULE>()) as u32;
        let mut found = None;
        if EnumProcessModulesEx(h, mods.as_mut_ptr(), size, &mut need, LIST_MODULES_ALL).is_ok() {
            let n = (need as usize / std::mem::size_of::<HMODULE>()).min(mods.len());
            let mut buf = [0u16; 1024];
            for m in &mods[..n] {
                let len = GetModuleFileNameExW(Some(h), Some(*m), &mut buf) as usize;
                if len == 0 {
                    continue;
                }
                let path = String::from_utf16_lossy(&buf[..len]);
                let low = path.to_lowercase();
                // любая DLL прямо из нашей папки
                if let Some(rest) = low.strip_prefix(&d)
                    && let Some(name) = rest.strip_prefix('\\')
                    && !name.contains('\\')
                    && name.ends_with(".dll")
                {
                    found = Some(path);
                    break;
                }
            }
        }
        let _ = CloseHandle(h);
        found
    }
}

fn inject(pid: u32, dll: &Path) -> bool {
    let wide: Vec<u16> = dll.as_os_str().to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = wide.len() * 2;
    unsafe {
        let access = PROCESS_CREATE_THREAD | PROCESS_QUERY_INFORMATION | PROCESS_VM_OPERATION | PROCESS_VM_WRITE | PROCESS_VM_READ;
        let p: HANDLE = match OpenProcess(access, false, pid) {
            Ok(p) => p,
            Err(e) => {
                log::warn!("оформление панели: OpenProcess {pid}: {e}");
                return false;
            }
        };
        let mut ok = false;
        let mem = VirtualAllocEx(p, None, bytes, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
        if !mem.is_null() && WriteProcessMemory(p, mem, wide.as_ptr() as *const _, bytes, None).is_ok() {
            let start = GetModuleHandleW(w!("kernel32.dll"))
                .ok()
                .and_then(|k| GetProcAddress(k, s!("LoadLibraryW")))
                .map(|f| std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "system" fn(*mut core::ffi::c_void) -> u32>(f));
            if start.is_some() {
                match CreateRemoteThread(p, None, 0, start, Some(mem as *const _), 0, None) {
                    Ok(t) => {
                        ok = true;
                        // «Пуск» может быть приостановлен — поток отработает, когда меню откроют; долго не ждём
                        if WaitForSingleObject(t, 3000) == WAIT_OBJECT_0 {
                            let _ = VirtualFreeEx(p, mem, 0, MEM_RELEASE);
                        }
                        let _ = CloseHandle(t);
                    }
                    Err(e) => log::warn!("оформление панели: CreateRemoteThread: {e}"),
                }
            }
        }
        let _ = CloseHandle(p);
        ok
    }
}

// ------------------------------------------------------------------ поиск на панели

/// на доке поиск — значком (широкое поле не помещается); выключили — как было до Подоконника
fn search_fix(themed: bool) {
    let hk = RegKey::predef(HKEY_CURRENT_USER);
    let sk = r"Software\Microsoft\Windows\CurrentVersion\Search";
    let cur: u32 = hk.open_subkey(sk).and_then(|k| k.get_value("SearchboxTaskbarMode")).unwrap_or(1);
    let Ok((bk, _)) = hk.create_subkey(BACKUP_KEY) else { return };
    let saved = bk.get_value::<u32, _>("SearchSaved").unwrap_or(0) != 0;
    let mut want = cur;
    if themed {
        if !saved {
            let _ = bk.set_value("SearchWas", &cur);
            let _ = bk.set_value("SearchSaved", &1u32);
        }
        if cur >= 2 {
            want = 1;
        }
    } else if saved {
        want = bk.get_value::<u32, _>("SearchWas").unwrap_or(cur);
        let _ = bk.set_value("SearchSaved", &0u32);
    }
    if want == cur {
        return;
    }
    if let Ok((k, _)) = hk.create_subkey(sk) {
        let _ = k.set_value("SearchboxTaskbarMode", &want);
    }
    unsafe {
        let _ = SendMessageTimeoutW(
            windows::Win32::UI::WindowsAndMessaging::HWND_BROADCAST,
            WM_SETTINGCHANGE,
            windows::Win32::Foundation::WPARAM(0),
            windows::Win32::Foundation::LPARAM(w!("TraySettings").as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            1000,
            None,
        );
    }
}

// ------------------------------------------------------------------ снег на доке

/// форма дока (рамка TaskbarFrame и «таблетка» трея) — из UI Automation раз в секунду, без внедрения: снег копится
/// на доке, а не на невидимом прямоугольнике старой панели
fn shapes_want(on: bool) {
    SHAPES_WANTED.store(on, Ordering::SeqCst);
    if !on {
        super::set_native_docks(Vec::new(), false);
        return;
    }
    if SHAPES_RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        shapes_loop();
        SHAPES_RUNNING.store(false, Ordering::SeqCst);
        super::set_native_docks(Vec::new(), false);
    });
}

fn shapes_loop() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let ua: IUIAutomation = match unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) } {
        Ok(u) => u,
        Err(e) => {
            log::warn!("оформление панели: UI Automation: {e}");
            return;
        }
    };
    while SHAPES_WANTED.load(Ordering::SeqCst) {
        let (radius, visible) = *SHAPE_LOOK.lock();
        let mut out = Vec::new();
        for (n, tray) in trays().into_iter().enumerate() {
            let mut tr = RECT::default();
            if unsafe { GetWindowRect(tray, &mut tr) }.is_err() {
                continue;
            }
            let dpi = match unsafe { GetDpiForWindow(tray) } {
                0 => 1.0,
                d => d as f32 / 96.0,
            };
            let els = collect(&ua, tray);
            if visible {
                for (k, (r, rad)) in shapes_from(&els, &tr, dpi, radius).into_iter().enumerate() {
                    out.push((format!("xs:{n}:{k}"), (r.left, r.top, r.right, r.bottom, rad)));
                }
            }
        }
        super::set_native_docks(out, true);
        for _ in 0..10 {
            if !SHAPES_WANTED.load(Ordering::SeqCst) {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

fn trays() -> Vec<HWND> {
    let mut v = Vec::new();
    unsafe {
        if let Ok(t) = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) {
            v.push(t);
        }
        let mut after: Option<HWND> = None;
        while let Ok(t) = FindWindowExW(None, after, w!("Shell_SecondaryTrayWnd"), PCWSTR::null()) {
            if t.0.is_null() {
                break;
            }
            v.push(t);
            after = Some(t);
        }
    }
    v
}

struct Elem {
    cls: String,
    id: String,
    r: RECT,
    button: bool,
}

fn collect(ua: &IUIAutomation, tray: HWND) -> Vec<Elem> {
    let mut out = Vec::new();
    unsafe {
        let Ok(root) = ua.ElementFromHandle(tray) else { return out };
        let (Ok(cr), Ok(all)) = (ua.CreateCacheRequest(), ua.CreateTrueCondition()) else { return out };
        for p in [UIA_BoundingRectanglePropertyId, UIA_ClassNamePropertyId, UIA_AutomationIdPropertyId, UIA_ControlTypePropertyId] {
            let _ = cr.AddProperty(p);
        }
        let Ok(arr) = root.FindAllBuildCache(TreeScope_Descendants, &all, &cr) else { return out };
        let n = arr.Length().unwrap_or(0).min(400);
        for i in 0..n {
            let Ok(e) = arr.GetElement(i) else { continue };
            out.push(Elem {
                cls: e.CachedClassName().map(|b| b.to_string()).unwrap_or_default(),
                id: e.CachedAutomationId().map(|b| b.to_string()).unwrap_or_default(),
                r: e.CachedBoundingRectangle().unwrap_or_default(),
                button: e.CachedControlType().is_ok_and(|t| t == UIA_ButtonControlTypeId),
            });
        }
    }
    out
}

/// фигуры дока: сам док — рамка TaskbarFrame (без неё — по кнопкам), трей — «таблетка» вокруг его кнопок
fn shapes_from(els: &[Elem], tray: &RECT, dpi: f32, radius: f32) -> Vec<(RECT, f32)> {
    let in_tray = |r: &RECT| {
        r.right - r.left >= 8
            && r.bottom - r.top >= 8
            && r.top >= tray.top - 4
            && r.bottom <= tray.bottom + 4
            && r.left >= tray.left
            && r.right <= tray.right
    };
    let union = |a: &mut RECT, b: &RECT| {
        a.left = a.left.min(b.left);
        a.top = a.top.min(b.top);
        a.right = a.right.max(b.right);
        a.bottom = a.bottom.max(b.bottom);
    };
    let mut dock: Option<RECT> = els.iter().filter(|e| e.id == "TaskbarFrame" && in_tray(&e.r)).map(|e| e.r).last();
    let has_frame = dock.is_some();
    let mut tr: Option<RECT> = None;
    for e in els.iter().filter(|e| e.button && in_tray(&e.r)) {
        if e.cls.starts_with("SystemTray.") {
            if e.cls == "SystemTray.ShowDesktopButton" {
                continue; // узкая полоска у края — не часть «таблетки»
            }
            tr = Some(match tr {
                Some(mut t) => {
                    union(&mut t, &e.r);
                    t
                }
                None => e.r,
            });
        } else if !has_frame {
            dock = Some(match dock {
                Some(mut d) => {
                    union(&mut d, &e.r);
                    d
                }
                None => e.r,
            });
        }
    }
    let r = radius * dpi;
    let mut out = Vec::new();
    if let Some(mut d) = dock {
        if !has_frame {
            let pad = (6.0 * dpi) as i32;
            d.left -= pad;
            d.right += pad;
        }
        out.push((d, r));
    }
    if let Some(mut t) = tr {
        t.right = t.right.min(tray.right);
        out.push((t, r.max(4.0 * dpi)));
    }
    out
}

// ------------------------------------------------------------------ мелочи

fn fnv(data: &[u8]) -> u32 {
    let mut h: u32 = 2166136261;
    for &c in data {
        h = (h ^ c as u32).wrapping_mul(16777619);
    }
    h
}

fn now_ms() -> u64 {
    CLOCK.elapsed().as_millis() as u64
}
