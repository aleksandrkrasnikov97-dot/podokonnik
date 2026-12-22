//! Паки значков, как в Подоконнике 5.x: значки папок, «Этот компьютер», Корзины и ярлыков программ и игр.
//! Паки (Papirus, Candy, WhiteSur, Fluent, Tela, Colloid, Kora, Numix Circle и свои — зимний, новогодний) лежат на
//! сайте: `icons/catalog.txt`, `icons/<пак>/list.txt`, `icons/<пак>/<значок>.png`. Берём только нужные значки,
//! делаем .ico и ставим:
//!  • ярлыки (.lnk и .url) на рабочем столе, в «Пуске» и на панели задач;
//!  • «Этот компьютер», Корзину, папку пользователя — `HKCU\…\Explorer\CLSID\{…}\DefaultIcon`;
//!  • Загрузки, Документы, Музыку, Изображения, Видео, Рабочий стол и папки на рабочем столе — desktop.ini;
//!  • все остальные папки — `HKLM\…\Explorer\Shell Icons` (с правами администратора, через помощник 5.x).
//! Всё, что меняем, сначала запоминаем в `%LOCALAPPDATA%\Sugrob\icons\backup.txt` — в том же виде, что 5.x:
//! «Вернуть стандартные» и удаление программы (`podokonnik-restore.exe --restore-icons`) ставят как было.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

use seelen_core::state::{PodokonnikIconSettings, PodokonnikIconState};

use super::icons_win as win;
use crate::error::{Result, ResultLogExt};
use crate::utils::constants::SEELEN_COMMON;
use crate::utils::lock_free::TracedMutex;

const SITE: &str = "https://aleksandrkrasnikov97-dot.github.io/podokonnik/icons/";
const CLS_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\CLSID\";
const NONE: &str = "\u{1}";

static SETTINGS: LazyLock<TracedMutex<PodokonnikIconSettings>> = LazyLock::new(|| TracedMutex::new(load()));
static STATUS: LazyLock<TracedMutex<(bool, i32, String)>> = LazyLock::new(|| TracedMutex::new((false, 0, String::new())));
static BUSY: LazyLock<tokio::sync::Mutex<()>> = LazyLock::new(|| tokio::sync::Mutex::new(()));

pub fn state() -> PodokonnikIconState {
    let (busy, progress, message) = STATUS.lock().clone();
    let applied = applied();
    PodokonnikIconState {
        settings: SETTINGS.lock().clone(),
        applied_name: if applied.starts_with("web-") { super::icons_web::name(&ico_dir(), &applied) } else { String::new() },
        applied,
        busy,
        progress,
        message,
    }
}

fn set_status(busy: bool, progress: i32, msg: Option<&str>) {
    let mut st = STATUS.lock();
    st.0 = busy;
    st.1 = progress;
    if let Some(m) = msg {
        st.2 = m.to_string();
    }
}

fn data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Sugrob")
}

fn ico_dir() -> PathBuf {
    data_dir().join("icons")
}

/// какой пак стоит — пишем туда же, где его держал 5.x
fn applied() -> String {
    std::fs::read_to_string(ico_dir().join("applied.txt")).unwrap_or_default().trim().to_string()
}

fn set_applied(pack: &str) {
    let _ = std::fs::create_dir_all(ico_dir());
    let _ = std::fs::write(ico_dir().join("applied.txt"), pack);
}

// ------------------------------------------------------------------ каталог и правила

struct Rule {
    id: String,
    exe: Vec<String>,
    name: Vec<String>,
    path: Vec<String>,
}

fn parse_rules(t: &str) -> Vec<Rule> {
    let mut rules = Vec::new();
    for line in t.lines() {
        let Some(rest) = line.strip_prefix("rule\t") else { continue };
        let Some((id, keys)) = rest.split_once('\t') else { continue };
        let mut r = Rule { id: id.to_string(), exe: vec![], name: vec![], path: vec![] };
        // признаки через пробел, но имена бывают из нескольких слов: «n:google chrome e:chrome»
        let k: Vec<char> = keys.chars().collect();
        let mut i = 0;
        while i < k.len() {
            let Some(c) = (i..k.len()).find(|&j| k[j] == ':') else { break };
            if c == 0 {
                break;
            }
            let kind = k[c - 1];
            let mut next = k.len();
            let mut j = c + 1;
            while j + 2 < k.len() {
                if k[j] == ' ' && matches!(k[j + 1], 'e' | 'n' | 'p') && k[j + 2] == ':' {
                    next = j;
                    break;
                }
                j += 1;
            }
            let v: String = k[c + 1..next].iter().collect::<String>().to_lowercase();
            match kind {
                'e' => r.exe.push(v),
                'n' => r.name.push(v),
                'p' => r.path.push(v),
                _ => {}
            }
            i = next + 1;
        }
        rules.push(r);
    }
    rules
}

/// ярлык → запись для пака значков Seelen (док, «Пуск», плитки, папки на рабочем столе)
fn slu_item(s: &Shortcut, ico: String) -> super::icons_slu::Item {
    super::icons_slu::Item {
        link: s.path.clone(),
        target: s.target.clone(),
        ico,
        exe: if s.exe.is_empty() { String::new() } else { format!("{}.exe", s.exe) },
        umid: None,
    }
}

/// «Microsoft.WindowsCalculator_8wekyb3d8bbwe!App» → «windowscalculator»; «MSEdge» → «msedge» —
/// для правил пака (e:…), как имя .exe у обычных программ
fn umid_exe(umid: &str) -> String {
    let family = umid.split('!').next().unwrap_or(umid);
    let name = family.split('_').next().unwrap_or(family);
    name.rsplit('.').next().unwrap_or(name).to_lowercase()
}

fn match_rule(rules: &[Rule], exe: &str, name: &str, path: &str, have: &HashSet<String>) -> Option<String> {
    rules
        .iter()
        .find(|r| {
            (r.exe.iter().any(|x| x == exe) || r.name.iter().any(|x| x == name) || r.path.iter().any(|x| path.contains(x.as_str())))
                && have.contains(&r.id)
        })
        .map(|r| r.id.clone())
}

/// список пака: значки и «base <пак>», откуда брать остальное
fn parse_list(list: &str, pack: &str, where_: &mut HashMap<String, String>, base: &mut String) {
    for line in list.lines() {
        let id = line.trim();
        if let Some(b) = id.strip_prefix("base ") {
            *base = b.to_string();
            continue;
        }
        if !id.is_empty() && !where_.contains_key(id) {
            where_.insert(id.to_string(), pack.to_string());
        }
    }
}

// ------------------------------------------------------------------ PNG → ICO (256 — PNG, 48/32/16 — BMP)

