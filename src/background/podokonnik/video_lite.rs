//! Облегчённые видео-обои: видео больше экрана (например, 4K/60 на экране 1080p) один раз пережимается
//! штатным перекодировщиком Windows (`Windows.Media.Transcoding.MediaTranscoder`, на видеокарте) в размер
//! экрана — с той же частотой кадров, что у оригинала (6.1.4; раньше всегда было 30 кадров/с — в 5.x такого
//! не было, плавность терялась). Обои играют облегчённую копию — декодер WebView2 держит в памяти кадры в 4 раза
//! меньше, а файл, который проигрыватель кэширует в памяти, — в разы легче. Оригинал остаётся рядом:
//! выключили настройку — обои снова играют оригинал.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use seelen_core::resource::{ResourceKind, SluResource};
use seelen_core::state::{Wallpaper, WallpaperKind};
use windows::Media::MediaProperties::{AudioEncodingProperties, MediaEncodingProfile, VideoEncodingQuality};
use windows::Media::Transcoding::MediaTranscoder;
use windows::Storage::{CreationCollisionOption, StorageFile, StorageFolder};
use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};
use windows_core::{BOOL, HSTRING};

use crate::error::Result;
use crate::resources::RESOURCES;
use crate::state::FULL_STATE;
use crate::utils::constants::SEELEN_COMMON;

/// облегчённая копия: `<имя>.lite3.mp4`. Старые копии переделываем заново из оригинала: 6.0 (`.lite.mp4`) —
/// слишком низкий битрейт, 6.0.x–6.1.3 (`.lite2.mp4`) — 30 кадров/с вместо родных 60.
const LITE: &str = ".lite3.mp4";
const LITE_OLDS: [&str; 2] = [".lite2.mp4", ".lite.mp4"];

fn old_lite_stem(name: &str) -> Option<&str> {
    LITE_OLDS.iter().find_map(|s| name.strip_suffix(s))
}

static BUSY: AtomicBool = AtomicBool::new(false);

fn dir() -> PathBuf {
    SEELEN_COMMON.app_data_dir().join("podokonnik")
}

/// включено ли облегчение (по умолчанию — да)
pub fn enabled() -> bool {
    !dir().join("video-lite-off.txt").exists()
}

pub fn set_enabled(on: bool) -> Result<()> {
    let off = dir().join("video-lite-off.txt");
    std::fs::create_dir_all(dir())?;
    if on {
        let _ = std::fs::remove_file(off);
    } else {
        std::fs::write(off, "1")?;
    }
    check_current();
    Ok(())
}

/// посмотреть текущие обои и, если надо, облегчить (или вернуть оригинал) — в фоне
pub fn check_current() {
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    tauri::async_runtime::spawn(async {
        if let Err(e) = run().await {
            log::warn!("облегчение обоев: {e}");
        }
        BUSY.store(false, Ordering::SeqCst);
    });
}

