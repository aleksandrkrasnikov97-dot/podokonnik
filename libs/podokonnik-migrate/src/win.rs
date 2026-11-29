use std::ffi::OsString;
use std::io::Write;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::Threading::{
    CreateProcessW, GetExitCodeProcess, INFINITE, PROCESS_INFORMATION, STARTUPINFOW, WaitForSingleObject,
    CREATE_NO_WINDOW,
};
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::{Plan, SETUP, SETUP_VERSION, exe_from_display_icon, plan};

const UNINSTALL_6: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Подоконник";
const UNINSTALL_5: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Podokonnik";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const TITLE: &str = "Подоконник";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn wide_path(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
}

fn log(msg: &str) {
    let Some(dir) = std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Sugrob")) else { return };
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("migrate.log")) {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = writeln!(f, "[{t}] {msg}");
    }
}

fn message(text: &str, icon: u32) {
    let t = wide(text);
    let c = wide(TITLE);
    unsafe { MessageBoxW(std::ptr::null_mut(), t.as_ptr(), c.as_ptr(), MB_OK | icon | MB_SETFOREGROUND) };
}

fn reg_str(root: HKEY, key: &str, value: &str) -> Option<String> {
    let k = wide(key);
    let v = wide(value);
    let flags = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_SUBKEY_WOW6464KEY;
    let mut size: u32 = 0;
    unsafe {
        if RegGetValueW(root, k.as_ptr(), v.as_ptr(), flags, std::ptr::null_mut(), std::ptr::null_mut(), &mut size) != 0 || size < 2 {
            return None;
        }
        let mut buf = vec![0u16; size as usize / 2 + 1];
        if RegGetValueW(root, k.as_ptr(), v.as_ptr(), flags, std::ptr::null_mut(), buf.as_mut_ptr() as _, &mut size) != 0 {
            return None;
        }
        let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(OsString::from_wide(&buf[..n]).to_string_lossy().into_owned())
    }
}

fn installed_version() -> Option<String> {
    [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER].into_iter().find_map(|r| reg_str(r, UNINSTALL_6, "DisplayVersion"))
}

/// exe установленного 6.x
fn installed_exe() -> Option<PathBuf> {
    for root in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        if let Some(icon) = reg_str(root, UNINSTALL_6, "DisplayIcon")
            && let Some(exe) = exe_from_display_icon(&icon)
        {
            let p = PathBuf::from(exe);
            if p.exists() {
                return Some(p);
            }
        }
    }
    None
}

