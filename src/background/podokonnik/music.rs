//! Музыка и радио, как в Подоконнике 5.x: подборки под каждый сезон (Kevin MacLeod, CC BY, с Викисклада),
//! своя музыка, интернет-радио, таймер сна, пауза в полноэкранном режиме.
//!
//! Играет скрытый виджет `@seelen/podokonnik-player` (`<audio>` — mp3, wav, m4a, aac и потоки радио).
//! Здесь — что и когда играть: он получает команды событием `podokonnik::player` и сообщает, что мелодия
//! кончилась или не играет (`podokonnik_player_report`). Встроенные мелодии скачиваются по очереди в
//! `%LOCALAPPDATA%\Sugrob\music\trackNN.mp3` — туда же, где они лежали у 5.x (скачанное раньше не качаем заново).

use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use seelen_core::handlers::SeelenEvent;
use seelen_core::state::{
    PodokonnikMusicSettings, PodokonnikMusicState, PodokonnikPlayerCommand, PodokonnikStation, PodokonnikTrack,
};
use tauri_plugin_dialog::DialogExt;

use crate::app::{emit_to_webviews, get_app_handle};
use crate::error::{Result, ResultLogExt};
use crate::utils::constants::SEELEN_COMMON;
use crate::utils::lock_free::TracedMutex;

const WM: &str = "https://upload.wikimedia.org";
const MY: i32 = 4;
const AUDIO_EXT: [&str; 8] = ["mp3", "wav", "wma", "m4a", "aac", "ogg", "flac", "opus"];

