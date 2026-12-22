//! The Settings window: tabs at the left, a page of rows at the right, drawn from a small
//! description of the page.

use super::canvas::Canvas;
use super::kit::{self, Back, Control, Event, Ink, Kind, Side, Words, is_down, words};
use super::main_loop::MainThreadMarker;
use super::screen::{Mark, Said, Screen, put};
use super::squares::SquaresView;
use super::text::{BOLD, MEDIUM, REGULAR, SEMIBOLD};
use super::{accelerator_of, work_areas};
use crate::screens::{page_shape, read_number, written};
use crate::{Change, Input, Page, PageRow, Rect, SettingsEvent};
use resvg::{tiny_skia, usvg};
use std::cell::{Cell, OnceCell, RefCell};
use std::rc::{Rc, Weak};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    VK_BACK, VK_CONTROL, VK_DELETE, VK_DOWN, VK_ESCAPE, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN,
    VK_MENU, VK_RCONTROL, VK_RETURN, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT, VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{MSG, WM_KEYDOWN, WM_SYSKEYDOWN};

const SIZE: [f64; 2] = [866.0, 640.0];
const MIN_SIZE: [f64; 2] = [656.0, 440.0];
const SIDEBAR: f64 = 230.0;
/// The column of sections never gets wider than this.
const COLUMN: f64 = 680.0;
const MARGIN: f64 = 24.0;
const PADDING: f64 = 12.0;
const GAP: f64 = 16.0;
const QR_SIDE: f64 = 160.0;
/// The height of a control, and of a line in the list of tabs.
const TALL: f64 = 28.0;
const TAB: f64 = 34.0;

const TITLE: Words = words(20.0, SEMIBOLD, Ink::Text).wrapped();
const SUBTITLE: Words = words(12.0, REGULAR, Ink::Muted).wrapped();
const SECTION: Words = words(13.0, BOLD, Ink::Text).wrapped();
const LABEL: Words = words(13.0, REGULAR, Ink::Text).wrapped();
const ABOUT: Words = words(11.0, REGULAR, Ink::Muted).wrapped();
const VALUE: Words = words(13.0, REGULAR, Ink::Text);

enum Widget {
    Switch(Control),
    Choice(Control, Cell<usize>),
    Slider(Control, Control),
    Number(Control, Control),
    Shortcut(Control, RefCell<String>),
    Text(Control),
    Secret(Control, Option<Control>),
    Button(Control),
    Note(Control),
    Squares(SquaresView),
    Picture(Control, Control),
}

struct RowView {
    row: PageRow,
    label: Option<Control>,
    description: Option<Control>,
    widget: Widget,
}

struct SectionView {
    title: Option<Control>,
    /// How many of the rows are its own.
    rows: usize,
}

#[derive(Default)]
struct Built {
    page: Page,
    /// The size of the words, 1 for the system's.
    size: f64,
    heading: Vec<(Control, Words)>,
    sections: Vec<SectionView>,
    rows: Vec<RowView>,
}

struct Shared {
    mtm: MainThreadMarker,
    on_event: Box<dyn Fn(SettingsEvent)>,
    screen: OnceCell<Screen>,
    tabs: RefCell<Vec<Control>>,
    titles: RefCell<Vec<String>>,
    /// The tab whose page shows.
    tab: Cell<Option<usize>>,
    built: RefCell<Built>,
    /// The place of the row whose shortcut waits for its keys.
    listening: Cell<Option<usize>>,
    height: Cell<f64>,
}

/// How points become pixels, and how large the words are.
#[derive(Clone, Copy)]
struct Fit {
    scale: f64,
    size: f64,
}

impl Fit {
    fn height(self, words: Words, text: &str, width: f64) -> f64 {
        words.height(text, width / self.size, self.scale * self.size, None) * self.size
    }

    fn width(self, words: Words, text: &str) -> f64 {
        words.width(text, self.scale * self.size) * self.size
    }

    fn put(self, control: &Control, x: f64, y: f64, w: f64, h: f64) {
        put(control, x, y, w, h, self.scale, self.size);
    }
}

fn amount(value: f64, unit: &str) -> String {
    format!("{}{unit}", written(value))
}

