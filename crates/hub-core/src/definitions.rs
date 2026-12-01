//! Metric definitions shipped with the app, so Compare and tooltips work offline. Each entry states what the number
//! counts in this app's own implementation (`derive/metrics.rs`), and names the public definition it follows.
//! Wording and sources were checked against the football-docs metric cards (https://github.com/withqwerty/football-docs).

use crate::derive::metrics::PpdaVariant;

pub struct Definition {
    pub id: &'static str,
    pub name: &'static str,
    /// Compare labels and aliases that resolve to this entry (lowercase)
    pub labels: &'static [&'static str],
    /// one sentence, for tooltips and the line under a Compare row
    pub short: &'static str,
    /// what is counted, exactly
    pub long: &'static str,
    pub source: &'static str,
}

pub static DEFINITIONS: &[Definition] = &[
    Definition {
        id: "ppda",
        name: "PPDA (passes allowed per defensive action)",
        labels: &["ppda", "passes per defensive action"],
        short: "Opponent passes per defensive action in the pressing zone. Lower means more pressing.",
        long: "The opponent's passes divided by the pressing team's tackles, interceptions, challenges (failed tackles) and fouls, both counted in the pressing team's attacking 60% of the pitch. A team with no counted action has no value. Public definitions differ in the zone and in whether failed passes count, so values from different definitions are not comparable. This app offers two: Standard (Trainor 2014) counts all opponent passes, Hudl StatsBomb counts completed opponent passes only.",
        source: "Colin Trainor, StatsBomb blog, 30 July 2014; Hudl StatsBomb, Passes Per Defensive Action",
    },
    Definition {
        id: "field_tilt",
        name: "Field tilt",
        labels: &["field tilt", "field tilt %"],
        short: "Share of both teams' final-third passes that one team made.",
        long: "The team's passes that start in the final third (x of 70 or more on a 100-long pitch, in the team's own attacking direction) divided by all final-third passes of both teams. 50% is an even game; above 50% the team plays more of the game in the opponent's third.",
        source: "Opta Analyst field tilt; football-docs metric card field_tilt",
    },
    Definition {
        id: "xg",
        name: "xG (expected goals)",
        labels: &["xg", "npxg", "expected goals"],
        short: "The chance that a shot becomes a goal, from where and how it was taken.",
        long: "Each shot gets a probability from the in-house logistic model trained on StatsBomb Open Data (distance, angle, body part, situation). Team xG is the sum over its shots; npxG leaves penalties out. It does not use the shooter or the goalkeeper.",
        source: "In-house model on StatsBomb Open Data; football-docs metric cards xg and npxg",
    },
    Definition {
        id: "xgot",
        name: "xGOT (expected goals on target)",
        labels: &["xgot", "psxg", "post-shot xg"],
        short: "The chance a shot on target becomes a goal, once its placement is known.",
        long: "Post-shot expected goals: only shots on target count, and the value uses where the ball was heading (goal-mouth placement) as well as the chance quality. Comparing xGOT with xG shows shot placement and the goalkeeper's work. Where the source feed has its own per-shot value it is used and recorded as a fallback note; otherwise the in-house placement model supplies it.",
        source: "In-house PSxG model; FotMob / SofaScore per-shot values where available",
    },
    Definition {
        id: "progressive_passes",
        name: "Progressive passes and carries",
        labels: &["progressive passes", "progressive actions", "progressive carries"],
        short: "Completed passes and carries that move the ball clearly toward the opponent's goal.",
        long: "A completed pass or carry that starts at x of 35 or more, ends at least 5 m further up the pitch and cuts the distance to the goal by 25% or more, or one that enters the penalty area from outside it. Corners, throw-ins, goal kicks and kick-offs are left out.",
        source: "football-docs metric cards progressive_passes and progressive_carries (threshold variants differ by provider)",
    },
    Definition {
        id: "line_breaking",
        name: "Line-breaking passes",
        labels: &["line-breaking", "line-breaking passes"],
        short: "Open-play passes that move 10 m or more forward past the opponent's midfield (event-only approximation).",
        long: "An open-play, non-cross pass that gains at least 10 m, ends at x of 35 or more, starts below x of 88.5 and touches the central channel at either end. Shown as completed / attempted. This is an event-data approximation: without tracking data the opponent's lines cannot be seen.",
        source: "In-house event approximation",
    },
    Definition {
        id: "high_regains",
        name: "High regains",
        labels: &["high regains"],
        short: "Open-play ball wins in the attacking 40% of the pitch.",
        long: "A tackle, interception, recovery or similar ball win by the team at x of 63 or more that is not from a restart. Each regain records what followed within the possession (a shot, a box touch or nothing) and what the opponent did in the 5 seconds before (loose touch, failed pass, dispossession).",
        source: "In-house definition; compare football-docs notes on high turnovers",
    },
    Definition {
        id: "big_chances",
        name: "Big chances",
        labels: &["big chances", "big chance"],
        short: "A shot the feed marks as a big chance, or any shot worth 0.12 xG or more.",
        long: "Opta's big-chance qualifier (WhoScored shows it) or an in-house xG of 0.12 or more, whichever applies, counted once per shot.",
        source: "Opta qualifier 'Big Chance'; in-house threshold",
    },
    Definition {
        id: "box_entries",
        name: "Box entries",
        labels: &["box entries"],
        short: "Completed passes or carries into the penalty area from outside it, corners excluded.",
        long: "Each completed pass or carry whose start is outside the penalty area and whose end is inside. Entries followed by a shot in the same possession are marked on the boards.",
        source: "In-house definition",
    },
    Definition {
        id: "xt",
        name: "Pass xT (expected threat)",
        labels: &["pass xt", "xt", "expected threat"],
        short: "How much a pass raises the chance of scoring soon, from where the ball moves.",
        long: "Expected threat values each zone of a 16 by 12 grid by the chance of scoring within the next actions from there, learned by value iteration. A pass or carry earns the difference between the value of where it ends and where it starts; only positive gains are summed.",
        source: "Karun Singh, Introducing Expected Threat (2018); football-docs metric card xt",
    },
    Definition {
        id: "counterpress",
        name: "Counterpress",
        labels: &["counterpress"],
        short: "Regains within 5 seconds of losing the ball.",
        long: "Shown as regained / lost: possessions lost where the team wins the ball back within 5 seconds.",
        source: "In-house definition",
    },
    Definition {
        id: "transitions",
        name: "Transitions",
        labels: &["transitions"],
        short: "Open-play regains that turn into a fast attack.",
        long: "An open-play regain followed by a forward move of at least 20 m, a final-third entry or a shot within the possession.",
        source: "In-house definition",
    },
    Definition {
        id: "vaep",
        name: "VAEP",
        labels: &["vaep"],
        short: "The change in scoring minus conceding chances an action causes.",
        long: "Valuing Actions by Estimating Probabilities: a logistic pair of models estimates the chance of scoring and of conceding in the next 10 actions; an action is worth the change in the first minus the change in the second.",
        source: "Decroos et al., Actions Speak Louder than Goals (KDD 2019); football-docs metric card vaep",
    },
];

