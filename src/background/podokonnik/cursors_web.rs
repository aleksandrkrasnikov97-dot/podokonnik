//! Наборы курсоров сообщества с rw-designer.com (как в 5.x, cursorsweb.h): каталог из github.com/rohzzn/cursors,
//! 11 тысяч наборов. Выбранный набор: открываем его страницу, берём ссылку на .zip и роли курсоров, которые сайт
//! подписал, распаковываем, раскладываем по ролям Windows (install.inf → подписи сайта → имена файлов) и кладём в
//! `%LOCALAPPDATA%\Sugrob\cursors\web-<slug>` с описанием `roles.txt` — так же, как 5.x, поэтому уже скачанные
//! в 5.x наборы подхватываются.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::error::Result;

/// роли Windows в порядке реестра (как ROLES в cursors.rs)
pub const ROLES: [&str; 17] = [
    "Arrow", "Help", "AppStarting", "Wait", "Crosshair", "IBeam", "NWPen", "No", "SizeNS", "SizeWE", "SizeNWSE",
    "SizeNESW", "SizeAll", "UpArrow", "Hand", "Pin", "Person",
];
const CR_ARROW: usize = 0;
const CR_HELP: usize = 1;
const CR_APPSTARTING: usize = 2;
const CR_WAIT: usize = 3;
const CR_CROSS: usize = 4;
const CR_IBEAM: usize = 5;
const CR_NWPEN: usize = 6;
const CR_NO: usize = 7;
const CR_SIZENS: usize = 8;
const CR_SIZEWE: usize = 9;
const CR_SIZENWSE: usize = 10;
const CR_SIZENESW: usize = 11;
const CR_SIZEALL: usize = 12;
const CR_UPARROW: usize = 13;
const CR_HAND: usize = 14;
const CR_PIN: usize = 15;
const CR_PERSON: usize = 16;

/// классы ролей на странице набора, в порядке ролей реестра
const WEB_ROLE_CLASSES: [&str; 15] = [
    "curarrow", "curhelp", "curwork", "curbusy", "curprec", "curtext", "curpen", "curunav", "curvert", "curhorz",
    "curnwse", "curnesw", "curmove", "curalt", "curlink",
];

pub fn slug_ok(s: &str) -> bool {
    !s.is_empty() && s.len() <= 120 && s.bytes().all(|c| c.is_ascii_alphanumeric() || b"_.~-".contains(&c))
}

// ---------------------------------------------------------------- роль по имени файла
/// порядок правил важен: сначала конкретные слова, потом общие
const RULES: &[(usize, &[&str])] = &[
    (CR_APPSTARTING, &["appstarting", "appstart", "appstrt", "workinginbackground", "background", "working", "progress", "work"]),
    (CR_HELP, &["helpselect", "helpsel", "help", "question"]),
    (CR_WAIT, &["busy", "wait", "loading", "hourglass"]),
    (CR_CROSS, &["precisionselect", "precision", "crosshair", "cross"]),
    (CR_IBEAM, &["textselect", "ibeam", "beam", "text"]),
    (CR_NWPEN, &["handwriting", "nwpen", "pencil", "draft", "pen", "write"]),
    (CR_NO, &["unavailable", "unavailiable", "unavail", "nodrop", "notallowed", "forbidden", "denied", "no"]),
    (CR_SIZENWSE, &["diagonalresize1", "diagonal1", "dgn1", "dng1", "diag1", "nwse", "=size2"]),
    (CR_SIZENESW, &["diagonalresize2", "diagonal2", "dgn2", "dng2", "diag2", "nesw", "=size1"]),
    (CR_SIZENS, &["verticalresize", "vertical", "vert", "sizens", "=size4", "ns"]),
    (CR_SIZEWE, &["horizontalresize", "horizontal", "horiz", "horz", "sizewe", "=size3", "ew", "we"]),
    (CR_SIZEALL, &["sizeall", "move"]),
    (CR_UPARROW, &["alternateselect", "alternate", "uparrow", "up", "alt"]),
    (CR_PIN, &["locationselect", "location", "pin"]),
    (CR_PERSON, &["personselect", "person"]),
    (CR_HAND, &["linkselect", "link", "hand"]),
    (CR_ARROW, &["normalselect", "normal", "arrow", "pointer", "default", "select", "cursor"]),
];

