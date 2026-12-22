//! A bubble with pages: text, options to pick, a field to type in and buttons that wait for
//! an answer. Questions and plans use it.
//!
//! Like [`super::Bubble`] it leaves the keyboard to the app in front. Only a click in one of its
//! text fields takes it, until the form goes.

use super::bubble::{BUTTON_HEIGHT, GAP, PADDING, WIDTH};
use super::kit::{
    self, BIG, BODY, Back, CAPTION, CHECK_ROOM, Control, Event, Kind, Words, is_down,
};
use super::main_loop::MainThreadMarker;
use super::popup::{Placed, Popup};
use super::rich_text::RichText;
use super::scale::{scaled, text_scale};
use crate::{FormAction, FormButton, FormItem, FormNeeds, FormPage, FormResult, Rect};
use std::cell::{Cell, OnceCell, RefCell};
use std::rc::{Rc, Weak};
use windows_sys::Win32::UI::Controls::EM_REPLACESEL;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    VK_CONTROL, VK_ESCAPE, VK_MENU, VK_RETURN, VK_SHIFT, VK_TAB, VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    MSG, SendMessageW, SetForegroundWindow, WM_KEYDOWN,
};

const TEXT_LINES: u32 = 6;
const FIELD_HEIGHT: f64 = 26.0;

#[derive(Default)]
struct Page {
    /// All of it, to show or hide.
    controls: Vec<Control>,
    texts: Vec<Rc<RichText>>,
    /// Labels, in order, then Other's when there is one.
    labels: Vec<String>,
    choices: Vec<Control>,
    multi: bool,
    other: Option<Control>,
    field: Option<Control>,
    buttons: Vec<(FormButton, Control)>,
}

impl Page {
    fn has_options(&self) -> bool {
        !self.choices.is_empty()
    }

    /// Empty until complete.
    fn answer(&self) -> String {
        let mut parts = Vec::new();
        for (index, choice) in self.choices.iter().enumerate() {
            if !choice.is_checked() {
                continue;
            }
            let is_other = self.other.is_some() && index == self.choices.len() - 1;
            if is_other {
                let words = self.other_text();
                if words.trim().is_empty() {
                    return String::new();
                }
                parts.push(words.trim().to_string());
            } else {
                parts.push(self.labels[index].clone());
            }
        }
        parts.join(", ")
    }

    fn other_text(&self) -> String {
        self.other.as_ref().map(Control::text).unwrap_or_default()
    }

    fn text(&self) -> String {
        self.field.as_ref().map(Control::text).unwrap_or_default()
    }

    fn allows(&self, needs: FormNeeds) -> bool {
        match needs {
            FormNeeds::Nothing => true,
            FormNeeds::Answer => !self.answer().is_empty(),
            FormNeeds::Text => !self.text().trim().is_empty(),
        }
    }
}

struct Shared {
    on_finish: Box<dyn Fn(FormResult)>,
    finished: Cell<bool>,
    current: Cell<usize>,
    pages: RefCell<Vec<Page>>,
    window: isize,
}

impl Shared {
    fn pressed(&self, page: usize, place: usize) {
        if self.finished.get() || page != self.current.get() {
            return;
        }
        let pages = self.pages.borrow();
        let Some((button, _)) = pages[page].buttons.get(place) else {
            return;
        };
        if !pages[page].allows(button.needs) {
            return;
        }
        match button.action {
            FormAction::Page(next) => {
                drop(pages);
                self.show_page(next);
            }
            FormAction::Finish(code) => {
                let result = FormResult {
                    code,
                    answers: (pages.iter())
                        .filter(|page| page.has_options())
                        .map(Page::answer)
                        .collect(),
                    text: pages[page].text(),
                };
                for (_, button) in pages.iter().flat_map(|page| page.buttons.iter()) {
                    button.enable(false);
                }
                drop(pages);
                self.finished.set(true);
                (self.on_finish)(result);
            }
        }
    }

