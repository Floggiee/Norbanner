//! The place the weather is of: looked for by name, and kept in the settings
//! (`services.weatherLocation`) as one line with its name and where it is,
//! such as `Cali, Valle del Cauca, Colombia (3.4372, -76.5225)`. Many places
//! share a name, so the name alone would not say which one was chosen.

use serde::Serialize;
use serde_json::Value;

use crate::google_fonts::get;

/// How many places a search offers.
const MOST: usize = 6;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Place {
    /// The city, with its region and country.
    pub name: String,
    pub latitude: f64,
    pub longitude: f64,
    /// What the settings keep of it (see [`kept`]).
    pub kept: String,
}

impl Place {
    fn new(name: String, latitude: f64, longitude: f64) -> Self {
        let kept = format!("{name} ({latitude:.4}, {longitude:.4})");
        Self {
            name,
            latitude,
            longitude,
            kept,
        }
    }
}

/// The places called `query`, the best known first, named in `language`
/// ("es", "en"…). Blocks on the network.
pub fn search(query: &str, language: &str) -> Result<Vec<Place>, String> {
    let query = query.trim();
    // The service answers nothing to a single letter.
    if query.chars().count() < 2 {
        return Ok(Vec::new());
    }
    let language: String = language
        .chars()
        .filter(char::is_ascii_alphabetic)
        .take(2)
        .collect();
    let body = get(
        "geocoding-api.open-meteo.com",
        &format!(
            "/v1/search?name={}&count={MOST}&language={}&format=json",
            percent_encode(query),
            if language.is_empty() { "en" } else { &language },
        ),
        256 * 1024,
    )?;
    let answer: Value = serde_json::from_slice(&body).map_err(|e| format!("places: {e}"))?;
    Ok(places(&answer))
}

/// The places in the service's answer; it has no list when it found none.
fn places(answer: &Value) -> Vec<Place> {
    let mut found: Vec<Place> = Vec::new();
    for item in answer
        .get("results")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let part = |key: &str| item.get(key).and_then(Value::as_str).unwrap_or_default();
        let at = |key: &str| item.get(key).and_then(Value::as_f64);
        let (Some(latitude), Some(longitude)) = (at("latitude"), at("longitude")) else {
            continue;
        };
        let mut name: Vec<&str> = Vec::new();
        for part in [part("name"), part("admin1"), part("country")] {
            // A city that is a region of its own is named once.
            if !part.is_empty() && !name.contains(&part) {
                name.push(part);
            }
        }
        if name.is_empty() {
            continue;
        }
        let place = Place::new(name.join(", "), latitude, longitude);
        if !found.contains(&place) {
            found.push(place);
        }
    }
    found
}

/// The place a line of the settings tells whole: its name and where it is.
/// `None` for a bare name, written by hand, that has to be looked for.
#[must_use]
pub fn kept(line: &str) -> Option<Place> {
    let (name, at) = line.trim().strip_suffix(')')?.rsplit_once('(')?;
    let (latitude, longitude) = at.split_once(',')?;
    let latitude: f64 = latitude.trim().parse().ok()?;
    let longitude: f64 = longitude.trim().parse().ok()?;
    let name = name.trim();
    (!name.is_empty() && latitude.abs() <= 90.0 && longitude.abs() <= 180.0)
        .then(|| Place::new(name.to_string(), latitude, longitude))
}

fn percent_encode(text: &str) -> String {
    text.bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_that_share_a_name_are_told_apart() {
        let answer = serde_json::json!({ "results": [
            { "name": "Springfield", "admin1": "Missouri", "country": "Estados Unidos",
              "latitude": 37.21533, "longitude": -93.29824 },
            { "name": "Springfield", "admin1": "Illinois", "country": "Estados Unidos",
              "latitude": 39.80172, "longitude": -89.64371 },
            { "name": "Singapur", "country": "Singapur", "latitude": 1.28967, "longitude": 103.85007 },
            { "name": "nowhere" },
        ] });
        let names: Vec<String> = places(&answer).into_iter().map(|p| p.name).collect();
        assert_eq!(
            names,
            [
                "Springfield, Missouri, Estados Unidos",
                "Springfield, Illinois, Estados Unidos",
                "Singapur"
            ]
        );
        assert!(places(&serde_json::json!({ "generationtime_ms": 0.5 })).is_empty());
    }

    #[test]
    fn a_kept_place_comes_back_whole_and_a_bare_name_does_not() {
        let place = Place::new("Cali, Valle del Cauca, Colombia".into(), 3.43722, -76.5225);
        assert_eq!(
            place.kept,
            "Cali, Valle del Cauca, Colombia (3.4372, -76.5225)"
        );
        let back = kept(&place.kept);
        assert_eq!(
            back.as_ref().map(|p| p.name.as_str()),
            Some(place.name.as_str())
        );
        assert_eq!(
            back.map(|p| (p.latitude, p.longitude)),
            Some((3.4372, -76.5225))
        );
        for bare in [
            "",
            "Cali",
            "Washington (DC)",
            "(3.4, -76.5)",
            "Cali (3.4)",
            "Cali (NaN, 1)",
            "Cali (300, 1)",
        ] {
            assert_eq!(kept(bare), None, "{bare}");
        }
    }

    #[test]
    fn a_name_travels_encoded() {
        assert_eq!(percent_encode("Bogotá & co"), "Bogot%C3%A1%20%26%20co");
    }

    #[test]
    #[ignore = "goes online"]
    fn finds_real_places() -> Result<(), String> {
        let found = search("Medellín", "es")?;
        println!("{found:#?}");
        assert!(found.iter().any(|p| p.name.contains("Colombia")));
        assert!(search("zzqqxxzz", "es")?.is_empty());
        Ok(())
    }
}
