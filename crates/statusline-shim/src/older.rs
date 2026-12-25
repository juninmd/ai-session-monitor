//! Recognizes a reading that an idle session is repeating. Every Claude Code session keeps the
//! limits of its own last API response and pipes them again on each redraw, with the windows that
//! have reset since left out. All sessions share one recording, so without this check a terminal
//! nobody used for hours removes the open 5-hour window and brings an older weekly number back.

use serde_json::{Map, Value};

/// The same reset can be stated a little apart by two responses.
const SAME_RESET_SECS: u64 = 120;

/// True only when `payload` must predate `recorded`: it lacks a window the recording still has
/// open, and nothing in it is news (every window it carries is in the recording, in the same
/// pass, with at least as much use). A response from another account or plan, or one with any
/// higher number, never matches, so it replaces the recording as before.
pub fn predates(payload: &Value, recorded: &Value, now: i64) -> bool {
    let (Some(payload), Some(recorded)) = (payload.as_object(), recorded.as_object()) else {
        return false;
    };
    let lacks_open_window =
        recorded.iter().any(|(name, window)| is_open(window, now) && !payload.contains_key(name));
    lacks_open_window && payload.iter().all(|(name, window)| no_news(window, recorded.get(name)))
}

fn is_open(window: &Value, now: i64) -> bool {
    resets_at(window).is_some_and(|reset| reset > now)
}

fn no_news(window: &Value, recorded: Option<&Value>) -> bool {
    let Some(recorded) = recorded else { return false };
    let same_pass = match (resets_at(window), resets_at(recorded)) {
        (Some(a), Some(b)) => a.abs_diff(b) <= SAME_RESET_SECS,
        _ => false,
    };
    let used = |of: &Value| fields(of)?.get("used_percentage")?.as_f64();
    same_pass && used(window).zip(used(recorded)).is_some_and(|(now, before)| now <= before)
}

fn resets_at(window: &Value) -> Option<i64> {
    let stated = fields(window)?.get("resets_at")?;
    stated.as_i64().or_else(|| stated.as_f64().map(|secs| secs as i64))
}

fn fields(window: &Value) -> Option<&Map<String, Value>> {
    window.as_object()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const NOW: i64 = 1_800_000_000;
    const FIVE: i64 = NOW + 2 * 3600;
    const WEEK: i64 = NOW + 3 * 86_400;

    fn window(used: f64, resets_at: i64) -> Value {
        json!({ "used_percentage": used, "resets_at": resets_at })
    }

    fn recorded() -> Value {
        json!({ "five_hour": window(30.0, FIVE), "seven_day": window(62.0, WEEK) })
    }

    #[test]
    fn an_idle_session_repeating_only_its_old_week_predates_the_recording() {
        for old_week in [window(40.0, WEEK), window(62.0, WEEK), window(40.0, WEEK - 1)] {
            let payload = json!({ "seven_day": old_week });
            assert!(predates(&payload, &recorded(), NOW), "{payload}");
        }
    }

    #[test]
    fn anything_new_in_the_payload_makes_it_the_current_reading() {
        for (payload, why) in [
            (json!({ "seven_day": window(63.0, WEEK) }), "more use in the same pass"),
            (json!({ "seven_day": window(3.0, WEEK + 7 * 86_400) }), "the next week"),
            (json!({ "seven_day": window(10.0, WEEK - 86_400) }), "another account's week"),
            (json!({ "spend_limit": window(5.0, WEEK) }), "another kind of limit"),
            (json!({ "seven_day": { "used_percentage": 10 } }), "no reset to compare"),
            (json!({ "seven_day": "soon" }), "not a window"),
        ] {
            assert!(!predates(&payload, &recorded(), NOW), "{why}");
        }
    }

    #[test]
    fn a_payload_with_every_open_window_replaces_the_recording_even_with_lower_numbers() {
        // A plan change or a courtesy reset may lower the use: the newest response is right.
        let payload = json!({ "five_hour": window(2.0, FIVE), "seven_day": window(5.0, WEEK) });
        assert!(!predates(&payload, &recorded(), NOW));
    }

    #[test]
    fn a_window_that_already_reset_is_not_missed() {
        let payload = json!({ "seven_day": window(62.0, WEEK) });
        assert!(!predates(&payload, &recorded(), FIVE), "its 5-hour window ended by now");
    }
}
