//! What the screens show and report, alike on every system. Each system draws them its own way.

use crate::Rect;
use clawd_core::dashboard::DigitKey;
use clawd_core::hud::Badge;
use std::path::PathBuf;

/// A question with a button to go ahead, one to cancel, and a box to tick.
#[derive(Clone, Debug, Default)]
pub struct Confirm {
    pub title: String,
    pub text: String,
    /// The box under the text, such as "Don't ask again"; without words there is none.
    pub checkbox: String,
    pub confirm: String,
    pub cancel: String,
}

/// The words on the screen.
#[derive(Clone, Debug)]
pub struct PickerText {
    pub hint: String,
    pub too_small: String,
    pub cancel: String,
    pub apply: String,
}

/// One drawing of a theme, as the converter wrote it, for a screen to show.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Portrait {
    /// The folder with its `clip.json`.
    pub dir: PathBuf,
    /// Where its canvas and the pet's body are, in the same units: x, y, width and height.
    pub canvas: [f64; 4],
    pub body: [f64; 4],
}

impl Portrait {
    /// How tall the body may be to fit in this width and height.
    pub(crate) fn body_in(&self, [w, h]: [f64; 2]) -> f64 {
        let [_, _, wide, tall] = self.body;
        h.min(w * tall.max(1.0) / wide.max(1.0))
    }
}

/// One of the pets of a [`Input::Gallery`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Thumb {
    pub name: String,
    /// `None` when there is nothing to show, now or ever.
    pub pet: Option<Portrait>,
    /// The drawing is being made ready.
    pub waits: bool,
}

/// A pet of a gallery, without the line of its name, and the space to the next one.
pub(crate) const TILE: [f64; 2] = [116.0, 90.0];
pub(crate) const TILE_GAP: f64 = 8.0;
/// The height of the line of its name.
pub(crate) const TILE_NAME: f64 = 20.0;
/// How far down it stands, and the room its body has.
pub(crate) const TILE_FEET: f64 = 80.0;
pub(crate) const TILE_BODY: [f64; 2] = [80.0, 56.0];

/// The words in a bubble.
#[derive(Clone, Debug, Default)]
pub struct BubbleText {
    /// Small, above the title: what kind of bubble it is.
    pub caption: String,
    pub title: String,
    pub summary: String,
    /// Shown when the pointer rests on the summary.
    pub detail: String,
    /// The original's destructive-action badge, under the summary; empty for none.
    pub warning: String,
    pub allow: String,
    pub deny: String,
    /// One button each, below Allow and Deny.
    pub suggestions: Vec<String>,
    /// Stands on top of the bubble.
    pub pet: Option<Portrait>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BubbleChoice {
    Allow,
    Deny,
    Suggestion(usize),
}

/// One page of a [`Form`].
#[derive(Clone, Debug, Default)]
pub struct FormPage {
    pub items: Vec<FormItem>,
}

#[derive(Clone, Debug)]
pub enum FormItem {
    /// Small and grey.
    Caption(String),
    /// Bold.
    Title(String),
    /// Wraps, up to six lines.
    Text(String),
    /// Long text that scrolls past `max_height`; Markdown is styled when `markdown`.
    Scroll {
        text: String,
        max_height: f64,
        markdown: bool,
    },
    /// Radio buttons, or checkboxes when `multi`: each a label and a description, which may be
    /// empty. `other` adds a last choice with a field to type in: its label and placeholder.
    Options {
        multi: bool,
        options: Vec<(String, String)>,
        other: Option<(String, String)>,
    },
    /// A field to type in.
    Field { placeholder: String, height: f64 },
    /// Side by side, of equal width.
    Buttons(Vec<FormButton>),
}

#[derive(Clone, Debug)]
pub struct FormButton {
    pub title: String,
    pub action: FormAction,
    pub needs: FormNeeds,
    /// Return presses it.
    pub default: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormAction {
    /// Show this page.
    Page(usize),
    /// Done: the form reports this code.
    Finish(usize),
}

/// What the page must hold before the button works.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormNeeds {
    Nothing,
    /// An option picked; Other with words typed.
    Answer,
    /// Words in the page's field.
    Text,
}

/// What the owner gave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormResult {
    /// The code of the button pressed.
    pub code: usize,
    /// One per page with options, in page order: the labels picked, in the order shown, joined
    /// by ", ", with Other's words in place of its label. Empty when nothing was picked.
    pub answers: Vec<String>,
    /// What the page with the button has in its field, as typed.
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HudClick {
    Row(usize),
    Pin,
}

/// How long a change of drawing takes, in milliseconds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fade {
    /// For the old drawing to go away.
    pub before: f64,
    /// For the new one to appear.
    pub after: f64,
}