fn ico_from_rgba(img: &image::RgbaImage, out: &Path) -> bool {
    let mut blobs: Vec<(u32, Vec<u8>)> = Vec::new();
    for sz in [256u32, 48, 32, 16] {
        let small = image::imageops::resize(img, sz, sz, image::imageops::FilterType::Lanczos3);
        if sz >= 256 {
            let mut png = Vec::new();
            if image::DynamicImage::ImageRgba8(small)
                .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
                .is_ok()
            {
                blobs.push((sz, png));
            }
            continue;
        }
        // классическая картинка: BITMAPINFOHEADER, BGRA снизу вверх, маска
        let s = sz as usize;
        let mask_row = s.div_ceil(32) * 4;
        let mut b = Vec::with_capacity(40 + s * s * 4 + mask_row * s);
        let hdr = |v: &mut Vec<u8>, x: u32| v.extend_from_slice(&x.to_le_bytes());
        hdr(&mut b, 40);
        hdr(&mut b, sz);
        hdr(&mut b, sz * 2);
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&32u16.to_le_bytes());
        hdr(&mut b, 0);
        hdr(&mut b, (s * s * 4 + mask_row * s) as u32);
        for _ in 0..4 {
            hdr(&mut b, 0);
        }
        for y in (0..s).rev() {
            for x in 0..s {
                let p = small.get_pixel(x as u32, y as u32).0;
                b.extend_from_slice(&[p[2], p[1], p[0], p[3]]);
            }
        }
        for y in (0..s).rev() {
            let mut row = vec![0u8; mask_row];
            for x in 0..s {
                if small.get_pixel(x as u32, y as u32).0[3] == 0 {
                    row[x >> 3] |= 0x80 >> (x & 7);
                }
            }
            b.extend_from_slice(&row);
        }
        blobs.push((sz, b));
    }
    if blobs.is_empty() {
        return false;
    }
    let mut ico = Vec::new();
    ico.extend_from_slice(&0u16.to_le_bytes());
    ico.extend_from_slice(&1u16.to_le_bytes());
    ico.extend_from_slice(&(blobs.len() as u16).to_le_bytes());
    let mut off = 6 + 16 * blobs.len() as u32;
    for (sz, b) in &blobs {
        let d = if *sz >= 256 { 0 } else { *sz as u8 };
        ico.extend_from_slice(&[d, d, 0, 0]);
        ico.extend_from_slice(&1u16.to_le_bytes());
        ico.extend_from_slice(&32u16.to_le_bytes());
        ico.extend_from_slice(&(b.len() as u32).to_le_bytes());
        ico.extend_from_slice(&off.to_le_bytes());
        off += b.len() as u32;
    }
    for (_, b) in &blobs {
        ico.extend_from_slice(b);
    }
    let tmp = out.with_extension("tmp");
    std::fs::write(&tmp, &ico).is_ok() && std::fs::rename(&tmp, out).is_ok()
}

fn ico_from_png(png: &[u8], out: &Path) -> bool {
    match image::load_from_memory(png) {
        Ok(img) => {
            let img = image::imageops::resize(&img.to_rgba8(), 256, 256, image::imageops::FilterType::Lanczos3);
            ico_from_rgba(&img, out)
        }
        Err(_) => false,
    }
}

/// значок программы на рамке пака
fn ico_framed(tile_png: &[u8], inner: f32, offy: f32, file: &str, idx: i32, out: &Path) -> bool {
    let Some((n, app)) = win::app_icon_pixels(file, idx) else { return false };
    if n < 8 {
        return false;
    }
    let Ok(tile) = image::load_from_memory(tile_png) else { return false };
    let mut tile = image::imageops::resize(&tile.to_rgba8(), 256, 256, image::imageops::FilterType::Lanczos3);
    // BGRA премультиплированный → RGBA обычный
    let mut a = image::RgbaImage::new(n as u32, n as u32);
    for (i, p) in a.pixels_mut().enumerate() {
        let q = &app[i * 4..i * 4 + 4];
        let al = q[3] as u32;
        let un = |c: u8| if al == 0 { 0 } else { ((c as u32 * 255) / al).min(255) as u8 };
        *p = image::Rgba([un(q[2]), un(q[1]), un(q[0]), q[3]]);
    }
    let s = ((256.0 * inner) as u32).max(16);
    let filter = if (n as u32) < s { image::imageops::FilterType::CatmullRom } else { image::imageops::FilterType::Lanczos3 };
    let small = image::imageops::resize(&a, s, s, filter);
    let ox = (256 - s as i64) / 2;
    let oy = (256 - s as i64) / 2 + (offy * 256.0) as i64;
    image::imageops::overlay(&mut tile, &small, ox, oy);
    ico_from_rgba(&tile, out)
}

// ------------------------------------------------------------------ запоминаем, как было
// строки: lnk|url|reg|ini <TAB> где <TAB> что было (у reg — ключ<TAB>значение<TAB>было или \x01 — не было)

struct Backup {
    lines: Vec<String>,
}

impl Backup {
    fn load() -> Self {
        let t = std::fs::read_to_string(ico_dir().join("backup.txt")).unwrap_or_default();
        Self { lines: t.lines().filter(|l| !l.is_empty()).map(String::from).collect() }
    }
    fn save(&self) {
        let _ = std::fs::create_dir_all(ico_dir());
        let mut t = String::new();
        for l in &self.lines {
            t.push_str(l);
            t.push('\n');
        }
        // по этому списку возвращаются значки Windows — потерять его нельзя
        crate::utils::atomic_write_file(&ico_dir().join("backup.txt"), t.as_bytes()).log_error();
    }
    fn has(&self, prefix: &str) -> bool {
        self.lines.iter().any(|l| l.starts_with(prefix))
    }
    fn add(&mut self, line: String, key: &str) {
        if !self.has(key) {
            self.lines.push(line);
        }
    }
}

// ------------------------------------------------------------------ ярлыки

#[derive(Clone, Default)]
struct Shortcut {
    path: String,
    exe: String,
    name: String,
    full: String,
    /// куда ведёт ярлык (.exe)
    target: String,
    ico_file: String,
    ico_idx: i32,
    url: bool,
    steam: i64,
}

