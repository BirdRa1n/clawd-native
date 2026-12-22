//! The Footprints (Recap) tab, as upstream `settings-tab-recap.js`: its recording switch and
//! the button that clears what was recorded. The summary above them is drawn by the app from
//! `extras::recap`.

use crate::tabs::{button, row, section, switch};
use crate::{Command, Tab};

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
