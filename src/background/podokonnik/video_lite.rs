//! Облегчённые видео-обои: видео больше экрана (например, 4K/60 на экране 1080p) один раз пережимается
//! штатным перекодировщиком Windows (`Windows.Media.Transcoding.MediaTranscoder`, на видеокарте) в размер
//! экрана и 30 кадров/с. Обои играют облегчённую копию — декодер WebView2 держит в памяти кадры в 4 раза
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

/// облегчённая копия: `<имя>.lite2.mp4`. Копии 6.0 (`.lite.mp4`) пережимались со слишком низким битрейтом —
/// их переделываем заново из оригинала.
const LITE: &str = ".lite2.mp4";
const LITE_OLD: &str = ".lite.mp4";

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
    let stem = name.strip_suffix(LITE).or_else(|| name.strip_suffix(LITE_OLD))?;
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
    // пропадают со стола; старая копия 6.0 — плохого качества. В обоих случаях начинаем с оригинала
    // и, что бы ни случилось дальше, сохраняем обоям рабочий файл.
    let mut old_lite: Option<PathBuf> = None;
    let is_lite = name.ends_with(LITE) || name.ends_with(LITE_OLD);
    if is_lite && (!folder.join(&name).exists() || name.ends_with(LITE_OLD)) {
        match original_name(&name, &folder) {
            Some(orig) => {
                if name.ends_with(LITE_OLD) {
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
        // старая копия 6.0 больше не нужна (обои уже смотрят на другой файл)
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
    // битрейт с запасом (≈0,25 бита на пиксель: 1080p — ~15 Мбит/с, 1440p — ~28): аппаратные кодировщики
    // на низком битрейте дают «мыло» и квадраты; но не больше, чем было у оригинала
    let rate = ((tw as f64 * th as f64 * 30.0 * 0.25) as u32).clamp(8_000_000, 45_000_000);
    let rate = if bitrate > 0 { rate.min(bitrate) } else { rate };
    log::info!("облегчение обоев: {w}×{h} {bitrate} бит/с → {tw}×{th} 30 к/с {rate} бит/с");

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
            fr.SetNumerator(30)?;
            fr.SetDenominator(1)?;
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