fn scan(dir: &str, out: &mut Vec<Shortcut>, depth: u32) {
    if dir.is_empty() || depth > 4 || out.len() > 3000 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() {
            if !ft.is_symlink() {
                scan(&p.to_string_lossy(), out, depth + 1);
            }
            continue;
        }
        let n = e.file_name().to_string_lossy().to_lowercase();
        let (lnk, url) = (n.ends_with(".lnk"), n.ends_with(".url"));
        if !lnk && !url {
            continue;
        }
        let ps = p.to_string_lossy().to_string();
        let mut s = Shortcut { path: ps.clone(), url, name: n[..n.len() - 4].to_string(), steam: -1, ..Default::default() };
        if url {
            s.full = win::ini_get("InternetShortcut", "URL", &ps).unwrap_or_default().to_lowercase();
            if let Some(k) = s.full.find("steam://rungameid/") {
                s.steam = s.full[k + 18..].chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(-1);
            }
            s.ico_file = win::expand_env(&win::ini_get("InternetShortcut", "IconFile", &ps).unwrap_or_default());
            s.ico_idx = win::ini_get("InternetShortcut", "IconIndex", &ps).and_then(|x| x.trim().parse().ok()).unwrap_or(0);
        } else if let Some(li) = win::read_link(&ps) {
            s.full = format!("{} {}", li.target, li.args).to_lowercase();
            s.target = li.target.clone();
            let t = li.target.to_lowercase();
            let f = t.rsplit(['\\', '/']).next().unwrap_or(&t).to_string();
            s.exe = f.strip_suffix(".exe").unwrap_or(&f).to_string();
            if li.icon.is_empty() {
                s.ico_file = li.target.clone();
                s.ico_idx = 0;
            } else {
                s.ico_file = li.icon.clone();
                s.ico_idx = li.icon_idx;
            }
            // Discord и другие: Update.exe --processStart Discord.exe
            if let Some(k) = s.full.find("--processstart ") {
                let q: String = s.full[k + 15..].chars().take_while(|c| *c != ' ' && *c != '"').collect();
                if q.len() > 4 {
                    s.exe = q[..q.len() - 4].to_string();
                }
            }
        }
        out.push(s);
    }
}

fn set_shortcut(bk: &mut Backup, s: &Shortcut, ico: &str) -> bool {
    if s.url {
        let f = win::ini_get("InternetShortcut", "IconFile", &s.path).unwrap_or_else(|| NONE.to_string());
        let ix = win::ini_get("InternetShortcut", "IconIndex", &s.path).unwrap_or_else(|| "0".into());
        if !(f.contains("\\icons\\") && f.contains("Sugrob")) {
            bk.add(format!("url\t{}\t{}\t{}", s.path, f, ix), &format!("url\t{}\t", s.path));
        }
        let attr = win::attrs(&s.path);
        let ro = attr.is_some_and(|a| a & 1 != 0);
        if ro {
            win::set_attrs(&s.path, attr.unwrap_or(0) & !1);
        }
        let ok = win::ini_set("InternetShortcut", "IconFile", Some(ico), &s.path)
            && win::ini_set("InternetShortcut", "IconIndex", Some("0"), &s.path);
        if ro {
            win::set_attrs(&s.path, attr.unwrap_or(0));
        }
        if ok {
            win::notify_item(&s.path);
        }
        return ok;
    }
    let Some(li) = win::read_link(&s.path) else { return false };
    if !li.icon.contains("\\Sugrob\\icons\\") {
        let old = if li.icon.is_empty() { NONE.to_string() } else { li.icon.clone() };
        bk.add(format!("lnk\t{}\t{}\t{}", s.path, old, li.icon_idx), &format!("lnk\t{}\t", s.path));
    }
    win::set_link_icon(&s.path, ico, 0)
}

// ------------------------------------------------------------------ реестр (HKCU) и desktop.ini

fn reg_set(bk: &mut Backup, sub: &str, name: &str, val: &str) {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, REG_EXPAND_SZ};
    let hk = RegKey::predef(HKEY_CURRENT_USER);
    let key = format!("reg\t{sub}\t{name}\t");
    let old = hk.open_subkey(sub).ok().and_then(|k| k.get_value::<String, _>(name).ok());
    match old {
        Some(o) if o.contains("\\Sugrob\\icons\\") => {}
        Some(o) => bk.add(format!("reg\t{sub}\t{name}\t{o}"), &key),
        None => bk.add(format!("reg\t{sub}\t{name}\t{NONE}"), &key),
    }
    if let Ok((k, _)) = hk.create_subkey(sub) {
        let mut bytes: Vec<u8> = val.encode_utf16().chain(std::iter::once(0)).flat_map(|c| c.to_le_bytes()).collect();
        if bytes.is_empty() {
            bytes = vec![0, 0];
        }
        let _ = k.set_raw_value(name, &winreg::RegValue { vtype: REG_EXPAND_SZ, bytes: bytes.into() });
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len() / 2).filter_map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()).collect()
}

fn set_folder(bk: &mut Backup, dir: &str, ico: &str) -> bool {
    if dir.is_empty() || win::attrs(dir).is_none() {
        return false;
    }
    let ini = format!("{dir}\\desktop.ini");
    let key = format!("ini\t{dir}\t");
    if !bk.has(&key) {
        let old = std::fs::read(&ini).ok();
        let da = win::attrs(dir).unwrap_or(0);
        bk.add(format!("ini\t{dir}\t{}\t{da}", old.map(|b| hex(&b)).unwrap_or_else(|| NONE.into())), &key);
    }
    if win::attrs(&ini).is_some() {
        win::set_attrs(&ini, 0x80); // FILE_ATTRIBUTE_NORMAL
    }
    let ok = win::ini_set(".ShellClassInfo", "IconResource", Some(&format!("{ico},0")), &ini);
    win::ini_set(".ShellClassInfo", "IconFile", Some(ico), &ini);
    win::ini_set(".ShellClassInfo", "IconIndex", Some("0"), &ini);
    win::set_attrs(&ini, 0x2 | 0x4); // скрытый + системный
    let da = win::attrs(dir).unwrap_or(0);
    if da & (0x1 | 0x4) == 0 {
        win::set_attrs(dir, da | 0x1); // без этого Проводник desktop.ini не читает
    }
    win::notify_item(dir);
    ok
}

// ------------------------------------------------------------------ обновить и вернуть

fn refresh_shell() {
    for id in [&win::FOLDERID_Desktop, &win::FOLDERID_PublicDesktop, &win::FOLDERID_Programs, &win::FOLDERID_Profile] {
        let d = win::known_folder(id);
        if !d.is_empty() {
            win::notify_dir(&d);
        }
    }
    win::notify_assoc();
    let sys = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    let mut cmd = std::process::Command::new(format!("{sys}\\System32\\ie4uinit.exe"));
    cmd.arg("-show");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let _ = cmd.spawn();
}

/// помощник 5.x рядом с программой (умеет «все папки» с правами администратора и вернуть всё при удалении)
fn hklm_set() -> bool {
    use winreg::RegKey;
    use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY};
    RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Shell Icons", KEY_READ | KEY_WOW64_64KEY)
        .ok()
        .and_then(|k| k.get_value::<String, _>("3").ok())
        .is_some_and(|v| v.contains("\\Podokonnik\\icons\\") || v.contains("\\Sugrob\\icons\\"))
}

