//! A bubble with pages: text, options to pick, a field to type in and buttons that wait for
//! an answer. Questions and plans use it.
//!
//! Like [`super::Bubble`] it shows without becoming key, so the app in front keeps the
//! keyboard. Only a click in one of its text fields makes it key, and even then the app is not
//! brought forward.

use super::bubble::label;
use super::garden::{Look, Pill, Weight, dress, enter, rounded, shade, with_shadow};
use super::panel::{FLOATING_STYLE, make_floating};
use super::text_scale::scaled;
use super::to_appkit;
pub use crate::{FormAction, FormButton, FormItem, FormNeeds, FormPage, FormResult};
use crate::{Portrait, Rect};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAutoresizingMaskOptions, NSBackingStoreType, NSBezierPath, NSButton, NSControl,
    NSControlStateValueOff, NSControlStateValueOn, NSControlTextEditingDelegate, NSFont,
    NSLineBreakMode, NSPanel, NSScrollView, NSTextField, NSTextFieldDelegate, NSTextView, NSView,
};
use objc2_foundation::{NSNotification, NSPoint, NSRange, NSRect, NSSize, NSString};
use std::cell::{Cell, RefCell};

const WIDTH: f64 = 340.0;
const PADDING: f64 = 18.0;
const GAP: f64 = 6.0;
const BUTTON_HEIGHT: f64 = 32.0;
const TEXT_LINES: isize = 6;
const INDENT: f64 = 20.0;
/// Around the words of an option, inside its own box.
const INSET: f64 = 10.0;
const FIELD_HEIGHT: f64 = 24.0;

struct Page {
    view: Retained<NSView>,
    /// Labels, in order, then Other's when there is one.
    labels: Vec<String>,
    choices: Vec<Retained<NSButton>>,
    /// Behind each choice; a click there is a click on it.
    backs: Vec<Retained<OptionBack>>,
    multi: bool,
    other: Option<Retained<NSTextField>>,
    field: Option<Retained<NSTextField>>,
    buttons: Vec<(FormButton, Retained<NSButton>)>,
}

impl Page {
    fn has_options(&self) -> bool {
        !self.choices.is_empty()
    }

    /// Empty until complete.
    fn answer(&self) -> String {
        let mut parts = Vec::new();
        for (index, choice) in self.choices.iter().enumerate() {
            if choice.state() != NSControlStateValueOn {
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
        (self.other.as_ref())
            .map(|field| field.stringValue().to_string())
            .unwrap_or_default()
    }

    fn text(&self) -> String {
        (self.field.as_ref())
            .map(|field| field.stringValue().to_string())
            .unwrap_or_default()
    }

    fn allows(&self, needs: FormNeeds) -> bool {
        match needs {
            FormNeeds::Nothing => true,
            FormNeeds::Answer => !self.answer().is_empty(),
            FormNeeds::Text => !self.text().trim().is_empty(),
        }
    }
}

struct Ivars {
    on_finish: Box<dyn Fn(FormResult)>,
    finished: Cell<bool>,
    current: Cell<usize>,
    pages: RefCell<Vec<Page>>,
}

define_class!(
    // SAFETY: NSView has no subclassing requirements and the type has no `Drop`.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClawdFormView"]
    #[ivars = Ivars]
    struct FormView;

    impl FormView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&AnyObject>) -> bool {
            true
        }

        #[unsafe(method(press:))]
        fn press_button(&self, sender: Option<&NSButton>) {
            if let Some(sender) = sender {
                self.pressed(sender.tag().max(0) as usize);
            }
        }

        #[unsafe(method(pick:))]
        fn pick_choice(&self, sender: Option<&NSButton>) {
            if let Some(sender) = sender {
                let index = sender.tag().max(0) as usize;
                self.picked(index, false);
                self.ready_to_type(index);
            }
        }
    }

    unsafe impl NSObjectProtocol for FormView {}

    unsafe impl NSControlTextEditingDelegate for FormView {
        #[unsafe(method(controlTextDidChange:))]
        fn text_did_change(&self, _notification: &NSNotification) {
            self.typed();
        }

