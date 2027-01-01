//! Opta (Stats Perform F24) event-type and qualifier IDs, as WhoScored's `matchCentreData` carries them in
//! `type.value`. The WhoScored parser identifies events and qualifiers by these IDs first and falls back to the
//! `displayName` text, so a feed that sends only numbers (or renames a label) still parses the same way.
//! IDs and meanings were checked against the football-docs Opta pages (event-types, qualifiers, coordinate-system).

use serde_json::Value;

/// Event types the parser reads: (typeId, the name `whoscored::parse` matches on).
pub const EVENT_TYPES: &[(u64, &str)] = &[
    (1, "Pass"),
    (2, "OffsidePass"),
    (3, "TakeOn"),
    (4, "Foul"),
    (7, "Tackle"),
    (8, "Interception"),
    (10, "Save"),
    (11, "Claim"),
    (12, "Clearance"),
    (13, "MissedShots"),
    (14, "ShotOnPost"),
    (15, "SavedShot"),
    (16, "Goal"),
    (17, "Card"),
    (18, "SubstitutionOff"),
    (19, "SubstitutionOn"),
    (41, "Punch"),
    (44, "Aerial"),
    (45, "Challenge"),
    (49, "BallRecovery"),
    (50, "Dispossessed"),
    (51, "Error"),
    (52, "KeeperPickup"),
    (54, "Smother"),
    (59, "KeeperSweeper"),
    (61, "BallTouch"),
    (74, "BlockedPass"),
];

/// Types Opta removed: never analysed (43 deleted event, 84 deleted after a VAR review).
pub const DELETED_TYPES: [u64; 2] = [43, 84];

/// Shot event types: 13 miss, 14 post, 15 attempt saved, 16 goal.
pub const SHOT_TYPES: [u64; 4] = [13, 14, 15, 16];

/// Qualifiers the parser reads: (qualifier id, the name `whoscored::parse` matches on).
pub const QUALIFIERS: &[(u64, &str)] = &[
    (1, "Longball"),
    (2, "Cross"),
    (3, "HeadPass"),
    (4, "Throughball"),
    (5, "FreekickTaken"),
    (6, "CornerTaken"),
    (9, "Penalty"),
    (15, "Head"),
    (20, "RightFoot"),
    (21, "OtherBodyPart"),
    (26, "DirectFreekick"),
    (28, "OwnGoal"),
    (31, "Yellow"),
    (32, "SecondYellow"),
    (33, "Red"),
    (72, "LeftFoot"),
    (82, "Blocked"),
    (102, "GoalMouthY"),
    (103, "GoalMouthZ"),
    (107, "ThrowIn"),
    (124, "GoalKick"),
    (140, "PassEndX"),
    (141, "PassEndY"),
    (154, "IntentionalAssist"),
    (210, "KeyPass"),
    (214, "BigChance"),
    (279, "KickOff"),
    (328, "FirstTouch"),
];

pub fn event_name_of(id: u64) -> Option<&'static str> {
    EVENT_TYPES.iter().find(|(i, _)| *i == id).map(|(_, n)| *n)
}

pub fn qualifier_name_of(id: u64) -> Option<&'static str> {
    QUALIFIERS.iter().find(|(i, _)| *i == id).map(|(_, n)| *n)
}

/// The name of an event: from `type.value` when it is a known Opta ID, else its `displayName`.
/// Deleted events come back as "Deleted".
pub fn event_name(e: &Value) -> String {
    if let Some(id) = e["type"]["value"].as_u64() {
        if DELETED_TYPES.contains(&id) {
            return "Deleted".into();
        }
        if let Some(n) = event_name_of(id) {
            return n.to_string();
        }
    }
    e["type"]["displayName"].as_str().unwrap_or("").to_string()
}

/// Names of a qualifier: the one for its Opta ID, and its `displayName` when that differs (a label this app also reads).
pub fn qualifier_names(q: &Value) -> Vec<String> {
    let mut v = vec![];
    if let Some(n) = q["type"]["value"].as_u64().and_then(qualifier_name_of) {
        v.push(n.to_string());
    }
    if let Some(d) = q["type"]["displayName"].as_str() {
        if !d.is_empty() && !v.iter().any(|x| x == d) {
            v.push(d.to_string());
        }
    }
    v
}
