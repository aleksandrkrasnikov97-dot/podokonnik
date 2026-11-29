//! Windows-часть значков: ярлыки (IShellLinkW), ini-файлы (.url, desktop.ini), папки Windows,
//! значок программы из файла, уведомления Проводнику, запуск с правами администратора.

use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::Graphics::Gdi::{
    BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, GetObjectW, HGDIOBJ,
    ReleaseDC,
};
use windows::Win32::Storage::FileSystem::{FILE_FLAGS_AND_ATTRIBUTES, GetFileAttributesW, SetFileAttributesW};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, IPersistFile,
    STGM_READ, STGM_READWRITE,
};
use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
use windows::Win32::System::WindowsProgramming::{GetPrivateProfileStringW, WritePrivateProfileStringW};
use windows::Win32::UI::Shell::{
    IShellLinkW, KF_FLAG_DEFAULT, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHCNE_ASSOCCHANGED, SHCNE_UPDATEDIR,
    SHCNE_UPDATEITEM, SHCNF_FLUSH, SHCNF_FLUSHNOWAIT, SHCNF_IDLIST, SHCNF_PATHW, SHChangeNotify, SHDefExtractIconW,
    SHELLEXECUTEINFOW, SHGetKnownFolderPath, ShellExecuteExW, ShellLink,
};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO, SW_HIDE};
use windows::core::{GUID, HSTRING, PCWSTR, w};

pub use windows::Win32::UI::Shell::{
    FOLDERID_CommonPrograms, FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music,
    FOLDERID_Pictures, FOLDERID_Profile, FOLDERID_Programs, FOLDERID_PublicDesktop, FOLDERID_RoamingAppData,
    FOLDERID_Videos,
};

pub fn com_init() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
}

pub fn known_folder(id: &GUID) -> String {
    unsafe {
        match SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None) {
            Ok(p) => {
                let s = p.to_string().unwrap_or_default();
                CoTaskMemFree(Some(p.0 as *const _));
                s
            }
            Err(_) => String::new(),
        }
    }
}

fn from_buf(b: &[u16]) -> String {
    let n = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf16_lossy(&b[..n])
}