    /// Up from the start of Other's field goes to the last of the options before it.
    fn leave_other(&self) -> bool {
        let last = {
            let pages = self.pages.borrow();
            let page = &pages[self.current.get()];
            let count = page.choices.len();
            let last = (page.other.is_some() && count > 1).then(|| (count - 2, page.multi));
            last.map(|(index, multi)| (index, multi, page.choices[index].clone()))
        };
        let Some((index, multi, choice)) = last else {
            return false;
        };
        choice.focus();
        if !multi {
            self.picked(index, true);
        }
        true
    }

    /// Escape in a field goes to the page before, when a button does.
    fn go_back(&self) -> bool {
        let here = self.current.get();
        let back = {
            let pages = self.pages.borrow();
            let mut buttons = pages[here].buttons.iter().enumerate();
            buttons.find_map(|(place, (button, _))| match button.action {
                FormAction::Page(page) if page < here => Some(place),
                _ => None,
            })
        };
        back.inspect(|place| self.pressed(here, *place)).is_some()
    }

    fn press_default(&self) {
        let here = self.current.get();
        let place = {
            let pages = self.pages.borrow();
            pages[here]
                .buttons
                .iter()
                .position(|(button, _)| button.default)
        };
        if let Some(place) = place {
            self.pressed(here, place);
        }
    }

    fn clicked(&self, index: usize) {
        let (multi, on) = {
            let pages = self.pages.borrow();
            let page = &pages[self.current.get()];
            let on = page.choices.get(index).is_some_and(Control::is_checked);
            (page.multi, on)
        };
        self.picked(index, !(multi && on));
        self.ready_to_type(index);
    }

    /// Other was picked by a click: its field is ready to type in.
    fn ready_to_type(&self, index: usize) {
        let field = {
            let pages = self.pages.borrow();
            let page = &pages[self.current.get()];
            let is_other = index + 1 == page.choices.len() && page.choices[index].is_checked();
            page.other.clone().filter(|_| is_other)
        };
        if let Some(field) = field {
            // SAFETY: our own window, which the owner has just clicked.
            unsafe { SetForegroundWindow(self.window as _) };
            field.focus();
        }
    }

    fn picked(&self, index: usize, on: bool) {
        {
            let pages = self.pages.borrow();
            let page = &pages[self.current.get()];
            if let Some(choice) = page.choices.get(index) {
                choice.set_checked(on);
                if !page.multi && on {
                    for (other, button) in page.choices.iter().enumerate() {
                        if other != index {
                            button.set_checked(false);
                        }
                    }
                }
            }
        }
        self.refresh();
    }

    fn typed(&self) {
        let other = {
            let pages = self.pages.borrow();
            let page = &pages[self.current.get()];
            let has_words = !page.other_text().trim().is_empty();
            (page.other.is_some() && has_words).then(|| page.choices.len() - 1)
        };
        match other {
            Some(index) => self.picked(index, true),
            None => self.refresh(),
        }
    }

    fn show_page(&self, index: usize) {
        {
            let pages = self.pages.borrow();
            if index >= pages.len() {
                return;
            }
            for (at, page) in pages.iter().enumerate() {
                page.controls.iter().for_each(|it| it.show(at == index));
                page.texts.iter().for_each(|it| it.show(at == index));
            }
        }
        self.current.set(index);
        self.refresh();
        kit::redraw_all(self.window as _);
    }

    /// Buttons work only once the page holds what they need.
    fn refresh(&self) {
        let pages = self.pages.borrow();
        let page = &pages[self.current.get()];
        let finished = self.finished.get();
        for (button, view) in &page.buttons {
            view.enable(!finished && page.allows(button.needs));
        }
    }

