//! Markdown read by [`clawd_core::markdown`], styled for a text view.

use super::text_scale::scaled;
use clawd_core::markdown::{Block, Span, parse};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AnyThread, MainThreadMarker, Message};
use objc2_app_kit::{
    NSBackgroundColorAttributeName, NSColor, NSFont, NSFontAttributeName, NSFontManager,
    NSFontTraitMask, NSFontWeightRegular, NSForegroundColorAttributeName, NSMutableParagraphStyle,
    NSParagraphStyleAttributeName, NSTextAlignment, NSTextTab,
};
use objc2_foundation::{
    NSAttributedString, NSAttributedStringKey, NSDictionary, NSMutableAttributedString, NSString,
};

const SIZE: f64 = 12.0;
const LIST_INDENT: f64 = 16.0;
const NEST_INDENT: f64 = 14.0;
const QUOTE_INDENT: f64 = 10.0;

/// How a block's text looks, before its spans add bold, italic or code.
struct Look {
    size: f64,
    bold: bool,
    italic: bool,
    colour: Retained<NSColor>,
    paragraph: Retained<NSMutableParagraphStyle>,
}

pub(super) fn markdown(mtm: MainThreadMarker, text: &str) -> Retained<NSAttributedString> {
    let out = NSMutableAttributedString::new();
    let blocks = parse(text);
    for (at, block) in blocks.iter().enumerate() {
        let paragraph = NSMutableParagraphStyle::new();
        paragraph.setParagraphSpacing(4.0);
        let mut look = Look {
            size: scaled(SIZE),
            bold: false,
            italic: false,
            colour: NSColor::labelColor(),
            paragraph,
        };
        let newline = if at == 0 { "" } else { "\n" };
        match block {
            Block::Heading { level, spans } => {
                look.size = match level {
                    1 => scaled(15.0),
                    2 => scaled(13.5),
                    _ => scaled(12.5),
                };
                look.bold = true;
                if at > 0 {
                    look.paragraph.setParagraphSpacingBefore(6.0);
                }
                append_spans(&out, mtm, newline, spans, &look);
            }
            Block::Paragraph(spans) => append_spans(&out, mtm, newline, spans, &look),
            Block::Item {
                marker,
                depth,
                spans,
            } => {
                let start = *depth as f64 * scaled(NEST_INDENT);
                let text_at = start
                    + scaled(LIST_INDENT)
                    + if marker.chars().count() > 2 { 8.0 } else { 0.0 };
                look.paragraph.setFirstLineHeadIndent(start);
                look.paragraph.setHeadIndent(text_at);
                // SAFETY: a tab stop with no options.
                let tab = unsafe {
                    NSTextTab::initWithTextAlignment_location_options(
                        NSTextTab::alloc(),
                        NSTextAlignment::Left,
                        text_at,
                        &NSDictionary::new(),
                    )
                };
                look.paragraph
                    .setTabStops(Some(&objc2_foundation::NSArray::from_retained_slice(&[
                        tab,
                    ])));
                look.paragraph.setParagraphSpacing(2.0);
                let mut all = vec![Span {
                    text: format!("{marker}\t"),
                    ..Span::default()
                }];
                all.extend(spans.iter().cloned());
                append_spans(&out, mtm, newline, &all, &look);
            }
            Block::Quote(spans) => {
                look.italic = true;
                look.colour = NSColor::secondaryLabelColor();
                look.paragraph.setFirstLineHeadIndent(scaled(QUOTE_INDENT));
                look.paragraph.setHeadIndent(scaled(QUOTE_INDENT));
                append_spans(&out, mtm, newline, spans, &look);
            }
            Block::Code(code) => {
                // Under a list item, with the item's text.
                let indent = match at.checked_sub(1).map(|before| &blocks[before]) {
                    Some(Block::Item { depth, .. }) => {
                        *depth as f64 * scaled(NEST_INDENT) + scaled(LIST_INDENT)
                    }
                    _ => scaled(QUOTE_INDENT),
                };
                look.paragraph.setFirstLineHeadIndent(indent);
                look.paragraph.setHeadIndent(indent);
                let span = Span {
                    text: code.clone(),
                    code: true,
                    ..Span::default()
                };
                append_spans(&out, mtm, newline, &[span], &look);
            }
            Block::Rule => {
                look.colour = NSColor::tertiaryLabelColor();
                let line = Span {
                    text: "─".repeat(24),
                    ..Span::default()
                };
                append_spans(&out, mtm, newline, &[line], &look);
            }
        }
    }
    out.into_super()
}

fn append_spans(
    out: &NSMutableAttributedString,
    mtm: MainThreadMarker,
    newline: &str,
    spans: &[Span],
    look: &Look,
) {
    if !newline.is_empty() {
        let font = font(mtm, look, false, false, false);
        out.appendAttributedString(&piece(newline, &font, look, false));
    }
    for span in spans {
        let font = font(mtm, look, span.bold, span.italic, span.code);
        out.appendAttributedString(&piece(&span.text, &font, look, span.code));
    }
}

fn font(
    mtm: MainThreadMarker,
    look: &Look,
    bold: bool,
    italic: bool,
    code: bool,
) -> Retained<NSFont> {
    let size = look.size;
    let mut font = if code {
        // SAFETY: a plain constant of AppKit.
        NSFont::monospacedSystemFontOfSize_weight(size - 1.0, unsafe { NSFontWeightRegular })
    } else if bold || look.bold {
        NSFont::boldSystemFontOfSize(size)
    } else {
        NSFont::systemFontOfSize(size)
    };
    if italic || look.italic {
        font = NSFontManager::sharedFontManager(mtm)
            .convertFont_toHaveTrait(&font, NSFontTraitMask::ItalicFontMask);
    }
    font
}

fn piece(text: &str, font: &NSFont, look: &Look, code: bool) -> Retained<NSAttributedString> {
    // SAFETY: the keys are AppKit's constants, each with a value of the type it expects.
    let (keys, mut values): (Vec<&NSAttributedStringKey>, Vec<Retained<AnyObject>>) = unsafe {
        (
            vec![
                NSFontAttributeName,
                NSForegroundColorAttributeName,
                NSParagraphStyleAttributeName,
            ],
            vec![
                Retained::into_super(Retained::into_super(font.retain())),
                Retained::into_super(Retained::into_super(look.colour.clone())),
                // Not changed once its block is styled, so it can be shared.
                Retained::into_super(Retained::into_super(Retained::into_super(
                    look.paragraph.clone(),
                ))),
            ],
        )
    };
    let mut keys = keys;
    if code {
        // SAFETY: as above.
        keys.push(unsafe { NSBackgroundColorAttributeName });
        values.push(Retained::into_super(Retained::into_super(
            NSColor::quaternaryLabelColor(),
        )));
    }
    let attributes = NSDictionary::from_retained_objects(&keys, &values);
    // SAFETY: the attributes are those AppKit draws, with values of the right types.
    unsafe {
        NSAttributedString::initWithString_attributes(
            NSAttributedString::alloc(),
            &NSString::from_str(text),
            Some(&attributes),
        )
    }
}
