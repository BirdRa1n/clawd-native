//! The clipboard.

use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
use objc2_foundation::NSString;

/// Returns whether the clipboard now holds this text.
pub fn copy_text(text: &str) -> bool {
    let board = NSPasteboard::generalPasteboard();
    let text = NSString::from_str(text);
    // SAFETY: a constant of AppKit.
    let kind = unsafe { NSPasteboardTypeString };
    board.clearContents();
    board.setString_forType(&text, kind) && board.stringForType(kind).is_some_and(|it| it == text)
}
