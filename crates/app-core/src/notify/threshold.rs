//! Usage-threshold alerts: one toast per window per crossing, per reset epoch. The fired state
//! lives in memory like the other notification state; a reading seen for the first time after a
//! start only sets the baseline, so a restart never repeats a toast.

use std::collections::HashMap;

use usage_model::status::is_expired;
use usage_model::{HarnessId, Settings, Snapshot, ViewState};

use super::{Notification, text};
use crate::epoch::same_epoch;

type Key = (HarnessId, String);

/// What was told about one pass of a window. A reading of another pass re-arms the window.
struct Told {
    /// The pass's reset as last stated: a provider may re-state it a few seconds apart.
    resets_at: Option<i64>,
    /// Highest threshold already told (or baselined).
    level: u8,
}

#[derive(Default)]
pub(crate) struct ThresholdState {
    fired: HashMap<Key, Told>,
}

impl ThresholdState {
    /// Alerts for the crossings between `prev` and `next`; a jump over several thresholds tells
    /// only the highest. Unknown percentages, stale views and expired windows never alert.
    pub(crate) fn plan(
        &mut self,
        prev: Option<&Snapshot>,
        next: &Snapshot,
        settings: &Settings,
        now_secs: i64,
    ) -> Vec<Notification> {
        let levels = &settings.general.alert_thresholds;
        if levels.is_empty() {
            self.fired.clear();
            return Vec::new();
        }
        let mut planned = Vec::new();
        for view in next.views.iter().filter(|v| v.state == ViewState::Ready && !v.stale) {
            let before = prev.and_then(|p| p.views.iter().find(|b| b.id == view.id));
            let before = before.filter(|b| b.state == ViewState::Ready);
            for window in view.windows.iter().filter(|w| !is_expired(w, now_secs)) {
                let Some(used) = window.used_pct else { continue };
                let Some(&level) = levels.iter().rev().find(|&&t| f64::from(t) <= used) else {
                    continue;
                };
                let key = (view.id, window.id.clone());
                let known = before.is_some_and(|b| b.windows.iter().any(|w| w.id == window.id));
                let last = self.fired.get(&key);
                let told =
                    last.filter(|t| same_epoch(t.resets_at, window.resets_at)).map(|t| t.level);
                let highest = told.map_or(level, |t| t.max(level));
                self.fired.insert(key, Told { resets_at: window.resets_at, level: highest });
                if known && told.is_none_or(|t| level > t) {
                    planned.push(text::threshold(
                        settings.general.language,
                        view.id,
                        window,
                        level,
                        used,
                        now_secs,
                    ));
                }
            }
        }
        self.fired.retain(|key, told| shown(next, key, told.resets_at));
        planned
    }
}

/// Whether `snapshot` still has that pass of the window, so its state is still needed.
fn shown(snapshot: &Snapshot, key: &Key, resets_at: Option<i64>) -> bool {
    let ready = snapshot.views.iter().filter(|v| v.id == key.0 && v.state == ViewState::Ready);
    ready.flat_map(|v| &v.windows).any(|w| w.id == key.1 && same_epoch(w.resets_at, resets_at))
}

#[cfg(test)]
mod tests;