impl RowView {
    /// The controls beside each other, each with its width and height.
    fn parts(&self, fit: Fit) -> Vec<(&Control, [f64; 2])> {
        let size = fit.size;
        let tall = TALL * size;
        let button = |control: &Control, least: f64| {
            let title = Words {
                weight: MEDIUM,
                ..VALUE
            };
            [(fit.width(title, &control.text()) + 28.0).max(least), tall]
        };
        match (&self.widget, &self.row.input) {
            (Widget::Switch(control), _) => vec![(control, [46.0 * size, 24.0 * size])],
            (Widget::Choice(control, _), Input::Choice { options, .. }) => {
                let widest = options.iter().map(|it| fit.width(VALUE, it));
                let wide = widest.fold(60.0, f64::max) + 40.0;
                vec![(control, [wide.min(300.0 * size), tall])]
            }
            (Widget::Slider(control, words), _) => {
                vec![(control, [180.0, 24.0]), (words, [52.0 * size, tall])]
            }
            (Widget::Number(field, words), Input::Number { unit, zero, .. }) => {
                let widest = fit.width(VALUE, unit).max(fit.width(VALUE, zero));
                vec![(field, [72.0 * size, tall]), (words, [widest + 2.0, tall])]
            }
            (Widget::Shortcut(control, _), Input::Shortcut { listening, .. }) => {
                let least = fit.width(VALUE, listening) + 28.0;
                vec![(control, button(control, least.max(150.0 * size)))]
            }
            (Widget::Text(field), _) => vec![(field, [240.0 * size, tall])],
            (Widget::Secret(field, remove), _) => {
                let mut parts = vec![(field, [240.0 * size, tall])];
                parts.extend(remove.iter().map(|it| (it, button(it, 0.0))));
                parts
            }
            (Widget::Button(control), _) => vec![(control, button(control, 0.0))],
            (Widget::Picture(picture, words), Input::Picture { text, .. }) => {
                let wide = 260.0 * size;
                let height = fit.height(LABEL, text, wide) + 4.0;
                vec![(picture, [QR_SIDE, QR_SIDE]), (words, [wide, height])]
            }
            _ => Vec::new(),
        }
    }

    /// Returns the row's height.
    fn lay_out(&self, fit: Fit, x: f64, y: f64, width: f64) -> f64 {
        let parts = self.parts(fit);
        let across = (parts.iter()).map(|(_, [w, _])| w + GAP / 2.0).sum::<f64>() - GAP / 2.0;
        let tallest = parts.iter().map(|(_, [_, h])| *h).fold(0.0, f64::max);
        let set = |mut left: f64, top: f64| {
            for (control, [w, h]) in &parts {
                fit.put(control, left, top + (tallest - h) / 2.0, *w, *h);
                left += w + GAP / 2.0;
            }
        };
        let Some(label) = &self.label else {
            set(x, y + PADDING);
            return tallest + 2.0 * PADDING;
        };
        let wide = matches!(
            self.widget,
            Widget::Note(_) | Widget::Squares(_) | Widget::Picture(..)
        );
        // Words go under the label, controls beside it.
        let beside = !wide && across + 160.0 <= width;
        let text_width = if beside { width - across - GAP } else { width };
        let label_height = fit.height(LABEL, &self.row.label, text_width);
        let about_height = (self.description.as_ref())
            .map(|_| fit.height(ABOUT, &self.row.description, text_width));
        let text_height = label_height + about_height.map_or(0.0, |h| h + 2.0);
        let under = match (&self.widget, &self.row.input) {
            (Widget::Note(control), Input::Note(text)) => {
                let height = fit.height(LABEL, text, width - 4.0) + 4.0;
                fit.put(control, x, y + PADDING + text_height + 6.0, width, height);
                height
            }
            (Widget::Squares(view), _) => {
                let height = view.fit(width, fit.scale);
                let top = y + PADDING + text_height + 6.0;
                fit.put(&view.control, x, top, width, height);
                height
            }
            _ => tallest,
        };
        let height = 2.0 * PADDING
            + if beside {
                text_height.max(tallest)
            } else {
                text_height + 6.0 + under
            };
        let at = if beside {
            y + (height - text_height) / 2.0
        } else {
            y + PADDING
        };
        fit.put(label, x, at, text_width, label_height);
        if let (Some(description), Some(own)) = (&self.description, about_height) {
            fit.put(description, x, at + label_height + 2.0, text_width, own);
        }
        if beside {
            set(x + width - across, y + (height - tallest) / 2.0);
        } else if !parts.is_empty() {
            set(x, y + height - PADDING - tallest);
        }
        height
    }

    /// Shows the row's value and whether it can be changed.
    fn update(&mut self, row: &PageRow) {
        match (&self.widget, &row.input) {
            (Widget::Switch(switch), Input::Switch(on)) => switch.set_checked(*on),
            (
                Widget::Choice(choice, picked),
                Input::Choice {
                    picked: at,
                    options,
                },
            ) => {
                picked.set(*at);
                show_choice(choice, &row.label, options, *at);
            }
            (Widget::Slider(slider, words), Input::Slider { value, unit, .. }) => {
                slider.set_value(*value);
                words.set_text(&amount(*value, unit));
            }
            (Widget::Number(field, words), Input::Number { value, unit, zero }) => {
                if !field.has_focus() {
                    field.set_text(&written(*value));
                }
                let off = *value == 0.0 && !zero.is_empty();
                words.set_text(if off { zero } else { unit });
            }
            (Widget::Shortcut(button, shown), Input::Shortcut { text, .. }) => {
                shown.replace(text.clone());
                button.set_text(text);
                button.set_name(&format!("{}, {text}", row.label));
            }
            (Widget::Text(field), Input::Text { value, .. }) if !field.has_focus() => {
                field.set_text(value);
            }
            _ => {}
        }
        for control in self.controls() {
            control.enable(row.enabled);
        }
        if let Some(label) = &self.label {
            let ink = if row.enabled { Ink::Text } else { Ink::Faint };
            label.set_kind(Kind::Label(LABEL.inked(ink)));
        }
        self.row = row.clone();
    }

