//! When two readings speak of the same pass of a window. The moment a pass resets names it, but
//! providers re-state that moment a little apart between reads (`22:59:59.861Z`, then `23:00:00Z`)
//! or give only the time left, so it is compared with a tolerance and never for equality.

/// Windows are far longer than this, so two resets this close belong to one pass.
const TOLERANCE_SECS: i64 = 120;

pub(crate) fn same_reset(a: i64, b: i64) -> bool {
    a.abs_diff(b) <= TOLERANCE_SECS.unsigned_abs()
}

/// `same_reset` for windows that may state no reset: unknown only matches unknown.
pub(crate) fn same_epoch(a: Option<i64>, b: Option<i64>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => same_reset(a, b),
        (None, None) => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reset_restated_up_to_two_minutes_apart_is_the_same_pass() {
        assert!(same_reset(1_000, 1_000) && same_reset(1_000, 999) && same_reset(1_000, 1_120));
        assert!(!same_reset(1_000, 1_121) && !same_reset(1_121, 1_000));
        assert!(!same_reset(i64::MIN, i64::MAX), "absurd values never overflow");
    }

    #[test]
    fn an_unknown_reset_only_matches_another_unknown_one() {
        assert!(same_epoch(None, None) && same_epoch(Some(5), Some(6)));
        assert!(!same_epoch(None, Some(5)) && !same_epoch(Some(5), None));
    }
}
