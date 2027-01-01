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

/// Where a league's fixtures are on WhoScored.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct LeagueConfig {
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub url: String,
    #[serde(default = "on")]
    pub enabled: bool,
    #[serde(default)]
    pub region_id: u32,
    #[serde(default)]
    pub tournament_id: u32,
    #[serde(default)]
    pub season_id: u32,
    #[serde(default)]
    pub stage_id: u32,
    #[serde(default)]
    pub stages: Vec<Stage>,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct Stage {
    pub stage_id: u32,
}

fn on() -> bool {
    true
}

impl LeagueConfig {
    /// Every stage of the season: the regular season plus any split or play-offs.
    pub fn stage_ids(&self) -> Vec<String> {
        if self.stages.is_empty() { vec![self.stage_id.to_string()] } else { self.stages.iter().map(|s| s.stage_id.to_string()).collect() }
    }
}

/// The leagues the ingest fetches, with their WhoScored ids.
pub fn enabled() -> Vec<LeagueConfig> {
    let all: Vec<LeagueConfig> = serde_json::from_value(parsed()["leagues"].clone()).unwrap_or_default();
    all.into_iter().filter(|l| l.enabled && !l.url.is_empty() && l.season_id > 0).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn embedded_config_is_the_top5() {
        assert_eq!(season(), "2026-27");
        assert_eq!(enabled_slugs(), ["premier-league", "la-liga", "bundesliga", "serie-a", "ligue-1"]);
        let l = enabled();
        assert_eq!(l.iter().map(|l| l.slug.clone()).collect::<Vec<_>>(), enabled_slugs());
        assert_eq!((l[2].region_id, l[2].tournament_id, l[2].season_id, l[2].stage_ids()), (81, 3, 11217, vec!["25666".to_string()]));
    }
}