/// закрыть работающий 5.x (у него служебное окно класса SugrobMsg)
fn close_old() {
    let cls = wide("SugrobMsg");
    for i in 0..60 {
        let h = unsafe { FindWindowW(cls.as_ptr(), std::ptr::null()) };
        if h.is_null() {
            if i > 0 {
                log("5.x закрыт");
            }
            break;
        }
        if i % 10 == 0 {
            unsafe { PostMessageW(h, WM_CLOSE, 0, 0) };
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    // файлу .old нужно время, чтобы освободиться
    std::thread::sleep(std::time::Duration::from_millis(500));
}

enum SetupResult {
    Ok,
    Cancelled,
    Failed(String),
}

fn run_setup() -> SetupResult {
    let path = std::env::temp_dir().join("podokonnik-6-setup.exe");
    if let Err(e) = std::fs::write(&path, SETUP) {
        return SetupResult::Failed(format!("не записать установщик: {e}"));
    }
    let file = wide_path(&path);
    let verb = wide("runas");
    let params = wide("/S");
    let mut sei: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    sei.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    sei.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
    sei.lpVerb = verb.as_ptr();
    sei.lpFile = file.as_ptr();
    sei.lpParameters = params.as_ptr();
    sei.nShow = SW_SHOWNORMAL;
    let ok = unsafe { ShellExecuteExW(&mut sei) } != 0;
    if !ok {
        let err = unsafe { GetLastError() };
        let _ = std::fs::remove_file(&path);
        return if err == ERROR_CANCELLED { SetupResult::Cancelled } else { SetupResult::Failed(format!("запуск установщика: {err}")) };
    }
    let mut code: u32 = 1;
    unsafe {
        WaitForSingleObject(sei.hProcess, INFINITE);
        GetExitCodeProcess(sei.hProcess, &mut code);
        CloseHandle(sei.hProcess);
    }
    let _ = std::fs::remove_file(&path);
    if code == 0 { SetupResult::Ok } else { SetupResult::Failed(format!("установщик вернул {code}")) }
}

fn launch(exe: &Path) {
    let f = wide_path(exe);
    let open = wide("open");
    unsafe { ShellExecuteW(std::ptr::null_mut(), open.as_ptr(), f.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
}

fn self_path() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}

/// не вышло — вернуть 5.x на место и запустить его
fn restore_old() {
    let cur = self_path();
    let mut old = cur.clone().into_os_string();
    old.push(".old");
    let old = PathBuf::from(old);
    if !old.exists() {
        log("возврат: файла .old нет");
        return;
    }
    let mut parked = cur.clone().into_os_string();
    parked.push(".migrate");
    let parked = PathBuf::from(parked);
    let _ = std::fs::remove_file(&parked);
    if std::fs::rename(&cur, &parked).is_ok() && std::fs::rename(&old, &cur).is_ok() {
        log("возврат: 5.x на месте");
        launch(&cur);
    } else {
        log("возврат: не удалось переставить файлы");
        launch(&old);
    }
}

fn delete_value(root: HKEY, key: &str, value: &str) {
    let k = wide(key);
    let v = wide(value);
    unsafe { RegDeleteKeyValueW(root, k.as_ptr(), v.as_ptr()) };
}

fn delete_tree(root: HKEY, key: &str) {
    let k = wide(key);
    unsafe { RegDeleteTreeW(root, k.as_ptr()) };
    unsafe { RegDeleteKeyW(root, k.as_ptr()) };
}

fn known_folder(id: &windows_sys::core::GUID) -> Option<PathBuf> {
    let mut p: windows_sys::core::PWSTR = std::ptr::null_mut();
    unsafe {
        if SHGetKnownFolderPath(id, 0 as _, std::ptr::null_mut(), &mut p) != 0 || p.is_null() {
            return None;
        }
        let mut n = 0;
        while *p.add(n) != 0 {
            n += 1;
        }
        let s = OsString::from_wide(std::slice::from_raw_parts(p, n));
        windows_sys::Win32::System::Com::CoTaskMemFree(p as _);
        Some(PathBuf::from(s))
    }
}

/// exe 5.x, которые ещё лежат на диске (не сам переходник): рядом с нами (.old), папка из реестра,
/// обычные места установки
fn find_5x() -> Vec<PathBuf> {
    let me = self_path();
    let my_size = std::fs::metadata(&me).map(|m| m.len()).unwrap_or(0);
    let mut cands: Vec<PathBuf> = Vec::new();
    let mut old = me.clone().into_os_string();
    old.push(".old");
    cands.push(PathBuf::from(old));
    if let Some(d) = reg_str(HKEY_CURRENT_USER, r"Software\Podokonnik", "InstallDir") {
        cands.push(PathBuf::from(d).join("Подоконник.exe"));
    }
    if let Some(d) = std::env::var_os("LOCALAPPDATA") {
        cands.push(PathBuf::from(d).join(r"Programs\Podokonnik\Подоконник.exe"));
    }
    if let Some(d) = std::env::var_os("USERPROFILE") {
        cands.push(PathBuf::from(d).join(r"Podokonnik\Подоконник.exe"));
    }
    let mut out: Vec<PathBuf> = Vec::new();
    for c in cands {
        let Ok(m) = std::fs::metadata(&c) else { continue };
        // переходник сам по себе (уже заменил 5.x) — не 5.x
        if !m.is_file() || m.len() == my_size || m.len() < 1_000_000 || c == me {
            continue;
        }
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

fn run_wait(exe: &Path, arg: &str) {
    let mut cmd = wide(&format!("\"{}\" {arg}", exe.display()));
    let app = wide_path(exe);
    let mut si: STARTUPINFOW = unsafe { std::mem::zeroed() };
    si.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
    let mut pi: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
    let ok = unsafe {
        CreateProcessW(app.as_ptr(), cmd.as_mut_ptr(), std::ptr::null(), std::ptr::null(), 0, CREATE_NO_WINDOW, std::ptr::null(), std::ptr::null(), &si, &mut pi)
    } != 0;
    if !ok {
        log(&format!("сброс {arg}: не запустить {}", exe.display()));
        return;
    }
    unsafe {
        WaitForSingleObject(pi.hProcess, 90_000);
        CloseHandle(pi.hThread);
        CloseHandle(pi.hProcess);
    }
    log(&format!("сброс {arg}: готово"));
}

/// перед переходом вернуть всё, что 5.x поменял в Windows: курсоры, значки ярлыков и папок,
/// тему панели задач и «Пуска» — теми же командами, что вызывает удаление 5.x
fn reset_5x(exes: &[PathBuf]) {
    // 5.x на диске нет — тот же сброс умеет помощник, который ставится вместе с 6.x
    let helper = installed_exe().and_then(|e| e.parent().map(|d| d.join("podokonnik-restore.exe"))).filter(|p| p.exists());
    let Some(exe) = exes.first().cloned().or(helper) else {
        log("сброс: ни 5.x, ни помощника сброса не найдено");
        return;
    };
    let exe = &exe;
    log(&format!("сброс через {}", exe.display()));
    for arg in ["--restore-cursors", "--restore-icons", "--restore-theme"] {
        run_wait(exe, arg);
    }
}

/// другие копии 5.x (не рядом с нами) заменить переходником: их ярлыки и значки будут открывать 6.x
fn replace_other_5x(exes: &[PathBuf]) {
    let me = self_path();
    for exe in exes {
        if exe.extension().is_some_and(|e| e == "old") {
            continue;
        }
        if let Some(dir) = exe.parent() {
            for f in ["WebView2Loader.dll", "Студия Подоконника.exe", "Прочитай меня.txt", "WebWallGL — лицензия.txt", "GPL-3.0 — лицензия.txt", "LGPL-3.0 — лицензия.txt", "Uninstall.exe"] {
                let _ = std::fs::remove_file(dir.join(f));
            }
        }
        match std::fs::copy(&me, exe) {
            Ok(_) => log(&format!("5.x заменён переходником: {}", exe.display())),
            Err(e) => log(&format!("не заменить {}: {e}", exe.display())),
        }
    }
}

/// убрать 5.x: автозапуск, запись в «Программы и компоненты», ярлык в корне «Пуска», лишние файлы.
/// Настройки (HKCU\Software\Sugrob) и данные (%LOCALAPPDATA%\Sugrob) остаются — их берёт 6.x.
fn cleanup_5x() {
    delete_value(HKEY_CURRENT_USER, RUN_KEY, "Podokonnik");
    delete_value(HKEY_CURRENT_USER, RUN_KEY, "Sugrob");
    delete_tree(HKEY_CURRENT_USER, UNINSTALL_5);
    delete_tree(HKEY_CURRENT_USER, r"Software\Podokonnik");
    if let Some(progs) = known_folder(&FOLDERID_Programs) {
        let _ = std::fs::remove_file(progs.join("Подоконник.lnk"));
    }
    let cur = self_path();
    // файлы чистим, только если переходник стоит на месте exe 5.x (его так кладёт обновление 5.x),
    // а не запущен, скажем, из «Загрузок»
    let in_5x_dir = cur.file_name().is_some_and(|n| n == "Подоконник.exe");
    if let Some(dir) = cur.parent().filter(|_| in_5x_dir) {
        let mut old = cur.clone().into_os_string();
        old.push(".old");
        for _ in 0..10 {
            if std::fs::remove_file(&old).is_ok() || !Path::new(&old).exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        for f in [
            "Подоконник.exe.new",
            "Подоконник.exe.migrate",
            "WebView2Loader.dll",
            "Студия Подоконника.exe",
            "Студия Подоконника.exe.new",
            "Прочитай меня.txt",
            "WebWallGL — лицензия.txt",
            "GPL-3.0 — лицензия.txt",
            "LGPL-3.0 — лицензия.txt",
            "Uninstall.exe",
        ] {
            let _ = std::fs::remove_file(dir.join(f));
        }
    }
    log("5.x убран (настройки и данные оставлены)");
}

pub fn run() {
    let args: Vec<String> = std::env::args().collect();
    log(&format!("запуск: {:?}", &args[1..]));
    close_old();
    let installed = installed_exe();
    let ver = installed.as_ref().map(|_| installed_version().unwrap_or_else(|| "0".into()));
    log(&format!("установлен 6.x: {ver:?}, внутри: {SETUP_VERSION}"));
    match plan(ver.as_deref(), !SETUP.is_empty(), SETUP_VERSION) {
        Plan::Launch => {
            let old = find_5x();
            reset_5x(&old);
            replace_other_5x(&old);
            cleanup_5x();
            let exe = installed.unwrap();
            log(&format!("6.x уже стоит: {}", exe.display()));
            launch(&exe);
        }
        Plan::Broken => {
            log("установщика внутри нет");
            message("Не получилось перейти на новую версию Подоконника: файл обновления повреждён.\nСкачай новую версию с сайта.", MB_ICONERROR);
            restore_old();
        }
        Plan::Install => {
            {
                message(
                    "Подоконник переходит на новую версию 6.\n\nСейчас Windows спросит разрешение на установку — нажми «Да».\nНастройки сохранятся. Значки, курсоры и тема панели задач вернутся к обычным, чтобы ничего не сломалось.",
                    MB_ICONINFORMATION,
                );
            }
            // сначала — сброс всего, что поменял 5.x (курсоры, тема панели и «Пуска», значки), как при удалении
            let old = find_5x();
            reset_5x(&old);
            match run_setup() {
                SetupResult::Ok => match installed_exe() {
                    Some(exe) => {
                        log(&format!("6.x установлен: {}", exe.display()));
                        replace_other_5x(&old);
                        cleanup_5x();
                        launch(&exe);
                    }
                    None => {
                        log("установщик отработал, но 6.x не найден");
                        message("Новая версия установилась, но не нашлась. Открой Подоконник из меню «Пуск».", MB_ICONWARNING);
                    }
                },
                SetupResult::Cancelled => {
                    log("отказ в правах администратора");
                    message("Переход на новую версию отложен. Подоконник 5 продолжит работать — обновиться можно в любой момент.", MB_ICONINFORMATION);
                    restore_old();
                }
                SetupResult::Failed(e) => {
                    log(&format!("ошибка: {e}"));
                    message(&format!("Не получилось установить новую версию ({e}).\nПодоконник 5 продолжит работать."), MB_ICONERROR);
                    restore_old();
                }
            }
        }
    }
}