        #[unsafe(method(control:textView:doCommandBySelector:))]
        fn does_command(&self, _field: &NSControl, words: &NSTextView, command: Sel) -> bool {
            let at_start = words.selectedRange() == NSRange::new(0, 0);
            if command == sel!(moveUp:) && at_start {
                self.leave_other()
            } else if command == sel!(cancelOperation:) {
                self.go_back()
            } else {
                false
            }
        }
    }

    unsafe impl NSTextFieldDelegate for FormView {}
);

define_class!(
    // SAFETY: NSView has no subclassing requirements and the type has no `Drop`.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClawdFormPageView"]
    struct PageView;

    impl PageView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }
    }
);

define_class!(
    // SAFETY: NSView has no subclassing requirements and the type has no `Drop`.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClawdOptionBack"]
    #[ivars = Retained<NSButton>]
    struct OptionBack;

    impl OptionBack {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&AnyObject>) -> bool {
            true
        }

        // Otherwise the release would go elsewhere.
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, _event: &AnyObject) {}

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, _event: &AnyObject) {
            // SAFETY: the option's target is the view that holds this one.
            unsafe { self.ivars().performClick(None) };
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            let area = self.bounds();
            let inside = NSRect::new(
                NSPoint::new(1.0, 1.0),
                NSSize::new(area.size.width - 2.0, area.size.height - 2.0),
            );
            let shape =
                NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(inside, 12.0, 12.0);
            shade(|g| g.soft).setFill();
            shape.fill();
            if self.ivars().state() == NSControlStateValueOn {
                shade(|g| g.accent).setStroke();
                shape.setLineWidth(2.0);
                shape.stroke();
            }
        }
    }
);

define_class!(
    // SAFETY: NSPanel has no subclassing requirements and the type has no `Drop`.
    #[unsafe(super(NSPanel))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClawdFormPanel"]
    struct FormPanel;

    impl FormPanel {
        // A panel without a title bar only takes the keyboard when it says so: here, only
        // when the owner clicks into a field, as `becomesKeyOnlyIfNeeded` asks.
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key_window(&self) -> bool {
            true
        }
    }
);

impl FormView {
    fn page_count(&self) -> usize {
        self.ivars().pages.borrow().len()
    }