    /// Those the owner uses.
    fn controls(&self) -> Vec<&Control> {
        match &self.widget {
            Widget::Switch(it)
            | Widget::Choice(it, _)
            | Widget::Slider(it, _)
            | Widget::Number(it, _)
            | Widget::Shortcut(it, _)
            | Widget::Text(it)
            | Widget::Button(it) => vec![it],
            Widget::Secret(it, remove) => std::iter::once(it).chain(remove).collect(),
            Widget::Note(_) | Widget::Squares(_) | Widget::Picture(..) => Vec::new(),
        }
    }

    fn all(&self) -> Vec<&Control> {
        let mut all = self.controls();
        all.extend(&self.label);
        all.extend(&self.description);
        match &self.widget {
            Widget::Slider(_, words) | Widget::Number(_, words) | Widget::Note(words) => {
                all.push(words);
            }
            Widget::Squares(view) => all.push(&view.control),
            Widget::Picture(picture, words) => all.extend([picture, words]),
            _ => {}
        }
        all
    }

    /// What its control shows now.
    fn shown(&self) -> Input {
        match (&self.widget, &self.row.input) {
            (Widget::Switch(switch), _) => Input::Switch(switch.is_checked()),
            (Widget::Choice(_, picked), Input::Choice { options, .. }) => Input::Choice {
                options: options.clone(),
                picked: picked.get(),
            },
            (
                Widget::Slider(slider, _),
                Input::Slider {
                    min,
                    max,
                    step,
                    unit,
                    ..
                },
            ) => Input::Slider {
                value: slider.value(),
                min: *min,
                max: *max,
                step: *step,
                unit: unit.clone(),
            },
            (Widget::Number(field, words), Input::Number { zero, .. }) => Input::Number {
                value: read_number(&field.text()).unwrap_or(f64::NAN),
                unit: words.text(),
                zero: zero.clone(),
            },
            (Widget::Shortcut(button, _), Input::Shortcut { listening, .. }) => Input::Shortcut {
                text: button.text(),
                listening: listening.clone(),
            },
            (Widget::Text(field), Input::Text { placeholder, .. }) => Input::Text {
                value: field.text(),
                placeholder: placeholder.clone(),
            },
            (_, input) => input.clone(),
        }
    }
}

fn show_choice(choice: &Control, label: &str, options: &[String], at: usize) {
    let picked = options.get(at).map(String::as_str).unwrap_or_default();
    choice.set_text(picked);
    choice.set_name(&format!("{label}, {picked}"));
}

impl Shared {
    fn screen(&self) -> &Screen {
        self.screen.get().expect("set when made")
    }

    /// `at` is the row's place in the page.
    fn changed(&self, at: usize, change: Change) {
        let row = self.built.borrow().rows.get(at).map(|row| row.row.id);
        if let Some(row) = row {
            (self.on_event)(SettingsEvent::Changed { row, change });
        }
    }

    fn input(&self, at: usize) -> Option<Input> {
        Some(self.built.borrow().rows.get(at)?.row.input.clone())
    }

    fn flip(&self, at: usize) {
        let on = {
            let built = self.built.borrow();
            let Some(Widget::Switch(switch)) = built.rows.get(at).map(|row| &row.widget) else {
                return;
            };
            switch.set_checked(!switch.is_checked());
            switch.is_checked()
        };
        self.changed(at, Change::Flag(on));
    }

    fn open_choice(&self, at: usize) {
        let found = {
            let built = self.built.borrow();
            match built.rows.get(at).map(|row| (&row.widget, &row.row.input)) {
                Some((Widget::Choice(choice, picked), Input::Choice { options, .. })) => {
                    Some((choice.clone(), options.clone(), picked.get()))
                }
                _ => None,
            }
        };
        if let Some((choice, options, picked)) = found
            && let Some(picked) = kit::choose(self.mtm, &choice, &options, picked)
        {
            self.pick(at, picked);
        }
    }

    fn pick(&self, at: usize, option: usize) {
        {
            let built = self.built.borrow();
            let Some(row) = built.rows.get(at) else {
                return;
            };
            if let (Widget::Choice(choice, picked), Input::Choice { options, .. }) =
                (&row.widget, &row.row.input)
            {
                picked.set(option);
                show_choice(choice, &row.row.label, options, option);
            }
        }
        self.changed(at, Change::Pick(option));
    }