fn current() -> Option<Wallpaper> {
    let state = FULL_STATE.load();
    let s = &state.settings;
    if !s.by_widget.wall.enabled {
        return None;
    }
    let cid = s.by_widget.wall.default_collection?;
    let col = s.wallpaper_collections.iter().find(|c| c.id == cid)?;
    let wid = col.wallpapers.first()?;
    let wp = RESOURCES.wallpapers.get_sync(wid)?;
    (wp.r#type == WallpaperKind::Video).then(|| Wallpaper::clone(&wp))
}

/// имя оригинала по имени облегчённой копии (любой версии)
fn original_name(name: &str, folder: &Path) -> Option<String> {
    let stem = name.strip_suffix(LITE).or_else(|| old_lite_stem(name))?;
    // оригинал мог быть .mp4, .webm, .mkv… — ищем файл с тем же именем
    for ext in ["mp4", "webm", "mkv", "mov", "avi", "m4v", "wmv"] {
        let cand = format!("{stem}.{ext}");
        if folder.join(&cand).exists() {
            return Some(cand);
        }
    }
    None
}

fn lite_name(name: &str) -> String {
    let stem = Path::new(name).with_extension("");
    format!("{}{LITE}", stem.to_string_lossy().replace('\\', "/"))
}

async fn run() -> Result<()> {
    let Some(mut wp) = current() else { return Ok(()) };
    // как в wallpapers::current_file: папка обоев (в памяти `path` — уже папка, а не metadata.yml)
    let folder = wp.metadata.directory().ok().ok_or("bad wallpaper path")?;
    let Some(mut name) = wp.filename.clone() else { return Ok(()) };

    // обои смотрят на облегчённую копию, которой нет (удалили, не докопировали) — иначе они просто
    // пропадают со стола; старая копия — хуже качеством (битрейт, 30 кадров/с). В обоих случаях начинаем
    // с оригинала и, что бы ни случилось дальше, сохраняем обоям рабочий файл.
    let mut old_lite: Option<PathBuf> = None;
    let is_old = old_lite_stem(&name).is_some();
    let is_lite = name.ends_with(LITE) || is_old;
    if is_lite && (!folder.join(&name).exists() || is_old) {
        match original_name(&name, &folder) {
            Some(orig) => {
                if is_old {
                    old_lite = Some(folder.join(&name));
                }
                name = orig;
            }
            None => {
                log::warn!("облегчение обоев: у {} нет ни копии, ни оригинала", wp.id);
                return Ok(());
            }
        }
    }
    let reverted = wp.filename.as_deref() != Some(name.as_str());

    let target = if enabled() {
        match lite_for(&name, &folder).await {
            Some(lite) => lite,
            None if reverted => name.clone(),
            None => return Ok(()),
        }
    } else {
        // выключили — вернуть оригинал
        match original_name(&name, &folder) {
            Some(orig) => orig,
            None if reverted => name.clone(),
            None => return Ok(()),
        }
    };

    if wp.filename.as_deref() == Some(target.as_str()) {
        return Ok(());
    }
    // обои могли смениться, пока пережимали
    if current().is_none_or(|c| c.id != wp.id) {
        return Ok(());
    }
    wp.filename = Some(target.clone());
    wp.save().await?;
    RESOURCES.load(&ResourceKind::Wallpaper, &folder).await?;
    RESOURCES.emit_wallpapers();
    log::info!("облегчение обоев: {} теперь играет {target}", wp.id);
    if let Some(p) = old_lite {
        // старая копия больше не нужна (обои уже смотрят на другой файл)
        let _ = std::fs::remove_file(p);
    }
    Ok(())
}

/// облегчённая копия для оригинала `name`: найти готовую или сделать. None — облегчать не нужно или не вышло.
async fn lite_for(name: &str, folder: &Path) -> Option<String> {
    if name.ends_with(LITE) {
        return Some(name.to_string());
    }
    let lite = lite_name(name);
    if folder.join(&lite).exists() {
        return Some(lite);
    }
    let src = folder.join(name);
    let dst = folder.join(&lite);
    let failed = dir().join("video-lite-failed.txt");
    let key = src.to_string_lossy().to_string();
    if std::fs::read_to_string(&failed).unwrap_or_default().lines().any(|l| l == key) {
        return None;
    }
    let made = tokio::task::spawn_blocking(move || make_lite(&src, &dst)).await.ok()?;
    match made {
        Ok(true) => Some(lite),
        Ok(false) => None,
        Err(e) => {
            log::warn!("облегчение обоев: {e}");
            let _ = std::fs::create_dir_all(dir());
            let mut list = std::fs::read_to_string(&failed).unwrap_or_default();
            list.push_str(&key);
            list.push('\n');
            let _ = std::fs::write(&failed, list);
            None
        }
    }
}

/// самый высокий экран в физических пикселях
fn max_monitor_height() -> u32 {
    unsafe extern "system" fn cb(_: HMONITOR, _: HDC, rc: *mut RECT, data: LPARAM) -> BOOL {
        unsafe {
            let max = &mut *(data.0 as *mut i32);
            if let Some(r) = rc.as_ref() {
                *max = (*max).max(r.bottom - r.top);
            }
        }
        BOOL(1)
    }
    let mut max: i32 = 0;
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut max as *mut i32 as isize));
    }
    if max <= 0 { 1080 } else { max as u32 }
}

fn hs(p: &Path) -> HSTRING {
    // WinRT (StorageFile) не понимает прямые слэши: «files/x.mp4» → «files\\x.mp4»
    HSTRING::from(p.to_string_lossy().replace('/', "\\").as_str())
}