/// встроенные мелодии (Kevin MacLeod, incompetech.com, CC BY) с Викисклада: название, путь, размер, сезон
pub const TRACKS: [(&str, &str, u64, i32); 39] = [
    ("Jingle Bells", "/wikipedia/commons/4/4d/Jingle_Bells_%28ISRC_USUAN1100187%29.mp3", 4186274, 0),
    ("We Wish You a Merry Christmas", "/wikipedia/commons/a/a6/We_Wish_you_a_Merry_Christmas_%28ISRC_USUAN1100369%29.mp3", 5643283, 0),
    ("Танец Феи Драже («Щелкунчик»)", "/wikipedia/commons/d/d1/Dance_of_the_Sugar_Plum_Fairy_%28ISRC_USUAN1100625%29.mp3", 4800178, 0),
    ("Up on a Housetop", "/wikipedia/commons/3/35/Up_on_a_Housetop_%28ISRC_USUAN1100365%29.mp3", 2820567, 0),
    ("O Tannenbaum (О ёлочка)", "/wikipedia/commons/9/99/Oh%2C_Christmas_Tree_%28ISRC_USUAN1100366%29.mp3", 2070347, 0),
    ("Deck the Halls", "/wikipedia/commons/a/a6/Deck_the_Halls_A_%28ISRC_USUAN1100263%29.mp3", 9738607, 0),
    ("Jingle Bells (спокойная)", "/wikipedia/commons/8/8a/Jingle_Bells_%28Calm%29_%28ISRC_USUAN1100188%29.mp3", 4836673, 0),
    ("Holiday Weasel", "/wikipedia/commons/c/ce/Kevin_MacLeod_-_Holiday_Weasel_%28cc-by%29_%28filmmusic%29.mp3", 3053280, 0),
    ("Greensleeves (What Child Is This)", "/wikipedia/commons/4/48/What_Child_is_This_%28ISRC_USUAN1100012%29.mp3", 5717008, 0),
    ("Тихая ночь (Silent Night)", "/wikipedia/commons/0/0f/Silent_Night_%28ISRC_USUAN1100075%29.mp3", 5369410, 0),
    ("O Little Town of Bethlehem", "/wikipedia/commons/f/fd/Oh%2C_Little_Town_of_Bethlehem_%28ISRC_USUAN1100307%29.mp3", 4365144, 0),
    ("It Came Upon a Midnight Clear", "/wikipedia/commons/1/1d/It_Came_Upon_a_Midnight_Clear_%28ISRC_USUAN1100191%29.mp3", 9567470, 0),
    ("Winter Chimes", "/wikipedia/commons/0/0a/Winter_Chimes_%28ISRC_USUAN1100009%29.mp3", 2617123, 0),
    ("Winter Reflections", "/wikipedia/commons/9/9e/Winter_Reflections_%28ISRC_USUAN1100580%29.mp3", 5781640, 0),
    ("Frost Waltz", "/wikipedia/commons/6/62/Frost_Waltz_%28ISRC_USUAN1100516%29.mp3", 5526812, 0),
    ("Shades of Spring", "/wikipedia/commons/1/13/Shades_of_Spring_%28ISRC_USUAN1100080%29.mp3", 7220629, 1),
    ("Cherry Blossom", "/wikipedia/commons/a/a8/Cherry_Blossom_%28ISRC_USUAN1100382%29.mp3", 5297320, 1),
    ("Spring Thaw", "/wikipedia/commons/9/94/Spring_Thaw_%28ISRC_USUAN1100652%29.mp3", 2167035, 1),
    ("Plucky Daisy", "/wikipedia/commons/1/15/Plucky_Daisy_%28ISRC_USUAN1100110%29.mp3", 6948884, 1),
    ("Daybreak", "/wikipedia/commons/b/b1/Daybreak_%28ISRC_USUAN1100266%29.mp3", 6864771, 1),
    ("Water Lily", "/wikipedia/commons/b/b3/Water_Lily_%28ISRC_USUAN1400035%29.mp3", 4612305, 1),
    ("Village Dawn", "/wikipedia/commons/2/29/Village_Dawn_%28ISRC_USUAN1100025%29.mp3", 2973351, 1),
    ("Fresh Air", "/wikipedia/commons/d/dc/Fresh_Air_%28ISRC_USUAN1500084%29.mp3", 9412181, 1),
    ("Summer Day", "/wikipedia/commons/4/4c/Summer_Day_%28ISRC_USUAN1200083%29.mp3", 7924620, 2),
    ("Midsummer Sky", "/wikipedia/commons/b/b9/Midsummer_Sky_%28ISRC_USUAN1100158%29.mp3", 3841216, 2),
    ("Somewhere Sunny", "/wikipedia/commons/0/0c/Somewhere_Sunny_%28ISRC_USUAN1100493%29.mp3", 2482004, 2),
    ("Sunshine", "/wikipedia/commons/0/08/Sunshine_%28ISRC_USUAN1100517%29.mp3", 8206216, 2),
    ("Happy Bee", "/wikipedia/commons/8/8a/Happy_Bee_%28ISRC_USUAN1300014%29.mp3", 12082281, 2),
    ("Carefree", "/wikipedia/commons/f/f5/Carefree_%28ISRC_USUAN1400037%29.mp3", 6566713, 2),
    ("Porch Swing Days", "/wikipedia/commons/6/6f/Porch_Swing_Days_-_slower_%28ISRC_USUAN1100715%29.mp3", 8653643, 2),
    ("Fireflies and Stardust", "/wikipedia/commons/8/84/Fireflies_and_Stardust_%28ISRC_USUAN1600061%29.mp3", 8164148, 2),
    ("Autumn Day", "/wikipedia/commons/7/71/Autumn_Day_%28ISRC_USUAN1100765%29.mp3", 7395072, 3),
    ("Evening Fall (фортепиано)", "/wikipedia/commons/f/fd/Evening_Fall_%28Piano%29_%28ISRC_USUAN1100235%29.mp3", 5397796, 3),
    ("Evening Fall (арфа)", "/wikipedia/commons/e/e2/Evening_Fall_%28Harp%29_%28ISRC_USUAN1100236%29.mp3", 4759305, 3),
    ("Luminous Rain", "/wikipedia/commons/2/2e/Luminous_Rain_%28ISRC_USUAN1100169%29.mp3", 3744555, 3),
    ("Lone Harvest", "/wikipedia/commons/a/a3/Lone_Harvest_%28ISRC_USUAN1100409%29.mp3", 2502138, 3),
    ("Гимнопедия № 1 (Эрик Сати)", "/wikipedia/commons/2/2a/Gymnopedie_No._1_%28ISRC_USUAN1100787%29.mp3", 7487656, 3),
    ("Reminiscing", "/wikipedia/commons/3/3d/Reminiscing_%28ISRC_USUAN1100097%29.mp3", 6217924, 3),
    ("Wallpaper", "/wikipedia/commons/1/1e/Wallpaper_%28ISRC_USUAN1100843%29.mp3", 8804339, 3),
];