    /// Follows the knob; reports once the mouse lets go, or for each key.
    fn slid(&self, at: usize, settled: bool) {
        let Some(Input::Slider {
            unit, value: old, ..
        }) = self.input(at)
        else {
            return;
        };
        let value = {
            let built = self.built.borrow();
            let Some(Widget::Slider(slider, words)) = built.rows.get(at).map(|row| &row.widget)
            else {
                return;
            };
            words.set_text(&amount(slider.value(), &unit));
            slider.value()
        };
        if settled && value != old {
            self.changed(at, Change::Amount(value));
        }
    }

    /// On Return and on leaving the field; nothing when it says what it said.
    fn finished_typing(&self, at: usize) {
        let field = {
            let built = self.built.borrow();
            match built.rows.get(at).map(|row| &row.widget) {
                Some(Widget::Number(field, _) | Widget::Text(field) | Widget::Secret(field, _)) => {
                    field.clone()
                }
                _ => return,
            }
        };
        let text = field.text();
        match self.input(at) {
            Some(Input::Text { value, .. }) if value != text => {
                self.changed(at, Change::Text(text));
            }
            Some(Input::Number { value, .. }) => match read_number(&text) {
                Some(number) if number != value => self.changed(at, Change::Amount(number)),
                Some(_) => {}
                None => field.set_text(&written(value)),
            },
            Some(Input::Secret { .. }) if !text.trim().is_empty() => {
                field.set_text("");
                self.changed(at, Change::Text(text));
            }
            _ => {}
        }
    }

    /// Another row listens, or none.
    fn listen(&self, at: Option<usize>) {
        let before = self.listening.replace(at);
        if before == at {
            return;
        }
        for (row, on) in [(before, false), (at, true)] {
            let Some(row) = row else { continue };
            {
                let built = self.built.borrow();
                let Some(view) = built.rows.get(row) else {
                    continue;
                };
                if let (Widget::Shortcut(button, text), Input::Shortcut { listening, .. }) =
                    (&view.widget, &view.row.input)
                {
                    let shown = if on {
                        listening.clone()
                    } else {
                        text.borrow().clone()
                    };
                    button.set_text(&shown);
                    button.set_name(&format!("{}, {shown}", view.row.label));
                }
            }
            self.changed(row, Change::Listening(on));
        }
    }

    /// While a shortcut listens every key is for it. Escape stops; Backspace alone clears.
    fn heard(&self, at: usize, message: &MSG) -> bool {
        if !matches!(message.message, WM_KEYDOWN | WM_SYSKEYDOWN) {
            return true;
        }
        let key = message.wParam as u16;
        const HELD: [u16; 11] = [
            VK_SHIFT,
            VK_CONTROL,
            VK_MENU,
            VK_LSHIFT,
            VK_RSHIFT,
            VK_LCONTROL,
            VK_RCONTROL,
            VK_LMENU,
            VK_RMENU,
            VK_LWIN,
            VK_RWIN,
        ];
        if HELD.contains(&key) {
            return true;
        }
        match (key, accelerator_of(u32::from(key))) {
            (VK_ESCAPE, None) => self.listen(None),
            (VK_BACK | VK_DELETE, None) => {
                self.listen(None);
                self.changed(at, Change::Keys(String::new()));
            }
            (_, Some(keys)) => {
                self.listen(None);
                self.changed(at, Change::Keys(keys));
            }
            // A key alone is no combination: keep listening.
            _ => {}
        }
        true
    }

    fn key(&self, message: &MSG) -> bool {
        if let Some(at) = self.listening.get() {
            return self.heard(at, message);
        }
        if message.message != WM_KEYDOWN {
            return false;
        }
        let key = message.wParam as u16;
        match (kit::focused_kind(), key) {
            // Up and Down in the list of tabs.
            (Some(Kind::Tab), VK_UP | VK_DOWN) => {
                let next = {
                    let tabs = self.tabs.borrow();
                    let at = tabs.iter().position(Control::has_focus);
                    at.and_then(|at| {
                        if key == VK_UP {
                            at.checked_sub(1)
                        } else {
                            (at + 1 < tabs.len()).then_some(at + 1)
                        }
                    })
                };
                if let Some(next) = next {
                    let tab = self.tabs.borrow()[next].clone();
                    kit::set_keyboard(true);
                    tab.focus();
                    self.pick_tab(next);
                }
                true
            }
            (Some(Kind::Field { .. }), VK_RETURN) => {
                let at = self.focused_place();
                at.inspect(|at| self.finished_typing(*at));
                true
            }
            // A choice opens as those of the system do.
            (Some(Kind::Choice), VK_DOWN | VK_UP) if !is_down(VK_CONTROL) => {
                let at = self.focused_place();
                at.inspect(|at| self.open_choice(*at));
                true
            }
            _ => false,
        }
    }

    /// The place of the row whose control has the keyboard.
    fn focused_place(&self) -> Option<usize> {
        let built = self.built.borrow();
        let has = |row: &RowView| row.controls().into_iter().any(Control::has_focus);
        built.rows.iter().position(has)
    }

    fn pick_tab(&self, tab: usize) {
        if self.tab.get().is_some_and(|now| now != tab) {
            (self.on_event)(SettingsEvent::Tab(tab));
        }
    }

