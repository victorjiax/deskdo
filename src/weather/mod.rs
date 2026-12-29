//! Zero-API-key, ultra-lightweight Open-Meteo weather & city geocoding client (< 0.1 MB RAM).

use chrono::{DateTime, Utc};
use reqwest::Client;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyForecast {
    pub date: String,
    pub weather_code: u16,
    pub temp_max_c: f32,
    pub temp_min_c: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeatherSnapshot {
    pub city_name: String,
    pub latitude: f64,
    pub longitude: f64,
    pub temp_c: f32,
    pub apparent_c: f32,
    pub humidity: u8,
    pub wind_kmh: f32,
    pub weather_code: u16,
    pub is_day: bool,
    pub daily: Vec<DailyForecast>,
    pub fetched_at_utc: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CitySearchResult {
    pub name: String,
    pub admin1: Option<String>,
    pub country: Option<String>,
    pub latitude: f64,
    pub longitude: f64,
}

impl CitySearchResult {
    pub fn display_label(&self) -> String {
        let mut parts = vec![self.name.clone()];
        if let Some(a) = self.admin1.as_deref().filter(|s| !s.is_empty() && *s != self.name) {
            parts.push(a.to_string());
        }
        if let Some(c) = self.country.as_deref().filter(|s| !s.is_empty()) {
            parts.push(c.to_string());
        }
        parts.join(" · ")
    }
}

impl WeatherSnapshot {
    pub fn format_temp(&self, use_fahrenheit: bool) -> String {
        format_temp_c(self.temp_c, use_fahrenheit)
    }

    pub fn condition_label(&self, is_zh: bool) -> &'static str {
        wmo_code_label(self.weather_code, is_zh)
    }

    pub fn icon(&self) -> crate::ui::icons::Icon {
        wmo_code_icon(self.weather_code, self.is_day)
    }
}

pub fn format_temp_c(temp_c: f32, use_fahrenheit: bool) -> String {
    if use_fahrenheit {
        let f = temp_c * 9.0 / 5.0 + 32.0;
        format!("{}°F", f.round() as i32)
    } else {
        format!("{}°C", temp_c.round() as i32)
    }
}

pub fn wmo_code_label(code: u16, is_zh: bool) -> &'static str {
    match code {
        0 => if is_zh { "晴" } else { "Clear" },
        1 => if is_zh { "大部晴朗" } else { "Mainly Clear" },
        2 => if is_zh { "多云" } else { "Partly Cloudy" },
        3 => if is_zh { "阴" } else { "Overcast" },
        45 | 48 => if is_zh { "雾" } else { "Fog" },
        51 | 53 | 55 | 56 | 57 => if is_zh { "毛毛雨" } else { "Drizzle" },
        61 | 63 | 65 | 66 | 67 => if is_zh { "雨" } else { "Rain" },
        71 | 73 | 75 | 77 => if is_zh { "雪" } else { "Snow" },
        80 | 81 | 82 => if is_zh { "阵雨" } else { "Showers" },
        85 | 86 => if is_zh { "阵雪" } else { "Snow Showers" },
        95 | 96 | 99 => if is_zh { "雷阵雨" } else { "Thunderstorm" },
        _ => if is_zh { "多云" } else { "Cloudy" },
    }
}

pub fn wmo_code_icon(code: u16, is_day: bool) -> crate::ui::icons::Icon {
    use crate::ui::icons::Icon;
    match code {
        0 | 1 => if is_day { Icon::Sun } else { Icon::Moon },
        2 => if is_day { Icon::CloudSun } else { Icon::Cloud },
        3 => Icon::Cloud,
        45 | 48 => Icon::Fog,
        51..=67 | 80..=82 => Icon::CloudRain,
        71..=77 | 85 | 86 => Icon::Snow,
        95 | 96 | 99 => Icon::Bolt,
        _ => Icon::Cloud,
    }
}

#[derive(Deserialize)]
struct IpWhoResponse {
    success: Option<bool>,
    city: Option<String>,
    region: Option<String>,
    latitude: Option<f64>,
    longitude: Option<f64>,
}

#[derive(Deserialize)]
struct GeoJsResponse {
    city: Option<String>,
    region: Option<String>,
    latitude: Option<String>,
    longitude: Option<String>,
}

/// Resolves current approximate city & coordinates via free, zero-API-key IP geolocation.
pub async fn detect_location_by_ip(http: &Client) -> Result<(String, f64, f64), String> {
    if let Ok(resp) = http.get("https://ipwho.is/").send().await {
        if resp.status().is_success() {
            if let Ok(j) = resp.json::<IpWhoResponse>().await {
                if j.success.unwrap_or(true) {
                    if let (Some(lat), Some(lon)) = (j.latitude, j.longitude) {
                        let city = j
                            .city
                            .filter(|s| !s.is_empty())
                            .or(j.region)
                            .unwrap_or_else(|| "Current Location".to_string());
                        return Ok((city, lat, lon));
                    }
                }
            }
        }
    }

    if let Ok(resp) = http.get("https://get.geojs.io/v1/ip/geo.json").send().await {
        if resp.status().is_success() {
            if let Ok(j) = resp.json::<GeoJsResponse>().await {
                if let (Some(lat_s), Some(lon_s)) = (j.latitude, j.longitude) {
                    if let (Ok(lat), Ok(lon)) = (lat_s.parse::<f64>(), lon_s.parse::<f64>()) {
                        let city = j
                            .city
                            .filter(|s| !s.is_empty())
                            .or(j.region)
                            .unwrap_or_else(|| "Current Location".to_string());
                        return Ok((city, lat, lon));
                    }
                }
            }
        }
    }

    Err("自动定位失败（请检查网络或在设置中手动搜索城市）".to_string())
}

