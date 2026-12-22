//! A grid of squares, darker where there was more, or a line of bars; each says what it is
//! under the pointer.

use super::bubble::label;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAccessibility, NSAccessibilityImageRole, NSBezierPath, NSColor, NSFont, NSTextField, NSView,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use std::cell::RefCell;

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

const SPACE: f64 = 2.0;
const BARS: f64 = 72.0;

pub(super) struct Ivars {
    squares: Squares,
    names: Vec<Retained<NSTextField>>,
    /// The words of each square's hint, which the system does not keep.
    hints: Vec<Retained<NSString>>,
    places: RefCell<Vec<NSRect>>,
    scale: f64,
}

define_class!(
    // SAFETY: NSView has no subclassing requirements and the type has no `Drop`.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClawdSquares"]
    #[ivars = Ivars]
    pub(super) struct SquaresView;

    impl SquaresView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, dirty: NSRect) {
            self.draw(dirty);
        }
    }
);

fn area(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}

/// The height of a square, given its width.
fn height_of(squares: &Squares, width: f64, scale: f64) -> f64 {
    if squares.bars {
        BARS
    } else if squares.columns.len() == 7 {
        26.0 * scale
    } else {
        width.clamp(10.0, 18.0)
    }
}

impl SquaresView {
    pub(super) fn new(
        mtm: MainThreadMarker,
        squares: &Squares,
        name: &str,
        scale: f64,
    ) -> Retained<Self> {
        let font = NSFont::systemFontOfSize(10.0 * scale);
        let names: Vec<_> = (squares.columns.iter().chain(&squares.rows))
            .map(|text| {
                let name = label(mtm, text, &font, false);
                name.setTextColor(Some(&NSColor::secondaryLabelColor()));
                name.sizeToFit();
                name
            })
            .collect();
        let hints = (squares.cells.iter()).map(|cell| NSString::from_str(&cell.hint));
        let view = Self::alloc(mtm).set_ivars(Ivars {
            squares: squares.clone(),
            hints: hints.collect(),
            names,
            places: RefCell::default(),
            scale,
        });
        // SAFETY: the designated initializer of NSView.
        let view: Retained<Self> = unsafe { msg_send![super(view), initWithFrame: NSRect::ZERO] };
        for name in &view.ivars().names {
            view.addSubview(name);
        }
        // VoiceOver reads the squares with something in them.
        let busy = squares.cells.iter().filter(|cell| cell.level > 0.0);
        let busy: Vec<String> = busy.map(|cell| cell.hint.replace('\n', ", ")).collect();
        view.setAccessibilityElement(true);
        // SAFETY: a constant of AppKit.
        view.setAccessibilityRole(Some(unsafe { NSAccessibilityImageRole }));
        view.setAccessibilityLabel(Some(&NSString::from_str(name)));
        view.setAccessibilityHelp(Some(&NSString::from_str(&busy.join(". "))));
        view
    }