    /// Whether the key was for the form and not for what has the keyboard.
    fn key(&self, message: &MSG) -> bool {
        if message.message != WM_KEYDOWN {
            return false;
        }
        let many = match kit::focused_kind() {
            Some(Kind::Field { many, .. }) => Some(many),
            _ => None,
        };
        match message.wParam as u16 {
            VK_TAB => {
                kit::tab(self.window as _, is_down(VK_SHIFT));
                true
            }
            VK_RETURN => {
                let new_line = [VK_CONTROL, VK_SHIFT, VK_MENU].map(is_down).contains(&true);
                if many == Some(true) && new_line {
                    let line = super::window::wide("\r\n");
                    // SAFETY: the field that has the keyboard, and a text that lives on.
                    unsafe { SendMessageW(message.hwnd, EM_REPLACESEL, 1, line.as_ptr() as isize) };
                } else {
                    self.press_default();
                }
                true
            }
            VK_ESCAPE => self.go_back(),
            VK_UP if many.is_some() => {
                let at_start = {
                    let pages = self.pages.borrow();
                    let other = &pages[self.current.get()].other;
                    (other.as_ref()).is_some_and(|field| field.has_focus() && field.at_start())
                };
                at_start && self.leave_other()
            }
            _ => false,
        }
    }
}

/// Everything with its place in points.
#[derive(Default)]
struct Layout {
    placed: Placed,
    texts: RefCell<Vec<(Rc<RichText>, Rect)>>,
}

impl Layout {
    fn fit(&self, scale: f64, words: f64) {
        self.placed.fit(scale, words);
        for (text, area) in &*self.texts.borrow() {
            text.place(*area, scale, words);
        }
    }
}

pub struct Form {
    popup: Popup,
    shared: Rc<Shared>,
    layout: Layout,
    words: f64,
    size: [f64; 2],
}