#[derive(Deserialize)]
struct GeocodingResp {
    results: Option<Vec<GeocodingItem>>,
}

#[derive(Deserialize)]
struct GeocodingItem {
    name: String,
    admin1: Option<String>,
    country: Option<String>,
    latitude: f64,
    longitude: f64,
}

/// Searches cities worldwide in Chinese or English via Open-Meteo Geocoding API (no API key).
pub async fn search_cities(
    http: &Client,
    query: &str,
    is_zh: bool,
) -> Result<Vec<CitySearchResult>, String> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let lang = if is_zh { "zh" } else { "en" };
    let mut url = url::Url::parse("https://geocoding-api.open-meteo.com/v1/search")
        .map_err(|e| e.to_string())?;
    url.query_pairs_mut()
        .append_pair("name", q)
        .append_pair("count", "8")
        .append_pair("language", lang)
        .append_pair("format", "json");

    let resp = http
        .get(url)
        .send()
        .await
        .map_err(|e| format!("城市搜索请求失败：{e}"))?;
    if !resp.status().is_success() {
        return Err(format!("城市搜索服务错误：HTTP {}", resp.status()));
    }
    let body: GeocodingResp = resp
        .json()
        .await
        .map_err(|e| format!("解析城市结果失败：{e}"))?;
    Ok(body
        .results
        .unwrap_or_default()
        .into_iter()
        .map(|r| CitySearchResult {
            name: r.name,
            admin1: r.admin1,
            country: r.country,
            latitude: r.latitude,
            longitude: r.longitude,
        })
        .collect())
}

#[derive(Deserialize)]
struct OpenMeteoForecastResp {
    current: OpenMeteoCurrent,
    daily: Option<OpenMeteoDaily>,
}

#[derive(Deserialize)]
struct OpenMeteoCurrent {
    temperature_2m: f32,
    apparent_temperature: Option<f32>,
    relative_humidity_2m: Option<f32>,
    weather_code: u16,
    wind_speed_10m: Option<f32>,
    is_day: Option<u8>,
}

#[derive(Deserialize)]
struct OpenMeteoDaily {
    time: Vec<String>,
    weather_code: Vec<u16>,
    temperature_2m_max: Vec<f32>,
    temperature_2m_min: Vec<f32>,
}

/// Fetches current weather + 4-day forecast from Open-Meteo (free, no API key).
pub async fn fetch_weather(
    http: &Client,
    city_name: String,
    latitude: f64,
    longitude: f64,
) -> Result<WeatherSnapshot, String> {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={latitude:.4}&longitude={longitude:.4}\
         &current=temperature_2m,apparent_temperature,relative_humidity_2m,is_day,weather_code,wind_speed_10m\
         &daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=4"
    );
    let resp = http
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("获取天气失败：{e}"))?;
    if !resp.status().is_success() {
        return Err(format!("天气服务错误：HTTP {}", resp.status()));
    }
    let parsed: OpenMeteoForecastResp = resp
        .json()
        .await
        .map_err(|e| format!("解析天气数据失败：{e}"))?;

    let mut daily = Vec::new();
    if let Some(d) = parsed.daily {
        let len = d
            .time
            .len()
            .min(d.weather_code.len())
            .min(d.temperature_2m_max.len())
            .min(d.temperature_2m_min.len());
        for i in 0..len {
            daily.push(DailyForecast {
                date: d.time[i].clone(),
                weather_code: d.weather_code[i],
                temp_max_c: d.temperature_2m_max[i],
                temp_min_c: d.temperature_2m_min[i],
            });
        }
    }

    Ok(WeatherSnapshot {
        city_name,
        latitude,
        longitude,
        temp_c: parsed.current.temperature_2m,
        apparent_c: parsed
            .current
            .apparent_temperature
            .unwrap_or(parsed.current.temperature_2m),
        humidity: parsed
            .current
            .relative_humidity_2m
            .unwrap_or(0.0)
            .clamp(0.0, 100.0) as u8,
        wind_kmh: parsed.current.wind_speed_10m.unwrap_or(0.0),
        weather_code: parsed.current.weather_code,
        is_day: parsed.current.is_day.unwrap_or(1) != 0,
        daily,
        fetched_at_utc: Utc::now(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_celsius_and_fahrenheit() {
        assert_eq!(format_temp_c(22.4, false), "22°C");
        assert_eq!(format_temp_c(0.0, true), "32°F");
        assert_eq!(format_temp_c(25.0, true), "77°F");
    }

    #[test]
    fn maps_wmo_codes_bilingually() {
        assert_eq!(wmo_code_label(0, true), "晴");
        assert_eq!(wmo_code_label(61, false), "Rain");
        assert_eq!(wmo_code_label(95, true), "雷阵雨");
    }
}