    fn show_tab(&self) {
        for (at, tab) in self.tabs.borrow().iter().enumerate() {
            let on = self.tab.get() == Some(at);
            tab.set_checked(on);
            // The arrows go from one to the next.
            tab.set_tab_stop(on);
        }
    }

    fn lay_out(&self) {
        let Some(screen) = self.screen.get() else {
            return;
        };
        let scale = screen.scale();
        let [_, h] = screen.size();
        let tabs = self.tabs.borrow();
        // All of them always show.
        let each = TAB.min((h - 20.0) / tabs.len().max(1) as f64);
        for (at, tab) in tabs.iter().enumerate() {
            let y = 10.0 + at as f64 * each;
            put(tab, 8.0, y, SIDEBAR - 16.0, each - 4.0, scale, 1.0);
        }
        let Ok(built) = self.built.try_borrow() else {
            return;
        };
        let fit = Fit {
            scale,
            size: built.size.max(0.1),
        };
        screen.lay_out(|width| {
            let (height, marks) = built.lay_out(fit, width);
            self.height.set(height);
            (height, marks)
        });
    }
}

impl Built {
    fn lay_out(&self, fit: Fit, width: f64) -> (f64, Vec<Mark>) {
        let mut marks = Vec::new();
        let inner = (width - 2.0 * MARGIN).clamp(200.0, COLUMN);
        let left = ((width - inner) / 2.0).max(MARGIN);
        let mut y = MARGIN * 0.75;
        for (line, words) in &self.heading {
            let height = fit.height(*words, &line.text(), inner);
            fit.put(line, left, y, inner, height);
            y += height + 4.0;
        }
        y += GAP;
        let mut rows = self.rows.iter();
        for section in &self.sections {
            if let Some(title) = &section.title {
                let height = fit.height(SECTION, &title.text(), inner);
                fit.put(title, left, y, inner, height);
                y += height + 6.0;
            }
            let (top, first) = (y, marks.len());
            for at in 0..section.rows {
                let Some(row) = rows.next() else { break };
                if at > 0 {
                    marks.push(Mark::Line(Rect {
                        x: left + PADDING,
                        y,
                        w: inner - 2.0 * PADDING,
                        h: 1.0,
                    }));
                }
                y += row.lay_out(fit, left + PADDING, y, inner - 2.0 * PADDING);
            }
            let card = Rect {
                x: left,
                y: top,
                w: inner,
                h: y - top,
            };
            marks.insert(first, Mark::Card(card));
            y += GAP * 1.25;
        }
        (y, marks)
    }
}

/// Draws an image, always on white: it is a code for a camera.
fn draw_svg(canvas: &mut Canvas, from: [f64; 2], size: [f64; 2], tree: &usvg::Tree) {
    let [w, h] = size.map(|n| n as u32);
    let Some(mut pixmap) = tiny_skia::Pixmap::new(w.max(1), h.max(1)) else {
        return;
    };
    pixmap.fill(tiny_skia::Color::WHITE);
    let (own, side) = (tree.size(), w.min(h) as f32);
    let place = tiny_skia::Transform::from_scale(side / own.width(), side / own.height());
    resvg::render(tree, place, &mut pixmap.as_mut());
    let [across, down] = canvas.size().map(|n| n as usize);
    let [left, top] = from.map(|n| n as usize);
    let pixels = canvas.pixels_mut();
    for y in 0..down.min((h as usize).saturating_sub(top)) {
        for x in 0..across.min((w as usize).saturating_sub(left)) {
            if let Some(it) = pixmap.pixel((x + left) as u32, (y + top) as u32) {
                pixels[y * across + x] = u32::from_be_bytes([255, it.red(), it.green(), it.blue()]);
            }
        }
    }
}