/// станции: название, описание, адреса (по очереди, если не отвечает)
const STATIONS: [(&str, &str, &[&str]); 7] = [
    ("Лоу-фай для работы", "Спокойные биты без слов — freeCodeCamp", &["https://coderadio-admin-v2.freecodecamp.org/listen/coderadio/radio.mp3"]),
    ("Groove Salad", "Эмбиент и даунтемпо — SomaFM", &["https://ice1.somafm.com/groovesalad-128-mp3", "https://ice2.somafm.com/groovesalad-128-mp3", "https://ice4.somafm.com/groovesalad-128-mp3"]),
    ("Drone Zone", "Космический эмбиент без ритма — SomaFM", &["https://ice1.somafm.com/dronezone-128-mp3", "https://ice2.somafm.com/dronezone-128-mp3", "https://ice4.somafm.com/dronezone-128-mp3"]),
    ("Fluid", "Инструментальный хип-хоп — SomaFM", &["https://ice1.somafm.com/fluid-128-mp3", "https://ice2.somafm.com/fluid-128-mp3", "https://ice4.somafm.com/fluid-128-mp3"]),
    ("Lush", "Мягкий вокал и электроника — SomaFM", &["https://ice1.somafm.com/lush-128-mp3", "https://ice2.somafm.com/lush-128-mp3", "https://ice4.somafm.com/lush-128-mp3"]),
    ("Christmas Lounge", "Новогодняя музыка — SomaFM (зимой)", &["https://ice1.somafm.com/christmas-128-mp3", "https://ice2.somafm.com/christmas-128-mp3", "https://ice4.somafm.com/christmas-128-mp3"]),
    ("Radio Paradise Mellow", "Спокойный микс — Radio Paradise", &["https://stream.radioparadise.com/mellow-128", "https://stream.radioparadise.com/mellow-192"]),
];

static MUSIC: LazyLock<TracedMutex<Music>> = LazyLock::new(|| TracedMutex::new(Music::load()));
/// какие встроенные мелодии надо скачать — будит поток скачивания
static WANT_DL: LazyLock<tokio::sync::Notify> = LazyLock::new(tokio::sync::Notify::new);

struct Music {
    s: PodokonnikMusicSettings,
    /// что сейчас отдано проигрывателю
    title: String,
    status: String,
    /// стоит на паузе из-за полноэкранного окна
    hold_fs: bool,
    /// 6.1.4: пауза потому, что открыта программа («Только на рабочем столе»), а не игра на весь экран
    hold_desk: bool,
    /// когда сработает таймер сна
    sleep_at: Option<Instant>,
    /// мелодия, которую ждём из скачивания
    waiting: bool,
    /// подряд не сыгравших файлов своей музыки
    fails: i32,
    season: i32,
    /// 6.1.4: где сейчас мелодия и сколько длится, секунды (присылает проигрыватель раз в секунду)
    time: (f64, f64),
}

impl Music {
    fn load() -> Self {
        let s = std::fs::read_to_string(settings_path())
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_else(import_5x);
        Self {
            s,
            title: String::new(),
            status: String::new(),
            hold_fs: false,
            hold_desk: false,
            sleep_at: None,
            waiting: false,
            fails: 0,
            season: super::calendar_season(),
            time: (0.0, 0.0),
        }
    }

    fn count(&self, pl: i32) -> usize {
        if pl == MY { self.s.my_music.len() } else { playlist(pl).len() }
    }

    /// путь к мелодии и название
    fn track(&self, pl: i32, i: usize) -> Option<(PathBuf, String)> {
        if pl == MY {
            let p = PathBuf::from(self.s.my_music.get(i)?);
            let name = p.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            return Some((p, name));
        }
        let ti = *playlist(pl).get(i)?;
        Some((track_file(ti), TRACKS[ti].0.to_string()))
    }

