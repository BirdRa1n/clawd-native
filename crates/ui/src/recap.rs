//! The Footprints (Recap) tab, as upstream `settings-tab-recap.js`: its recording switch and
//! the button that clears what was recorded. The summary above them is drawn by the app from
//! `extras::recap`.

use crate::tabs::{button, row, section, switch};
use crate::{Command, Tab};

/// `extras::recap`'s periods and their names.
pub const PERIODS: [(&str, &str); 4] = [
    ("today", "recapPeriod_today"),
    ("week", "recapPeriod_week"),
    ("month", "recapPeriod_month"),
    ("year", "recapPeriod_year"),
];
/// In the order of a line of the summary.
pub const METRICS: [&str; 3] = ["recapMetricTurns", "recapMetricTools", "recapMetricSignals"];
/// When nothing was recorded yet.
pub const NOTHING_YET: &str = "recapEmptyBody";

pub(crate) fn tab() -> Tab {
    Tab {
        id: "recap",
        title: "sidebarRecap",
        subtitle: Some("recapSubtitle"),
        sections: vec![section(
            "recapPrivacyTitle",
            vec![
                row("recapRecordingLabel", switch("recapEnabled")).described("recapRecordingDesc"),
                row(
                    "recapClearLabel",
                    button(Command::ClearRecap, "recapClearAction"),
                )
                .described("recapClearDesc"),
            ],
        )],
    }
}