    /// A button's tag is its page times 100 plus its place.
    fn pressed(&self, tag: usize) {
        let (page, place) = (tag / 100, tag % 100);
        if self.ivars().finished.get() || page != self.ivars().current.get() {
            return;
        }
        let pages = self.ivars().pages.borrow();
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
                    button.setEnabled(false);
                }
                drop(pages);
                self.ivars().finished.set(true);
                (self.ivars().on_finish)(result);
            }
        }
    }

    /// Up from the start of Other's field goes to the last of the options before it.
    fn leave_other(&self) -> bool {
        let last = {
            let pages = self.ivars().pages.borrow();
            let page = &pages[self.ivars().current.get()];
            let count = page.choices.len();
            let last = (page.other.is_some() && count > 1).then(|| (count - 2, page.multi));
            last.map(|(index, multi)| (index, multi, page.choices[index].clone()))
        };
        let Some((index, multi, choice)) = last else {
            return false;
        };
        if let Some(window) = self.window() {
            window.makeFirstResponder(Some(&choice));
        }
        if !multi {
            choice.setState(NSControlStateValueOn);
            self.picked(index, false);
        }
        true
    }

    /// Escape in a field goes to the page before, when a button does.
    fn go_back(&self) -> bool {
        let here = self.ivars().current.get();
        let back = {
            let pages = self.ivars().pages.borrow();
            let mut buttons = pages[here].buttons.iter().enumerate();
            buttons.find_map(|(place, (button, _))| match button.action {
                FormAction::Page(page) if page < here => Some(here * 100 + place),
                _ => None,
            })
        };
        back.inspect(|tag| self.pressed(*tag)).is_some()
    }

    /// Other was picked by a click: its field is ready to type in.
    fn ready_to_type(&self, index: usize) {
        let field = {
            let pages = self.ivars().pages.borrow();
            let page = &pages[self.ivars().current.get()];
            let is_other = index + 1 == page.choices.len()
                && page.choices[index].state() == NSControlStateValueOn;
            page.other.clone().filter(|_| is_other)
        };
        if let (Some(field), Some(window)) = (field, self.window()) {
            window.makeKeyWindow();
            window.makeFirstResponder(Some(&field));
        }
    }

    /// `typing` says the owner wrote in Other's field, which picks it.
    fn picked(&self, index: usize, typing: bool) {
        {
            let pages = self.ivars().pages.borrow();
            let page = &pages[self.ivars().current.get()];
            if let Some(choice) = page.choices.get(index) {
                if typing {
                    choice.setState(NSControlStateValueOn);
                }
                if !page.multi && choice.state() == NSControlStateValueOn {
                    for (other, button) in page.choices.iter().enumerate() {
                        if other != index {
                            button.setState(NSControlStateValueOff);
                        }
                    }
                }
            }
        }
        self.refresh();
    }

    fn typed(&self) {
        let other = {
            let pages = self.ivars().pages.borrow();
            let page = &pages[self.ivars().current.get()];
            let has_words = !page.other_text().trim().is_empty();
            (page.other.is_some() && has_words).then(|| page.choices.len() - 1)
        };
        match other {
            Some(index) => self.picked(index, true),
            None => self.refresh(),
        }
    }

    fn show_page(&self, index: usize) {
        let pages = self.ivars().pages.borrow();
        if index >= pages.len() {
            return;
        }
        for (at, page) in pages.iter().enumerate() {
            page.view.setHidden(at != index);
        }
        drop(pages);
        self.ivars().current.set(index);
        self.refresh();
    }

    /// Buttons work only once the page holds what they need.
    fn refresh(&self) {
        let pages = self.ivars().pages.borrow();
        let page = &pages[self.ivars().current.get()];
        let finished = self.ivars().finished.get();
        for (button, view) in &page.buttons {
            view.setEnabled(!finished && page.allows(button.needs));
        }
        for back in &page.backs {
            back.setNeedsDisplay(true);
        }
    }

    fn target(&self) -> &AnyObject {
        self.as_ref()
    }

    /// Lays out one page; returns it and its height.
    fn build(&self, number: usize, items: &[FormItem]) -> (Page, f64) {
        let mtm = self.mtm();
        let inner = scaled(WIDTH) - 2.0 * scaled(PADDING);
        // SAFETY: the designated initializer of NSView.
        let view: Retained<PageView> =
            unsafe { msg_send![PageView::alloc(mtm), initWithFrame: NSRect::ZERO] };
        let view: Retained<NSView> = view.into_super();
        let mut page = Page {
            view: view.clone(),
            labels: Vec::new(),
            choices: Vec::new(),
            backs: Vec::new(),
            multi: false,
            other: None,
            field: None,
            buttons: Vec::new(),
        };
        let mut y = scaled(PADDING);
        let place = |item: &NSView, x: f64, height: f64, y: &mut f64| {
            item.setFrame(NSRect::new(
                NSPoint::new(scaled(PADDING) + x, *y),
                NSSize::new(inner - x, height),
            ));
            view.addSubview(item);
            *y += height + scaled(GAP);
        };
        for item in items {
            match item {
                FormItem::Caption(text) => {
                    let caption = label(mtm, text, &NSFont::systemFontOfSize(scaled(11.0)), false);
                    caption.setTextColor(Some(&shade(|g| g.muted)));
                    place(&caption, 0.0, caption.fittingSize().height, &mut y);
                }
                FormItem::Title(text) => {
                    let title = label(mtm, text, &rounded(scaled(17.0), Weight::Heavy), false);
                    title.setTextColor(Some(&shade(|g| g.ink)));
                    place(&title, 0.0, title.fittingSize().height, &mut y);
                }
                FormItem::Text(text) => {
                    let body = label(mtm, text, &NSFont::systemFontOfSize(scaled(12.0)), true);
                    body.setTextColor(Some(&shade(|g| g.ink)));
                    body.setMaximumNumberOfLines(TEXT_LINES);
                    body.setPreferredMaxLayoutWidth(inner);
                    body.setToolTip(Some(&NSString::from_str(text)));
                    place(&body, 0.0, body.fittingSize().height, &mut y);
                }
                FormItem::Scroll {
                    text,
                    max_height,
                    markdown,
                } => {
                    let scroll = scroll_text(mtm, text, *markdown, inner, scaled(*max_height));
                    let height = scroll.frame().size.height;
                    place(&scroll, 0.0, height, &mut y);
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
                        let title = NSString::from_str(text);
                        // SAFETY: the view answers `pick:` and outlives its buttons.
                        let choice = unsafe {
                            if *multi {
                                NSButton::checkboxWithTitle_target_action(
                                    &title,
                                    Some(self.target()),
                                    Some(sel!(pick:)),
                                    mtm,
                                )
                            } else {
                                NSButton::radioButtonWithTitle_target_action(
                                    &title,
                                    Some(self.target()),
                                    Some(sel!(pick:)),
                                    mtm,
                                )
                            }
                        };
                        choice.setTag(index as isize);
                        choice.setFont(Some(&NSFont::systemFontOfSize(scaled(13.0))));
                        choice.setState(NSControlStateValueOff);
                        if !about.is_empty() {
                            choice.setToolTip(Some(&NSString::from_str(about)));
                        }
                        let inset = scaled(INSET);
                        let room = inner - 2.0 * inset;
                        let mut tall = inset * 0.7;
                        // SAFETY: the designated initializer of NSView.
                        let back: Retained<OptionBack> = unsafe {
                            let back = OptionBack::alloc(mtm).set_ivars(choice.clone());
                            msg_send![super(back), initWithFrame: NSRect::ZERO]
                        };
                        let height = choice.fittingSize().height;
                        choice.setFrame(NSRect::new(
                            NSPoint::new(inset, tall),
                            NSSize::new(room, height),
                        ));
                        back.addSubview(&choice);
                        tall += height;
                        if !about.is_empty() {
                            let line =
                                label(mtm, about, &NSFont::systemFontOfSize(scaled(11.0)), false);
                            line.setTextColor(Some(&shade(|g| g.muted)));
                            line.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
                            let height = line.fittingSize().height;
                            // The mark of a choice keeps its size, so its words stay where they were.
                            line.setFrame(NSRect::new(
                                NSPoint::new(inset + INDENT, tall),
                                NSSize::new(room - INDENT, height),
                            ));
                            back.addSubview(&line);
                            tall += height;
                        }
                        let is_other = other.is_some() && index == options.len();
                        if let Some((_, placeholder)) = other.as_ref().filter(|_| is_other) {
                            let field = self.field(placeholder, false);
                            field.setFrame(NSRect::new(
                                NSPoint::new(inset + INDENT, tall + 4.0),
                                NSSize::new(room - INDENT, scaled(FIELD_HEIGHT)),
                            ));
                            back.addSubview(&field);
                            tall += 4.0 + scaled(FIELD_HEIGHT) + inset * 0.3;
                            page.other = Some(field);
                        }
                        place(&back, 0.0, (tall + inset * 0.7).ceil(), &mut y);
                        page.backs.push(back);
                        page.labels.push(text.clone());
                        page.choices.push(choice);
                    }
                }
                FormItem::Field {
                    placeholder,
                    height,
                } => {
                    let field = self.field(placeholder, true);
                    place(
                        &field,
                        0.0,
                        scaled(*height).max(scaled(FIELD_HEIGHT)),
                        &mut y,
                    );
                    page.field = Some(field);
                }
                FormItem::Buttons(buttons) => {
                    y += scaled(GAP);
                    let count = buttons.len().max(1) as f64;
                    let width = (inner - scaled(GAP) * (count - 1.0)) / count;
                    for (at, button) in buttons.iter().enumerate() {
                        let place_in_page = page.buttons.len();
                        let look = if button.default {
                            Look::Main
                        } else {
                            Look::Plain
                        };
                        let view_button = Pill::new(mtm, &button.title, look, scaled(13.0));
                        // SAFETY: the view answers `press:` and outlives its buttons.
                        unsafe {
                            view_button.setTarget(Some(self.target()));
                            view_button.setAction(Some(sel!(press:)));
                        }
                        view_button.setTag((number * 100 + place_in_page) as isize);
                        if button.default {
                            view_button.setKeyEquivalent(&NSString::from_str("\r"));
                        }
                        view_button.setFrame(NSRect::new(
                            NSPoint::new(scaled(PADDING) + at as f64 * (width + scaled(GAP)), y),
                            NSSize::new(width, scaled(BUTTON_HEIGHT)),
                        ));
                        view.addSubview(&view_button);
                        page.buttons
                            .push((button.clone(), view_button.into_super()));
                    }
                    y += scaled(BUTTON_HEIGHT) + scaled(GAP);
                }
            }
        }
        (page, y - scaled(GAP) + scaled(PADDING))
    }

    fn field(&self, placeholder: &str, wraps: bool) -> Retained<NSTextField> {
        let field = NSTextField::textFieldWithString(&NSString::new(), self.mtm());
        field.setPlaceholderString(Some(&NSString::from_str(placeholder)));
        field.setFont(Some(&NSFont::systemFontOfSize(scaled(12.0))));
        if wraps {
            field.setUsesSingleLineMode(false);
            if let Some(cell) = field.cell() {
                cell.setWraps(true);
                cell.setScrollable(false);
            }
        }
        // SAFETY: the field holds its delegate weakly; the view outlives the field it holds.
        unsafe { field.setDelegate(Some(ProtocolObject::from_ref(self))) };
        field
    }
}