fn guess_role_name(name: &str) -> Option<usize> {
    if name.is_empty() {
        return None;
    }
    // camelCase → слова, всё в нижний регистр
    let ch: Vec<char> = name.chars().collect();
    let mut sp = String::new();
    for i in 0..ch.len() {
        if i > 0 && ch[i - 1].is_lowercase() && ch[i].is_uppercase() {
            sp.push(' ');
        }
        sp.extend(ch[i].to_lowercase());
    }
    let mut tokens: HashSet<String> = HashSet::new();
    for digits in [true, false] {
        let mut cur = String::new();
        for c in sp.chars() {
            if c.is_ascii_lowercase() || (digits && c.is_ascii_digit()) {
                cur.push(c);
            } else if !cur.is_empty() {
                tokens.insert(std::mem::take(&mut cur));
            }
        }
        if !cur.is_empty() {
            tokens.insert(cur);
        }
    }
    let compact: String = sp.chars().filter(|c| c.is_alphanumeric()).collect();
    for (role, keys) in RULES {
        for k in *keys {
            let hit = if let Some(t) = k.strip_prefix('=') {
                tokens.contains(t)
            } else if k.len() >= 4 {
                compact.contains(k)
            } else {
                tokens.contains(*k)
            };
            if hit {
                return Some(*role);
            }
        }
    }
    None
}

fn guess_role(name: &str) -> Option<usize> {
    // сайты называют файлы «<картинка> - <роль>»: смотрим сначала на часть после последнего « - »
    if let Some(d) = name.rfind(" - ")
        && d > 0
        && let Some(r) = guess_role_name(&name[d + 3..])
    {
        return Some(r);
    }
    guess_role_name(name)
}

fn base_name(p: &Path) -> String {
    p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
}

fn stem_of(p: &Path) -> String {
    let b = base_name(p);
    match b.rfind('.') {
        Some(d) => b[..d].to_string(),
        None => b,
    }
}

fn is_cursor_file(p: &Path) -> bool {
    let l = base_name(p).to_lowercase();
    l.ends_with(".cur") || l.ends_with(".ani")
}

fn list_files(dir: &Path) -> Vec<PathBuf> {
    walkdir::WalkDir::new(dir)
        .max_depth(7)
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
        .take(4000)
        .map(|e| e.into_path())
        .collect()
}

// ---------------------------------------------------------------- install.inf
fn read_text_any(p: &Path) -> String {
    let Ok(b) = std::fs::read(p) else { return String::new() };
    if b.len() > 1024 * 1024 {
        return String::new();
    }
    if b.starts_with(&[0xFF, 0xFE]) {
        let w: Vec<u16> = b[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        return String::from_utf16_lossy(&w);
    }
    let b = b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&b);
    match std::str::from_utf8(b) {
        Ok(s) => s.to_string(),
        // старые inf — в кодировке Windows; латиница совпадёт и так
        Err(_) => b.iter().map(|&c| c as char).collect(),
    }
}

fn inf_fields(line: &str) -> Vec<String> {
    let mut f = Vec::new();
    let mut cur = String::new();
    let mut q = false;
    let ch: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < ch.len() {
        let c = ch[i];
        if c == '"' {
            if q && i + 1 < ch.len() && ch[i + 1] == '"' {
                cur.push('"');
                i += 1;
            } else {
                q = !q;
            }
        } else if c == ',' && !q {
            f.push(cur.trim().to_string());
            cur.clear();
        } else {
            cur.push(c);
        }
        i += 1;
    }
    f.push(cur.trim().to_string());
    f
}

