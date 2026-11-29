//! Темы значков с сайта gnome-look.org (Pling, «Full Icon Themes», больше тысячи тем) — как в 5.x (iconweb.h).
//! Каталог — их открытый API (OCS). Выбранная тема скачивается архивом (.tar.xz, .tar.gz или .zip), из него достаём
//! только нужные значки (папки, Корзина, «Этот компьютер», программы из нашего списка и игры Steam), SVG рисуем сами
//! (resvg), PNG берём как есть — и кладём .ico в `icons\web-<id>`, дальше всё как у своих паков.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::error::Result;

const API: &str = "https://api.gnome-look.org";

fn client(timeout: u64) -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .user_agent("Podokonnik/6 (https://aleksandrkrasnikov97-dot.github.io/podokonnik/)")
        .timeout(Duration::from_secs(timeout))
        .build()?)
}

fn enc(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}

fn s(v: &serde_json::Value, k: &str) -> String {
    match &v[k] {
        serde_json::Value::String(x) => x.clone(),
        serde_json::Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

fn n(v: &serde_json::Value, k: &str) -> i64 {
    match &v[k] {
        serde_json::Value::Number(x) => x.as_f64().unwrap_or(0.0) as i64,
        serde_json::Value::String(x) => x.trim().parse::<f64>().unwrap_or(0.0) as i64,
        _ => 0,
    }
}

struct WebFile {
    url: String,
    name: String,
    kb: i64,
}

fn files_of(it: &serde_json::Value) -> Vec<WebFile> {
    (1..=30)
        .filter_map(|k| {
            let url = s(it, &format!("downloadlink{k}"));
            (!url.is_empty()).then(|| WebFile {
                url,
                name: s(it, &format!("downloadname{k}")),
                kb: n(it, &format!("downloadsize{k}")),
            })
        })
        .collect()
}

/// архив, который годится: tar.xz / tar.gz / tgz / zip, не курсоры
fn usable(name: &str) -> bool {
    let n = name.to_lowercase();
    !n.contains("cursor") && [".tar.xz", ".txz", ".tar.gz", ".tgz", ".zip"].iter().any(|e| n.ends_with(e))
}

/// страница списка тем: `sort` — "dl" | "new" | "top"
pub async fn list(page: u32, sort: String, search: String) -> Result<serde_json::Value> {
    let mode = match sort.as_str() {
        "new" => "new",
        "top" => "high",
        _ => "down",
    };
    let mut url = format!("{API}/ocs/v1/content/data?categories=132&format=json&pagesize=48&page={page}&sortmode={mode}");
    if !search.trim().is_empty() {
        url.push_str(&format!("&search={}", enc(search.trim())));
    }
    let v: serde_json::Value = client(30)?.get(url).send().await?.error_for_status()?.json().await?;
    let items: Vec<serde_json::Value> = v["data"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|it| {
                    let kb = files_of(it).iter().filter(|f| usable(&f.name)).map(|f| f.kb).min().unwrap_or(-1);
                    serde_json::json!({
                        "id": s(it, "id"),
                        "name": s(it, "name"),
                        "author": s(it, "personid"),
                        "dl": n(it, "downloads"),
                        "score": n(it, "score"),
                        "pic": s(it, "smallpreviewpic1"),
                        "page": s(it, "detailpage"),
                        "kb": kb,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(serde_json::json!({ "total": n(&v, "totalitems"), "items": items }))
}

// ---------------------------------------------------------------- tar по кусочкам: берём только нужные файлы
#[derive(Default)]
struct Tar<F: Fn(&str) -> bool> {
    want: F,
    files: HashMap<String, Vec<u8>>,
    links: HashMap<String, String>,
    hdr: Vec<u8>,
    long_name: String,
    pax_path: String,
    pax_link: String,
    data: Vec<u8>,
    name: String,
    left: u64,
    pad: u64,
    typ: u8,
    keep: bool,
    st: u8, // 0 — заголовок, 1 — данные, 2 — добивка до 512
}

fn tar_num(p: &[u8]) -> u64 {
    if p[0] & 0x80 != 0 {
        return p[1..].iter().fold(0u64, |v, &b| (v << 8) | b as u64);
    }
    let mut v = 0u64;
    for &c in p {
        if c == 0 {
            break;
        }
        if (b'0'..=b'7').contains(&c) {
            v = v * 8 + (c - b'0') as u64;
        }
    }
    v
}

fn cstr(b: &[u8]) -> String {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end]).to_string()
}

impl<F: Fn(&str) -> bool> Tar<F> {
    fn new(want: F) -> Self {
        Self {
            want,
            files: HashMap::new(),
            links: HashMap::new(),
            hdr: Vec::with_capacity(512),
            long_name: String::new(),
            pax_path: String::new(),
            pax_link: String::new(),
            data: Vec::new(),
            name: String::new(),
            left: 0,
            pad: 0,
            typ: 0,
            keep: false,
            st: 0,
        }
    }

    fn header(&mut self) {
        let h = std::mem::take(&mut self.hdr);
        if h.iter().all(|&c| c == 0) {
            self.st = 0;
            self.hdr = h;
            self.hdr.clear();
            return;
        }
        let mut nm = cstr(&h[..100]);
        let prefix = cstr(&h[345..500]);
        if &h[257..262] == b"ustar" && !prefix.is_empty() {
            nm = format!("{prefix}/{nm}");
        }
        if !self.long_name.is_empty() {
            nm = std::mem::take(&mut self.long_name);
        }
        if !self.pax_path.is_empty() {
            nm = std::mem::take(&mut self.pax_path);
        }
        while nm.starts_with("./") {
            nm.drain(..2);
        }
        self.typ = h[156];
        self.left = tar_num(&h[124..136]);
        self.pad = (512 - self.left % 512) % 512;
        self.data.clear();
        self.keep = match self.typ {
            b'2' | b'1' => {
                let target = if self.pax_link.is_empty() { cstr(&h[157..257]) } else { std::mem::take(&mut self.pax_link) };
                self.links.insert(nm.clone(), target);
                false
            }
            b'L' | b'x' => true,
            b'0' | 0 | b'7' => self.left < 4 * 1024 * 1024 && (self.want)(&nm),
            _ => false,
        };
        self.name = nm;
        self.st = if self.left > 0 { 1 } else if self.pad > 0 { 2 } else { 0 };
        if self.left == 0 {
            self.finish();
        }
        self.hdr = h;
        self.hdr.clear();
    }

    fn finish(&mut self) {
        let data = std::mem::take(&mut self.data);
        match self.typ {
            b'L' => self.long_name = cstr(&data),
            b'x' => {
                // pax: «NN path=...\n»
                let t = String::from_utf8_lossy(&data);
                if let Some(p) = t.find(" path=") {
                    let rest = &t[p + 6..];
                    self.pax_path = rest[..rest.find('\n').unwrap_or(rest.len())].to_string();
                }
                if let Some(p) = t.find(" linkpath=") {
                    let rest = &t[p + 10..];
                    self.pax_link = rest[..rest.find('\n').unwrap_or(rest.len())].to_string();
                }
            }
            _ if self.keep => {
                self.files.insert(self.name.clone(), data);
            }
            _ => {}
        }
        if self.typ != b'x' {
            self.pax_link.clear();
        }
    }
}

impl<F: Fn(&str) -> bool> Write for Tar<F> {
    fn write(&mut self, mut p: &[u8]) -> std::io::Result<usize> {
        let total = p.len();
        while !p.is_empty() {
            match self.st {
                0 => {
                    let k = p.len().min(512 - self.hdr.len());
                    self.hdr.extend_from_slice(&p[..k]);
                    p = &p[k..];
                    if self.hdr.len() == 512 {
                        self.header();
                    }
                }
                1 => {
                    let k = (p.len() as u64).min(self.left) as usize;
                    if self.keep {
                        self.data.extend_from_slice(&p[..k]);
                    }
                    p = &p[k..];
                    self.left -= k as u64;
                    if self.left == 0 {
                        self.finish();
                        self.st = if self.pad > 0 { 2 } else { 0 };
                    }
                }
                _ => {
                    let k = (p.len() as u64).min(self.pad) as usize;
                    p = &p[k..];
                    self.pad -= k as u64;
                    if self.pad == 0 {
                        self.st = 0;
                    }
                }
            }
        }
        Ok(total)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// распаковать архив: xz и gz — потоком в tar, zip — по оглавлению
fn unpack<F: Fn(&str) -> bool>(file: &Path, tar: &mut Tar<F>) -> std::result::Result<(), String> {
    let mut f = std::fs::File::open(file).map_err(|e| e.to_string())?;
    let mut magic = [0u8; 6];
    let got = f.read(&mut magic).map_err(|e| e.to_string())?;
    drop(f);
    let f = std::fs::File::open(file).map_err(|e| e.to_string())?;
    if got >= 6 && magic[..6] == [0xFD, b'7', b'z', b'X', b'Z', 0] {
        let mut r = std::io::BufReader::new(f);
        lzma_rs::xz_decompress(&mut r, tar).map_err(|e| format!("xz: {e}"))
    } else if got >= 2 && magic[0] == 0x1F && magic[1] == 0x8B {
        let mut d = flate2::read::MultiGzDecoder::new(std::io::BufReader::new(f));
        std::io::copy(&mut d, tar).map(|_| ()).map_err(|e| format!("gz: {e}"))
    } else if got >= 2 && &magic[..2] == b"PK" {
        let mut z = zip::ZipArchive::new(f).map_err(|e| format!("zip: {e}"))?;
        for i in 0..z.len() {
            let Ok(mut e) = z.by_index(i) else { continue };
            let nm = e.name().to_string();
            let is_link = e.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000);
            if e.is_dir() || (!is_link && !(tar.want)(&nm)) || e.size() > 8 * 1024 * 1024 {
                continue;
            }
            let mut data = Vec::new();
            if e.read_to_end(&mut data).is_err() {
                continue;
            }
            if is_link {
                tar.links.insert(nm, String::from_utf8_lossy(&data).to_string());
            } else {
                tar.files.insert(nm, data);
            }
        }
        Ok(())
    } else {
        Err("format".into())
    }
}

// ---------------------------------------------------------------- из распакованного — значки для Windows
#[derive(Default)]
struct Names {
    /// id значка → какие имена искать в теме (по порядку)
    cands: HashMap<String, Vec<String>>,
    by_name: HashMap<String, ()>,
}

/// из каталога: «names <id> <имя> <имя>…»
fn parse_names(cat: &str) -> Names {
    let mut nm = Names::default();
    for line in cat.lines() {
        let Some(rest) = line.strip_prefix("names\t") else { continue };
        let Some((id, list)) = rest.split_once('\t') else { continue };
        let v: Vec<String> = list.split(' ').filter(|x| !x.is_empty()).map(String::from).collect();
        for x in &v {
            nm.by_name.insert(x.clone(), ());
            nm.by_name.insert(format!("default-{x}"), ());
        }
        nm.cands.insert(id.to_string(), v);
    }
    nm
}

fn base(p: &str) -> &str {
    let b = p.rsplit('/').next().unwrap_or(p);
    match b.rfind('.') {
        Some(d) => &b[..d],
        None => b,
    }
}

fn ext(p: &str) -> String {
    let b = p.rsplit('/').next().unwrap_or(p);
    b.rfind('.').map(|d| b[d + 1..].to_lowercase()).unwrap_or_default()
}

fn norm(p: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for s in p.split('/') {
        match s {
            ".." => {
                parts.pop();
            }
            "" | "." => {}
            x => parts.push(x),
        }
    }
    parts.join("/")
}

/// размер по папкам пути: scalable → 1000, 256x256 → 256 …; symbolic — не годится
fn size_score(p: &str) -> i32 {
    if p.contains("symbolic") {
        return -1;
    }
    let mut best = 0;
    for s in p.split('/') {
        if s == "scalable" {
            best = best.max(1000);
        } else if s.starts_with(|c: char| c.is_ascii_digit()) {
            let mut n: i32 = s.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0);
            if s.contains("@2x") {
                n *= 2;
            }
            if s.contains("@3x") {
                n *= 3;
            }
            best = best.max(n);
        }
    }
    if best == 0 { 64 } else { best }
}

/// какой файл темы — значок id: подходящая папка (apps/places/devices), самый крупный, ссылки — до настоящего файла
fn pick<F: Fn(&str) -> bool>(
    tar: &Tar<F>,
    root: &str,
    id: &str,
    nm: &Names,
    by_base: &HashMap<String, Vec<String>>,
) -> Option<(String, Vec<u8>)> {
    let cands = nm.cands.get(id)?;
    let place = id.starts_with("folder") || id == "user-home" || id == "trash" || id == "trash-full";
    let dev = id == "computer";
    let cat_ok = |p: &str| {
        if place {
            p.contains("/places/") || p.starts_with("places/")
        } else if dev {
            ["/devices/", "/places/", "/apps/", "/preferences/"].iter().any(|x| p.contains(x))
        } else {
            p.contains("/apps/") || p.starts_with("apps/")
        }
    };
    let resolve = |mut p: String| -> Option<(String, Vec<u8>)> {
        for _ in 0..10 {
            if let Some(d) = tar.files.get(&p) {
                return Some((p, d.clone()));
            }
            let l = tar.links.get(&p)?;
            let dir = p.rfind('/').map(|i| &p[..i]).unwrap_or("");
            let mut t = if let Some(abs) = l.strip_prefix('/') { abs.to_string() } else { norm(&format!("{dir}/{l}")) };
            if !tar.files.contains_key(&t) && !tar.links.contains_key(&t) {
                // ссылка на файл, которого нет по этому пути — ищем по имени в теме
                let best = by_base
                    .get(base(&t))?
                    .iter()
                    .filter(|c| c.starts_with(root))
                    .max_by_key(|c| size_score(c))?
                    .clone();
                if best == p {
                    return None;
                }
                t = best;
            }
            p = t;
        }
        None
    };
    for cand in cands {
        for n in [cand.clone(), format!("default-{cand}")] {
            let Some(list) = by_base.get(&n) else { continue };
            let mut opts: Vec<&String> =
                list.iter().filter(|p| p.starts_with(root) && cat_ok(p) && size_score(p) >= 0).collect();
            opts.sort_by_key(|p| -(size_score(p) + (ext(p) == "svg") as i32));
            for p in opts {
                if let Some(r) = resolve(p.clone()) {
                    return Some(r);
                }
            }
        }
    }
    None
}

/// SVG → 256×256 RGBA
fn svg_to_rgba(svg: &[u8]) -> Option<image::RgbaImage> {
    let tree = resvg::usvg::Tree::from_data(svg, &resvg::usvg::Options::default()).ok()?;
    let size = tree.size();
    let (w, h) = (size.width(), size.height());
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let sc = 256.0 / w.max(h);
    let (ox, oy) = ((256.0 - w * sc) / 2.0, (256.0 - h * sc) / 2.0);
    let mut pm = resvg::tiny_skia::Pixmap::new(256, 256)?;
    resvg::render(&tree, resvg::tiny_skia::Transform::from_row(sc, 0.0, 0.0, sc, ox, oy), &mut pm.as_mut());
    let mut img = image::RgbaImage::new(256, 256);
    let mut any = false;
    for (i, px) in pm.pixels().iter().enumerate() {
        let c = px.demultiply();
        if c.alpha() > 0 {
            any = true;
        }
        img.as_mut()[i * 4..i * 4 + 4].copy_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
    }
    any.then_some(img)
}

/// скачать архив в файл с ходом
async fn download(url: &str, out: &Path, prog: &(dyn Fn(i32) + Sync)) -> Result<()> {
    let mut r = client(600)?.get(url).send().await?.error_for_status()?;
    let total = r.content_length().unwrap_or(0);
    let mut f = tokio::fs::File::create(out).await?;
    let mut have: u64 = 0;
    let mut last = -1;
    while let Some(chunk) = r.chunk().await? {
        have += chunk.len() as u64;
        if have > 400 * 1024 * 1024 {
            return Err("too big".into()); // больше 400 МБ — не тема значков
        }
        tokio::io::AsyncWriteExt::write_all(&mut f, &chunk).await?;
        let pct = if total > 0 { (have * 100 / total) as i32 } else { (have >> 20).min(95) as i32 };
        if pct != last {
            last = pct;
            prog(pct);
        }
    }
    tokio::io::AsyncWriteExt::flush(&mut f).await?;
    if have == 0 {
        return Err("empty".into());
    }
    Ok(())
}

pub fn web_dir(ico_dir: &Path, pack: &str) -> PathBuf {
    ico_dir.join(pack)
}

/// название темы (name.txt)
pub fn name(ico_dir: &Path, pack: &str) -> String {
    std::fs::read_to_string(web_dir(ico_dir, pack).join("name.txt")).unwrap_or_default().trim().to_string()
}

/// скачать и разобрать тему с сайта → `icons\web-<id>`: .ico, list.txt, name.txt
pub async fn prepare(
    pack: &str,
    cat: &str,
    ico_dir: &Path,
    en: bool,
    prog: &(dyn Fn(i32) + Sync),
    ico_from_png: fn(&[u8], &Path) -> bool,
    ico_from_rgba: fn(&image::RgbaImage, &Path) -> bool,
) -> Result<()> {
    let id = pack.strip_prefix("web-").ok_or("bad pack")?;
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) {
        return Err("bad pack".into());
    }
    let dir = web_dir(ico_dir, pack);
    let list = dir.join("list.txt");
    if std::fs::read_to_string(&list).is_ok_and(|t| !t.trim().is_empty()) {
        return Ok(()); // уже разобрана
    }
    let tr = |ru: &str, e: &str| if en { e.to_string() } else { ru.to_string() };
    // свежие ссылки на скачивание (они живут пару дней)
    let v: serde_json::Value =
        client(30)?.get(format!("{API}/ocs/v1/content/data/{id}?format=json")).send().await?.error_for_status()?.json().await?;
    let item = v["data"].get(0).ok_or("theme not found")?;
    let title = s(item, "name");
    let mut files: Vec<WebFile> = files_of(item).into_iter().filter(|f| usable(&f.name)).collect();
    files.sort_by_key(|f| f.kb);
    if files.is_empty() {
        return Err(tr("У этой темы нет архива, который Подоконник умеет открыть", "This theme has no archive Podokonnik can open").into());
    }
    let nm = parse_names(cat);
    std::fs::create_dir_all(&dir)?;
    let tmp = ico_dir.join("web-download.tmp");
    let mut err = String::new();
    for f in files.iter().take(3) {
        log::info!("значки с сайта: {title} — {} ({} КБ)", f.name, f.kb);
        if download(&f.url, &tmp, &|p| prog(p * 60 / 100)).await.is_err() {
            err = tr("Не удалось скачать тему с gnome-look.org", "Couldn't download the theme from gnome-look.org");
            continue;
        }
        prog(62);
        let tmp2 = tmp.clone();
        let dir2 = dir.clone();
        let names = Names { cands: nm.cands.clone(), by_name: nm.by_name.clone() };
        let res = tokio::task::spawn_blocking(move || convert(&tmp2, &dir2, names, ico_from_png, ico_from_rgba))
            .await
            .map_err(|e| e.to_string())?;
        let _ = std::fs::remove_file(&tmp);
        match res {
            Ok(got) if !got.is_empty() => {
                let mut lst = got.join("\n");
                lst.push('\n');
                std::fs::write(dir.join("name.txt"), &title)?;
                std::fs::write(&list, lst)?;
                prog(100);
                return Ok(());
            }
            Ok(_) => err = tr("В этой теме не нашлось значков для Windows", "No Windows icons found in this theme"),
            Err(e) => {
                log::warn!("значки с сайта: не распаковать: {e}");
                err = tr("Не удалось открыть архив темы", "Couldn't open the theme archive");
            }
        }
    }
    let _ = std::fs::remove_file(&tmp);
    Err(err.into())
}

/// архив → .ico нужных значков в `dir`; возвращает их id
fn convert(
    archive: &Path,
    dir: &Path,
    mut nm: Names,
    ico_from_png: fn(&[u8], &Path) -> bool,
    ico_from_rgba: fn(&image::RgbaImage, &Path) -> bool,
) -> std::result::Result<Vec<String>, String> {
    let by_name = nm.by_name.clone();
    let mut tar = Tar::new(move |p: &str| {
        let e = ext(p);
        if e == "theme" {
            return true;
        }
        if e != "svg" && e != "png" {
            return false;
        }
        let b = base(p);
        by_name.contains_key(b) || b.starts_with("steam_icon_")
    });
    unpack(archive, &mut tar)?;
    // папки тем — где лежит index.theme; если таких нет — весь архив
    let mut roots: Vec<String> = tar
        .files
        .keys()
        .filter(|k| base(k) == "index" && ext(k) == "theme")
        .map(|k| k.rfind('/').map(|i| k[..=i].to_string()).unwrap_or_default())
        .collect();
    if roots.is_empty() {
        roots.push(String::new());
    }
    roots.sort();
    let mut by_base: HashMap<String, Vec<String>> = HashMap::new();
    for k in tar.files.keys().chain(tar.links.keys()) {
        by_base.entry(base(k).to_string()).or_default().push(k.clone());
    }
    // какая из тем в архиве знает больше наших значков (светлую — чуть охотнее)
    let mut root = String::new();
    let mut best = -1;
    for r in &roots {
        let cnt = nm.cands.keys().filter(|id| pick(&tar, r, id, &nm, &by_base).is_some()).count() as i32;
        let bonus = (!r.to_lowercase().contains("dark")) as i32;
        if cnt * 2 + bonus > best {
            best = cnt * 2 + bonus;
            root = r.clone();
        }
    }
    let mut ids: Vec<String> = nm.cands.keys().cloned().collect();
    // игры Steam: любой файл с этим именем
    for k in by_base.keys() {
        if let Some(sid) = k.strip_prefix("steam_icon_") {
            let id = format!("steam_{sid}");
            nm.cands.insert(id.clone(), vec![k.clone()]);
            ids.push(id);
        }
    }
    ids.sort();
    let mut got = Vec::new();
    for id in ids {
        let found = if id.starts_with("steam_") {
            let key = &nm.cands[&id][0];
            by_base.get(key).and_then(|v| {
                v.iter().filter(|c| c.starts_with(&root)).find_map(|c| tar.files.get(c).map(|d| (c.clone(), d.clone())))
            })
        } else {
            pick(&tar, &root, &id, &nm, &by_base)
        };
        let Some((p, data)) = found else { continue };
        let out = dir.join(format!("{id}-2.ico"));
        let made = if ext(&p) == "png" {
            ico_from_png(&data, &out)
        } else {
            svg_to_rgba(&data).is_some_and(|img| ico_from_rgba(&img, &out))
        };
        if made {
            got.push(id);
        }
    }
    log::info!("значки с сайта: тема {root:?}, значков {}", got.len());
    Ok(got)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tar_entry(name: &str, typ: u8, data: &[u8], link: &str) -> Vec<u8> {
        let mut h = vec![0u8; 512];
        h[..name.len()].copy_from_slice(name.as_bytes());
        let size = format!("{:011o}\0", data.len());
        h[124..136].copy_from_slice(size.as_bytes());
        h[156] = typ;
        h[157..157 + link.len()].copy_from_slice(link.as_bytes());
        let mut out = h;
        out.extend_from_slice(data);
        out.resize(out.len().div_ceil(512) * 512, 0);
        out
    }

    #[test]
    fn tar_keeps_only_wanted_and_links() {
        let mut t = Tar::new(|p: &str| p.ends_with(".svg"));
        let mut a = tar_entry("Theme/index.theme", b'0', b"[Icon Theme]", "");
        a.extend(tar_entry("Theme/places/48/folder.svg", b'0', b"<svg/>", ""));
        a.extend(tar_entry("Theme/places/48/folder-open.svg", b'2', b"", "folder.svg"));
        a.extend(tar_entry("Theme/readme.txt", b'0', b"hi", ""));
        a.extend(vec![0u8; 1024]);
        // кусками, как из распаковщика
        for c in a.chunks(100) {
            t.write_all(c).unwrap();
        }
        assert!(t.files.contains_key("Theme/places/48/folder.svg"));
        assert!(!t.files.contains_key("Theme/readme.txt"));
        assert_eq!(t.links.get("Theme/places/48/folder-open.svg").map(String::as_str), Some("folder.svg"));
    }

    #[test]
    fn pick_follows_links_and_prefers_big() {
        let mut t = Tar::new(|_: &str| true);
        t.files.insert("T/places/16/folder.png".into(), vec![1]);
        t.files.insert("T/places/scalable/folder-blue.svg".into(), vec![2]);
        t.links.insert("T/places/scalable/folder.svg".into(), "folder-blue.svg".into());
        let nm = parse_names("names\tfolder\tfolder\n");
        let mut by_base: HashMap<String, Vec<String>> = HashMap::new();
        for k in t.files.keys().chain(t.links.keys()) {
            by_base.entry(base(k).to_string()).or_default().push(k.clone());
        }
        let (p, d) = pick(&t, "T/", "folder", &nm, &by_base).unwrap();
        assert_eq!(p, "T/places/scalable/folder-blue.svg");
        assert_eq!(d, vec![2]);
    }

    #[test]
    fn svg_renders() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="16" height="16" fill="#3a7"/></svg>"##;
        let img = svg_to_rgba(svg).unwrap();
        assert_eq!(img.get_pixel(128, 128).0, [0x33, 0xaa, 0x77, 255]);
    }

    /// PK_THEME_ARCHIVE=<архив темы> PK_CATALOG=<catalog.txt> cargo test real_theme -- --ignored
    #[test]
    #[ignore]
    fn real_theme() {
        let a = std::env::var("PK_THEME_ARCHIVE").unwrap();
        let cat = std::fs::read_to_string(std::env::var("PK_CATALOG").unwrap()).unwrap();
        let dir = std::env::temp_dir().join("pk-web-icons");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let got = convert(
            Path::new(&a),
            &dir,
            parse_names(&cat),
            |png, out| std::fs::write(out, png).is_ok(),
            |img, out| img.save_with_format(out.with_extension("png"), image::ImageFormat::Png).is_ok(),
        )
        .unwrap();
        println!("icons: {} {:?}", got.len(), &got[..got.len().min(30)]);
        assert!(got.len() > 5);
    }

    #[test]
    fn sizes() {
        assert_eq!(size_score("a/scalable/places/x.svg"), 1000);
        assert_eq!(size_score("a/48x48@2x/places/x.png"), 96);
        assert_eq!(size_score("a/symbolic/x.svg"), -1);
        assert!(usable("Papirus.tar.xz") && !usable("cursors.tar.gz") && !usable("x.7z"));
    }
}