/// Selectable text that scrolls once it is taller than `max_height`.
fn scroll_text(
    mtm: MainThreadMarker,
    text: &str,
    markdown: bool,
    width: f64,
    max_height: f64,
) -> Retained<NSScrollView> {
    let text_view = NSTextView::initWithFrame(
        NSTextView::alloc(mtm),
        NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(width, 10.0)),
    );
    text_view.setEditable(false);
    text_view.setSelectable(true);
    text_view.setDrawsBackground(false);
    text_view.setRichText(false);
    text_view.setFont(Some(&NSFont::systemFontOfSize(scaled(12.0))));
    text_view.setTextContainerInset(NSSize::new(0.0, 2.0));
    text_view.setVerticallyResizable(true);
    text_view.setHorizontallyResizable(false);
    text_view.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
    // SAFETY: a text view made with a frame has a text container.
    if let Some(container) = unsafe { text_view.textContainer() } {
        container.setWidthTracksTextView(true);
        container.setLineFragmentPadding(0.0);
    }
    text_view.setTextColor(Some(&shade(|g| g.ink)));
    text_view.setString(&NSString::from_str(text));
    if markdown {
        // SAFETY: a text view made with a frame has its storage.
        if let Some(storage) = unsafe { text_view.textStorage() } {
            storage.setAttributedString(&super::rich_text::markdown(mtm, text));
        }
    }
    text_view.sizeToFit();
    let height = text_view
        .frame()
        .size
        .height
        .min(max_height)
        .max(scaled(FIELD_HEIGHT))
        .ceil();
    let scroll = NSScrollView::initWithFrame(
        NSScrollView::alloc(mtm),
        NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(width, height)),
    );
    scroll.setDrawsBackground(false);
    scroll.setHasVerticalScroller(text_view.frame().size.height > height);
    scroll.setAutohidesScrollers(true);
    scroll.setDocumentView(Some(&text_view));
    scroll
}