    fn state(&self) -> PodokonnikMusicState {
        let pl = self.s.playlist;
        let tracks = (0..self.count(pl))
            .filter_map(|i| self.track(pl, i))
            .map(|(p, name)| PodokonnikTrack { ready: p.exists(), name })
            .collect();
        PodokonnikMusicState {
            settings: self.s.clone(),
            title: self.title.clone(),
            status: self.status.clone(),
            tracks,
            stations: STATIONS
                .iter()
                .map(|(n, d, _)| PodokonnikStation { name: n.to_string(), desc: d.to_string() })
                .collect(),
            sleep_left: self
                .sleep_at
                .map(|t| t.saturating_duration_since(Instant::now()).as_secs().div_ceil(60) as i32)
                .unwrap_or(0),
            season: self.season,
        }
    }

    fn volume(&self) -> f32 {
        (self.s.volume.clamp(0, 100) as f32 / 100.0).powf(1.6)
    }

    /// что должен делать проигрыватель сейчас
    fn command(&mut self) -> PodokonnikPlayerCommand {
        let mut cmd = PodokonnikPlayerCommand {
            action: "stop".into(),
            volume: self.volume(),
            ..Default::default()
        };
        self.waiting = false;
        if self.hold_fs {
            cmd.action = "pause".into();
            self.status = if self.hold_desk { "paused_desk".into() } else { "paused".into() };
            return cmd;
        }
        if self.s.radio_on {
            let urls: Vec<String> = if self.s.radio_station < 0 {
                vec![self.s.radio_url.clone()]
            } else {
                STATIONS
                    .get(self.s.radio_station as usize)
                    .map(|s| s.2.iter().map(|u| u.to_string()).collect())
                    .unwrap_or_default()
            };
            self.title = if self.s.radio_station < 0 {
                self.s.radio_url.clone()
            } else {
                STATIONS.get(self.s.radio_station as usize).map(|s| s.0.to_string()).unwrap_or_default()
            };
            self.status = "radio".into();
            cmd.action = "play".into();
            cmd.urls = urls;
            cmd.stream = true;
            return cmd;
        }
        if !self.s.on {
            self.title.clear();
            self.status.clear();
            return cmd;
        }
        let pl = self.s.playlist;
        let n = self.count(pl);
        if n == 0 {
            self.title.clear();
            self.status = "empty".into();
            return cmd;
        }
        let i = (self.s.track.max(0) as usize) % n;
        self.s.track = i as i32;
        let Some((path, name)) = self.track(pl, i) else { return cmd };
        self.title = name;
        if !path.exists() {
            // встроенная ещё не скачалась — ждём
            self.waiting = true;
            self.status = "downloading".into();
            WANT_DL.notify_one();
            return cmd;
        }
        self.status = "playing".into();
        cmd.action = "play".into();
        cmd.urls = vec![path.to_string_lossy().to_string()];
        cmd
    }
}

pub fn start() {
    let rt = crate::get_tokio_handle();
    rt.spawn(downloader());
    rt.spawn(async {
        // проигрыватель сам попросит команду, когда загрузится («ready»); здесь — раз в секунду смотрим
        // полноэкранные окна, таймер сна и смену сезона
        let mut n = 0u32;
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            n += 1;
            tick(n % 60 == 0);
        }
    });
}

/// проигрыватель (скрытый виджет) держим запущенным, только пока музыка или радио включены:
/// выключили — через 30 секунд закрываем, он больше не занимает память
static PLAYER_RUNNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static PLAYER_IDLE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn player_keep(active: bool, idle_step: u32) {
    use std::sync::atomic::Ordering::SeqCst;
    let id = seelen_core::resource::WidgetId::from("@seelen/podokonnik-player");
    static CHECK: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    if active {
        PLAYER_IDLE.store(0, SeqCst);
        // 6.1.3: раз в 5 секунд проверяем, что проигрыватель жив: игровой режим Windows закрывал все окна
        // программы, и после игры музыка так и не возвращалась (запуск повторно ничего не делает, если окно есть)
        let recheck = idle_step == 1 && CHECK.fetch_add(1, SeqCst) % 5 == 4;
        if !PLAYER_RUNNING.swap(true, SeqCst) || recheck {
            crate::widgets::loader::ensure_widget_running(&id);
        }
    } else if PLAYER_IDLE.fetch_add(idle_step, SeqCst) + idle_step >= 30 && PLAYER_RUNNING.swap(false, SeqCst) {
        crate::widgets::loader::stop_widget(&id);
    }
}

