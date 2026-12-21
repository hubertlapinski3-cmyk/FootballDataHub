//! The league/season configuration, embedded from `scripts/leagues.json` (the Python ingest's source of
//! truth) so the app never needs a scripts folder next to it to know the season or which leagues are on.

/// `scripts/leagues.json`, verbatim.
pub const LEAGUES_JSON: &str = include_str!("../../../scripts/leagues.json");

fn parsed() -> serde_json::Value {
    serde_json::from_str(LEAGUES_JSON).unwrap_or(serde_json::Value::Null)
}

/// Season label ("2026-27").
pub fn season() -> String {
    parsed()["season"].as_str().unwrap_or("2026-27").to_string()
}

/// Slugs of the leagues the ingest fetches: enabled and with a WhoScored page filled in.
pub fn enabled_slugs() -> Vec<String> {
    parsed()["leagues"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|l| l["enabled"].as_bool() != Some(false) && l["url"].as_str().is_some_and(|u| !u.is_empty()))
        .filter_map(|l| l["slug"].as_str().map(String::from))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn embedded_config_is_the_top5() {
        assert_eq!(season(), "2026-27");
        assert_eq!(enabled_slugs(), ["premier-league", "la-liga", "bundesliga", "serie-a", "ligue-1"]);
    }
}