fn parse_inf(inf: &Path, files: &[PathBuf]) -> Option<[Option<PathBuf>; 17]> {
    let text = read_text_any(inf);
    if text.is_empty() {
        return None;
    }
    // строки с «\» в конце склеиваем
    let mut lines: Vec<String> = Vec::new();
    let mut acc = String::new();
    for l in text.split('\n') {
        let l = l.strip_suffix('\r').unwrap_or(l);
        let t = l.trim_end_matches([' ', '\t']);
        if t.ends_with('\\') && !t.ends_with("\\\\") {
            acc.push_str(&t[..t.len() - 1]);
            continue;
        }
        acc.push_str(l);
        lines.push(std::mem::take(&mut acc));
    }
    let mut strs: HashMap<String, String> = HashMap::new();
    let mut body: Vec<String> = Vec::new();
    let mut section = String::new();
    for raw in &lines {
        // комментарии «;» вне кавычек убираем
        let mut l = String::new();
        let mut q = false;
        for c in raw.chars() {
            if c == '"' {
                q = !q;
            } else if c == ';' && !q {
                break;
            }
            l.push(c);
        }
        let l = l.trim();
        if l.is_empty() {
            continue;
        }
        if l.starts_with('[') && l.ends_with(']') {
            section = l[1..l.len() - 1].trim().to_lowercase();
            continue;
        }
        if section == "strings" {
            if let Some(eq) = l.find('=')
                && eq > 0
            {
                let mut v = l[eq + 1..].trim();
                if v.len() >= 2 && v.starts_with('"') && v.ends_with('"') {
                    v = &v[1..v.len() - 1];
                }
                strs.insert(l[..eq].trim().to_lowercase(), v.to_string());
            }
        } else {
            body.push(l.to_string());
        }
    }
    let expand = |s: &str| -> String {
        let mut s = s.to_string();
        for _ in 0..8 {
            if !s.contains('%') {
                break;
            }
            let mut o = String::new();
            let mut rest = s.as_str();
            let mut changed = false;
            loop {
                let Some(a) = rest.find('%') else {
                    o.push_str(rest);
                    break;
                };
                let Some(b) = rest[a + 1..].find('%').map(|b| a + 1 + b) else {
                    o.push_str(rest);
                    break;
                };
                o.push_str(&rest[..a]);
                let k = rest[a + 1..b].to_lowercase();
                if k.is_empty() {
                    o.push('%');
                } else if let Some(v) = strs.get(&k) {
                    o.push_str(v);
                }
                changed = true;
                rest = &rest[b + 1..];
            }
            if !changed || o == s {
                break;
            }
            s = o;
        }
        s
    };
    let resolve = |entry: &str| -> Option<PathBuf> {
        let e = entry.trim().trim_matches(|c| c == ' ' || c == '\t' || c == '"');
        let fname = e.rsplit(['\\', '/']).next().unwrap_or(e).to_lowercase();
        if fname.is_empty() {
            return None;
        }
        files.iter().find(|f| base_name(f).to_lowercase() == fname).cloned()
    };
    let mut pos: Vec<Option<PathBuf>> = vec![None; 17];
    let mut extras: Vec<PathBuf> = Vec::new();
    for l in &body {
        let f = inf_fields(l);
        if f.len() < 3 {
            continue;
        }
        let key = expand(&f[1]).trim_matches(|c| c == ' ' || c == '\t' || c == '\\').to_lowercase();
        if key == "control panel\\cursors\\schemes" && f.len() >= 5 {
            let list = expand(&f[4..].join(","));
            for (idx, part) in list.split(',').enumerate() {
                let r = resolve(part);
                if idx < 17 {
                    if pos[idx].is_none() {
                        pos[idx] = r;
                    }
                } else if let Some(r) = r {
                    extras.push(r);
                }
            }
        } else if key == "control panel\\cursors" {
            let vn = expand(&f[2]);
            let vn = vn.trim();
            if vn.is_empty() {
                continue;
            }
            let v = if f.len() >= 5 { expand(&f[4]) } else { String::new() };
            for (i, r) in ROLES.iter().enumerate() {
                if vn.eq_ignore_ascii_case(r) && pos[i].is_none() {
                    pos[i] = resolve(&v);
                }
            }
        }
    }
    if pos.iter().all(Option::is_none) {
        // нет строк реестра — по ключам [Strings]: pointer, help, work, busy…
        let mut keys: Vec<(&String, &String)> = strs.iter().collect();
        keys.sort();
        for (k, v) in keys {
            if !is_cursor_file(Path::new(v)) {
                continue;
            }
            let r = match k.as_str() {
                "hand" => Some(CR_NWPEN),
                "work" => Some(CR_APPSTARTING),
                _ => guess_role(k),
            }
            .or_else(|| guess_role(&stem_of(Path::new(v))));
            if let Some(r) = r
                && pos[r].is_none()
            {
                pos[r] = resolve(v);
            }
        }
    }
    // inf с перепутанным порядком: файл, чьё имя явно называет роль, важнее позиции
    let mut fixed: Vec<Option<PathBuf>> = vec![None; 17];
    let mut unplaced = Vec::new();
    for i in 0..17 {
        let Some(p) = &pos[i] else { continue };
        match guess_role(&stem_of(p)) {
            Some(g) if fixed[g].is_none() => fixed[g] = Some(p.clone()),
            _ => unplaced.push(i),
        }
    }
    for f in &extras {
        if let Some(g) = guess_role(&stem_of(f))
            && fixed[g].is_none()
            && !fixed.iter().any(|x| x.as_ref() == Some(f))
        {
            fixed[g] = Some(f.clone());
        }
    }
    for i in unplaced {
        if fixed[i].is_none() && !fixed.iter().any(|x| x == &pos[i]) {
            fixed[i] = pos[i].clone();
        }
    }
    if fixed.iter().all(Option::is_none) {
        return None;
    }
    fixed.try_into().ok()
}