fn row_view(own: &Weak<Shared>, page: HWND, row: &PageRow, at: usize, size: f64) -> RowView {
    // A button that says what its row says needs no label.
    let bare = matches!(&row.input, Input::Button(title) if *title == row.label);
    let label = |words, text: &str| Control::new(page, Kind::Label(words), Back::Card, text);
    // The label comes last before its control: that is where screen readers look for its name.
    let description =
        (!bare && !row.description.is_empty()).then(|| label(ABOUT, &row.description));
    let title = (!bare).then(|| label(LABEL, &row.label));
    let control = |kind: Kind, text: &str, react: fn(&Shared, usize, Event)| {
        let own = own.clone();
        Control::new(page, kind, Back::Card, text).on(move |event| {
            if let Some(shared) = own.upgrade() {
                react(&shared, at, event);
            }
        })
    };
    let named = |control: Control| {
        control.set_name(&row.label);
        control
    };
    let field = |secret: bool, placeholder: &str| {
        let kind = Kind::Field {
            many: false,
            secret,
        };
        let field = control(kind, "", |shared, at, event| {
            if event == Event::Blur {
                shared.finished_typing(at);
            }
        });
        field.set_placeholder(placeholder);
        field
    };
    let press = |title: &str, react: fn(&Shared, usize)| {
        let own = own.clone();
        let kind = Kind::Button { strong: false };
        Control::new(page, kind, Back::Card, title).on(move |event| {
            if let (Event::Press, Some(shared)) = (event, own.upgrade()) {
                react(&shared, at);
            }
        })
    };
    let widget = match &row.input {
        Input::Switch(_) => {
            Widget::Switch(named(control(Kind::Switch, "", |shared, at, event| {
                if event == Event::Press {
                    shared.flip(at);
                }
            })))
        }
        Input::Choice { picked, .. } => {
            let choice = control(Kind::Choice, "", |shared, at, event| {
                if event == Event::Press {
                    shared.open_choice(at);
                }
            });
            Widget::Choice(choice, Cell::new(*picked))
        }
        Input::Slider {
            min,
            max,
            step,
            unit,
            value,
        } => {
            let slider = control(
                Kind::Slider([*min, *max, *step]),
                "",
                |shared, at, event| match event {
                    Event::Changed => shared.slid(at, false),
                    Event::Settled => shared.slid(at, true),
                    _ => {}
                },
            );
            slider.set_value(*value);
            let words = label(VALUE.at(Side::Right), &amount(*value, unit));
            Widget::Slider(named(slider), words)
        }
        Input::Number { .. } => Widget::Number(field(false, ""), label(VALUE, "")),
        Input::Shortcut { text, .. } => {
            let button =
                control(
                    Kind::Button { strong: false },
                    text,
                    |shared, at, event| match event {
                        Event::Press => {
                            let on = shared.listening.get() == Some(at);
                            shared.listen((!on).then_some(at));
                        }
                        Event::Blur if shared.listening.get() == Some(at) => shared.listen(None),
                        _ => {}
                    },
                );
            Widget::Shortcut(button, RefCell::new(text.clone()))
        }
        Input::Text { placeholder, .. } => Widget::Text(field(false, placeholder)),
        Input::Secret {
            placeholder,
            remove,
        } => {
            let field = field(true, placeholder);
            let remove = remove.as_ref().map(|title| {
                press(title, |shared, at| {
                    shared.changed(at, Change::Text(String::new()));
                })
            });
            Widget::Secret(field, remove)
        }
        Input::Button(title) => {
            let button = press(title, |shared, at| shared.changed(at, Change::Press));
            Widget::Button(if bare { button } else { named(button) })
        }
        Input::Note(text) => Widget::Note(quote(page, text)),
        Input::Squares(squares) => Widget::Squares(SquaresView::new(
            page,
            Back::Card,
            squares,
            &row.label,
            size,
        )),
        Input::Picture { svg, text } => {
            let options = usvg::Options::default();
            let tree = usvg::Tree::from_data(svg, &options, &usvg::Resolvers::default()).ok();
            let picture = Control::new(page, Kind::Drawing, Back::Card, &row.label).drawn_by(
                move |canvas, from, size, _| {
                    if let Some(tree) = &tree {
                        draw_svg(canvas, from, size, tree);
                    }
                },
            );
            Widget::Picture(picture, quote(page, text))
        }
    };
    let mut view = RowView {
        row: row.clone(),
        label: title,
        description,
        widget,
    };
    view.update(row);
    view
}

fn quote(page: HWND, text: &str) -> Control {
    let control = Control::new(page, Kind::Quote(LABEL), Back::Card, "");
    control.set_text(text);
    control
}

fn build(own: &Weak<Shared>, screen: &Screen, page: &Page, size: f64) -> Built {
    let window = screen.page();
    let label = |words, text: &str| Control::new(window, Kind::Label(words), Back::Window, text);
    let mut built = Built {
        page: page.clone(),
        size,
        heading: vec![(label(TITLE, &page.title), TITLE)],
        ..Built::default()
    };
    if !page.subtitle.is_empty() {
        let line = label(SUBTITLE, &page.subtitle);
        built.heading.push((line, SUBTITLE));
    }
    for section in &page.sections {
        let title = (!section.title.is_empty()).then(|| label(SECTION, &section.title));
        for row in &section.rows {
            let at = built.rows.len();
            built.rows.push(row_view(own, window, row, at, size));
        }
        built.sections.push(SectionView {
            title,
            rows: section.rows.len(),
        });
    }
    built
}

pub struct SettingsWindow {
    shared: Rc<Shared>,
}