/// пережать видео под экран; Ok(false) — облегчать нечего
fn make_lite(src: &Path, dst: &Path) -> Result<bool> {
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }

    let file = StorageFile::GetFileFromPathAsync(&hs(src))?.join()?;
    let props = file.Properties()?.GetVideoPropertiesAsync()?.join()?;
    // частота кадров оригинала — копия играет так же плавно (не узнали — 30, как было)
    let (fr_n, fr_d) = MediaEncodingProfile::CreateFromFileAsync(&file)
        .and_then(|op| op.join())
        .and_then(|p| p.Video())
        .and_then(|v| v.FrameRate())
        .and_then(|r| Ok((r.Numerator()?, r.Denominator()?)))
        .ok()
        .filter(|&(n, d)| n > 0 && d > 0 && n / d <= 240)
        .unwrap_or((30, 1));
    let fps = fr_n as f64 / fr_d as f64;
    let (w, h, bitrate) = (props.Width()?, props.Height()?, props.Bitrate()?);
    if w == 0 || h == 0 {
        return Ok(false);
    }

    let screen = max_monitor_height().clamp(720, 2160);
    // только видео заметно больше экрана: пережимать то же разрешение ради битрейта — терять качество зря
    if (h as f32) <= screen as f32 * 1.15 {
        return Ok(false);
    }
    // чётные размеры — так любят кодеки
    let th = screen & !1;
    let tw = ((w as u64 * th as u64 / h as u64) as u32) & !1;
    // битрейт с запасом (≈0,25 бита на пиксель: 1080p/30 — ~15 Мбит/с, 1080p/60 — ~31): аппаратные кодировщики
    // на низком битрейте дают «мыло» и квадраты; но не больше, чем было у оригинала
    let rate = ((tw as f64 * th as f64 * fps * 0.25) as u32).clamp(8_000_000, 60_000_000);
    let rate = if bitrate > 0 { rate.min(bitrate) } else { rate };
    log::info!("облегчение обоев: {w}×{h} {fps:.2} к/с {bitrate} бит/с → {tw}×{th} {fps:.2} к/с {rate} бит/с");

    let folder = StorageFolder::GetFolderFromPathAsync(&hs(dst.parent().ok_or("bad path")?))?.join()?;
    let tmp_name = format!(
        "{}.tmp",
        dst.file_name().ok_or("bad path")?.to_string_lossy()
    );
    let tmp_path = dst.with_file_name(&tmp_name);

    let result = (|| -> Result<bool> {
        for with_audio in [true, false] {
            let out = folder.CreateFileAsync(&HSTRING::from(tmp_name.as_str()), CreationCollisionOption::ReplaceExisting)?.join()?;
            let profile = MediaEncodingProfile::CreateMp4(VideoEncodingQuality::HD1080p)?;
            let video = profile.Video()?;
            video.SetWidth(tw)?;
            video.SetHeight(th)?;
            video.SetBitrate(rate)?;
            let fr = video.FrameRate()?;
            fr.SetNumerator(fr_n)?;
            fr.SetDenominator(fr_d)?;
            if !with_audio {
                profile.SetAudio(None::<&AudioEncodingProperties>)?;
            }
            let tc = MediaTranscoder::new()?;
            tc.SetHardwareAccelerationEnabled(true)?;
            let prepared = tc.PrepareFileTranscodeAsync(&file, &out, &profile)?.join()?;
            if !prepared.CanTranscode()? {
                log::info!("облегчение обоев: перекодировщик отказался (звук: {with_audio}): {:?}", prepared.FailureReason());
                continue;
            }
            if let Err(e) = prepared.TranscodeAsync()?.join() {
                log::info!("облегчение обоев: не вышло (звук: {with_audio}): {e:?}");
                continue;
            }
            let ok = std::fs::metadata(&tmp_path).map(|m| m.len() > 10_000).unwrap_or(false);
            if ok {
                std::fs::rename(&tmp_path, dst)?;
                return Ok(true);
            }
        }
        Err("не удалось пережать видео".into())
    })();
    let _ = std::fs::remove_file(&tmp_path);
    result
}