pub struct Form {
    panel: Retained<FormPanel>,
    view: Retained<FormView>,
    size: [f64; 2],
}

impl Form {
    /// Made hidden, on the first page; [`Form::show`] puts it on screen. `on_finish` is called
    /// once, for the first button that finishes.
    pub fn new(
        mtm: MainThreadMarker,
        pages: &[FormPage],
        on_finish: impl Fn(FormResult) + 'static,
    ) -> Self {
        Self::with_pet(mtm, pages, None, on_finish)
    }

    /// The same, with the pet standing on it.
    pub fn with_pet(
        mtm: MainThreadMarker,
        pages: &[FormPage],
        pet: Option<&Portrait>,
        on_finish: impl Fn(FormResult) + 'static,
    ) -> Self {
        let view = FormView::alloc(mtm).set_ivars(Ivars {
            on_finish: Box::new(on_finish),
            finished: Cell::new(false),
            current: Cell::new(0),
            pages: RefCell::default(),
        });
        // SAFETY: the designated initializer of NSView.
        let view: Retained<FormView> = unsafe {
            msg_send![super(view), initWithFrame: NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(scaled(WIDTH), 100.0))]
        };
        let built: Vec<(Page, f64)> = (pages.iter().enumerate())
            .map(|(number, page)| view.build(number, &page.items))
            .collect();
        let height = built.iter().map(|(_, h)| *h).fold(60.0, f64::max).ceil();
        for (page, own) in &built {
            // Every page is as tall as the tallest; the buttons stay at the bottom.
            let shift = height - own;
            for (_, button) in &page.buttons {
                let mut frame = button.frame();
                frame.origin.y += shift;
                button.setFrame(frame);
            }
            page.view.setFrame(NSRect::new(
                NSPoint::new(0.0, 0.0),
                NSSize::new(scaled(WIDTH), height),
            ));
            view.addSubview(&page.view);
        }
        *view.ivars().pages.borrow_mut() = built.into_iter().map(|(page, _)| page).collect();
        let size = [scaled(WIDTH), height];
        view.setFrameSize(NSSize::new(size[0], size[1]));
        if view.page_count() > 0 {
            view.show_page(0);
        }