impl SettingsWindow {
    /// Made hidden and empty. `frame` is where it was left; without one, or when that place is
    /// on no display now, it opens in the middle.
    pub fn new(
        mtm: MainThreadMarker,
        title: &str,
        tabs: &[String],
        frame: Option<Rect>,
        on_event: impl Fn(SettingsEvent) + 'static,
    ) -> Self {
        let works = work_areas(mtm);
        let work = works.first().copied().unwrap_or_default();
        let [w, h] = [SIZE[0].min(work.w), SIZE[1].min(work.h)];
        let middle = Rect {
            x: work.x + ((work.w - w) / 2.0).round(),
            y: work.y + ((work.h - h) / 2.0).round(),
            w,
            h,
        };
        let frame = frame
            .filter(|it| on_a_display(*it, &works))
            .unwrap_or(middle);
        let shared = Rc::new(Shared {
            mtm,
            on_event: Box::new(on_event),
            screen: OnceCell::new(),
            tabs: RefCell::default(),
            titles: RefCell::default(),
            tab: Cell::new(None),
            built: RefCell::default(),
            listening: Cell::new(None),
            height: Cell::new(0.0),
        });
        let own: Weak<Shared> = Rc::downgrade(&shared);
        let said = move |said| {
            let Some(shared) = own.upgrade().filter(|it| it.screen.get().is_some()) else {
                return;
            };
            match said {
                Said::Resized => shared.lay_out(),
                Said::LeftKeyboard => shared.listen(None),
                Said::Closing => {
                    // What was being typed counts.
                    shared.listen(None);
                    shared.screen().leave_controls();
                    let frame = shared.screen().frame();
                    (shared.on_event)(SettingsEvent::Closed(frame));
                }
            }
        };
        let own: Weak<Shared> = Rc::downgrade(&shared);
        let key = move |message: &MSG| own.upgrade().is_some_and(|it| it.key(message));
        let screen = Screen::new(mtm, title, frame, MIN_SIZE, SIDEBAR, said, key);
        let _ = shared.screen.set(screen);
        let window = Self { shared };
        window.set_tabs(title, tabs);
        window
    }

    /// Shows this tab's page. The same controls take their new values and keep the keyboard;
    /// a page of another shape is made again, at the same scroll position within a tab.
    /// `scale` is the text size, 1 for the system's.
    pub fn show_page(&self, tab: usize, page: &Page, scale: f64) {
        let page = &page.plain();
        let shared = &self.shared;
        let same_tab = shared.tab.replace(Some(tab)) == Some(tab);
        shared.show_tab();
        let same = {
            let built = shared.built.borrow();
            built.size == scale && page_shape(&built.page) == page_shape(page)
        };
        if same_tab && same {
            let mut built = shared.built.borrow_mut();
            let rows = page.sections.iter().flat_map(|section| &section.rows);
            let listening = shared.listening.get();
            for (at, (view, row)) in built.rows.iter_mut().zip(rows).enumerate() {
                if listening != Some(at) && (view.row != *row || view.shown() != row.input) {
                    view.update(row);
                }
            }
            built.page = page.clone();
            return;
        }
        let focused = if same_tab { self.focused_row() } else { None };
        // Ending an edit reports it, which reads the old page: before it goes.
        shared.listen(None);
        if shared
            .built
            .borrow()
            .rows
            .iter()
            .any(|row| row.controls().iter().any(|it| it.has_focus()))
        {
            shared.screen().leave_controls();
        }
        let screen = shared.screen();
        let built = build(&Rc::downgrade(shared), screen, page, scale);
        let old = shared.built.replace(built);
        for (line, _) in &old.heading {
            line.remove();
        }
        for title in old
            .sections
            .iter()
            .filter_map(|section| section.title.as_ref())
        {
            title.remove();
        }
        for control in old.rows.iter().flat_map(RowView::all) {
            control.remove();
        }
        if !same_tab {
            screen.scroll_to_top();
        }
        shared.lay_out();
        if let Some(id) = focused {
            self.with_row(id, |row| {
                if let Some(control) = row.controls().first() {
                    control.focus();
                }
            });
        }
    }

    /// The guide, which here has the list of its steps at the side and no landscape.
    pub fn guide(
        mtm: MainThreadMarker,
        title: &str,
        steps: &[String],
        on_event: impl Fn(SettingsEvent) + 'static,
    ) -> Self {
        Self::new(mtm, title, steps, None, on_event)
    }

    /// Not drawn here.
    pub fn set_signs(&self, _signs: &[&str]) {}

    /// Not drawn here.
    pub fn set_pet(&self, _pet: Option<&crate::Portrait>) {}

    /// Its words in another language, or with other tabs.
    pub fn set_tabs(&self, title: &str, tabs: &[String]) {
        let shared = &self.shared;
        let screen = shared.screen();
        screen.set_title(title);
        if *shared.titles.borrow() == tabs {
            return;
        }
        shared.titles.replace(tabs.to_vec());
        let made: Vec<Control> = (tabs.iter().enumerate())
            .map(|(at, title)| {
                let own = Rc::downgrade(shared);
                Control::new(screen.window(), Kind::Tab, Back::Side, title).on(move |event| {
                    if let (Event::Press, Some(shared)) = (event, own.upgrade()) {
                        shared.pick_tab(at);
                    }
                })
            })
            .collect();
        let old = shared.tabs.replace(made);
        old.iter().for_each(Control::remove);
        shared.show_tab();
        shared.lay_out();
    }

