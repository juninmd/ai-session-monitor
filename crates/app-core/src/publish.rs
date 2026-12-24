//! Turns hub changes into `snapshot_changed` events: only when the content really changed, at
//! most one per `EMIT_MIN_GAP`, with a trailing emit so the last change is never lost. Also the
//! one place that tells a reset the clock announced, so a reading confirming it stays quiet.

use tokio::time::Instant;
use usage_model::{HarnessView, Settings, Snapshot};

use crate::notify::{self, Notification, PaceState, ResetKey, ThresholdState};
use crate::shared::Shared;
use crate::timing::EMIT_MIN_GAP;

#[derive(Default)]
pub(crate) struct Publisher {
    published: Option<Snapshot>,
    last_emit: Option<Instant>,
    /// When a change held back by the rate limit becomes due.
    flush_at: Option<Instant>,
    /// Resets announced by the clock, kept while the window is still shown out with that reset.
    told: Vec<ResetKey>,
    thresholds: ThresholdState,
    pace: PaceState,
}

impl Publisher {
    pub(crate) fn flush_at(&self) -> Option<Instant> {
        self.flush_at
    }

    /// The earliest reset of a window shown as out, which only the clock will report.
    pub(crate) fn next_lapse(&self, settings: &Settings, now_secs: i64) -> Option<i64> {
        notify::next_lapse(self.published.as_ref()?, settings, now_secs)
    }

    /// Emits the current snapshot if it differs from the last one emitted and the rate limit
    /// allows; otherwise schedules the emit. The first call always emits (the initial state).
    /// Then tells the resets that came due with no reading, after the snapshot they belong to.
    pub(crate) fn publish(&mut self, shared: &Shared) {
        let now_secs = shared.clock.now_secs();
        let views = shared.with_hub(|hub| hub.views_at(now_secs));
        // Judged against the snapshot the user saw, before the emit below replaces it.
        let lapsed = self.collect_lapsed(shared, &views, now_secs);
        self.emit_changes(shared, views, now_secs);
        announce(shared, lapsed.iter().map(|(at, note)| (*at, note)));
        if let Some(shown) = &self.published {
            self.told.retain(|key| notify::still_waiting(shown, key));
        }
    }

    /// Resets that came due with no reading behind them, marked told as they are taken.
    fn collect_lapsed(
        &mut self,
        shared: &Shared,
        views: &[HarnessView],
        now_secs: i64,
    ) -> Vec<(i64, Notification)> {
        let Some(shown) = &self.published else { return Vec::new() };
        let due = notify::lapsed_resets(shown, views, &shared.settings(), now_secs);
        // The reset's own moment decides quiet hours, not the moment the clock noticed it.
        due.into_iter()
            .filter_map(|(key, note)| {
                let at = key.2;
                let known = self.told.iter().any(|told| notify::same_key(told, &key));
                (!known).then(|| {
                    self.told.push(key);
                    (at, note)
                })
            })
            .collect()
    }

    fn emit_changes(&mut self, shared: &Shared, views: Vec<HarnessView>, now_secs: i64) {
        if self.published.as_ref().is_some_and(|last| last.views == views) {
            self.flush_at = None;
            return;
        }
        let now = Instant::now();
        if let Some(due) = self.last_emit.map(|at| at + EMIT_MIN_GAP)
            && now < due
        {
            self.flush_at = Some(due);
            return;
        }
        let snapshot = Snapshot { generated_at: now_secs, views };
        let settings = shared.settings();
        let mut notes = match &self.published {
            Some(previous) => {
                let planned = notify::plan(previous, &snapshot, &settings, now_secs);
                without_told(&mut self.told, previous, planned)
            }
            None => Vec::new(),
        };
        notes.extend(self.thresholds.plan(self.published.as_ref(), &snapshot, &settings, now_secs));
        notes.extend(self.pace.plan(self.published.as_ref(), &snapshot, &settings, now_secs));
        self.published = Some(snapshot.clone());
        self.last_emit = Some(now);
        self.flush_at = None;
        shared.sink.snapshot_changed(&snapshot);
        announce(shared, notes.iter().map(|note| (now_secs, note)));
    }
}

/// Hands the toasts to the shell, unless the user's quiet hours are on at `now_secs`. A held toast
/// is dropped, not queued: the snapshot still updates, and the window's markers are already spent.
fn announce<'a>(shared: &Shared, notes: impl IntoIterator<Item = (i64, &'a Notification)>) {
    let settings = shared.settings();
    let offset = shared.clock.utc_offset_secs();
    for (at, note) in notes {
        for run in crate::hooks::plan(note, &settings) {
            shared.sink.run_hook(&run);
        }
        if !notify::is_quiet(&settings.general, at, offset) {
            shared.sink.notify(note);
        }
    }
}

/// Drops a reset notice for a window whose reset the clock already announced; that mark is spent.
fn without_told(
    told: &mut Vec<ResetKey>,
    previous: &Snapshot,
    notes: Vec<Notification>,
) -> Vec<Notification> {
    let mut spent = |note: &Notification| {
        let Some(key) = notify::key_of(previous, note) else { return false };
        let at = told.iter().position(|known| notify::same_key(known, &key));
        at.map(|index| told.swap_remove(index)).is_some()
    };
    notes.into_iter().filter(|note| !spent(note)).collect()
}
