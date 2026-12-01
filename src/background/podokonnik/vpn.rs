//! VPN через Happ (happ.su): включить, выключить и показать, подключён ли он.
//! У Happ нет команд «подключиться/отключиться», поэтому:
//!  • включить — запускаем Happ; подключается он сам, если в Happ включено «Автоподключение»
//!    (иначе открываем его окно — подключиться там одной кнопкой);
//!  • выключить — закрываем Happ и его ядро xray. Служба Happ (happd) сама гасит TUN, когда окно Happ закрылось;
//!    если Happ работал в режиме системного прокси — возвращаем прокси Windows как было.
//!  • подключён — работает ядро Happ (xray.exe / sing-box из папки Happ).

use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Once};
use std::time::Duration;

use seelen_core::handlers::SeelenEvent;
use seelen_core::state::{PodokonnikVpn, WegItem};

use crate::app::emit_to_webviews;
use crate::error::{Result, ResultLogExt};
use crate::utils::lock_free::TracedMutex;

const PLUGIN_ID: &str = "@podokonnik/weg-vpn";
const POLL: Duration = Duration::from_secs(3);

static STATE: LazyLock<TracedMutex<PodokonnikVpn>> = LazyLock::new(|| TracedMutex::new(PodokonnikVpn::default()));
static BUSY: LazyLock<tokio::sync::Mutex<()>> = LazyLock::new(|| tokio::sync::Mutex::new(()));

/// что сейчас с Happ
struct Scan {
    exe: Option<PathBuf>,
    running: bool,
    connected: bool,
}

/// при запуске программы: следим за Happ и ставим кнопку в док
pub fn start() {
    std::thread::spawn(start_watch);
}

pub fn get() -> PodokonnikVpn {
    start_watch();
    STATE.lock().clone()
}

pub async fn toggle() -> Result<()> {
    let on = !STATE.lock().connected;
    set(on).await
}

pub async fn set(on: bool) -> Result<()> {
    start_watch();
    let _guard = BUSY.lock().await;
    update(|s| {
        s.busy = true;
        s.message.clear();
    });
    let r = if on { turn_on().await } else { turn_off().await };
    let msg = match &r {
        Ok(m) => m.to_string(),
        Err(e) => format!("error:{e}"),
    };
    let sc = tokio::task::spawn_blocking(scan).await.map_err(|e| e.to_string())?;
    update(|s| {
        apply_scan(s, &sc);
        s.busy = false;
        s.message = msg.clone();
    });
    r.map(|_| ())
}

/// показать окно Happ (подключиться или выбрать сервер — там)
pub fn open() -> Result<()> {
    let exe = happ_exe().ok_or("no_happ")?;
    launch(&exe)
}

/// кнопка VPN в доке, сразу после «Пуска»: добавить или убрать
pub fn set_button(on: bool) -> Result<()> {
    use crate::state::WEG_ITEMS_MANAGER;
    let mut items = WEG_ITEMS_MANAGER.get();
    let present = [&items.left, &items.center, &items.right].iter().any(|v| v.iter().any(is_ours));
    if present == on {
        update(|s| s.button = on);
        return Ok(());
    }
    if on {
        let item = WegItem::Plugin { id: uuid::Uuid::new_v4(), plugin: PLUGIN_ID.into() };
        // рядом с «Пуском» (где бы он ни был), иначе — первым слева
        let mut placed = false;
        for side in [&mut items.left, &mut items.center, &mut items.right] {
            if let Some(at) = side.iter().position(is_start) {
                side.insert(at + 1, item.clone());
                placed = true;
                break;
            }
        }
        if !placed {
            items.left.insert(0, item);
        }
    } else {
        items.left.retain(|i| !is_ours(i));
        items.center.retain(|i| !is_ours(i));
        items.right.retain(|i| !is_ours(i));
    }
    WEG_ITEMS_MANAGER.write(items)?;
    emit_to_webviews(SeelenEvent::WegItemsChanged, WEG_ITEMS_MANAGER.get());
    update(|s| s.button = on);
    Ok(())
}

fn is_ours(i: &WegItem) -> bool {
    matches!(i, WegItem::Plugin { plugin, .. } if plugin.as_str() == PLUGIN_ID)
}

fn is_start(i: &WegItem) -> bool {
    matches!(i, WegItem::Plugin { plugin, .. } if plugin.as_str() == "@default/weg-start-menu")
}

fn button_on() -> bool {
    let items = crate::state::WEG_ITEMS_MANAGER.get();
    items.left.iter().chain(items.center.iter()).chain(items.right.iter()).any(is_ours)
}