    /// In front, with the keyboard.
    pub fn open(&self) {
        self.shared.screen().open();
        // SAFETY: a plain question.
        let nothing = kit::focused_kind().is_none();
        if nothing {
            let tab = {
                let tabs = self.shared.tabs.borrow();
                tabs.get(self.shared.tab.get().unwrap_or(0)).cloned()
            };
            tab.inspect(Control::focus);
        }
    }

    /// As its close button.
    pub fn close(&self) {
        self.shared.screen().close();
    }

    pub fn is_visible(&self) -> bool {
        self.shared.screen().is_visible()
    }

    pub fn frame(&self) -> Rect {
        self.shared.screen().frame()
    }

    fn with_row<T>(&self, id: usize, read: impl FnOnce(&RowView) -> T) -> Option<T> {
        let built = self.shared.built.borrow();
        built.rows.iter().find(|row| row.row.id == id).map(read)
    }

    /// The row whose control has the keyboard.
    fn focused_row(&self) -> Option<usize> {
        let at = self.shared.focused_place()?;
        Some(self.shared.built.borrow().rows.get(at)?.row.id)
    }

    /// What the row's control shows, read from the control.
    pub fn shown(&self, id: usize) -> Option<Input> {
        self.with_row(id, RowView::shown)
    }

    /// What a screen reader says of the row's control: its name, and whether it can be used.
    pub fn read_aloud(&self, id: usize) -> Option<(String, bool)> {
        self.with_row(id, |row| {
            let enabled = row.controls().first().is_none_or(|it| it.is_enabled());
            let label = row.label.as_ref().map(Control::text).unwrap_or_default();
            let name = match &row.widget {
                Widget::Switch(it) | Widget::Slider(it, _) | Widget::Button(it) => it.name(),
                // Named by the label before them, or with their value after it.
                _ => label,
            };
            (name, enabled)
        })
    }

    /// How tall the page is, for tests.
    pub fn page_height(&self) -> f64 {
        self.shared.height.get()
    }

    /// As if the owner did this to the row's control. Returns whether it could be done.
    pub fn act(&self, id: usize, change: &Change) -> bool {
        enum Do {
            Press(Control),
            Pick(usize, usize),
            Slide(Control, f64),
            Type(usize, Control, String),
        }
        let at = {
            let built = self.shared.built.borrow();
            built.rows.iter().position(|row| row.row.id == id)
        };
        let Some(at) = at else { return false };
        let todo = self.with_row(id, |row| {
            if !row.row.enabled {
                return None;
            }
            match (&row.widget, change) {
                (Widget::Switch(switch), Change::Flag(on)) => {
                    (switch.is_checked() != *on).then(|| Do::Press(switch.clone()))
                }
                (Widget::Choice(..), Change::Pick(option)) => Some(Do::Pick(at, *option)),
                (Widget::Slider(slider, _), Change::Amount(amount)) => {
                    Some(Do::Slide(slider.clone(), *amount))
                }
                (Widget::Number(field, _), Change::Amount(amount)) => {
                    Some(Do::Type(at, field.clone(), written(*amount)))
                }
                (Widget::Number(field, _) | Widget::Text(field), Change::Text(text)) => {
                    Some(Do::Type(at, field.clone(), text.clone()))
                }
                (Widget::Secret(field, _), Change::Text(text)) if !text.is_empty() => {
                    Some(Do::Type(at, field.clone(), text.clone()))
                }
                (Widget::Secret(_, Some(remove)), Change::Text(_)) => {
                    Some(Do::Press(remove.clone()))
                }
                (Widget::Shortcut(button, _), Change::Listening(_))
                | (Widget::Button(button), Change::Press) => Some(Do::Press(button.clone())),
                _ => None,
            }
        });
        match todo.flatten() {
            Some(Do::Press(control)) => control.press(),
            Some(Do::Pick(at, option)) => {
                self.shared.pick(at, option);
                true
            }
            Some(Do::Slide(slider, amount)) => {
                slider.slide(amount);
                true
            }
            Some(Do::Type(at, field, text)) => {
                field.set_text(&text);
                self.shared.finished_typing(at);
                true
            }
            None => false,
        }
    }

    /// As if this key went down in the window, for tests.
    pub fn send_key(&self, key: u32) {
        let own = self.shared.clone();
        let hear = move |message: &MSG| own.key(message);
        self.shared.screen().send_key(&hear, key, 0, true, false);
    }

    /// The window, for tests.
    pub fn window(&self) -> isize {
        self.shared.screen().window() as isize
    }
}

/// Enough of it to grab is on some display.
fn on_a_display(frame: Rect, works: &[Rect]) -> bool {
    const ENOUGH: f64 = 80.0;
    works.iter().any(|work| {
        let across = (frame.x + frame.w).min(work.x + work.w) - frame.x.max(work.x);
        // The title bar is what moves it.
        across >= ENOUGH && frame.y >= work.y - 1.0 && frame.y + 30.0 <= work.y + work.h
    })
}