/// Entry by id.
pub fn get(id: &str) -> Option<&'static Definition> {
    DEFINITIONS.iter().find(|d| d.id == id)
}

/// Entry for a Compare label or alias, case-insensitive.
pub fn by_label(label: &str) -> Option<&'static Definition> {
    let l = label.trim().to_lowercase();
    DEFINITIONS.iter().find(|d| d.id == l || d.labels.contains(&l.as_str()))
}

/// One line for a Compare row or tooltip. PPDA names the active variant.
pub fn line(label: &str, variant: PpdaVariant) -> Option<String> {
    let d = by_label(label)?;
    Some(if d.id == "ppda" { format!("{} Active variant: {}.", d.short, variant.label()) } else { d.short.to_string() })
}

/// The full text of a tooltip: name, what is counted, source. PPDA names the active variant first.
pub fn tooltip(label: &str, variant: PpdaVariant) -> Option<String> {
    let d = by_label(label)?;
    let head = if d.id == "ppda" { format!("{}\nActive variant: {}\n\n", d.name, variant.label()) } else { format!("{}\n\n", d.name) };
    Some(format!("{head}{}\n\nSource: {}", d.long, d.source))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_compare_label_resolves() {
        for l in ["Goals", "xG", "xGOT", "Big chances", "Box entries", "Pass xT", "Progressive passes", "Line-breaking", "Field tilt %", "PPDA", "High regains", "Counterpress", "Transitions", "VAEP"] {
            if l == "Goals" {
                continue;
            }
            assert!(by_label(l).is_some(), "{l}");
        }
        assert!(by_label("progressive actions").is_some());
    }
    #[test]
    fn ppda_lines_name_the_active_variant() {
        assert!(line("PPDA", PpdaVariant::Standard).unwrap().contains("Standard (Trainor 2014): all opponent passes"));
        assert!(line("ppda", PpdaVariant::Hudl).unwrap().contains("Hudl StatsBomb: completed opponent passes only"));
        assert!(tooltip("PPDA", PpdaVariant::Hudl).unwrap().contains("Active variant: Hudl StatsBomb"));
        assert!(line("xG", PpdaVariant::Hudl).unwrap().len() > 10);
    }
    #[test]
    fn ids_are_unique_and_sources_named() {
        let mut ids: Vec<&str> = DEFINITIONS.iter().map(|d| d.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), DEFINITIONS.len());
        assert!(DEFINITIONS.iter().all(|d| !d.source.is_empty() && !d.short.is_empty()));
    }
}