/// кнопку в док ставим сами один раз (если Happ установлен); убрали — больше не возвращаем
fn add_button_once(found: bool) {
    let mark = crate::utils::constants::SEELEN_COMMON.app_data_dir().join("podokonnik").join("vpn-dock.txt");
    if !found || mark.exists() {
        return;
    }
    if set_button(true).is_ok() {
        let _ = std::fs::create_dir_all(mark.parent().unwrap_or(Path::new(".")));
        let _ = std::fs::write(&mark, "1");
    }
}

// ------------------------------------------------------------------ включить / выключить

async fn turn_on() -> Result<&'static str> {
    let Some(exe) = happ_exe() else { return Ok("no_happ") };
    let before = tokio::task::spawn_blocking(scan).await.map_err(|e| e.to_string())?;
    if before.connected {
        return Ok("on");
    }
    launch(&exe)?;
    // ждём, пока Happ подключится сам (автоподключение); нет — значит, нажать «Подключить» в его окне
    for _ in 0..25 {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let sc = tokio::task::spawn_blocking(scan).await.map_err(|e| e.to_string())?;
        update(|s| apply_scan(s, &sc));
        if sc.connected {
            return Ok("on");
        }
    }
    Ok("need_connect")
}

async fn turn_off() -> Result<&'static str> {
    tokio::task::spawn_blocking(|| {
        let dir = happ_exe().and_then(|e| e.parent().map(Path::to_path_buf));
        let mut sys = sysinfo::System::new();
        refresh(&mut sys);
        let mut killed = 0;
        for p in sys.processes().values() {
            let name = p.name().to_string_lossy().to_lowercase();
            let in_dir = match (p.exe(), &dir) {
                (Some(e), Some(d)) => e.starts_with(d),
                _ => false,
            };
            // окно Happ и его ядро; служба happd (от системы) остаётся — она сама уберёт TUN
            let gui = name == "happ.exe" || (in_dir && name.starts_with("happ") && !name.starts_with("happd"));
            let core = (name == "xray.exe" || name.starts_with("sing-box")) && (in_dir || p.exe().is_none());
            if (gui || core) && p.kill() {
                killed += 1;
            }
        }
        reset_proxy();
        log::info!("vpn: закрыли Happ ({killed} процессов)");
    })
    .await
    .map_err(|e| e.to_string())?;
    // ядро гаснет не сразу
    for _ in 0..10 {
        let sc = tokio::task::spawn_blocking(scan).await.map_err(|e| e.to_string())?;
        if !sc.connected {
            break;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    Ok("off")
}

fn launch(exe: &Path) -> Result<()> {
    let mut cmd = std::process::Command::new(exe);
    if let Some(d) = exe.parent() {
        cmd.current_dir(d);
    }
    cmd.spawn()?;
    Ok(())
}

/// Happ в режиме системного прокси ставит 127.0.0.1:10808/10809 — без него интернет пропал бы
fn reset_proxy() {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
    let Ok(k) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(
        r"Software\Microsoft\Windows\CurrentVersion\Internet Settings",
        KEY_READ | KEY_WRITE,
    ) else {
        return;
    };
    let enabled = k.get_value::<u32, _>("ProxyEnable").unwrap_or(0) != 0;
    let server = k.get_value::<String, _>("ProxyServer").unwrap_or_default();
    let ours = ["127.0.0.1:1080", "localhost:1080"].iter().any(|p| server.contains(p));
    if enabled && ours {
        k.set_value("ProxyEnable", &0u32).log_error();
        notify_proxy();
        log::info!("vpn: выключили системный прокси Happ");
    }
}

fn notify_proxy() {
    use windows::Win32::Networking::WinInet::{
        INTERNET_OPTION_REFRESH, INTERNET_OPTION_SETTINGS_CHANGED, InternetSetOptionW,
    };
    unsafe {
        let _ = InternetSetOptionW(None, INTERNET_OPTION_SETTINGS_CHANGED, None, 0);
        let _ = InternetSetOptionW(None, INTERNET_OPTION_REFRESH, None, 0);
    }
}

// ------------------------------------------------------------------ что с Happ сейчас

/// один список процессов на всё время работы: путь к exe узнаём только у новых процессов,
/// а не у всех двухсот каждые 3 секунды
static SYS: std::sync::LazyLock<std::sync::Mutex<sysinfo::System>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(sysinfo::System::new()));