/// 6.1.3: музыка должна играть и в играх — проигрыватель не выключается в игровом режиме Windows
pub fn always_play() -> bool {
    let m = MUSIC.lock();
    m.s.always_play && (m.s.on || m.s.radio_on)
}

fn tick(minute: bool) {
    let active_now = {
        let m = MUSIC.lock();
        m.s.on || m.s.radio_on
    };
    player_keep(active_now, 1);
    let mut changed = false;
    let mut resend = false;
    {
        let mut m = MUSIC.lock();
        let active = m.s.on || m.s.radio_on;
        let fs = active && m.s.pause_fullscreen && !m.s.always_play && win::fullscreen_app();
        // 6.1.4: «Только на рабочем столе» — пауза, пока в фокусе окно программы
        let desk = active && m.s.desktop_only && !m.s.always_play && !win::desktop_focused();
        let hold = fs || desk;
        let by_desk = desk && !fs;
        if hold != m.hold_fs || by_desk != m.hold_desk {
            m.hold_fs = hold;
            m.hold_desk = by_desk;
            resend = true;
        }
        if m.sleep_at.is_some_and(|t| Instant::now() >= t) {
            m.sleep_at = None;
            m.s.sleep_min = 0;
            m.s.on = false;
            m.s.radio_on = false;
            resend = true;
            changed = true;
        }
        if minute {
            let sea = current_season();
            if sea != m.season {
                m.season = sea;
                if m.s.follow_season && m.s.playlist != MY && m.s.playlist != sea {
                    m.s.playlist = sea;
                    m.s.track = 0;
                    resend = m.s.on;
                }
                changed = true;
            }
            if m.sleep_at.is_some() {
                changed = true; // минуты до сна на странице
            }
        }
    }
    if resend {
        send_command(true);
    } else if changed {
        notify();
    }
}

fn current_season() -> i32 {
    let mode = super::fx_settings().season_mode;
    if (0..4).contains(&mode) { mode } else { super::calendar_season() }
}

/// мелодии подборки сезона (номера в TRACKS)
fn playlist(pl: i32) -> Vec<usize> {
    TRACKS.iter().enumerate().filter(|(_, t)| t.3 == pl).map(|(i, _)| i).collect()
}

fn music_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Sugrob")
        .join("music")
}

fn track_file(i: usize) -> PathBuf {
    music_dir().join(format!("track{:02}.mp3", i + 1))
}

fn track_ready(i: usize) -> bool {
    std::fs::metadata(track_file(i)).is_ok_and(|m| m.len() == TRACKS[i].2)
}

/// качает мелодии выбранной подборки по очереди (сначала текущую)
async fn downloader() {
    let client = match reqwest::Client::builder()
        .user_agent("Podokonnik/6 (https://aleksandrkrasnikov97-dot.github.io/podokonnik/)")
        .timeout(Duration::from_secs(300))
        .build()
    {
        Ok(c) => c,
        Err(e) => return log::error!("музыка: {e}"),
    };
    loop {
        let next = {
            let m = MUSIC.lock();
            let pl = m.s.playlist;
            if pl == MY || !m.s.on {
                None
            } else {
                let list = playlist(pl);
                let cur = (m.s.track.max(0) as usize).min(list.len().saturating_sub(1));
                list.iter().cycle().skip(cur).take(list.len()).copied().find(|&i| !track_ready(i))
            }
        };
        let Some(i) = next else {
            WANT_DL.notified().await;
            continue;
        };
        let url = format!("{WM}{}", TRACKS[i].1);
        let ok = fetch_track(&client, &url, i).await;
        match ok {
            Ok(()) => {
                let waiting = MUSIC.lock().waiting;
                if waiting {
                    send_command(false);
                } else {
                    notify();
                }
            }
            Err(e) => {
                log::warn!("музыка: не скачать {url}: {e}");
                MUSIC.lock().status = "download_failed".into();
                notify();
                // нет интернета — попробуем позже
                tokio::time::sleep(Duration::from_secs(60)).await;
            }
        }
    }
}

type DlResult = std::result::Result<(), Box<dyn std::error::Error + Send + Sync>>;