/// одна строка резервной копии ярлыка (`lnk|url  путь  значок  номер`): поставить этот значок
fn apply_link_line(f: &[&str]) -> bool {
    match f[0] {
        "lnk" => {
            let ico = if f[2] == NONE { "" } else { f[2] };
            win::set_link_icon(f[1], ico, f[3].parse().unwrap_or(0))
        }
        "url" => {
            let attr = win::attrs(f[1]);
            let ro = attr.is_some_and(|a| a & 1 != 0);
            if ro {
                win::set_attrs(f[1], attr.unwrap_or(0) & !1);
            }
            let ok = if f[2] == NONE {
                win::ini_set("InternetShortcut", "IconFile", None, f[1])
                    && win::ini_set("InternetShortcut", "IconIndex", None, f[1])
            } else {
                win::ini_set("InternetShortcut", "IconFile", Some(f[2]), f[1])
                    && win::ini_set("InternetShortcut", "IconIndex", Some(f[3]), f[1])
            };
            if ro {
                win::set_attrs(f[1], attr.unwrap_or(0));
            }
            if ok {
                win::notify_item(f[1]);
            }
            ok
        }
        // «Все папки»: значок обычной папки для всей Windows (HKLM, нужны права администратора)
        "shellicons" => shell_icons(Some((f[1], f[2]))),
        "shellicons-reset" => shell_icons(None),
        _ => false,
    }
}

const SHELL_ICONS: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Shell Icons";
/// строка задания «вернуть обычные папки»
const RESET_LINE: &str = "shellicons-reset\t-\t-\t0";

fn shell_icons(set: Option<(&str, &str)>) -> bool {
    use winreg::RegKey;
    use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_ALL_ACCESS, KEY_WOW64_64KEY};
    let hk = RegKey::predef(HKEY_LOCAL_MACHINE);
    match set {
        Some((folder, open)) => {
            let Ok((k, _)) = hk.create_subkey_with_flags(SHELL_ICONS, KEY_ALL_ACCESS | KEY_WOW64_64KEY) else {
                return false;
            };
            k.set_value("3", &format!("{folder},0")).is_ok() && k.set_value("4", &format!("{open},0")).is_ok()
        }
        None => {
            let Ok(k) = hk.open_subkey_with_flags(SHELL_ICONS, KEY_ALL_ACCESS | KEY_WOW64_64KEY) else {
                return true; // ключа нет — и так обычные
            };
            let _ = k.delete_value("3");
            let _ = k.delete_value("4");
            true
        }
    }
}

/// ярлыки «для всех пользователей» (общий рабочий стол, общее меню «Пуск») без прав администратора не поменять:
/// одним запросом прав — сразу все. Возвращает строки, которые так и не получилось поставить.
fn admin_links(lines: &[String]) -> Vec<String> {
    if lines.is_empty() {
        return Vec::new();
    }
    let job = ico_dir().join("admin-job.txt");
    let done = ico_dir().join("admin-job.failed.txt");
    let _ = std::fs::create_dir_all(ico_dir());
    let _ = std::fs::remove_file(&done);
    if std::fs::write(&job, lines.join("\n")).is_err() {
        return lines.to_vec();
    }
    let Ok(me) = std::env::current_exe() else { return lines.to_vec() };
    log::info!("значки: {} общих ярлыков — прошу права администратора", lines.len());
    let ran = win::run_admin(&me.to_string_lossy(), &format!("--pk-icons-admin \"{}\"", job.display()));
    let failed = if ran && done.exists() {
        std::fs::read_to_string(&done).unwrap_or_default().lines().filter(|l| !l.is_empty()).map(String::from).collect()
    } else {
        lines.to_vec() // отказались или не вышло — всё как было
    };
    let _ = std::fs::remove_file(&job);
    let _ = std::fs::remove_file(&done);
    failed
}

/// `Podokonnik.exe --pk-icons-admin <файл>` — запущены с правами администратора: поставить значки общим ярлыкам
pub fn admin_main() -> Option<std::process::ExitCode> {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() != Some("--pk-icons-admin") {
        return None;
    }
    let job = PathBuf::from(args.next()?);
    win::com_init();
    let text = std::fs::read_to_string(&job).unwrap_or_default();
    let mut failed = String::new();
    for l in text.lines().filter(|l| !l.is_empty()) {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() < 4 || !apply_link_line(&f) {
            failed.push_str(l);
            failed.push('\n');
        }
    }
    let _ = std::fs::write(job.with_file_name("admin-job.failed.txt"), failed);
    Some(std::process::ExitCode::from(0))
}

/// вернуть всё как было (из backup.txt); hklm — и «все папки».
/// elevate — общие ярлыки вернуть с правами администратора сразу; иначе их строки остаются в backup.txt
/// (поставим заново или вернём при следующем разе). Возвращает (сколько вернули, сколько общих ярлыков осталось).
fn restore_all(hklm: bool, elevate: bool) -> (i32, usize) {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_WRITE, REG_EXPAND_SZ};
    let bk = Backup::load();
    let mut n = 0;
    let mut left: Vec<String> = Vec::new();
    for l in &bk.lines {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() < 4 {
            continue;
        }
        match f[0] {
            "lnk" | "url" => {
                if !Path::new(f[1]).exists() {
                    continue; // ярлык удалили — возвращать нечего
                }
                if apply_link_line(&f) {
                    n += 1;
                } else {
                    left.push(l.clone());
                }
            }
            "reg" => {
                if let Ok(k) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(f[1], KEY_WRITE) {
                    if f[3] == NONE {
                        let _ = k.delete_value(f[2]);
                    } else {
                        let bytes: Vec<u8> =
                            f[3].encode_utf16().chain(std::iter::once(0)).flat_map(|c| c.to_le_bytes()).collect();
                        let _ = k.set_raw_value(f[2], &winreg::RegValue { vtype: REG_EXPAND_SZ, bytes: bytes.into() });
                    }
                }
                n += 1;
            }
            "ini" => {
                let ini = format!("{}\\desktop.ini", f[1]);
                win::set_attrs(&ini, 0x80);
                if f[2] == NONE {
                    let _ = std::fs::remove_file(&ini);
                } else {
                    let _ = std::fs::write(&ini, unhex(f[2]));
                    win::set_attrs(&ini, 0x2 | 0x4);
                }
                if let Ok(da) = f[3].parse::<u32>()
                    && da != 0
                    && da != u32::MAX
                {
                    win::set_attrs(f[1], da);
                }
                win::notify_item(f[1]);
                n += 1;
            }
            _ => {}
        }
    }
    // «Все папки» вернуть — тем же запросом прав, что и общие ярлыки
    let reset_hklm = hklm && hklm_set();
    let mut job: Vec<String> = if elevate { left.clone() } else { Vec::new() };
    if reset_hklm {
        job.push(RESET_LINE.to_string());
    }
    if !job.is_empty() {
        let failed = admin_links(&job);
        n += (job.len() - failed.len()) as i32;
        if elevate {
            left = failed.into_iter().filter(|l| l != RESET_LINE).collect();
        }
    }
    // что не вернули — остаётся в резервной копии, ничего не теряем
    let kept = Backup { lines: left };
    if kept.lines.is_empty() {
        let _ = std::fs::remove_file(ico_dir().join("backup.txt"));
    } else {
        kept.save();
    }
    (n, kept.lines.len())
}