pub fn expand_env(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(a) = rest.find('%') {
        out.push_str(&rest[..a]);
        let after = &rest[a + 1..];
        match after.find('%') {
            Some(b) => {
                let name = &after[..b];
                match std::env::var(name) {
                    Ok(v) if !name.is_empty() => out.push_str(&v),
                    _ => {
                        out.push('%');
                        out.push_str(name);
                        out.push('%');
                    }
                }
                rest = &after[b + 1..];
            }
            None => {
                out.push('%');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// ярлык .lnk: цель (с раскрытыми %переменными%), аргументы, где значок
pub struct LinkInfo {
    pub target: String,
    pub args: String,
    pub icon: String,
    pub icon_idx: i32,
}

fn link(path: &str, mode_rw: bool) -> Option<(IShellLinkW, IPersistFile)> {
    unsafe {
        let sl: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let pf: IPersistFile = windows::core::Interface::cast(&sl).ok()?;
        pf.Load(&HSTRING::from(path), if mode_rw { STGM_READWRITE } else { STGM_READ }).ok()?;
        Some((sl, pf))
    }
}

pub fn read_link(path: &str) -> Option<LinkInfo> {
    let (sl, _pf) = link(path, false)?;
    unsafe {
        let mut tgt = [0u16; 1024];
        let _ = sl.GetPath(&mut tgt, std::ptr::null_mut(), 0x4 /* SLGP_RAWPATH */);
        let mut args = [0u16; 1024];
        let _ = sl.GetArguments(&mut args);
        let mut ic = [0u16; 1024];
        let mut idx = 0i32;
        let _ = sl.GetIconLocation(&mut ic, &mut idx);
        Some(LinkInfo {
            target: expand_env(&from_buf(&tgt)),
            args: from_buf(&args),
            icon: expand_env(&from_buf(&ic)),
            icon_idx: idx,
        })
    }
}

/// поставить значок ярлыку; путь пустой — значок по умолчанию
pub fn set_link_icon(path: &str, ico: &str, idx: i32) -> bool {
    let Some((sl, pf)) = link(path, true) else { return false };
    unsafe {
        let ok = sl.SetIconLocation(&HSTRING::from(ico), idx).is_ok() && pf.Save(&HSTRING::from(path), true).is_ok();
        if ok {
            notify_item(path);
        }
        ok
    }
}

/// значение из ini-файла (None — нет такого)
pub fn ini_get(section: &str, key: &str, file: &str) -> Option<String> {
    let mut buf = vec![0u16; 4096];
    unsafe {
        let n = GetPrivateProfileStringW(
            &HSTRING::from(section),
            &HSTRING::from(key),
            w!("\u{1}"),
            Some(&mut buf),
            &HSTRING::from(file),
        ) as usize;
        let s = String::from_utf16_lossy(&buf[..n.min(buf.len())]);
        (s != "\u{1}").then_some(s)
    }
}

/// записать (None — удалить ключ) и сбросить кэш ini Windows
pub fn ini_set(section: &str, key: &str, value: Option<&str>, file: &str) -> bool {
    unsafe {
        let f = HSTRING::from(file);
        let ok = match value {
            Some(v) => WritePrivateProfileStringW(&HSTRING::from(section), &HSTRING::from(key), &HSTRING::from(v), &f),
            None => WritePrivateProfileStringW(&HSTRING::from(section), &HSTRING::from(key), PCWSTR::null(), &f),
        }
        .is_ok();
        let _ = WritePrivateProfileStringW(PCWSTR::null(), PCWSTR::null(), PCWSTR::null(), &f);
        ok
    }
}

pub fn attrs(path: &str) -> Option<u32> {
    let a = unsafe { GetFileAttributesW(&HSTRING::from(path)) };
    (a != u32::MAX).then_some(a)
}

pub fn set_attrs(path: &str, a: u32) {
    unsafe {
        let _ = SetFileAttributesW(&HSTRING::from(path), FILE_FLAGS_AND_ATTRIBUTES(a));
    }
}

pub fn notify_item(path: &str) {
    let p = HSTRING::from(path);
    unsafe { SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_PATHW, Some(p.as_ptr() as *const _), None) };
}

pub fn notify_dir(path: &str) {
    let p = HSTRING::from(path);
    unsafe { SHChangeNotify(SHCNE_UPDATEDIR, SHCNF_PATHW | SHCNF_FLUSHNOWAIT, Some(p.as_ptr() as *const _), None) };
}

pub fn notify_assoc() {
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST | SHCNF_FLUSH, None, None) };
}

/// значок программы (BGRA, премультиплированный, n×n): из файла значка ярлыка или из самой программы
pub fn app_icon_pixels(file: &str, idx: i32) -> Option<(i32, Vec<u8>)> {
    unsafe {
        let mut hi = HICON::default();
        if SHDefExtractIconW(&HSTRING::from(file), idx, 0, Some(&mut hi), None, 256).is_err() || hi.is_invalid() {
            return None;
        }
        let mut ii = ICONINFO::default();
        let mut out = None;
        if GetIconInfo(hi, &mut ii).is_ok() && !ii.hbmColor.is_invalid() {
            let mut bm = BITMAP::default();
            GetObjectW(HGDIOBJ(ii.hbmColor.0), std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut _));
            let n = bm.bmWidth;
            if n > 0 && bm.bmHeight == n {
                let mut bi = BITMAPINFO::default();
                bi.bmiHeader = BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: n,
                    biHeight: -n,
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                };
                let mut px = vec![0u8; (n * n * 4) as usize];
                let dc = GetDC(None);
                let ok = GetDIBits(dc, ii.hbmColor, 0, n as u32, Some(px.as_mut_ptr() as *mut _), &mut bi, DIB_RGB_COLORS) != 0;
                let any_a = px.chunks(4).any(|p| p[3] != 0);
                if ok && !any_a && !ii.hbmMask.is_invalid() {
                    // старый значок без альфы — прозрачность из маски
                    let mut mk = vec![0u8; (n * n * 4) as usize];
                    if GetDIBits(dc, ii.hbmMask, 0, n as u32, Some(mk.as_mut_ptr() as *mut _), &mut bi, DIB_RGB_COLORS) != 0 {
                        for i in 0..(n * n) as usize {
                            px[i * 4 + 3] = if mk[i * 4] != 0 { 0 } else { 255 };
                        }
                    }
                }
                ReleaseDC(None, dc);
                if ok {
                    for i in 0..(n * n) as usize {
                        let a = px[i * 4 + 3] as u32;
                        for c in 0..3 {
                            px[i * 4 + c] = (px[i * 4 + c] as u32 * a / 255) as u8;
                        }
                    }
                    out = Some((n, px));
                }
            }
        }
        if !ii.hbmColor.is_invalid() {
            let _ = DeleteObject(HGDIOBJ(ii.hbmColor.0));
        }
        if !ii.hbmMask.is_invalid() {
            let _ = DeleteObject(HGDIOBJ(ii.hbmMask.0));
        }
        let _ = DestroyIcon(hi);
        out
    }
}

/// запустить программу с правами администратора и дождаться (true — код 0)
pub fn run_admin(exe: &str, params: &str) -> bool {
    unsafe {
        let file = HSTRING::from(exe);
        let par = HSTRING::from(params);
        let mut ei = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
            lpVerb: w!("runas"),
            lpFile: PCWSTR(file.as_ptr()),
            lpParameters: PCWSTR(par.as_ptr()),
            nShow: SW_HIDE.0,
            hwnd: HWND::default(),
            ..Default::default()
        };
        if ShellExecuteExW(&mut ei).is_err() || ei.hProcess.is_invalid() {
            return false;
        }
        let h: HANDLE = ei.hProcess;
        WaitForSingleObject(h, 60000);
        let mut code = 1u32;
        let _ = GetExitCodeProcess(h, &mut code);
        let _ = windows::Win32::Foundation::CloseHandle(h);
        code == 0
    }
}
