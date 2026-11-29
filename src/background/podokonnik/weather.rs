//! «Как на улице» (как в 5.x): погода по городу с open-meteo.com раз в 30 минут.
//! Дождь и гроза — дождь на экране, снег — зима, ветер — в ту же сторону.

use std::sync::LazyLock;
use std::time::{Duration, Instant};

use seelen_core::state::PodokonnikFxSettings;
use tokio::sync::Notify;

use crate::error::{Result, ResultLogExt};

static WAKE: LazyLock<Notify> = LazyLock::new(Notify::new);
const REFRESH: Duration = Duration::from_secs(30 * 60);
/// старше — уже не верим, эффекты идут как обычно
const STALE: Duration = Duration::from_secs(3 * 3600);

fn en() -> bool {
    let lang = crate::state::FULL_STATE.load().settings.language.clone();
    !(lang.is_empty() || lang.starts_with("ru"))
}

fn client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .user_agent("Podokonnik/6 (https://aleksandrkrasnikov97-dot.github.io/podokonnik/)")
        .timeout(Duration::from_secs(20))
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

/// город → (название, широта, долгота)
async fn geocode(city: &str) -> Result<(String, f64, f64)> {
    let url = format!(
        "https://geocoding-api.open-meteo.com/v1/search?count=1&format=json&language={}&name={}",
        if en() { "en" } else { "ru" },
        enc(city.trim())
    );
    let v: serde_json::Value = client()?.get(url).send().await?.error_for_status()?.json().await?;
    let r = v["results"].get(0).ok_or(if en() { "City not found" } else { "Город не найден" })?;
    let name = r["name"].as_str().unwrap_or(city).to_string();
    let lat = r["latitude"].as_f64().ok_or("no latitude")?;
    let lon = r["longitude"].as_f64().ok_or("no longitude")?;
    Ok((name, lat, lon))
}

struct Now {
    /// восход и закат, минуты от полуночи (местное время города)
    sun: Option<(i32, i32)>,
    code: i32,
    temp: f32,
    wind: f32,
    dir: f32,
}

async fn forecast(lat: f64, lon: f64) -> Result<Now> {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat:.4}&longitude={lon:.4}\
         &current=temperature_2m,weather_code,wind_speed_10m,wind_direction_10m&daily=sunrise,sunset&forecast_days=1&timezone=auto"
    );
    let v: serde_json::Value = client()?.get(url).send().await?.error_for_status()?.json().await?;
    let c = &v["current"];
    // «2026-11-29T06:12» → минуты
    let mins = |k: &str| -> Option<i32> {
        let t = v["daily"][k].get(0)?.as_str()?.split('T').nth(1)?;
        let (h, m) = t.split_once(':')?;
        Some(h.parse::<i32>().ok()? * 60 + m.get(..2).unwrap_or(m).parse::<i32>().ok()?)
    };
    Ok(Now {
        sun: mins("sunrise").zip(mins("sunset")),
        code: c["weather_code"].as_i64().ok_or("no weather_code")? as i32,
        temp: c["temperature_2m"].as_f64().unwrap_or(0.0) as f32,
        wind: c["wind_speed_10m"].as_f64().unwrap_or(0.0) as f32,
        dir: c["wind_direction_10m"].as_f64().unwrap_or(0.0) as f32,
    })
}

fn describe(code: i32, en: bool) -> &'static str {
    let (ru, e) = match code {
        0 => ("ясно", "clear"),
        1..=3 => ("облачно", "cloudy"),
        45 | 48 => ("туман", "fog"),
        51..=57 => ("морось", "drizzle"),
        61..=67 | 80..=82 => ("дождь", "rain"),
        71..=77 | 85 | 86 => ("снег", "snow"),
        95..=99 => ("гроза", "thunderstorm"),
        _ => ("—", "—"),
    };
    if en { e } else { ru }
}

fn text(city: &str, n: &Now) -> String {
    let en = en();
    let t = n.temp.round() as i32;
    let t = if t > 0 { format!("+{t}") } else { t.to_string() };
    if en {
        format!("{city}: {t}°, {}, wind {} km/h", describe(n.code, true), n.wind.round() as i32)
    } else {
        format!("{city}: {t}°, {}, ветер {} км/ч", describe(n.code, false), n.wind.round() as i32)
    }
}