/// Red, green, blue and opacity.
pub type RingPaint = ([u8; 3], f64);

#[derive(Clone, Debug, PartialEq)]
pub struct RingArc {
    pub bed: RingPaint,
    pub dashed: bool,
    /// The share of the circle, from 0 to 1, clockwise from the top.
    pub fill: Option<(f64, RingPaint)>,
    /// The fill breathes, unless the system asks for less motion.
    pub breathes: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RingCoin {
    /// A letter or two in the middle.
    pub mark: String,
    /// The outer one first; one or two.
    pub arcs: Vec<RingArc>,
    pub number: String,
    pub note: String,
    pub foot: Option<String>,
    pub faded: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Square {
    /// One not shown only keeps its place.
    pub shown: bool,
    /// There can be nothing in it, such as a day to come.
    pub faint: bool,
    /// From 0 to 1.
    pub level: f64,
    pub text: String,
    /// Has a ring around it.
    pub now: bool,
    pub hint: String,
}

/// Row by row. There is a name for each column, and for each row unless `rows` is empty.
#[derive(Clone, Debug, PartialEq)]
pub struct Squares {
    pub columns: Vec<String>,
    pub rows: Vec<String>,
    pub cells: Vec<Square>,
    /// One row whose squares are filled from below, up to their level.
    pub bars: bool,
}

/// All that the window shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Board {
    pub title: String,
    /// Beside the title: how many sessions.
    pub count: String,
    /// The line at the bottom.
    pub notice: Option<String>,
    pub cards: Vec<Card>,
    /// When no card is of a session: a title and a hint.
    pub empty: [String; 2],
    pub words: CardWords,
    /// Quick select is on: Escape and Tab end it.
    pub quick: bool,
    /// The digits 1 to 9 are reported.
    pub digits: bool,
    /// The text size, 1 for the system's.
    pub scale: f64,
}

/// What VoiceOver and the pointer say of the small buttons.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CardWords {
    pub rename: String,
    pub name: String,
    pub hide: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub session: String,
    /// Over the card, where a group begins: its title and a hint, which may be empty.
    pub heading: Option<[String; 2]>,
    /// Not a session at work: no dot, no name to change and nothing to hide.
    pub plain: bool,
    pub digit: Option<u8>,
    /// Its session ended: only its digit, title and lines show.
    pub gone: bool,
    /// The end of its id, in a corner.
    pub tag: String,
    /// Two letters for the agent.
    pub initials: String,
    pub title: String,
    pub badge: Badge,
    /// The first one follows the dot.
    pub lines: Vec<String>,
    /// Two at most.
    pub buttons: Vec<CardButton>,
    pub picker: Option<Picker>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardButton {
    pub action: CardAction,
    pub title: String,
    /// It can be pressed now.
    pub ready: bool,
}

/// A choice on a card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picker {
    pub label: String,
    pub options: Vec<String>,
    pub picked: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardAction {
    Focus,
    OpenFolder,
    Hide,
    MarkRead,
    Resume,
    /// Shows the rows of the history that are not certain, or hides them.
    ShowOther,
    /// Asks for the limits again.
    Refresh,
}

#[derive(Clone, Debug, PartialEq)]
pub enum DashboardEvent {
    Pressed {
        session: String,
        action: CardAction,
    },
    Picked {
        session: String,
        option: usize,
    },
    /// The owner began to type a name.
    Editing,
    /// They stopped; `None` when the name is the one it had, or they gave up.
    Named {
        session: String,
        name: Option<String>,
    },
    Digit {
        key: DigitKey,
        down: bool,
        repeat: bool,
    },
    /// Escape or Tab in quick select.
    Cancel,
    /// The keyboard went to another window.
    LeftKeyboard,
    /// The window went away, from this place.
    Closed(Rect),
}

/// Boards alike in this differ only in words.
pub(crate) fn board_shape(board: &Board) -> impl PartialEq + use<> {
    let card = |card: &Card| {
        (
            card.session.clone(),
            card.gone,
            card.digit,
            card.lines.len(),
            card.buttons.clone(),
            card.heading.clone(),
            (card.picker.as_ref()).map(|it| (it.label.clone(), it.options.clone())),
        )
    };
    (
        board.cards.iter().map(card).collect::<Vec<_>>(),
        (board.scale * 100.0) as u32,
        board.words.clone(),
    )
}

/// One tab's content.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub title: String,
    pub subtitle: String,
    pub sections: Vec<PageSection>,
    /// Rows that open and close, to show or hide those that are part of them.
    pub folds: Vec<Fold>,
    /// The rows, by id, that are part of an open one above them. They are further in.
    pub parts: Vec<usize>,
    /// Over the page of a guide.
    pub scene: Option<Scene>,
    /// Under the page of a guide.
    pub steps: Steps,
}