// ------------------------------------------------------------------ поставить пак

async fn get(client: &reqwest::Client, rel: &str) -> Option<Vec<u8>> {
    // темы с gnome-look.org разобраны у нас на диске
    if rel.starts_with("web-") {
        return std::fs::read(ico_dir().join(rel)).ok().filter(|b| !b.is_empty());
    }
    let r = client.get(format!("{SITE}{rel}")).send().await.ok()?.error_for_status().ok()?;
    let b = r.bytes().await.ok()?;
    (!b.is_empty()).then(|| b.to_vec())
}

async fn get_text(client: &reqwest::Client, rel: &str) -> Option<String> {
    get(client, rel).await.and_then(|b| String::from_utf8(b).ok())
}

pub async fn set(s: PodokonnikIconSettings) -> Result<()> {
    save(&s)?;
    *SETTINGS.lock() = s;
    apply().await
}

pub async fn restore() -> Result<()> {
    let _guard = BUSY.lock().await;
    set_status(true, 1, None);
    let n = tokio::task::spawn_blocking(|| {
        win::com_init();
        let n = restore_all(true, true);
        refresh_shell();
        n
    })
    .await
    .unwrap_or((0, 0));
    let (n, left) = n;
    super::icons_slu::remove().await.log_error();
    set_applied("");
    {
        let mut s = SETTINGS.lock().clone();
        s.pack.clear();
        save(&s).log_error();
        *SETTINGS.lock() = s;
    }
    log::info!("значки: вернули стандартные ({n}), не вышло {left}");
    set_status(false, 0, Some(&if left > 0 { format!("restored|admin{left}") } else { "restored".into() }));
    Ok(())
}