fn refresh(sys: &mut sysinfo::System) {
    sys.refresh_processes_specifics(
        sysinfo::ProcessesToUpdate::All,
        true,
        sysinfo::ProcessRefreshKind::nothing().with_exe(sysinfo::UpdateKind::OnlyIfNotSet),
    );
}

fn scan() -> Scan {
    let exe = happ_exe();
    let dir = exe.as_ref().and_then(|e| e.parent().map(Path::to_path_buf));
    let mut sys = SYS.lock().unwrap_or_else(|e| e.into_inner());
    refresh(&mut sys);
    let (mut running, mut core) = (false, false);
    for p in sys.processes().values() {
        let name = p.name().to_string_lossy().to_lowercase();
        let in_dir = match (p.exe(), &dir) {
            (Some(e), Some(d)) => e.starts_with(d),
            _ => false,
        };
        if name == "happ.exe" || (in_dir && name.starts_with("happ") && !name.starts_with("happd")) {
            running = true;
        }
        if (name == "xray.exe" || name.starts_with("sing-box")) && (in_dir || p.exe().is_none()) {
            core = true;
        }
    }
    // xray без открытого Happ — чужой (v2rayN и т. п.), если он не из папки Happ
    Scan { exe, running, connected: core && (running || dir.is_some()) }
}

fn apply_scan(s: &mut PodokonnikVpn, sc: &Scan) {
    s.found = sc.exe.is_some();
    s.running = sc.running;
    s.connected = sc.connected;
    s.label = label(sc.connected, s.found);
}

fn label(connected: bool, found: bool) -> String {
    let lang = crate::state::FULL_STATE.load().settings.language.clone();
    let ru = lang.is_empty() || lang.starts_with("ru");
    match (found, connected, ru) {
        (false, _, true) => "VPN: Happ не найден".into(),
        (false, _, false) => "VPN: Happ not found".into(),
        (true, true, true) => "VPN включён — нажмите, чтобы выключить".into(),
        (true, true, false) => "VPN is on — click to turn off".into(),
        (true, false, true) => "VPN выключен — нажмите, чтобы включить".into(),
        (true, false, false) => "VPN is off — click to turn on".into(),
    }
}

/// где установлен Happ: ссылка happ:// в реестре, потом обычные папки
fn happ_exe() -> Option<PathBuf> {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    let from_reg = [
        (HKEY_CURRENT_USER, r"Software\Classes\happ\shell\open\command"),
        (HKEY_LOCAL_MACHINE, r"Software\Classes\happ\shell\open\command"),
        (HKEY_CLASSES_ROOT, r"happ\shell\open\command"),
    ]
    .into_iter()
    .find_map(|(root, key)| {
        let cmd: String = RegKey::predef(root).open_subkey(key).ok()?.get_value("").ok()?;
        exe_from_command(&cmd)
    });
    if from_reg.is_some() {
        return from_reg;
    }
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    [
        env("ProgramFiles").map(|p| p.join("Happ").join("Happ.exe")),
        env("ProgramFiles(x86)").map(|p| p.join("Happ").join("Happ.exe")),
        env("LOCALAPPDATA").map(|p| p.join("Programs").join("Happ").join("Happ.exe")),
    ]
    .into_iter()
    .flatten()
    .find(|p| p.exists())
}

/// `"C:\Program Files\Happ\Happ.exe" "%1"` → путь к .exe
fn exe_from_command(cmd: &str) -> Option<PathBuf> {
    let cmd = cmd.trim();
    let path = if let Some(rest) = cmd.strip_prefix('"') {
        rest.split('"').next()?.to_string()
    } else {
        let low = cmd.to_lowercase();
        let end = low.find(".exe")? + 4;
        cmd[..end].to_string()
    };
    let p = PathBuf::from(path);
    (p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) && p.exists()).then_some(p)
}

// ------------------------------------------------------------------ слежка

fn update(f: impl FnOnce(&mut PodokonnikVpn)) {
    let (changed, now) = {
        let mut st = STATE.lock();
        let before = st.clone();
        f(&mut st);
        (*st != before, st.clone())
    };
    if changed {
        emit_to_webviews(SeelenEvent::PodokonnikVpn, &now);
    }
}

fn start_watch() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let sc = scan();
        let button = button_on();
        update(|s| {
            apply_scan(s, &sc);
            s.button = button;
        });
        add_button_once(sc.exe.is_some());
        std::thread::spawn(|| {
            loop {
                // Happ не установлен — проверяем изредка
                let found = STATE.lock().found;
                std::thread::sleep(if found { POLL } else { POLL * 10 });
                let sc = scan();
                update(|s| apply_scan(s, &sc));
            }
        });
    });
}