fn apply_now(n: Option<&Now>, msg: Option<String>) {
    if let Some((r, st)) = n.and_then(|n| n.sun) {
        super::wall_seasons::set_sun(r, st);
    }
    super::patch_fx(|s| {
        match n {
            Some(n) => {
                s.weather_code = n.code;
                s.weather_temp = n.temp;
                s.weather_wind = n.wind;
                s.weather_dir = n.dir;
                s.weather_text = text(&s.weather_city, n);
            }
            None => {
                s.weather_code = -1;
                if let Some(m) = &msg {
                    s.weather_text = m.clone();
                }
            }
        }
    });
}

/// разбудить цикл (включили погоду или сменили город)
pub fn kick() {
    WAKE.notify_one();
}

pub fn start() {
    crate::get_tokio_handle().spawn(async {
        // когда спрашивать снова
        let mut next: Option<Instant> = None;
        let mut last_ok: Option<Instant> = None;
        let mut key = String::new();
        loop {
            let s = super::fx_settings();
            let k = format!("{}|{}|{}", s.weather_on, s.weather_lat, s.weather_lon);
            let changed = k != key;
            key = k;
            if s.weather_on && !s.weather_city.is_empty() {
                let due = changed || next.is_none_or(|t| Instant::now() >= t);
                if due {
                    next = Some(Instant::now() + REFRESH);
                    match fetch(&s).await {
                        Ok(n) => {
                            last_ok = Some(Instant::now());
                            apply_now(Some(&n), None);
                        }
                        Err(e) => {
                            log::warn!("Подоконник: погода не пришла: {e}");
                            if last_ok.is_none_or(|t| t.elapsed() >= STALE) {
                                let m = if en() { "no data (no internet?)" } else { "нет данных (нет интернета?)" };
                                apply_now(None, Some(format!("{}: {m}", s.weather_city)));
                            }
                            // повторим через 5 минут
                            next = Some(Instant::now() + Duration::from_secs(300));
                        }
                    }
                } else if s.weather_code >= 0 && last_ok.is_none_or(|t| t.elapsed() >= STALE) {
                    apply_now(None, None);
                }
            } else if s.weather_code >= 0 {
                last_ok = None;
                apply_now(None, None);
            }
            let _ = tokio::time::timeout(Duration::from_secs(60), WAKE.notified()).await;
        }
    });
}

async fn fetch(s: &PodokonnikFxSettings) -> Result<Now> {
    let (lat, lon) = if s.weather_lat == 0.0 && s.weather_lon == 0.0 {
        let (name, lat, lon) = geocode(&s.weather_city).await?;
        super::patch_fx(|x| {
            x.weather_city = name.clone();
            x.weather_lat = lat;
            x.weather_lon = lon;
        });
        (lat, lon)
    } else {
        (s.weather_lat, s.weather_lon)
    };
    forecast(lat, lon).await
}

/// «Найти» в настройках: ищем город, включаем погоду, сразу узнаём её
pub async fn set_city(city: String) -> Result<PodokonnikFxSettings> {
    let city = city.trim().to_string();
    if city.is_empty() {
        return Err((if en() { "Enter a city" } else { "Введите город" }).into());
    }
    let (name, lat, lon) = geocode(&city).await?;
    let now = forecast(lat, lon).await.ok_logged();
    super::patch_fx(|s| {
        s.weather_on = true;
        s.weather_city = name.clone();
        s.weather_lat = lat;
        s.weather_lon = lon;
    });
    match &now {
        Some(n) => apply_now(Some(n), None),
        None => apply_now(None, Some(format!("{name}: …"))),
    }
    kick();
    Ok(super::fx_settings())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_encode() {
        assert_eq!(enc("Нью Йорк"), "%D0%9D%D1%8C%D1%8E%20%D0%99%D0%BE%D1%80%D0%BA");
        assert_eq!(enc("Da-Nang"), "Da-Nang");
    }

    #[test]
    fn codes() {
        assert_eq!(describe(63, false), "дождь");
        assert_eq!(describe(95, true), "thunderstorm");
        assert_eq!(describe(73, false), "снег");
    }
}