/// The landscape over a page.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub pet: Option<Portrait>,
    /// Takes more of the window.
    pub tall: bool,
}

/// The buttons that lead through a guide.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Steps {
    pub back: Option<PageRow>,
    pub skip: Option<PageRow>,
    pub next: Option<PageRow>,
}

impl Steps {
    pub fn rows(&self) -> impl Iterator<Item = &PageRow> {
        [&self.back, &self.skip, &self.next].into_iter().flatten()
    }
}

/// A row with an arrow before its words, which reports [`Change::Fold`]. Whoever made the page
/// leaves the parts out while it is closed.
#[derive(Clone, Debug, PartialEq)]
pub struct Fold {
    /// The row's id.
    pub row: usize,
    pub open: bool,
    /// What a screen reader says of the arrow.
    pub name: String,
}

/// How much further in the words of a [`Fold`] and of its parts are.
pub(crate) const FOLD_INDENT: f64 = 28.0;

impl Page {
    pub(crate) fn is_part(&self, row: &PageRow) -> bool {
        self.parts.contains(&row.id)
    }

    pub(crate) fn fold(&self, row: &PageRow) -> Option<&Fold> {
        self.folds.iter().find(|fold| fold.row == row.id)
    }

    /// Every row, those of the steps last.
    pub fn rows(&self) -> impl Iterator<Item = &PageRow> {
        (self.sections.iter().flat_map(|section| &section.rows)).chain(self.steps.rows())
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageSection {
    pub title: String,
    pub rows: Vec<PageRow>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PageRow {
    /// The caller's number for it, given back in [`SettingsEvent::Changed`].
    pub id: usize,
    pub label: String,
    /// Under the label, small; may be empty.
    pub description: String,
    pub input: Input,
    pub enabled: bool,
}

/// A row's control, with what it shows.
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    Switch(bool),
    /// Side by side when they are few and short, and in a menu when not.
    Choice {
        options: Vec<String>,
        picked: usize,
    },
    /// The same, always in a menu.
    Menu {
        options: Vec<String>,
        picked: usize,
    },
    /// Pets side by side, one of them picked, which scroll when they do not fit.
    Gallery {
        options: Vec<Thumb>,
        picked: usize,
    },
    Slider {
        value: f64,
        min: f64,
        max: f64,
        step: f64,
        unit: String,
    },
    Number {
        value: f64,
        unit: String,
        /// Shown in place of the unit while the value is 0; may be empty.
        zero: String,
    },
    /// A key combination, as the owner reads it, and what it says while it listens.
    Shortcut {
        text: String,
        listening: String,
    },
    Text {
        value: String,
        placeholder: String,
    },
    /// Never shows what is saved; `remove` is its button's title while there is something.
    Secret {
        placeholder: String,
        remove: Option<String>,
    },
    Button(String),
    /// Words the owner can select.
    Note(String),
    /// An SVG image, this wide and tall, beside words the owner can select.
    Picture {
        svg: Vec<u8>,
        side: f64,
        text: String,
    },
    Squares(Squares),
}

/// What the owner did with a control.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Flag(bool),
    Pick(usize),
    Amount(f64),
    /// An accelerator as `CommandOrControl+Shift+Y`; empty clears it.
    Keys(String),
    /// A shortcut's field began to listen, or stopped.
    Listening(bool),
    /// Typed; for a secret, empty removes it.
    Text(String),
    Press,
    /// The arrow of a [`Fold`]: open it, or close it.
    Fold(bool),
}

#[derive(Clone, Debug, PartialEq)]
pub enum SettingsEvent {
    /// Another tab was picked: it waits for its page.
    Tab(usize),
    Changed {
        row: usize,
        change: Change,
    },
    /// The window went away, from this place.
    Closed(Rect),
}

/// The page with every value blank: pages alike in this differ only in values.
pub(crate) fn page_shape(page: &Page) -> Page {
    let mut page = page.clone();
    let steps = &mut page.steps;
    let steps = [&mut steps.back, &mut steps.skip, &mut steps.next];
    let rows = page.sections.iter_mut().flat_map(|s| s.rows.iter_mut());
    for row in rows.chain(steps.into_iter().flatten()) {
        row.enabled = true;
        match &mut row.input {
            Input::Switch(on) => *on = false,
            Input::Choice { picked, .. } | Input::Menu { picked, .. } => *picked = 0,
            Input::Gallery { options, picked } => {
                *picked = 0;
                for thumb in options {
                    (thumb.pet, thumb.waits) = (None, false);
                }
            }
            Input::Slider { value, .. } | Input::Number { value, .. } => *value = 0.0,
            Input::Shortcut { text, .. } | Input::Text { value: text, .. } => text.clear(),
            Input::Secret { .. }
            | Input::Button(_)
            | Input::Note(_)
            | Input::Picture { .. }
            | Input::Squares(_) => {}
        }
    }
    page
}

/// `20`, or `2.5`.
pub(crate) fn written(value: f64) -> String {
    format!("{value}")
}

pub(crate) fn read_number(text: &str) -> Option<f64> {
    let number: f64 = text.trim().replace(',', ".").parse().ok()?;
    number.is_finite().then_some(number)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wide_body_is_shorter() {
        let body = |w, h| Portrait {
            body: [0.0, 0.0, w, h],
            ..Portrait::default()
        };
        assert_eq!(body(50.0, 100.0).body_in([80.0, 56.0]), 56.0);
        assert_eq!(body(200.0, 50.0).body_in([80.0, 56.0]), 20.0);
    }

    #[test]
    fn a_pet_that_gets_ready_leaves_the_page_as_it_is() {
        let page = |pet: Option<Portrait>, picked| Page {
            sections: vec![PageSection {
                title: String::new(),
                rows: vec![PageRow {
                    id: 0,
                    label: String::new(),
                    description: String::new(),
                    input: Input::Gallery {
                        options: vec![Thumb {
                            name: "Clawd".into(),
                            waits: pet.is_none(),
                            pet,
                        }],
                        picked,
                    },
                    enabled: true,
                }],
            }],
            ..Page::default()
        };
        let ready = page(Some(Portrait::default()), 1);
        assert!(page_shape(&page(None, 0)) == page_shape(&ready));
    }

    #[test]
    fn the_steps_of_a_guide_are_rows_too() {
        let row = |id| PageRow {
            id,
            label: String::new(),
            description: String::new(),
            input: Input::Button(String::new()),
            enabled: true,
        };
        let page = Page {
            sections: vec![PageSection {
                title: String::new(),
                rows: vec![row(0)],
            }],
            scene: Some(Scene::default()),
            steps: Steps {
                back: Some(row(1)),
                skip: None,
                next: Some(row(2)),
            },
            ..Page::default()
        };
        let ids = |page: &Page| page.rows().map(|row| row.id).collect::<Vec<_>>();
        assert_eq!(ids(&page), [0, 1, 2]);
        let mut off = page.clone();
        off.steps.next.as_mut().unwrap().enabled = false;
        assert!(page_shape(&page) == page_shape(&off));
    }
}
