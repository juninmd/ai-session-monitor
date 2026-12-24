//! Sources re-state one reset a second apart between reads (`22:59:59.861Z`, then `23:00:00Z`).
//! It is still one pass of the window, so every alert about it is told once.

use app_core::NotificationKind;
use usage_model::HarnessId;

use crate::collector::{FakeCollector, Step};
use crate::rig::{Rig, rig, seconds};
use crate::views::ready_resetting;

const CODEX: HarnessId = HarnessId::Codex;

/// `(used percentage, seconds from the start to the stated reset)`, one per poll.
async fn reading(
    script: &[(f64, i64)],
    edit: impl FnOnce(&mut usage_model::settings::GeneralSettings),
) -> Rig {
    let steps: Vec<Step> =
        script.iter().map(|&(used, at)| Step::View(ready_resetting(CODEX, used, at))).collect();
    let last = steps.last().cloned().unwrap_or(Step::Hang);
    let source = FakeCollector::scripted(CODEX, steps, last);
    rig().settings(|s| edit(&mut s.general)).collector(source).start().await
}

fn kinds(rig: &Rig) -> Vec<NotificationKind> {
    rig.sink.notices().iter().map(|notice| notice.kind).collect()
}

#[tokio::test(start_paused = true)]
async fn a_usage_threshold_is_told_once() {
    let script = [(70.0, 9000), (81.0, 9000), (82.0, 8999), (83.0, 9000), (84.0, 8999)];
    let rig = reading(&script, |general| general.alert_thresholds = vec![80, 95]).await;
    rig.at(seconds(300)).await;

    assert!(rig.fake(CODEX).count() >= script.len(), "every reading arrived");
    assert_eq!(kinds(&rig), [NotificationKind::ThresholdCrossed]);
}

#[tokio::test(start_paused = true)]
async fn a_reset_the_clock_announced_is_not_told_again_by_a_late_reading() {
    // Hourly polls: told by the clock at 610, the old pass one second off at 3600, free at 7200.
    let script = [(100.0, 610), (100.0, 609), (5.0, 7200 + 18_000)];
    let rig = reading(&script, |general| {
        general.interval_secs = 3600;
        general.notify_on_reset = true;
    })
    .await;
    rig.at(seconds(7300)).await;

    assert_eq!(rig.fake(CODEX).count(), 3);
    assert_eq!(kinds(&rig), [NotificationKind::WindowReset]);
}
