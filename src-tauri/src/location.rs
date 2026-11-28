//! Approximate location from the public IP address (no GPS / no precise
//! location permission), plus manual city search via Open-Meteo geocoding.
//! Several free HTTPS providers are tried in turn; each response is validated.

use crate::error::{AppError, AppResult};
use crate::settings::Location;
use serde_json::Value;

fn num(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

fn text(v: &Value) -> Option<String> {
    v.as_str().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Turn one provider's JSON into a validated Location.
pub fn parse_provider(provider: &str, v: &Value) -> Option<Location> {
    let (lat, lon, city, country, tz) = match provider {
        "ipwho.is" => {
            if v.get("success").and_then(Value::as_bool) == Some(false) {
                return None;
            }
            (
                num(&v["latitude"])?,
                num(&v["longitude"])?,
                text(&v["city"]),
                text(&v["country"]),
                text(&v["timezone"]["id"]),
            )
        }
        "ipapi.co" => {
            if v.get("error").and_then(Value::as_bool) == Some(true) {
                return None;
            }
            (
                num(&v["latitude"])?,
                num(&v["longitude"])?,
                text(&v["city"]),
                text(&v["country_name"]),
                text(&v["timezone"]),
            )
        }
        "geojs.io" => (
            num(&v["latitude"])?,
            num(&v["longitude"])?,
            text(&v["city"]),
            text(&v["country"]),
            text(&v["timezone"]),
        ),
        _ => return None,
    };
    let loc = Location {
        name: city.or_else(|| country.clone())?,
        country: country.unwrap_or_default(),
        latitude: lat,
        longitude: lon,
        timezone: tz.filter(|t| t.parse::<chrono_tz::Tz>().is_ok()),
        source: "auto".into(),
    };
    loc.is_valid().then_some(loc)
}

const PROVIDERS: &[(&str, &str)] = &[
    ("ipwho.is", "https://ipwho.is/"),
    ("ipapi.co", "https://ipapi.co/json/"),
    ("geojs.io", "https://get.geojs.io/v1/ip/geo.json"),
];

pub async fn detect(client: &reqwest::Client) -> AppResult<Location> {
    let mut last_err = String::from("no provider answered");
    for (name, url) in PROVIDERS {
        match client.get(*url).send().await {
            Ok(resp) if resp.status().is_success() => match resp.json::<Value>().await {
                Ok(v) => {
                    if let Some(loc) = parse_provider(name, &v) {
                        log::info!("location detected via {name}: {}, {}", loc.name, loc.country);
                        return Ok(loc);
                    }
                    last_err = format!("{name}: unusable response");
                }
                Err(e) => last_err = format!("{name}: {e}"),
            },
            Ok(resp) => last_err = format!("{name}: HTTP {}", resp.status()),
            Err(e) => last_err = format!("{name}: {e}"),
        }
        log::warn!("location provider failed: {last_err}");
    }
    Err(AppError::Location(last_err))
}

pub fn parse_geocoding(v: &Value) -> Vec<Location> {
    let Some(arr) = v["results"].as_array() else { return Vec::new() };
    arr.iter()
        .filter_map(|r| {
            let name = text(&r["name"])?;
            let admin = text(&r["admin1"]);
            let country = text(&r["country"]).unwrap_or_default();
            let country = match admin {
                Some(a) if a != name => {
                    if country.is_empty() {
                        a
                    } else {
                        format!("{a}, {country}")
                    }
                }
                _ => country,
            };
            let loc = Location {
                name,
                country,
                latitude: num(&r["latitude"])?,
                longitude: num(&r["longitude"])?,
                timezone: text(&r["timezone"]).filter(|t| t.parse::<chrono_tz::Tz>().is_ok()),
                source: "manual".into(),
            };
            loc.is_valid().then_some(loc)
        })
        .collect()
}

pub async fn search_city(client: &reqwest::Client, query: &str, lang: &str) -> AppResult<Vec<Location>> {
    let q = query.trim();
    if q.chars().count() < 2 || q.chars().count() > 80 {
        return Ok(Vec::new());
    }
    let lang = match lang {
        "ru" | "en" | "uz" => lang,
        _ => "en",
    };
    let resp = client
        .get("https://geocoding-api.open-meteo.com/v1/search")
        .query(&[("name", q), ("count", "10"), ("language", lang), ("format", "json")])
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(AppError::Api(format!("geocoding HTTP {}", resp.status())));
    }
    let v: Value = resp.json().await.map_err(|e| AppError::InvalidResponse(e.to_string()))?;
    Ok(parse_geocoding(&v))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_each_provider() {
        let a = parse_provider(
            "ipwho.is",
            &json!({"success":true,"latitude":39.6542,"longitude":66.9597,"city":"Samarkand","country":"Uzbekistan","timezone":{"id":"Asia/Samarkand"}}),
        )
        .unwrap();
        assert_eq!((a.name.as_str(), a.timezone.as_deref()), ("Samarkand", Some("Asia/Samarkand")));
        let b = parse_provider("ipapi.co", &json!({"latitude":41.31,"longitude":69.28,"city":"Tashkent","country_name":"Uzbekistan","timezone":"Asia/Tashkent"})).unwrap();
        assert_eq!(b.country, "Uzbekistan");
        let c = parse_provider("geojs.io", &json!({"latitude":"55.75","longitude":"37.61","city":"Moscow","country":"Russia","timezone":"Europe/Moscow"})).unwrap();
        assert_eq!(c.latitude, 55.75);
    }

    #[test]
    fn rejects_bad_provider_data() {
        assert!(parse_provider("ipwho.is", &json!({"success":false,"message":"reserved range"})).is_none());
        assert!(parse_provider("ipapi.co", &json!({"error":true,"reason":"RateLimited"})).is_none());
        assert!(parse_provider("geojs.io", &json!({"latitude":"0","longitude":"0","city":"x"})).is_none());
        assert!(parse_provider("geojs.io", &json!({"latitude":"95","longitude":"10","city":"x"})).is_none());
        assert!(parse_provider("geojs.io", &json!({"city":"x"})).is_none());
    }

    #[test]
    fn parses_geocoding_results() {
        let v = json!({"results":[{"name":"Samarkand","latitude":39.65,"longitude":66.96,"country":"Uzbekistan","admin1":"Samarqand Region","timezone":"Asia/Samarkand"}]});
        let r = parse_geocoding(&v);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].country, "Samarqand Region, Uzbekistan");
        assert_eq!(r[0].source, "manual");
        assert!(parse_geocoding(&json!({})).is_empty());
    }
}
