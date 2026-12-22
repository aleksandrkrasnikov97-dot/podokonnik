//! Стекло Проводника — как в Подоконнике 5.x: ExplorerBlurMica 2.1.0 (Maplespe, LGPL-3.0,
//! https://github.com/Maplespe/ExplorerBlurMica). DLL лежит в программе без изменений (third_party/ExplorerBlurMica,
//! там же лицензия). Проводник сам загружает её как расширение папок (FolderExtension) и делает фон своих окон
//! прозрачным, а под ним — настоящее размытие / акрил / Mica. Регистрация только для текущего пользователя
//! (HKCU\Software\Classes), без прав администратора. Вид — config.ini рядом с DLL; Проводник читает его один раз,
//! когда загружает DLL, поэтому новый вид (и выключение) — после перезапуска Проводника.

use std::path::PathBuf;

use windows::Win32::Foundation::{CloseHandle, HMODULE, WAIT_OBJECT_0};
use windows::Win32::System::ProcessStatus::{EnumProcessModulesEx, GetModuleFileNameExW, LIST_MODULES_ALL};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, PROCESS_VM_READ, TerminateProcess,
    WaitForSingleObject,
};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowThreadProcessId};
use windows::core::w;
use winreg::RegKey;
use winreg::enums::HKEY_CURRENT_USER;

use crate::utils::constants::SEELEN_COMMON;

const CLSID: &str = "{887D3A6A-502E-4AF5-9CE6-D515E12AFE89}";
const DLL: &[u8] = include_bytes!("third_party/ExplorerBlurMica/ExplorerBlurMica.dll");
const LICENSE: &[u8] = include_bytes!("third_party/ExplorerBlurMica/COPYING.LESSER");
const LICENSE_GPL: &[u8] = include_bytes!("third_party/ExplorerBlurMica/COPYING");

/// вид стекла: эффект ExplorerBlurMica (0 размытие, 1 акрил, 2 Mica, 3 чистое размытие, 4 Mica Alt) и оттенок
/// (r, g, b, непрозрачность) для светлой и тёмной темы Windows
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub effect: i32,
    pub light: (u8, u8, u8, u8),
    pub dark: (u8, u8, u8, u8),
}

impl Look {
    fn config(&self) -> String {
        let tint = |(r, g, b, a): (u8, u8, u8, u8)| format!("r={r}\r\ng={g}\r\nb={b}\r\na={a}\r\n");
        format!(
            "[config]\r\neffect={}\r\nclearAddress=true\r\nclearBarBg=true\r\nclearWinUIBg=true\r\nshowLine=true\r\n\
             [light]\r\n{}[dark]\r\n{}",
            self.effect.clamp(0, 4),
            tint(self.light),
            tint(self.dark)
        )
    }
}

fn dir() -> PathBuf {
    SEELEN_COMMON.app_data_dir().join("podokonnik").join("ebm")
}

fn dll_path() -> PathBuf {
    dir().join("ExplorerBlurMica.dll")
}

/// включить (Some) или выключить (None) стекло Проводника. `restart` — если стекло уже загружено в Проводник
/// и вид поменялся (или стекло выключили), перезапустить Проводник, чтобы изменения стали видны сразу.
pub fn set(look: Option<Look>, restart: bool) {
    let changed = match look {
        Some(l) => {
            if !extract() {
                return;
            }
            let cfg = dir().join("config.ini");
            let text = l.config();
            let old = std::fs::read_to_string(&cfg).unwrap_or_default();
            if old != text {
                if let Err(e) = std::fs::write(&cfg, &text) {
                    log::warn!("стекло Проводника: не записался config.ini: {e}");
                }
            }
            let was = registered();
            register(true);
            old != text || !was
        }
        None => {
            let was = registered();
            register(false);
            was
        }
    };
    if restart && changed && loaded() {
        restart_explorer();
    }
}

/// 6.1.4: поменялось «Оформление» — записать новый оттенок. Проводник перечитает его при своём следующем запуске;
/// перезапускать его на каждое движение ползунка нельзя
pub fn update_config(look: &Look) {
    if !registered() {
        return;
    }
    let cfg = dir().join("config.ini");
    let text = look.config();
    if std::fs::read_to_string(&cfg).is_ok_and(|old| old != text)
        && let Err(e) = std::fs::write(&cfg, &text)
    {
        log::warn!("стекло Проводника: не записался config.ini: {e}");
    }
}

/// удаление программы: Проводник больше не загружает стекло
pub fn unregister() {
    register(false);
}