        let frame = to_appkit(
            Rect {
                x: 0.0,
                y: 0.0,
                w: size[0],
                h: size[1],
            },
            mtm,
        );
        // SAFETY: the designated initializer of NSPanel's NSWindow.
        let panel: Retained<FormPanel> = unsafe {
            msg_send![FormPanel::alloc(mtm), initWithContentRect: frame, styleMask: FLOATING_STYLE, backing: NSBackingStoreType::Buffered, defer: false]
        };
        make_floating(&panel);
        let size = dress(&panel, size, &view, pet);
        Self { panel, view, size }
    }

    /// Width and height in points.
    pub fn size(&self) -> [f64; 2] {
        self.size
    }

    /// At this place, in top-left coordinates, without taking the keyboard.
    pub fn show(&self, frame: Rect) {
        let mtm = self.view.mtm();
        let frame = to_appkit(with_shadow(frame), mtm);
        // It follows the pet frame by frame: nothing to do when it is already there.
        if self.panel.isVisible() && self.panel.frame() == frame {
            return;
        }
        let comes = !self.panel.isVisible();
        self.panel.setFrame_display(frame, true);
        self.panel.orderFrontRegardless();
        if comes {
            enter(&self.panel);
        }
    }

    pub fn close(&self) {
        self.panel.orderOut(None);
    }

    pub fn set_on_top(&self, on_top: bool) {
        super::panel::set_on_top(&self.panel, on_top);
    }

    pub fn is_visible(&self) -> bool {
        self.panel.isVisible()
    }

    pub fn is_key(&self) -> bool {
        self.panel.isKeyWindow()
    }

    /// The page shown, from 0.
    pub fn page(&self) -> usize {
        self.view.ivars().current.get()
    }

    /// As if the owner clicked the button with this title on the page shown. Returns whether it
    /// could be clicked.
    pub fn press(&self, title: &str) -> bool {
        let button = {
            let pages = self.view.ivars().pages.borrow();
            pages[self.page()]
                .buttons
                .iter()
                .find(|(button, _)| button.title == title)
                .map(|(_, view)| view.clone())
        };
        match button {
            Some(button) if button.isEnabled() => {
                // SAFETY: the button's target is the view, alive as long as `self`.
                unsafe { button.performClick(None) };
                true
            }
            _ => false,
        }
    }

    /// As if the owner clicked this option on the page shown; after the options, Other.
    pub fn pick(&self, index: usize) {
        let choice = {
            let pages = self.view.ivars().pages.borrow();
            pages[self.page()].choices.get(index).cloned()
        };
        if let Some(choice) = choice {
            // SAFETY: the option's target is the view, alive as long as `self`.
            unsafe { choice.performClick(None) };
        }
    }

    /// As if the owner pressed Up (or Escape) in the field, with the cursor at its start.
    /// Returns whether it did anything.
    pub fn press_key_in_field(&self, up: bool) -> bool {
        if up {
            self.view.leave_other()
        } else {
            self.view.go_back()
        }
    }

    /// As if the owner typed this, in place of what was there, in the page's field, or in
    /// Other's when the page has options.
    pub fn type_text(&self, text: &str) {
        let field = {
            let pages = self.view.ivars().pages.borrow();
            let page = &pages[self.page()];
            page.other.clone().or_else(|| page.field.clone())
        };
        if let Some(field) = field {
            field.setStringValue(&NSString::from_str(text));
            self.view.typed();
        }
    }
}

impl Drop for Form {
    fn drop(&mut self) {
        self.panel.orderOut(None);
    }
}
