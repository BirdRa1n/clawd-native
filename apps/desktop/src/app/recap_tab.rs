//! What the Footprints tab shows of a period: the grid of its hours or days, and a line for each
//! tool. Picking a tool leaves only its own activity in the grid.

use super::App;
use super::settings_window::{Target, say};
use crate::remote::agent_name;
use extras::recap::{Cell, CellState, Grid, Row, depth, shown};
use extras::recap_time::{days_from_civil, parse_date};
use platform::native::{Input, PageRow, PageSection, Square, Squares};
use ui::Lang;

/// What is picked in the tab.
#[derive(Default)]
pub(super) struct View {
    period: usize,
    agent: Option<String>,
    /// The tools of the list, in its order after *All*.
    agents: Vec<String>,
}

fn word(lang: Lang, words: &str, at: usize) -> String {
    say(lang, words)
        .split(' ')
        .nth(at)
        .unwrap_or_default()
        .to_owned()
}

/// `Mon, Jun 15` or `seg, 15 jun`.
fn day_name(lang: Lang, date: &str) -> String {
    let Some((year, month, day)) = parse_date(date) else {
        return date.to_owned();
    };
    let weekday = (days_from_civil(year, month, day) + 3).rem_euclid(7);
    let weekday = word(lang, "ownWeekdays", weekday as usize);
    let month = word(lang, "ownMonths", month as usize - 1);
    match lang {
        Lang::Portuguese => format!("{weekday}, {day} {month}"),
        _ => format!("{weekday}, {month} {day}"),
    }
}

fn hint(lang: Lang, cell: &Cell, agent: Option<&str>) -> String {
    let mut when = day_name(lang, &cell.date);
    if let Some(hour) = cell.hour {
        when += &format!(" {hour:02}:00");
    }
    let key = match cell.state {
        CellState::Blank => return String::new(),
        CellState::Activity => "recapCellActivity",
        CellState::Future => "recapCellFuture",
        CellState::NotStarted => "recapCellNotStarted",
        CellState::Gap => "recapCellGap",
        CellState::Nothing => "ownRecapNothing",
    };
    let count = cell.count(agent);
    let mut said = say(lang, key)
        .replace("{when}", &when)
        .replace("{count}", &count.to_string());
    if cell.state == CellState::Activity && agent.is_none() {
        for (agent, count) in &cell.counts {
            said += &format!("\n{}: {count}", agent_name(agent));
        }
    }
    said
}

/// The grid as the window draws it.
fn squares(lang: Lang, period: usize, grid: &Grid, agent: Option<&str>) -> Squares {
    let most = (grid.cells.iter().map(|cell| cell.count(agent)).max()).unwrap_or(0);
    let bars = period == 0;
    let square = |cell: &Cell| {
        let count = cell.count(agent);
        Square {
            shown: cell.state != CellState::Blank,
            faint: matches!(
                cell.state,
                CellState::Future | CellState::NotStarted | CellState::Gap
            ),
            level: match bars {
                true => count as f64 / most.max(1) as f64,
                false => f64::from(depth(count)) / 3.0,
            },
            text: match (period, cell.date.rsplit('-').next()) {
                (2, Some(day)) => day.trim_start_matches('0').to_owned(),
                _ => String::new(),
            },
            now: period == 2 && cell.date == grid.today,
            hint: hint(lang, cell, agent),
        }
    };
    let every = |step: usize| {
        let name = move |hour: usize| match hour % step {
            0 => format!("{hour:02}"),
            _ => String::new(),
        };
        (0..24).map(name).collect()
    };
    let columns = match period {
        0 => every(3),
        1 => every(6),
        2 => (0..7).map(|at| word(lang, "ownWeekdays", at)).collect(),
        _ => (1..=31)
            .map(|day| match day % 5 {
                0 => day.to_string(),
                _ => String::new(),
            })
            .collect(),
    };
    let rows = match period {
        1 => (grid.cells.iter().step_by(24))
            .map(|cell| day_name(lang, &cell.date))
            .collect(),
        3 => (0..12).map(|at| word(lang, "ownMonths", at)).collect(),
        _ => Vec::new(),
    };
    Squares {
        columns,
        rows,
        bars,
        cells: grid.cells.iter().map(square).collect(),
    }
}

fn agent_line(lang: Lang, row: &Row) -> String {
    let counts = [row.turns_completed, row.tool_calls, Some(row.activity)];
    let said: Vec<String> = (ui::METRICS.iter().zip(counts))
        .map(|(key, count)| format!("{}: {}", say(lang, key), shown(count)))
        .collect();
    said.join(" · ")
}