// ---------------------------------------------------------------- страница набора
fn html_decode(s: &str) -> String {
    s.replace("&quot;", "\"").replace("&#39;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

fn url_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut o = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16)
        {
            o.push(v);
            i += 3;
            continue;
        }
        o.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&o).to_string()
}

fn web_zip_path(html: &str) -> Option<String> {
    let mut rest = html;
    while let Some(p) = rest.find("href=\"") {
        rest = &rest[p + 6..];
        let e = rest.find('"')?;
        let mut h = html_decode(&rest[..e]);
        if let Some(x) = h.strip_prefix("https://www.rw-designer.com") {
            h = x.to_string();
        }
        if h.starts_with("/cursor-downloadset/") && h.to_lowercase().ends_with(".zip") {
            return Some(h);
        }
    }
    None
}

/// подписи сайта: имя файла (в нижнем регистре) → роль
fn web_role_hints(html: &str) -> HashMap<String, usize> {
    let mut out = HashMap::new();
    let mut taken = HashSet::new();
    let a = "class=\"itemteaser";
    let b = "\"><a class=\"download\" href=\"/cursor-download/";
    let mut p = 0;
    while let Some(i) = html[p..].find(a) {
        let start = p + i + 7; // начало значения class
        let Some(c_end) = html[start..].find('"').map(|x| start + x) else { break };
        let cls = &html[start..c_end];
        p = c_end;
        if !html[c_end..].starts_with(b) {
            continue;
        }
        let mut q = c_end + b.len();
        while q < html.len() && html.as_bytes()[q].is_ascii_digit() {
            q += 1;
        }
        if q >= html.len() || html.as_bytes()[q] != b'/' {
            continue;
        }
        let Some(fe) = html[q + 1..].find('"').map(|x| q + 1 + x) else { break };
        let file = url_decode(&html_decode(&html[q + 1..fe])).to_lowercase();
        let role = cls.to_lowercase().split(' ').find_map(|tok| WEB_ROLE_CLASSES.iter().position(|c| *c == tok));
        let Some(role) = role else { continue };
        if out.contains_key(&file) || taken.contains(&role) {
            continue;
        }
        taken.insert(role);
        out.insert(file, role);
    }
    out
}

fn run_hidden(cmd: &mut std::process::Command) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd.status().is_ok_and(|s| s.success())
}

fn unzip(zip: &Path, dst: &Path) -> bool {
    let _ = std::fs::create_dir_all(dst);
    run_hidden(std::process::Command::new("tar.exe").arg("-xf").arg(zip).arg("-C").arg(dst));
    if list_files(dst).iter().any(|f| is_cursor_file(f)) {
        return true;
    }
    let q = |p: &Path| p.to_string_lossy().replace('\'', "''");
    run_hidden(std::process::Command::new("powershell.exe").args([
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        &format!("Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force", q(zip), q(dst)),
    ]));
    list_files(dst).iter().any(|f| is_cursor_file(f))
}