async fn fetch_track(client: &reqwest::Client, url: &str, i: usize) -> DlResult {
    let b = client.get(url).send().await?.error_for_status()?.bytes().await?;
    if b.len() as u64 != TRACKS[i].2 {
        return Err("size mismatch".into());
    }
    tokio::fs::create_dir_all(music_dir()).await?;
    let tmp = track_file(i).with_extension("part");
    tokio::fs::write(&tmp, &b).await?;
    tokio::fs::rename(&tmp, track_file(i)).await?;
    Ok(())
}

/// отдать проигрывателю, что сейчас играть, и обновить страницу
fn send_command(save_settings: bool) {
    let (cmd, s) = {
        let mut m = MUSIC.lock();
        (m.command(), m.s.clone())
    };
    if save_settings {
        save(&s).log_error();
    }
    // проигрыватель запустится и сам попросит команду («ready»)
    player_keep(s.on || s.radio_on, 0);
    emit_to_webviews(SeelenEvent::PodokonnikPlayer, cmd);
    notify();
}

fn notify() {
    let st = MUSIC.lock().state();
    emit_to_webviews(SeelenEvent::PodokonnikMusicChanged, st);
}

pub fn state() -> PodokonnikMusicState {
    MUSIC.lock().state()
}

/// 6.1.4: [позиция, длительность] своей мелодии в секундах (у радио — нули)
pub fn time() -> Vec<f64> {
    let m = MUSIC.lock();
    if m.s.radio_on || !m.s.on {
        return vec![0.0, 0.0];
    }
    vec![m.time.0, m.time.1]
}

pub fn set(s: PodokonnikMusicSettings) -> Result<()> {
    let volume_only;
    {
        let mut m = MUSIC.lock();
        let old = m.s.clone();
        volume_only = PodokonnikMusicSettings { volume: s.volume, ..old.clone() } == s;
        if s.sleep_min != old.sleep_min {
            m.sleep_at = (s.sleep_min > 0).then(|| Instant::now() + Duration::from_secs(s.sleep_min as u64 * 60));
        }
        if s.follow_season && !old.follow_season && s.playlist != MY {
            m.s = PodokonnikMusicSettings { playlist: current_season(), track: 0, ..s };
        } else {
            m.s = s;
        }
    }
    if volume_only {
        let (v, s) = {
            let m = MUSIC.lock();
            (m.volume(), m.s.clone())
        };
        save(&s)?;
        emit_to_webviews(
            SeelenEvent::PodokonnikPlayer,
            PodokonnikPlayerCommand { action: "volume".into(), volume: v, ..Default::default() },
        );
        notify();
    } else {
        send_command(true);
    }
    WANT_DL.notify_one();
    Ok(())
}

/// кнопки страницы и меню значка
pub async fn action(action: &str, index: i32) -> Result<()> {
    {
        let mut m = MUSIC.lock();
        let n = m.count(m.s.playlist) as i32;
        match action {
            "toggle" => {
                if m.s.radio_on {
                    m.s.radio_on = false;
                } else {
                    m.s.on = !m.s.on;
                }
            }
            "play" => {
                m.s.radio_on = false;
                m.s.on = true;
            }
            "stop" => {
                m.s.on = false;
                m.s.radio_on = false;
            }
            "next" => {
                m.s.radio_on = false;
                m.s.on = true;
                m.s.track = if n > 0 { (m.s.track + 1).rem_euclid(n) } else { 0 };
            }
            "prev" => {
                m.s.radio_on = false;
                m.s.on = true;
                m.s.track = if n > 0 { (m.s.track - 1).rem_euclid(n) } else { 0 };
            }
            "track" => {
                m.s.radio_on = false;
                m.s.on = true;
                m.s.track = index.max(0);
            }
            // 6.1.4: перемотать мелодию (index — секунды); радио не перематывается
            "seek" => {
                if m.s.radio_on || !m.s.on {
                    return Ok(());
                }
                let v = m.volume();
                m.time.0 = index.max(0) as f64;
                drop(m);
                emit_to_webviews(
                    SeelenEvent::PodokonnikPlayer,
                    PodokonnikPlayerCommand { action: "seek".into(), volume: v, position: index.max(0) as f64, ..Default::default() },
                );
                return Ok(());
            }
            "playlist" => {
                m.s.playlist = index.clamp(0, MY);
                m.s.track = 0;
                if index != current_season() {
                    m.s.follow_season = false;
                }
            }
            "radio" => {
                m.s.radio_on = true;
                m.s.on = false;
                m.s.radio_station = index.clamp(-1, STATIONS.len() as i32 - 1);
            }
            "remove" => {
                if index >= 0 && (index as usize) < m.s.my_music.len() {
                    m.s.my_music.remove(index as usize);
                    if m.s.playlist == MY && m.s.track >= index && m.s.track > 0 {
                        m.s.track -= 1;
                    }
                }
            }
            "add_files" => {
                drop(m);
                pick_music(false);
                return Ok(());
            }
            "add_folder" => {
                drop(m);
                pick_music(true);
                return Ok(());
            }
            _ => return Err(format!("unknown music action {action}").into()),
        }
    }
    send_command(true);
    WANT_DL.notify_one();
    Ok(())
}