/// Its rows, and the tools of the list.
fn sections(
    lang: Lang,
    view: &mut View,
    first: usize,
    grid: &Grid,
    since: &str,
    agents: &[Row],
) -> Vec<PageSection> {
    view.agents = agents.iter().map(|row| row.agent.clone()).collect();
    // One with nothing in this period cannot stand out in it.
    let agent = (view.agent.as_deref()).filter(|agent| view.agents.iter().any(|it| it == agent));
    let mut names = vec![say(lang, "ownRecapAll")];
    names.extend((view.agents.iter()).map(|agent| agent_name(agent)));
    let picked = agent.and_then(|agent| view.agents.iter().position(|it| it == agent));
    let row = |id: usize, label: String, description: String, input: Input| PageRow {
        id: first + id,
        label,
        description,
        input,
        enabled: true,
    };
    let kind = match view.period {
        0 => "recapTimelineTodayBars",
        1 => "recapTimelineHours",
        _ => "recapTimelineDays",
    };
    let top = vec![
        row(
            0,
            say(lang, "recapPeriodLabel"),
            String::new(),
            Input::Choice {
                options: ui::PERIODS.iter().map(|(_, key)| say(lang, key)).collect(),
                picked: view.period,
            },
        ),
        row(
            1,
            say(lang, "ownRecapHighlight"),
            String::new(),
            Input::Choice {
                options: names,
                picked: picked.map_or(0, |at| at + 1),
            },
        ),
        row(
            2,
            say(lang, "recapTimelineLabel"),
            say(lang, kind),
            Input::Squares(squares(lang, view.period, grid, agent)),
        ),
    ];
    let since = say(lang, "recapRecordingSince").replace("{date}", &day_name(lang, since));
    let mut lines = vec![match agents.is_empty() {
        true => row(
            3,
            say(lang, ui::NOTHING_YET),
            since,
            Input::Note(String::new()),
        ),
        false => {
            let count = agents.len().to_string();
            let headline = say(lang, "recapHeadline").replace("{count}", &count);
            row(3, headline, since, Input::Note(String::new()))
        }
    }];
    lines.extend(agents.iter().enumerate().map(|(at, agent)| {
        let name = agent_name(&agent.agent);
        let said = agent_line(lang, agent);
        row(4 + at, name, said, Input::Note(String::new()))
    }));
    [top, lines]
        .map(|rows| PageSection {
            title: String::new(),
            rows,
        })
        .into()
}

impl App {
    /// Nothing while Footprints is off.
    pub(super) fn recap_sections(&self, lang: Lang, targets: &mut Vec<Target>) -> Vec<PageSection> {
        let mut view = self.recap_view.borrow_mut();
        let period = ui::PERIODS[view.period].0;
        let found = crate::extras::recap_grid(period).zip(crate::extras::recap_rows(period));
        let Some(((grid, since), agents)) = found else {
            return Vec::new();
        };
        let made = sections(lang, &mut view, targets.len(), &grid, &since, &agents);
        targets.extend([Target::RecapPeriod, Target::RecapAgent]);
        let others = made.iter().map(|section| section.rows.len()).sum::<usize>() - 2;
        targets.extend(std::iter::repeat_with(|| Target::Nothing).take(others));
        made
    }

    pub(super) fn recap_period(&self, at: usize) {
        self.recap_view.borrow_mut().period = at.min(ui::PERIODS.len() - 1);
    }

    pub(super) fn recap_agent(&self, at: usize) {
        let mut view = self.recap_view.borrow_mut();
        view.agent = (at.checked_sub(1)).and_then(|at| view.agents.get(at).cloned());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clawd_core::State;

    #[test]
    fn footprints_shows_a_grid_and_a_line_for_each_tool() {
        let root = std::env::temp_dir().join(format!("clawd-recap-tab-{}", std::process::id()));
        crate::extras::start(
            &root,
            crate::extras::Choices {
                recap: true,
                claude_quota: false,
                alerts: extras::alerts::Config {
                    enabled: false,
                    thresholds: serde_json::json!([]),
                    recovery: false,
                    suppressed: false,
                },
                portuguese: false,
            },
        );
        let mut view = View::default();
        let lang = Lang::English;
        let (grid, since) = crate::extras::recap_grid("today").unwrap();
        let empty = sections(lang, &mut view, 2, &grid, &since, &[]);
        assert_eq!(empty[1].rows[0].label, say(lang, ui::NOTHING_YET));
        for (name, state) in [
            ("UserPromptSubmit", State::Thinking),
            ("PreToolUse", State::Working),
            ("Stop", State::Attention),
        ] {
            let event = clawd_core::Event::new("claude-code", "s", name, state);
            crate::extras::record(&event);
        }
        let made: Vec<_> = (ui::PERIODS.iter().enumerate())
            .map(|(at, (period, _))| {
                view.period = at;
                view.agent = Some("claude-code".into());
                let (grid, since) = crate::extras::recap_grid(period).unwrap();
                let agents = crate::extras::recap_rows(period).unwrap();
                sections(lang, &mut view, 2, &grid, &since, &agents)
            })
            .collect();
        std::fs::remove_dir_all(root).unwrap();
        for page in &made {
            let rows: Vec<_> = page.iter().flat_map(|section| &section.rows).collect();
            let ids: Vec<usize> = rows.iter().map(|row| row.id).collect();
            assert_eq!(ids, [2, 3, 4, 5, 6]);
            assert!(matches!(rows[1].input, Input::Choice { picked: 1, .. }));
            let Input::Squares(squares) = &rows[2].input else {
                panic!("no grid");
            };
            let busy: Vec<_> = (squares.cells.iter())
                .filter(|cell| cell.level > 0.0)
                .collect();
            assert_eq!(busy.len(), 1);
            assert!(
                busy[0].hint.contains("recorded activity signals"),
                "{}",
                busy[0].hint
            );
            assert!(squares.cells.iter().all(|cell| !cell.hint.contains('{')));
            assert_eq!(rows[4].label, "Claude Code");
            assert!(
                rows[4]
                    .description
                    .starts_with("Turns completed: 1 · Tool calls: 1 · ")
            );
        }
    }

    #[test]
    fn days_have_the_names_of_the_language() {
        assert_eq!(day_name(Lang::English, "2025-06-15"), "Sun, Jun 15");
        assert_eq!(day_name(Lang::Portuguese, "2025-06-15"), "dom, 15 jun");
        for lang in [Lang::English, Lang::Portuguese] {
            assert_eq!(say(lang, "ownWeekdays").split(' ').count(), 7);
            assert_eq!(say(lang, "ownMonths").split(' ').count(), 12);
        }
    }
}