/// разложить курсоры набора по ролям
fn pick_roles(all: &[PathBuf], html: &str) -> Option<(Vec<Option<PathBuf>>, bool)> {
    let curs: Vec<PathBuf> = all.iter().filter(|f| is_cursor_file(f)).cloned().collect();
    let infs = all.iter().filter(|f| base_name(f).to_lowercase().ends_with(".inf"));
    for inf in infs {
        if let Some(r) = parse_inf(inf, &curs) {
            return Some((r.to_vec(), true));
        }
    }
    let mut roles: Vec<Option<PathBuf>> = vec![None; 17];
    let hints = web_role_hints(html);
    for f in &curs {
        if let Some(&r) = hints.get(&base_name(f).to_lowercase())
            && roles[r].is_none()
        {
            roles[r] = Some(f.clone());
        }
    }
    // остальное — по именам файлов (анимированные сначала)
    let mut sorted = curs.clone();
    sorted.sort_by_key(|f| {
        let l = base_name(f).to_lowercase();
        (!l.ends_with(".ani"), f.to_string_lossy().to_lowercase())
    });
    let mut left = Vec::new();
    for f in sorted {
        if roles.iter().any(|r| r.as_ref() == Some(&f)) {
            continue;
        }
        match guess_role(&stem_of(&f)) {
            Some(g) if roles[g].is_none() => roles[g] = Some(f),
            _ => left.push(f),
        }
    }
    if roles[CR_ARROW].is_none() && !left.is_empty() {
        roles[CR_ARROW] = Some(left.remove(0));
    }
    roles[CR_ARROW].is_some().then_some((roles, false))
}

/// скачать набор сообщества в `dir` (…\cursors\web-<slug>)
pub async fn download(slug: &str, name: &str, dir: &Path) -> Result<()> {
    if !slug_ok(slug) {
        return Err("bad cursor set".into());
    }
    let client = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) Podokonnik/6")
        .timeout(Duration::from_secs(60))
        .build()?;
    let html = client
        .get(format!("https://www.rw-designer.com/cursor-set/{slug}"))
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    let zip_path = web_zip_path(&html).ok_or("no zip on the cursor set page")?;
    let zip_data = client
        .get(format!("https://www.rw-designer.com{zip_path}"))
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    if zip_data.len() < 22 || zip_data.len() > 50 << 20 {
        return Err("bad cursor archive".into());
    }
    let dir = dir.to_path_buf();
    let (slug, name) = (slug.to_string(), name.to_string());
    tokio::task::spawn_blocking(move || install(&slug, &name, &zip_data, &html, &dir))
        .await
        .map_err(|e| e.to_string())?
}

fn install(slug: &str, name: &str, zip_data: &[u8], html: &str, dir: &Path) -> Result<()> {
    let tmp = dir.with_extension("tmp");
    let zip = dir.with_extension("zip");
    let _ = std::fs::remove_dir_all(&tmp);
    if let Some(p) = dir.parent() {
        std::fs::create_dir_all(p)?;
    }
    std::fs::write(&zip, zip_data)?;
    let ok = unzip(&zip, &tmp);
    let _ = std::fs::remove_file(&zip);
    if !ok {
        let _ = std::fs::remove_dir_all(&tmp);
        return Err("couldn't unpack the cursor set".into());
    }
    let all = list_files(&tmp);
    let Some((roles, by_inf)) = pick_roles(&all, html) else {
        let _ = std::fs::remove_dir_all(&tmp);
        return Err("no arrow cursor in the set".into());
    };
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir)?;
    let mut manifest = format!("name={name}\n");
    let mut n = 0;
    for (i, r) in roles.iter().enumerate() {
        let Some(src) = r else { continue };
        let ext = if base_name(src).to_lowercase().ends_with(".ani") { ".ani" } else { ".cur" };
        let fname = format!("{}{ext}", ROLES[i]);
        if std::fs::copy(src, dir.join(&fname)).is_ok() {
            manifest.push_str(&format!("{}={fname}\n", ROLES[i]));
            n += 1;
        }
    }
    let _ = std::fs::remove_dir_all(&tmp);
    let _ = std::fs::write(
        dir.join("Источник.txt"),
        format!(
            "Набор «{name}» с rw-designer.com: https://www.rw-designer.com/cursor-set/{slug}\r\n\
             Лицензия — на странице набора. Каталог — из проекта Cursors: https://github.com/rohzzn/cursors\r\n"
        ),
    );
    if n == 0 {
        return Err("no cursors in the set".into());
    }
    std::fs::write(dir.join("roles.txt"), manifest)?;
    log::info!("курсоры: набор сообщества {slug}, ролей {n}{}", if by_inf { " (inf)" } else { "" });
    Ok(())
}