/// ответ проигрывателя
pub fn report(state: &str) {
    // 6.1.4: «time:позиция:длительность» — раз в секунду, пока играет своя мелодия
    if let Some(rest) = state.strip_prefix("time:") {
        let mut it = rest.split(':').map(|v| v.parse::<f64>().unwrap_or(0.0));
        let (pos, dur) = (it.next().unwrap_or(0.0), it.next().unwrap_or(0.0));
        MUSIC.lock().time = (pos.max(0.0), if dur.is_finite() { dur.max(0.0) } else { 0.0 });
        return;
    }
    match state {
        // загрузился — отдаём, что играть
        "ready" => send_command(false),
        "ended" => {
            {
                let mut m = MUSIC.lock();
                if m.s.radio_on || !m.s.on {
                    return;
                }
                m.fails = 0;
                m.time = (0.0, 0.0);
                let n = m.count(m.s.playlist) as i32;
                if m.s.repeat_one {
                    // 6.1.4: повтор одной мелодии — та же самая сначала
                } else if m.s.track + 1 >= n && !m.s.repeat {
                    m.s.on = false;
                    m.s.track = 0;
                } else if n > 0 {
                    m.s.track = (m.s.track + 1) % n;
                }
            }
            send_command(true);
        }
        "error" => {
            {
                let mut m = MUSIC.lock();
                if m.s.radio_on {
                    m.status = "radio_error".into();
                    drop(m);
                    notify();
                    return;
                }
                if !m.s.on {
                    return;
                }
                // файл не играет — следующий; если не играет ни один — выключаем
                m.fails += 1;
                let n = m.count(m.s.playlist) as i32;
                if m.fails >= n.max(1) {
                    m.fails = 0;
                    m.s.on = false;
                    m.status = "error".into();
                } else if n > 0 {
                    m.s.track = (m.s.track + 1) % n;
                }
            }
            send_command(true);
        }
        "playing" => {
            let mut m = MUSIC.lock();
            m.fails = 0;
            m.status = if m.s.radio_on { "radio".into() } else { "playing".into() };
            drop(m);
            notify();
        }
        _ => {}
    }
}

fn pick_music(folder: bool) {
    let dlg = get_app_handle().dialog().file().set_title("Подоконник — своя музыка");
    let add = |paths: Vec<PathBuf>| {
        let added = {
            let mut m = MUSIC.lock();
            let mut added = 0;
            for p in paths {
                let s = p.to_string_lossy().to_string();
                if !m.s.my_music.iter().any(|x| x.eq_ignore_ascii_case(&s)) {
                    m.s.my_music.push(s);
                    added += 1;
                }
            }
            if added > 0 {
                m.s.playlist = MY;
                m.s.follow_season = false;
            }
            added
        };
        if added > 0 {
            let s = MUSIC.lock().s.clone();
            save(&s).log_error();
            notify();
        }
    };
    if folder {
        dlg.pick_folder(move |picked| {
            let Some(dir) = picked.and_then(|p| p.simplified().into_path().ok()) else { return };
            let mut files = Vec::new();
            collect_audio(&dir, &mut files, 0);
            files.sort();
            add(files);
        });
    } else {
        dlg.add_filter("audio", &AUDIO_EXT).pick_files(move |picked| {
            let files = picked
                .unwrap_or_default()
                .into_iter()
                .filter_map(|p| p.simplified().into_path().ok())
                .collect();
            add(files);
        });
    }
}