/// выложить DLL и лицензию (если DLL уже загружена в Проводник — файл тот же, не трогаем)
fn extract() -> bool {
    let d = dir();
    if let Err(e) = std::fs::create_dir_all(&d) {
        log::warn!("стекло Проводника: нет папки {}: {e}", d.display());
        return false;
    }
    let p = dll_path();
    if std::fs::read(&p).ok().as_deref() != Some(DLL) {
        if let Err(e) = std::fs::write(&p, DLL) {
            log::warn!("стекло Проводника: не выложилась DLL: {e}");
            return p.exists();
        }
    }
    let _ = std::fs::write(d.join("COPYING.LESSER"), LICENSE);
    let _ = std::fs::write(d.join("COPYING"), LICENSE_GPL);
    let _ = std::fs::write(
        d.join("README.txt"),
        "ExplorerBlurMica 2.1.0 (c) Maplespe, LGPL-3.0 — https://github.com/Maplespe/ExplorerBlurMica\r\n\
         Используется Подоконником без изменений для стекла в Проводнике.\r\n",
    );
    true
}

fn clsid_key() -> String {
    format!(r"Software\Classes\CLSID\{CLSID}")
}

fn ext_key() -> String {
    format!(r"Software\Classes\Drive\shellex\FolderExtensions\{CLSID}")
}

fn registered() -> bool {
    RegKey::predef(HKEY_CURRENT_USER).open_subkey(ext_key()).is_ok()
}

fn register(on: bool) {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if on {
        let path = dll_path().to_string_lossy().to_string();
        let res = (|| -> std::io::Result<()> {
            let (k, _) = hkcu.create_subkey(clsid_key())?;
            k.set_value("", &"ExplorerBlurMica")?;
            let (srv, _) = hkcu.create_subkey(format!(r"{}\InProcServer32", clsid_key()))?;
            srv.set_value("", &path)?;
            srv.set_value("ThreadingModel", &"Apartment")?;
            let (ext, _) = hkcu.create_subkey(ext_key())?;
            ext.set_value("DriveMask", &0xFFu32)?;
            Ok(())
        })();
        if let Err(e) = res {
            log::warn!("стекло Проводника: регистрация не удалась: {e}");
        }
    } else {
        let _ = hkcu.delete_subkey_all(ext_key());
        let _ = hkcu.delete_subkey_all(clsid_key());
    }
}

fn explorer_pid() -> u32 {
    unsafe {
        let Ok(tray) = FindWindowW(w!("Shell_TrayWnd"), windows::core::PCWSTR::null()) else { return 0 };
        let mut pid = 0u32;
        GetWindowThreadProcessId(tray, Some(&mut pid));
        pid
    }
}

/// стекло уже работает в Проводнике (наша DLL загружена)
fn loaded() -> bool {
    let pid = explorer_pid();
    if pid == 0 {
        return false;
    }
    let want = dll_path().to_string_lossy().to_lowercase();
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, pid) else { return false };
        let mut mods = vec![HMODULE::default(); 1024];
        let mut need = 0u32;
        let size = (mods.len() * std::mem::size_of::<HMODULE>()) as u32;
        let mut found = false;
        if EnumProcessModulesEx(h, mods.as_mut_ptr(), size, &mut need, LIST_MODULES_ALL).is_ok() {
            let n = (need as usize / std::mem::size_of::<HMODULE>()).min(mods.len());
            let mut buf = [0u16; 1024];
            for m in &mods[..n] {
                let len = GetModuleFileNameExW(Some(h), Some(*m), &mut buf) as usize;
                if len > 0 && String::from_utf16_lossy(&buf[..len]).to_lowercase() == want {
                    found = true;
                    break;
                }
            }
        }
        let _ = CloseHandle(h);
        found
    }
}

/// перезапуск Проводника: Windows поднимает его сама; если не подняла (AutoRestartShell выключен) — запускаем сами
fn restart_explorer() {
    super::xstyle::own_restart();
    let pid = explorer_pid();
    if pid == 0 {
        return;
    }
    log::info!("стекло Проводника: перезапуск Проводника, чтобы применить вид");
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, pid) {
            let _ = TerminateProcess(h, 1);
            if WaitForSingleObject(h, 5000) != WAIT_OBJECT_0 {
                log::warn!("стекло Проводника: Проводник не закрылся за 5 с");
            }
            let _ = CloseHandle(h);
        }
    }
    for _ in 0..40 {
        if explorer_pid() != 0 {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
    if explorer_pid() == 0 && !explorer_running() {
        let win = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
        let _ = std::process::Command::new(format!(r"{win}\explorer.exe")).spawn();
    }
}

fn explorer_running() -> bool {
    use sysinfo::{ProcessRefreshKind, RefreshKind, System};
    let sys = System::new_with_specifics(RefreshKind::nothing().with_processes(ProcessRefreshKind::nothing()));
    sys.processes().values().any(|p| p.name().eq_ignore_ascii_case("explorer.exe"))
}