pub fn restart_explorer() -> Result<()> {
    super::xstyle::own_restart();
    let mut kill = std::process::Command::new("taskkill");
    kill.args(["/f", "/im", "explorer.exe"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        kill.creation_flags(0x0800_0000);
    }
    let _ = kill.status();
    std::thread::sleep(Duration::from_millis(800));
    let sys = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    std::process::Command::new(format!("{sys}\\explorer.exe")).spawn()?;
    Ok(())
}

async fn apply() -> Result<()> {
    let _guard = BUSY.lock().await;
    let opt = SETTINGS.lock().clone();
    let pack = opt.pack.clone();
    set_status(true, 1, Some(""));
    let r = apply_inner(&opt).await;
    let msg = match &r {
        Ok(a) => {
            let mut m = if pack.is_empty() { "restored".to_string() } else { format!("done:{}", a.changed) };
            if a.admin_left > 0 {
                m.push_str(&format!("|admin{}", a.admin_left));
            }
            if a.taskbar {
                m.push_str("|taskbar");
            }
            m
        }
        Err(e) => format!("error:{e}"),
    };
    set_status(false, 0, Some(&msg));
    r.map(|_| ())
}

struct ApplyResult {
    changed: i32,
    /// общие ярлыки, которые так и не поменялись (не дали прав администратора)
    admin_left: usize,
    /// поменялись ярлыки на панели задач — она обновит их после перезапуска Проводника
    taskbar: bool,
}

async fn apply_inner(opt: &PodokonnikIconSettings) -> Result<ApplyResult> {
    apply_inner_mode(opt, false).await
}

/// 6.1.4: пересобрать только пак значков для дока, «Пуска», плиток и папок (ярлыки Windows не трогаем,
/// прав администратора не просим). Нужен после обновления: в пак добавились приложения из Store (по umid)
/// и программы вроде Discord (по настоящему .exe) — у тех, кто поставил значки раньше, их там не было.
pub async fn refresh_dock_pack() -> Result<()> {
    let opt = SETTINGS.lock().clone();
    if opt.pack.is_empty() || applied().is_empty() {
        return Ok(());
    }
    let _guard = BUSY.lock().await;
    let r = apply_inner_mode(&opt, true).await.map(|_| ());
    // пересборка шла молча — во вкладке «Значки» не должно остаться «идёт установка»
    set_status(false, 0, None);
    r
}

async fn apply_inner_mode(opt: &PodokonnikIconSettings, slu_only: bool) -> Result<ApplyResult> {
    let pack = opt.pack.clone();
    // сначала вернуть всё как было (другой пак или стандартные)
    let all = opt.all;
    // «стандартные» — общие ярлыки возвращаем сразу (с правами); при смене пака — одним запросом вместе с новыми
    let only_restore = pack.is_empty();
    let left = if slu_only {
        0
    } else {
        tokio::task::spawn_blocking(move || {
            win::com_init();
            restore_all(pack.is_empty() || !all, only_restore).1
        })
        .await
        .unwrap_or(0)
    };
    if opt.pack.is_empty() {
        set_applied("");
        super::icons_slu::remove().await.log_error();
        tokio::task::spawn_blocking(|| {
            win::com_init();
            refresh_shell();
        })
        .await
        .ok();
        return Ok(ApplyResult { changed: 0, admin_left: left, taskbar: false });
    }
    let pack = opt.pack.clone();
    let client = reqwest::Client::builder()
        .user_agent("Podokonnik/6 (https://aleksandrkrasnikov97-dot.github.io/podokonnik/)")
        .timeout(Duration::from_secs(30))
        .build()?;
    let cat = get_text(&client, "catalog.txt").await.ok_or("no_catalog")?;
    let rules = parse_rules(&cat);
    if rules.is_empty() {
        return Err("no_catalog".into());
    }
    if pack.starts_with("web-") {
        let lang = crate::state::FULL_STATE.load().settings.language.clone();
        let en = !(lang.is_empty() || lang.starts_with("ru"));
        super::icons_web::prepare(
            &pack,
            &cat,
            &ico_dir(),
            en,
            &|p| set_status(true, (p * 6 / 10).clamp(1, 60), None),
            ico_from_png,
            ico_from_rgba,
        )
        .await?;
    }
    let list = get_text(&client, &format!("{pack}/list.txt")).await.ok_or("no_pack")?;
    let mut where_: HashMap<String, String> = HashMap::new();
    let mut base = String::new();
    parse_list(&list, &pack, &mut where_, &mut base);
    if pack.starts_with("web-") {
        // рамка для остальных программ — светлая, как у Fluent (как в 5.x)
        where_.insert("tile".into(), "fluent".into());
    }
    if !base.is_empty()
        && let Some(bl) = get_text(&client, &format!("{base}/list.txt")).await
    {
        let mut b2 = String::new();
        parse_list(&bl, &base, &mut where_, &mut b2);
    }
    let have: HashSet<String> = where_.keys().cloned().collect();
    let ico_path = {
        let where_ = where_.clone();
        let pack = pack.clone();
        move |id: &str| -> PathBuf {
            let src = where_.get(id).cloned().unwrap_or_else(|| pack.clone());
            ico_dir().join(src).join(format!("{id}-2.ico")) // -2: маленькие размеры BMP (как в 5.x)
        }
    };

    // ярлыки и папки
    let (apps, folders_on) = (opt.apps, opt.folders);
    let (jobs, frames, folders, uwp) = {
        let rules_ids: Vec<(String, Vec<String>, Vec<String>, Vec<String>)> =
            rules.iter().map(|r| (r.id.clone(), r.exe.clone(), r.name.clone(), r.path.clone())).collect();
        let have2 = have.clone();
        let frame = opt.frame;
        tokio::task::spawn_blocking(move || {
            win::com_init();
            let rules: Vec<Rule> = rules_ids.into_iter().map(|(id, exe, name, path)| Rule { id, exe, name, path }).collect();
            let mut jobs: Vec<(Shortcut, String)> = Vec::new();
            let mut frames: Vec<Shortcut> = Vec::new();
            if apps {
                let mut sc = Vec::new();
                scan(&win::known_folder(&win::FOLDERID_Desktop), &mut sc, 1);
                scan(&win::known_folder(&win::FOLDERID_PublicDesktop), &mut sc, 1);
                scan(&win::known_folder(&win::FOLDERID_Programs), &mut sc, 0);
                scan(&win::known_folder(&win::FOLDERID_CommonPrograms), &mut sc, 0);
                // «Загрузки»: ярлыки в самой папке и на уровень глубже
                scan(&win::known_folder(&win::FOLDERID_Downloads), &mut sc, 3);
                let roam = win::known_folder(&win::FOLDERID_RoamingAppData);
                let ql = format!("{roam}\\Microsoft\\Internet Explorer\\Quick Launch");
                // панель задач: закреплённые и те, что Windows закрепила сама
                scan(&format!("{ql}\\User Pinned\\TaskBar"), &mut sc, 1);
                scan(&format!("{ql}\\User Pinned\\ImplicitAppShortcuts"), &mut sc, 1);
                // один ярлык может попасться дважды (рабочий стол — и он же в «Загрузках»)
                let mut seen = HashSet::new();
                sc.retain(|s| seen.insert(s.path.to_lowercase()));
                for s in sc {
                    let mut id = None;
                    if s.steam > 0 && have2.contains(&format!("steam_{}", s.steam)) {
                        id = Some(format!("steam_{}", s.steam));
                    }
                    if id.is_none() {
                        id = match_rule(&rules, &s.exe, &s.name, &s.full, &have2);
                    }
                    match id {
                        Some(id) => jobs.push((s, id)),
                        None if frame && have2.contains("tile") && !s.ico_file.is_empty() => frames.push(s),
                        None => {}
                    }
                }
                log::info!("значки: ярлыков {}, из пака {}, в рамке {}", jobs.len() + frames.len(), jobs.len(), frames.len());
            }
            // 6.1.4: приложения из Microsoft Store и с AppUserModelID («Калькулятор», «Проводник», «Параметры», Edge…).
            // У них нет ярлыка, который можно поменять, — Windows их значки не меняет, но в «Пуске», плитках, доке и
            // папках Подоконника их ищут по umid: даём им значки того же пака, что у ярлыков.
            let mut uwp: Vec<(String, String)> = Vec::new();
            if apps {
                let done: HashSet<String> = jobs.iter().map(|(s, _)| s.path.to_lowercase()).collect();
                let mut seen_umid = HashSet::new();
                for it in crate::system_modules::start::StartMenuManager::instance().get_all() {
                    let Some(umid) = it.umid.clone().filter(|u| !u.is_empty()) else { continue };
                    if done.contains(&it.path.to_string_lossy().to_lowercase()) || !seen_umid.insert(umid.to_lowercase()) {
                        continue;
                    }
                    let name = it.display_name.trim().to_lowercase();
                    let exe = umid_exe(&umid);
                    if let Some(id) = match_rule(&rules, &exe, &name, "", &have2) {
                        uwp.push((umid, id));
                    }
                }
                log::info!("значки: приложений по umid {}", uwp.len());
            }
            let mut folders: Vec<(String, String)> = Vec::new();
            if folders_on {
                for (id, ico) in [
                    (&win::FOLDERID_Downloads, "folder-download"),
                    (&win::FOLDERID_Documents, "folder-documents"),
                    (&win::FOLDERID_Music, "folder-music"),
                    (&win::FOLDERID_Pictures, "folder-pictures"),
                    (&win::FOLDERID_Videos, "folder-videos"),
                    (&win::FOLDERID_Desktop, "folder-desktop"),
                ] {
                    folders.push((win::known_folder(id), ico.to_string()));
                }
                // обычные папки на рабочем столе, в «Загрузках», «Документах», «Изображениях» (там «Снимки экрана»),
                // «Видео» и «Музыке» — каждой свой desktop.ini. Папки OneDrive не трогаем: он унёс бы desktop.ini в облако
                let bk = Backup::load();
                for desk in [
                    win::known_folder(&win::FOLDERID_Desktop),
                    win::known_folder(&win::FOLDERID_Downloads),
                    win::known_folder(&win::FOLDERID_Documents),
                    win::known_folder(&win::FOLDERID_Pictures),
                    win::known_folder(&win::FOLDERID_Videos),
                    win::known_folder(&win::FOLDERID_Music),
                ] {
                if desk.is_empty() || desk.to_lowercase().contains("\\onedrive") {
                    continue;
                }
                let Ok(rd) = std::fs::read_dir(&desk) else { continue };
                {
                    for e in rd.flatten().take(400) {
                        let Ok(ft) = e.file_type() else { continue };
                        if !ft.is_dir() || ft.is_symlink() {
                            continue;
                        }
                        let p = e.path().to_string_lossy().to_string();
                        if win::attrs(&p).is_some_and(|a| a & 0x2 != 0) {
                            continue;
                        }
                        if Path::new(&format!("{p}\\desktop.ini")).exists() && !bk.has(&format!("ini\t{p}\t")) {
                            continue; // у папки уже свой значок — не трогаем
                        }
                        folders.push((p, "folder".into()));
                        if folders.len() > 606 {
                            break;
                        }
                    }
                }
                }
            }
            (jobs, frames, folders, uwp)
        })
        .await
        .map_err(|e| e.to_string())?
    };

    // 1) нужные значки пака — скачать (что уже есть на диске — не качаем)
    let mut need: Vec<String> = Vec::new();
    {
        let mut seen = HashSet::new();
        let mut want = |id: &str| {
            if have.contains(id) && seen.insert(id.to_string()) {
                need.push(id.to_string());
            }
        };
        for (_, id) in &jobs {
            want(id);
        }
        for (_, id) in &uwp {
            want(id);
        }
        for (_, id) in &folders {
            want(id);
        }
        if opt.folders {
            for x in ["folder-desktop", "folder-documents", "folder-download", "folder-music", "folder-pictures", "folder-videos"] {
                want(x);
            }
        }
        if opt.system {
            for x in ["computer", "user-home", "trash", "trash-full"] {
                want(x);
            }
        }
        if opt.all {
            want("folder");
            want("folder-open");
        }
    }
    let total = need.len() + frames.len() + 1;
    let mut done = 0usize;
    for w in where_.values().collect::<HashSet<_>>() {
        let _ = std::fs::create_dir_all(ico_dir().join(w));
    }
    let _ = std::fs::create_dir_all(ico_dir().join(&pack));
    for chunk in need.chunks(8) {
        let mut set = tokio::task::JoinSet::new();
        for id in chunk {
            let p = ico_path(id);
            if p.exists() {
                continue;
            }
            let src = where_.get(id).cloned().unwrap_or_else(|| pack.clone());
            let client = client.clone();
            let id = id.clone();
            set.spawn(async move {
                if let Some(png) = get(&client, &format!("{src}/{id}.png")).await {
                    tokio::task::spawn_blocking(move || ico_from_png(&png, &p)).await.ok();
                }
            });
        }
        while set.join_next().await.is_some() {}
        done += chunk.len();
        set_status(true, (done * 100 / total).clamp(1, 99) as i32, None);
    }

    // 2) программы без значка — их значок в рамке пака
    let tsrc = where_.get("tile").cloned().unwrap_or_else(|| pack.clone());
    let mut framed: Vec<(Shortcut, PathBuf)> = Vec::new();
    if opt.frame && have.contains("tile") && !frames.is_empty() {
        let tile = get(&client, &format!("{tsrc}/tile.png")).await;
        let style = get_text(&client, &format!("{tsrc}/style.txt")).await.unwrap_or_default();
        let num = |k: &str, d: f32| {
            style.find(k).and_then(|a| style[a + k.len()..].split_whitespace().next()?.parse().ok()).unwrap_or(d)
        };
        let (inner, offy) = (num("inner ", 0.58), num("offy ", 0.0));
        if let Some(tile) = tile {
            let tdir = ico_dir().join(&tsrc);
            let frames2 = frames.clone();
            framed = tokio::task::spawn_blocking(move || {
                win::com_init();
                let mut out = Vec::new();
                for s in frames2 {
                    let mut h: u32 = 2166136261;
                    for c in format!("{}|{}", s.ico_file.to_lowercase(), s.ico_idx).encode_utf16() {
                        h ^= c as u32;
                        h = h.wrapping_mul(16777619);
                    }
                    let p = tdir.join(format!("app-{h:08x}-2.ico"));
                    if p.exists() || ico_framed(&tile, inner, offy, &s.ico_file, s.ico_idx, &p) {
                        out.push((s, p));
                    }
                }
                out
            })
            .await
            .unwrap_or_default();
        }
    }
    set_status(true, 95, None);

    // 3а) только пак для дока и «Пуска» — ярлыки, папки и реестр не трогаем
    if slu_only {
        let mut slu: Vec<super::icons_slu::Item> = Vec::new();
        for (s, id) in &jobs {
            let p = ico_path(id);
            if have.contains(id) && p.exists() {
                slu.push(slu_item(s, p.to_string_lossy().to_string()));
            }
        }
        for (s, p) in &framed {
            slu.push(slu_item(s, p.to_string_lossy().to_string()));
        }
        for (umid, id) in &uwp {
            let p = ico_path(id);
            if have.contains(id) && p.exists() {
                slu.push(super::icons_slu::Item {
                    link: String::new(),
                    target: String::new(),
                    ico: p.to_string_lossy().to_string(),
                    exe: String::new(),
                    umid: Some(umid.clone()),
                });
            }
        }
        let n = slu.len();
        super::icons_slu::apply(slu).await?;
        log::info!("значки: пак для дока и «Пуска» пересобран — {n}");
        return Ok(ApplyResult { changed: 0, admin_left: 0, taskbar: false });
    }

    // 3) поставить: ярлыки, папки, реестр
    let opt2 = opt.clone();
    let have2 = have.clone();
    let changed = tokio::task::spawn_blocking(move || {
        win::com_init();
        let mut bk = Backup::load();
        // после «вернуть» в копии остались только общие ярлыки, которые без прав вернуть не вышло
        let pending_restore: Vec<String> = bk.lines.iter().filter(|l| l.starts_with("lnk\t") || l.starts_with("url\t")).cloned().collect();
        let mut changed = 0;
        // не поменялись без прав администратора: (строка задания, путь)
        let mut admin: Vec<String> = Vec::new();
        let mut touched: HashSet<String> = HashSet::new();
        let mut taskbar = false;
        // те же значки — для дока и «Пуска» Seelen
        let mut slu: Vec<super::icons_slu::Item> = Vec::new();
        let mut put = |bk: &mut Backup, s: &Shortcut, ico: &str, admin: &mut Vec<String>, changed: &mut i32| {
            touched.insert(s.path.to_lowercase());
            if set_shortcut(bk, s, ico) {
                *changed += 1;
                if s.path.contains("\\User Pinned\\") {
                    taskbar = true;
                }
            } else if Path::new(&s.path).exists() {
                admin.push(format!("{}\t{}\t{}\t0", if s.url { "url" } else { "lnk" }, s.path, ico));
            }
        };
        let ico = |id: &str| -> Option<String> {
            if !have2.contains(id) {
                return None;
            }
            let p = ico_path(id);
            p.exists().then(|| p.to_string_lossy().to_string())
        };
        for (s, id) in &jobs {
            if let Some(p) = ico(id) {
                put(&mut bk, s, &p, &mut admin, &mut changed);
                slu.push(slu_item(s, p));
            }
        }
        for (umid, id) in &uwp {
            if let Some(p) = ico(id) {
                slu.push(super::icons_slu::Item {
                    link: String::new(),
                    target: String::new(),
                    ico: p,
                    exe: String::new(),
                    umid: Some(umid.clone()),
                });
            }
        }
        for (s, p) in &framed {
            let p = p.to_string_lossy().to_string();
            put(&mut bk, s, &p, &mut admin, &mut changed);
            slu.push(slu_item(s, p));
        }
        drop(put);
        // общие ярлыки, которые этот пак не трогает, — вернуть как было (тем же запросом прав)
        let mut restoring: HashSet<String> = HashSet::new();
        for l in &pending_restore {
            let path = l.split('\t').nth(1).unwrap_or_default().to_lowercase();
            if !touched.contains(&path) {
                admin.push(l.clone());
                restoring.insert(l.clone());
            }
        }
        // «Все папки» — в том же запросе прав администратора
        let mut shell_line = None;
        if opt2.all
            && let Some(f) = ico("folder")
        {
            let fo = ico("folder-open").unwrap_or_else(|| f.clone());
            let l = format!("shellicons\t{f}\t{fo}\t0");
            admin.push(l.clone());
            shell_line = Some(l);
        }
        let mut admin_failed = false;
        let admin_left = if admin.is_empty() {
            0
        } else {
            let failed: HashSet<String> = admin_links(&admin).into_iter().collect();
            changed += (admin.len() - failed.len()) as i32;
            // вернули — из копии долой; не вернули — строка остаётся, вернём в другой раз
            bk.lines.retain(|l| !restoring.contains(l) || failed.contains(l));
            if let Some(l) = &shell_line
                && failed.contains(l)
            {
                admin_failed = true;
            }
            failed.len() - usize::from(admin_failed)
        };
        for (dir, id) in &folders {
            if let Some(p) = ico(id)
                && set_folder(&mut bk, dir, &p)
            {
                changed += 1;
            }
        }
        if opt2.folders {
            // те же папки в «Этом компьютере» и слева в Проводнике — свои CLSID
            for (clsid, id) in [
                ("{B4BFCC3A-DB2C-424C-B029-7FE99A87C641}", "folder-desktop"),
                ("{d3162b92-9365-467a-956b-92703aca08af}", "folder-documents"),
                ("{A8CDFF1C-4878-43be-B5FD-F8091C1C60D0}", "folder-documents"),
                ("{088e3905-0323-4b02-9826-5d99428e115f}", "folder-download"),
                ("{374DE290-123F-4565-9164-39C4925E467B}", "folder-download"),
                ("{3dfdf296-dbec-4fb4-81d1-6a3438bcf4de}", "folder-music"),
                ("{1CF1260C-4DD0-4ebb-811F-33C572699FDE}", "folder-music"),
                ("{24ad3ad4-a569-4530-98e1-ab02f9417aa8}", "folder-pictures"),
                ("{3ADD1653-EB32-4cb0-BBD7-DFA0ABB5ACCA}", "folder-pictures"),
                ("{f86fa3ab-70d2-4fc7-9c99-fcbf05467f3a}", "folder-videos"),
                ("{A0953C92-50DC-43bf-BE83-3742FED03C9C}", "folder-videos"),
            ] {
                if let Some(p) = ico(id) {
                    reg_set(&mut bk, &format!(r"Software\Classes\CLSID\{clsid}\DefaultIcon"), "", &format!("{p},0"));
                }
            }
        }
        if opt2.system {
            for (clsid, id, val) in [
                ("{20D04FE0-3AEA-1069-A2D8-08002B30309D}", "computer", ""),
                ("{59031a47-3f72-44a7-89c5-5595fe6b30ee}", "user-home", ""),
                ("{645FF040-5081-101B-9F08-00AA002F954E}", "trash", "empty"),
                ("{645FF040-5081-101B-9F08-00AA002F954E}", "trash-full", "full"),
                ("{645FF040-5081-101B-9F08-00AA002F954E}", "trash", ""),
            ] {
                if let Some(p) = ico(id) {
                    reg_set(&mut bk, &format!("{CLS_KEY}{clsid}\\DefaultIcon"), val, &format!("{p},0"));
                    changed += 1;
                }
            }
        }
        bk.save();
        refresh_shell();
        (changed, admin_failed, admin_left, taskbar, slu)
    })
    .await
    .map_err(|e| e.to_string())?;
    let (c0, c1, c2, c3, slu) = changed;
    let changed = (c0, c1, c2, c3);
    let slu_n = slu.len();
    if let Err(e) = super::icons_slu::apply(slu).await {
        log::error!("значки: пак для дока не вышел: {e}");
    }
    log::info!("значки: в доке и «Пуске» Seelen — {slu_n}");
    set_applied(&opt.pack);
    log::info!("значки: пак {} — поставлено {}, без прав не вышло {}", opt.pack, changed.0, changed.2);
    if changed.1 {
        return Err("no_admin".into());
    }
    Ok(ApplyResult { changed: changed.0, admin_left: changed.2, taskbar: changed.3 })
}

fn path() -> PathBuf {
    SEELEN_COMMON.app_data_dir().join("podokonnik").join("icons.json")
}

fn load() -> PodokonnikIconSettings {
    if let Some(s) = std::fs::read_to_string(path()).ok().and_then(|t| serde_json::from_str(&t).ok()) {
        return s;
    }
    let s = PodokonnikIconSettings { pack: applied(), ..Default::default() };
    save(&s).log_error();
    s
}

fn save(s: &PodokonnikIconSettings) -> Result<()> {
    let p = path();
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir)?;
    }
    crate::utils::atomic_write_file(&p, serde_json::to_string_pretty(s)?.as_bytes())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_with_multiword_names() {
        let r = parse_rules("rule\tchrome\te:chrome n:google chrome\nrule\tsteam\tp:steam.exe e:steam\n");
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].exe, vec!["chrome"]);
        assert_eq!(r[0].name, vec!["google chrome"]);
        assert_eq!(r[1].path, vec!["steam.exe"]);
        let have: HashSet<String> = ["chrome".to_string()].into();
        assert_eq!(match_rule(&r, "x", "google chrome", "", &have), Some("chrome".into()));
        assert_eq!(match_rule(&r, "steam", "", "", &have), None);
    }

    #[test]
    fn hex_roundtrip() {
        let b = b"[.ShellClassInfo]\r\nIconResource=x,0\r\n";
        assert_eq!(unhex(&hex(b)), b.to_vec());
    }
}