/// роли готового набора сообщества (roles.txt): название и (роль, файл)
pub fn manifest(dir: &Path) -> Option<(String, BTreeMap<String, String>)> {
    let t = std::fs::read_to_string(dir.join("roles.txt")).ok()?;
    let mut name = String::new();
    let mut roles = BTreeMap::new();
    for l in t.lines() {
        let Some((k, v)) = l.split_once('=') else { continue };
        if k == "name" {
            name = v.to_string();
        } else if ROLES.contains(&k) {
            roles.insert(k.to_string(), v.to_string());
        }
    }
    if !roles.values().all(|f| dir.join(f).exists()) || !roles.contains_key("Arrow") {
        return None;
    }
    Some((name, roles))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roles_from_names() {
        assert_eq!(guess_role("Normal Select"), Some(CR_ARROW));
        assert_eq!(guess_role("Pikachu - Busy"), Some(CR_WAIT));
        assert_eq!(guess_role("working in background"), Some(CR_APPSTARTING));
        assert_eq!(guess_role("Diagonal Resize 1"), Some(CR_SIZENWSE));
        assert_eq!(guess_role("size3"), Some(CR_SIZEWE));
        assert_eq!(guess_role("LinkSelect"), Some(CR_HAND));
        assert_eq!(guess_role("Unavailable"), Some(CR_NO));
        assert_eq!(guess_role("xyz"), None);
    }

    #[test]
    fn page_parsing() {
        let html = r#"<a href="/cursor-downloadset/chroma.zip">Download</a>
            <div class="itemteaser curarrow"><a class="download" href="/cursor-download/134643/Chroma%20Arrow.ani">x</a></div>
            <div class="itemteaser curbusy"><a class="download" href="/cursor-download/134656/Chroma%20Spin.ani">x</a></div>"#;
        assert_eq!(web_zip_path(html).as_deref(), Some("/cursor-downloadset/chroma.zip"));
        let h = web_role_hints(html);
        assert_eq!(h.get("chroma arrow.ani"), Some(&CR_ARROW));
        assert_eq!(h.get("chroma spin.ani"), Some(&CR_WAIT));
    }

    #[test]
    fn inf_scheme_line() {
        let dir = std::env::temp_dir().join("pk-inf-test");
        let _ = std::fs::create_dir_all(&dir);
        let names = ["pointer.cur", "help.cur", "work.ani", "busy.ani", "link.cur"];
        let files: Vec<PathBuf> = names.iter().map(|n| dir.join(n)).collect();
        let inf = dir.join("install.inf");
        std::fs::write(
            &inf,
            "[Scheme.Reg]\r\nHKCU,\"Control Panel\\Cursors\\Schemes\",\"%SCHEME_NAME%\",,\"%10%\\%CUR_DIR%\\%pointer%,%10%\\%CUR_DIR%\\%help%,%10%\\%CUR_DIR%\\%work%,%10%\\%CUR_DIR%\\%busy%\"\r\n[Strings]\r\nCUR_DIR = \"Cursors\\X\"\r\npointer = \"pointer.cur\"\r\nhelp = \"help.cur\"\r\nwork = \"work.ani\"\r\nbusy = \"busy.ani\"\r\n",
        )
        .unwrap();
        let r = parse_inf(&inf, &files).unwrap();
        assert_eq!(r[CR_ARROW].as_ref().map(|p| base_name(p)), Some("pointer.cur".into()));
        assert_eq!(r[CR_APPSTARTING].as_ref().map(|p| base_name(p)), Some("work.ani".into()));
        assert_eq!(r[CR_WAIT].as_ref().map(|p| base_name(p)), Some("busy.ani".into()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