    /// Takes the whole width; returns the height.
    pub(super) fn fit(&self, width: f64) -> f64 {
        let Ivars {
            squares,
            names,
            hints,
            places,
            scale,
        } = self.ivars();
        let count = squares.columns.len().max(1);
        let (columns, rows) = names.split_at(squares.columns.len());
        let left = (rows.iter().map(|name| name.frame().size.width)).fold(0.0, f64::max);
        let left = if left > 0.0 { left + 6.0 } else { 0.0 };
        let each = (width - left) / count as f64;
        let tall = height_of(squares, each - SPACE, *scale) + SPACE;
        let head = 16.0 * scale;
        // The names of the bars go under them.
        let top = if squares.bars { 0.0 } else { head };
        for (at, name) in columns.iter().enumerate() {
            let size = name.frame().size;
            let x = left + each * (at as f64 + 0.5) - size.width / 2.0;
            let y = if squares.bars { tall } else { 0.0 };
            let x = x.clamp(0.0, (width - size.width).max(0.0));
            name.setFrameOrigin(NSPoint::new(x.round(), y));
        }
        for (at, name) in rows.iter().enumerate() {
            let y = top + tall * (at as f64 + 0.5) - name.frame().size.height / 2.0;
            name.setFrameOrigin(NSPoint::new(0.0, y.round()));
        }
        let mut made = Vec::with_capacity(squares.cells.len());
        for at in 0..squares.cells.len() {
            let (row, column) = ((at / count) as f64, (at % count) as f64);
            made.push(area(
                left + each * column,
                top + tall * row,
                each - SPACE,
                tall - SPACE,
            ));
        }
        self.removeAllToolTips();
        for (place, hint) in made.iter().zip(hints) {
            if hint.length() > 0 {
                let owner: &AnyObject = hint;
                // SAFETY: the owner is a string, which the view keeps for as long as it lives.
                unsafe {
                    let _: isize = msg_send![
                        self,
                        addToolTipRect: *place,
                        owner: owner,
                        userData: std::ptr::null_mut::<std::ffi::c_void>(),
                    ];
                }
            }
        }
        places.replace(made);
        let lines = squares.cells.len().div_ceil(count) as f64;
        let height = (top + tall * lines + if squares.bars { head } else { 0.0 }).ceil();
        self.setFrameSize(NSSize::new(width, height));
        self.setNeedsDisplay(true);
        height
    }

    fn draw(&self, dirty: NSRect) {
        let Ivars {
            squares,
            places,
            scale,
            ..
        } = self.ivars();
        let accent = NSColor::controlAccentColor();
        let ink = NSColor::labelColor();
        let font = NSFont::systemFontOfSize(11.0 * scale);
        for (cell, place) in squares.cells.iter().zip(&*places.borrow()) {
            let below = place.origin.y > dirty.origin.y + dirty.size.height;
            let above = place.origin.y + place.size.height < dirty.origin.y;
            if !cell.shown || below || above {
                continue;
            }
            let rounded = |place: NSRect| {
                NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(place, 2.5, 2.5)
            };
            ink.colorWithAlphaComponent(if cell.faint { 0.03 } else { 0.08 })
                .setFill();
            rounded(*place).fill();
            if cell.level > 0.0 {
                if squares.bars {
                    let height = (place.size.height * cell.level).max(3.0);
                    let y = place.origin.y + place.size.height - height;
                    accent.setFill();
                    rounded(area(place.origin.x, y, place.size.width, height)).fill();
                } else {
                    (accent.colorWithAlphaComponent(0.15 + 0.85 * cell.level)).setFill();
                    rounded(*place).fill();
                }
            }
            if cell.now {
                accent.setStroke();
                let inner = area(
                    place.origin.x + 0.75,
                    place.origin.y + 0.75,
                    place.size.width - 1.5,
                    place.size.height - 1.5,
                );
                let ring = rounded(inner);
                ring.setLineWidth(1.5);
                ring.stroke();
            }
            if !cell.text.is_empty() {
                let color = if cell.level > 0.9 {
                    NSColor::alternateSelectedControlTextColor()
                } else if cell.faint {
                    NSColor::tertiaryLabelColor()
                } else {
                    NSColor::labelColor()
                };
                write(&cell.text, &font, &color, *place);
            }
        }
    }
}

/// In the middle of `place`.
fn write(text: &str, font: &NSFont, color: &NSColor, place: NSRect) {
    use objc2_app_kit::{
        NSFontAttributeName, NSForegroundColorAttributeName, NSStringDrawing as _,
    };
    use objc2_foundation::NSDictionary;
    let text = NSString::from_str(text);
    // SAFETY: constants of AppKit, each with the kind of value it asks for.
    unsafe {
        let keys = [NSFontAttributeName, NSForegroundColorAttributeName];
        let values: [&AnyObject; 2] = [font, color];
        let look = NSDictionary::from_slices(&keys, &values);
        let size = text.sizeWithAttributes(Some(&look));
        let at = NSPoint::new(
            place.origin.x + (place.size.width - size.width) / 2.0,
            place.origin.y + (place.size.height - size.height) / 2.0,
        );
        text.drawAtPoint_withAttributes(at, Some(&look));
    }
}