fn collect_audio(dir: &std::path::Path, out: &mut Vec<PathBuf>, depth: u32) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            if depth < 4 {
                collect_audio(&p, out, depth + 1);
            }
        } else if p
            .extension()
            .is_some_and(|x| AUDIO_EXT.contains(&x.to_string_lossy().to_ascii_lowercase().as_str()))
            && out.len() < 5000
        {
            out.push(p);
        }
    }
}

fn settings_path() -> PathBuf {
    SEELEN_COMMON.app_data_dir().join("podokonnik").join("music.json")
}

fn save(s: &PodokonnikMusicSettings) -> Result<()> {
    let p = settings_path();
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir)?;
    }
    crate::utils::atomic_write_file(&p, serde_json::to_string_pretty(s)?.as_bytes())?;
    Ok(())
}

/// первый запуск: настройки музыки Подоконника 5.x (реестр и mymusic.txt)
fn import_5x() -> PodokonnikMusicSettings {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;
    let mut s = PodokonnikMusicSettings::default();
    if let Ok(k) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Sugrob") {
        let get = |n: &str, d: u32| k.get_value::<u32, _>(n).unwrap_or(d);
        s.volume = get("MusicVolume", 50).min(100) as i32;
        s.track = get("Track", 0) as i32;
        s.playlist = get("MusicPl", 0).min(4) as i32;
        s.follow_season = get("MusicFollow", 1) != 0;
        s.repeat = get("MusicRepeat", 1) != 0;
        s.pause_fullscreen = get("PauseMusicFullscreen", 1) != 0;
        s.radio_station = get("RadioIdx", 1) as i32 - 1;
        s.radio_url = k.get_value::<String, _>("RadioUrl").unwrap_or_default();
    }
    if let Ok(t) = std::fs::read_to_string(music_dir().join("mymusic.txt")) {
        s.my_music = t.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
    }
    if s.radio_station < 0 && s.radio_url.is_empty() {
        s.radio_station = 0;
    }
    s
}

/// окна самого рабочего стола и панели задач Windows
fn is_desktop_class(class: &str) -> bool {
    matches!(class, "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
}

mod win {
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
    use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow, GetWindowRect};

    /// 6.1.4: сейчас «на рабочем столе»: в фокусе сам рабочий стол, панель задач или окно Подоконника
    /// (док, верхняя панель, «Пуск», настройки) — а не программа
    pub fn desktop_focused() -> bool {
        use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
        unsafe {
            let hwnd: HWND = GetForegroundWindow();
            if hwnd.0.is_null() {
                return true;
            }
            let mut buf = [0u16; 64];
            let n = GetClassNameW(hwnd, &mut buf) as usize;
            let class = String::from_utf16_lossy(&buf[..n.min(buf.len())]);
            if super::is_desktop_class(&class) {
                return true;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            pid == std::process::id()
        }
    }

    /// активное окно занимает весь свой монитор (игра, видео на весь экран)
    pub fn fullscreen_app() -> bool {
        unsafe {
            let hwnd: HWND = GetForegroundWindow();
            if hwnd.0.is_null() {
                return false;
            }
            let mut buf = [0u16; 64];
            let n = GetClassNameW(hwnd, &mut buf) as usize;
            let class = String::from_utf16_lossy(&buf[..n.min(buf.len())]);
            if matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
                return false;
            }
            let mut r = RECT::default();
            if GetWindowRect(hwnd, &mut r).is_err() {
                return false;
            }
            let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            if !GetMonitorInfoW(mon, &mut mi).as_bool() {
                return false;
            }
            let m = mi.rcMonitor;
            r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_season_has_music() {
        for sea in 0..4 {
            assert!(playlist(sea).len() >= 6, "season {sea}");
        }
        assert_eq!(TRACKS.len(), 39);
    }

    #[test]
    fn desktop_windows() {
        assert!(is_desktop_class("Progman"));
        assert!(is_desktop_class("WorkerW"));
        assert!(!is_desktop_class("Chrome_WidgetWin_1"));
    }
}
