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

const LITE: &str = ".lite.mp4";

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

fn original_name(name: &str) -> Option<String> {
    let stem = name.strip_suffix(LITE)?;
    Some(stem.to_string())
}

fn lite_name(name: &str) -> String {
    let stem = Path::new(name).with_extension("");
    format!("{}{LITE}", stem.to_string_lossy().replace('\\', "/"))
}

async fn run() -> Result<()> {
    let Some(mut wp) = current() else { return Ok(()) };
    // как в wallpapers::current_file: папка обоев (в памяти `path` — уже папка, а не metadata.yml)
    let folder = wp.metadata.directory().ok().ok_or("bad wallpaper path")?;
    let Some(name) = wp.filename.clone() else { return Ok(()) };

    let on = enabled();
    let target = if on {
        // уже облегчённые — оставить; иначе найти облегчённую копию или сделать её
        if name.ends_with(LITE) {
            return Ok(());
        }
        let lite = lite_name(&name);
        if !folder.join(&lite).exists() {
            let src = folder.join(&name);
            let dst = folder.join(&lite);
            let failed = dir().join("video-lite-failed.txt");
            let key = src.to_string_lossy().to_string();
            if std::fs::read_to_string(&failed).unwrap_or_default().lines().any(|l| l == key) {
                return Ok(());
            }
            let made = tokio::task::spawn_blocking(move || make_lite(&src, &dst)).await.map_err(|e| e.to_string())?;
            match made {
                Ok(true) => {}
                Ok(false) => return Ok(()),
                Err(e) => {
                    let _ = std::fs::create_dir_all(dir());
                    let mut list = std::fs::read_to_string(&failed).unwrap_or_default();
                    list.push_str(&key);
                    list.push('\n');
                    let _ = std::fs::write(&failed, list);
                    return Err(e);
                }
            }
        }
        lite
    } else {
        // выключили — вернуть оригинал
        match original_name(&name) {
            Some(orig) if folder.join(&orig).exists() => orig,
            _ => return Ok(()),
        }
    };

    // обои могли смениться, пока пережимали
    if current().is_none_or(|c| c.id != wp.id) {
        return Ok(());
    }
    wp.filename = Some(target.clone());
    wp.save().await?;
    RESOURCES.load(&ResourceKind::Wallpaper, &folder).await?;
    RESOURCES.emit_wallpapers();
    log::info!("облегчение обоев: {} теперь играет {target}", wp.id);
    Ok(())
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
    let big = h as f32 > screen as f32 * 1.15;
    let heavy = bitrate > 25_000_000;
    if !big && !heavy {
        return Ok(false);
    }
    let th = if big { screen } else { h };
    // чётные размеры — так любят кодеки
    let th = th & !1;
    let tw = ((w as u64 * th as u64 / h as u64) as u32) & !1;
    let rate = ((tw as f64 * th as f64 * 30.0 * 0.12) as u32).clamp(2_000_000, 14_000_000);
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