/// Lays out one page; returns it and its height.
fn build(
    popup: &Popup,
    own: &Weak<Shared>,
    layout: &Layout,
    number: usize,
    items: &[FormItem],
    placed: &mut Vec<(Control, Rect, bool)>,
) -> (Page, f64) {
    let inner = scaled(WIDTH) - 2.0 * scaled(PADDING);
    let window = popup.window();
    let dense = popup.scale() * text_scale();
    let mut page = Page::default();
    let mut y = scaled(PADDING);
    // `lowest` ones stay at the bottom of the form.
    let mut put = |page: &mut Page, control: Control, area: Rect, lowest: bool| {
        page.controls.push(control.clone());
        placed.push((control, area, lowest));
    };
    let area = |x: f64, y: f64, w: f64, h: f64| Rect {
        x: scaled(PADDING) + x,
        y,
        w,
        h,
    };
    let height = |words: Words, text: &str, width: f64, lines| {
        words.height(text, width / text_scale(), dense, lines) * text_scale()
    };
    let field = |placeholder: &str, many: bool| {
        let own = own.clone();
        let kind = Kind::Field {
            many,
            secret: false,
        };
        let field = Control::new(window, kind, Back::Card, "").on(move |event| {
            if let (Event::Changed, Some(shared)) = (event, own.upgrade()) {
                shared.typed();
            }
        });
        field.set_placeholder(placeholder);
        field
    };
    for item in items {
        match item {
            FormItem::Caption(text) | FormItem::Title(text) => {
                let words = if matches!(item, FormItem::Caption(_)) {
                    CAPTION
                } else {
                    BIG
                };
                let h = height(words, text, inner, None);
                let label = Control::new(window, Kind::Label(words), Back::Card, text);
                put(&mut page, label, area(0.0, y, inner, h), false);
                y += h + scaled(GAP);
            }
            FormItem::Text(text) => {
                let words = BODY.wrapped();
                let h = height(words, text, inner, Some(TEXT_LINES));
                let label = Control::new(window, Kind::Label(words), Back::Card, text).on(|_| {});
                if height(words, text, inner, None) > h + 1.0 {
                    popup.hints.set(label.window(), text);
                }
                put(&mut page, label, area(0.0, y, inner, h), false);
                y += h + scaled(GAP);
            }
            FormItem::Scroll {
                text,
                max_height,
                markdown,
            } => {
                let rich = Rc::new(RichText::new(window, text, *markdown, Back::Card));
                let most = scaled(*max_height);
                rich.place(area(0.0, y, inner, most), popup.scale(), text_scale());
                let whole = rich.height() / popup.scale();
                let h = whole.min(most).max(scaled(FIELD_HEIGHT)).ceil();
                let place = area(0.0, y, inner, h);
                layout.texts.borrow_mut().push((rich.clone(), place));
                page.texts.push(rich);
                y += h + scaled(GAP);
            }
            FormItem::Options {
                multi,
                options,
                other,
            } => {
                page.multi = *multi;
                let all = options.iter().map(|(text, about)| (text, about.as_str()));
                let all = all.chain(other.iter().map(|(text, _)| (text, "")));
                for (index, (text, about)) in all.enumerate() {
                    let kind = if *multi { Kind::Check } else { Kind::Radio };
                    let own = own.clone();
                    let choice = Control::new(window, kind, Back::Card, text).on(move |event| {
                        if let (Event::Press, Some(shared)) = (event, own.upgrade()) {
                            shared.clicked(index);
                        }
                    });
                    let words = kit::words(13.0, super::text::REGULAR, kit::Ink::Text).wrapped();
                    let room = inner - scaled(CHECK_ROOM);
                    let h = height(words, text, room, Some(4)).max(scaled(20.0));
                    popup.hints.set(choice.window(), about);
                    page.labels.push(text.clone());
                    page.choices.push(choice.clone());
                    put(&mut page, choice, area(0.0, y, inner, h), false);
                    y += h + scaled(GAP);
                    if !about.is_empty() {
                        let h = height(CAPTION, about, room, None);
                        let line = Control::new(window, Kind::Label(CAPTION), Back::Card, about)
                            .on(|_| {});
                        popup.hints.set(line.window(), about);
                        y -= scaled(GAP) / 2.0;
                        put(&mut page, line, area(scaled(CHECK_ROOM), y, room, h), false);
                        y += h + scaled(GAP);
                    }
                }
                if let Some((_, placeholder)) = other {
                    let field = field(placeholder, false);
                    let room = inner - scaled(CHECK_ROOM);
                    let h = scaled(FIELD_HEIGHT);
                    page.other = Some(field.clone());
                    put(
                        &mut page,
                        field,
                        area(scaled(CHECK_ROOM), y, room, h),
                        false,
                    );
                    y += h + scaled(GAP);
                }
            }
            FormItem::Field {
                placeholder,
                height,
            } => {
                let field = field(placeholder, true);
                let h = scaled(*height).max(scaled(FIELD_HEIGHT));
                page.field = Some(field.clone());
                put(&mut page, field, area(0.0, y, inner, h), false);
                y += h + scaled(GAP);
            }
            FormItem::Buttons(buttons) => {
                y += scaled(GAP);
                let count = buttons.len().max(1) as f64;
                let width = (inner - scaled(GAP) * (count - 1.0)) / count;
                for (at, button) in buttons.iter().enumerate() {
                    let place = page.buttons.len();
                    let own = own.clone();
                    let kind = Kind::Button {
                        strong: button.default,
                    };
                    let control =
                        Control::new(window, kind, Back::Card, &button.title).on(move |event| {
                            if let (Event::Press, Some(shared)) = (event, own.upgrade()) {
                                shared.pressed(number, place);
                            }
                        });
                    let x = at as f64 * (width + scaled(GAP));
                    let place = area(x, y, width, scaled(BUTTON_HEIGHT));
                    page.buttons.push((button.clone(), control.clone()));
                    put(&mut page, control, place, true);
                }
                y += scaled(BUTTON_HEIGHT) + scaled(GAP);
            }
        }
    }
    (page, y - scaled(GAP) + scaled(PADDING))
}

impl Form {
    /// The pet is not drawn here.
    pub fn with_pet(
        mtm: MainThreadMarker,
        pages: &[FormPage],
        _pet: Option<&crate::Portrait>,
        on_finish: impl Fn(FormResult) + 'static,
    ) -> Self {
        Self::new(mtm, pages, on_finish)
    }

    /// Made hidden, on the first page; [`Form::show`] puts it on screen. `on_finish` is called
    /// once, for the first button that finishes.
    pub fn new(
        mtm: MainThreadMarker,
        pages: &[FormPage],
        on_finish: impl Fn(FormResult) + 'static,
    ) -> Self {
        let slot: Rc<OnceCell<Weak<Shared>>> = Rc::default();
        let own = slot.clone();
        let popup = Popup::new(mtm, [scaled(WIDTH), 100.0], move |message| {
            let shared = own.get().and_then(Weak::upgrade);
            shared.is_some_and(|shared| shared.key(message))
        });
        let shared = Rc::new(Shared {
            on_finish: Box::new(on_finish),
            finished: Cell::new(false),
            current: Cell::new(0),
            pages: RefCell::default(),
            window: popup.window() as isize,
        });
        let own = Rc::downgrade(&shared);
        let _ = slot.set(own.clone());
        let layout = Layout::default();
        let built: Vec<_> = (pages.iter().enumerate())
            .map(|(number, page)| {
                let mut placed = Vec::new();
                let (page, height) = build(&popup, &own, &layout, number, &page.items, &mut placed);
                (page, height, placed)
            })
            .collect();
        let height = built.iter().map(|(_, h, _)| *h).fold(60.0, f64::max).ceil();
        for (page, own, placed) in built {
            // Every page is as tall as the tallest; the buttons stay at the bottom.
            for (control, mut area, lowest) in placed {
                if lowest {
                    area.y += height - own;
                }
                layout.placed.add(&control, area);
            }
            shared.pages.borrow_mut().push(page);
        }
        layout.fit(popup.scale(), text_scale());
        if !pages.is_empty() {
            shared.show_page(0);
        }
        Self {
            popup,
            shared,
            layout,
            words: text_scale(),
            size: [scaled(WIDTH), height],
        }
    }

    /// Width and height in points.
    pub fn size(&self) -> [f64; 2] {
        self.size
    }

    /// At this place, in top-left coordinates, without taking the keyboard.
    pub fn show(&self, frame: Rect) {
        self.popup
            .show(frame, |scale| self.layout.fit(scale, self.words));
    }

    pub fn close(&self) {
        self.popup.close();
    }

    pub fn set_on_top(&self, on_top: bool) {
        self.popup.set_on_top(on_top);
    }

    pub fn is_visible(&self) -> bool {
        self.popup.is_visible()
    }

    pub fn is_key(&self) -> bool {
        self.popup.is_key()
    }

    /// The page shown, from 0.
    pub fn page(&self) -> usize {
        self.shared.current.get()
    }

    /// As if the owner clicked the button with this title on the page shown. Returns whether it
    /// could be clicked.
    pub fn press(&self, title: &str) -> bool {
        let button = {
            let pages = self.shared.pages.borrow();
            let mut buttons = pages[self.page()].buttons.iter();
            buttons
                .find(|(button, _)| button.title == title)
                .map(|(_, view)| view.clone())
        };
        button.is_some_and(|button| button.press())
    }

    /// As if the owner clicked this option on the page shown; after the options, Other.
    pub fn pick(&self, index: usize) {
        let choice = {
            let pages = self.shared.pages.borrow();
            pages[self.page()].choices.get(index).cloned()
        };
        choice.inspect(|choice| {
            choice.press();
        });
    }

    /// As if the owner pressed Up (or Escape) in the field, with the cursor at its start.
    /// Returns whether it did anything.
    pub fn press_key_in_field(&self, up: bool) -> bool {
        if up {
            self.shared.leave_other()
        } else {
            self.shared.go_back()
        }
    }

    /// As if the owner typed this, in place of what was there, in the page's field, or in
    /// Other's when the page has options.
    pub fn type_text(&self, text: &str) {
        let field = {
            let pages = self.shared.pages.borrow();
            let page = &pages[self.page()];
            page.other.clone().or_else(|| page.field.clone())
        };
        field.inspect(|field| field.type_text(text));
    }

    /// The window, for tests.
    pub fn window(&self) -> isize {
        self.popup.window() as isize
    }
}
