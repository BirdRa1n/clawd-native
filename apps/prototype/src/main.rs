//! Stage 1 prototype: one native pet on macOS.

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("The prototype only runs on macOS.");
}

#[cfg(target_os = "macos")]
fn main() -> std::io::Result<()> {
    use anim::{body_offset, eye_offset};
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
    use platform::Rect;
    use platform::macos::{CursorMonitor, PetPanel, cursor_position};
    use std::cell::Cell;
    use std::path::Path;
    use std::rc::Rc;

    /// Centre of the eyes in the test character's 64x64 viewBox.
    const EYES: [f64; 2] = [32.0, 40.0];
    const MAX_EYE_OFFSET: f64 = 3.0;
    const BODY_SCALE: f64 = 0.33;

    let mtm = MainThreadMarker::new().expect("main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

    let dir = Path::new(env!("OUT_DIR")).join("idle");
    let clip: anim::Clip = serde_json::from_slice(&std::fs::read(dir.join("clip.json"))?)?;
    let frame = Rect {
        x: 200.0,
        y: 200.0,
        w: 128.0,
        h: 128.0,
    };
    let panel = PetPanel::new(mtm, frame);
    panel.load(&clip, &dir)?;
    panel.show();

    let panel = Rc::new(panel);
    let look = {
        let panel = panel.clone();
        let last = Cell::new([0.0; 2]);
        move |cursor: [f64; 2]| {
            let eyes = [
                frame.x + frame.w * EYES[0] / 64.0,
                frame.y + frame.h * EYES[1] / 64.0,
            ];
            let offset = eye_offset(cursor, eyes, MAX_EYE_OFFSET);
            if last.replace(offset) != offset {
                let [x, y] = body_offset(offset, BODY_SCALE);
                panel.set_layer_offset("eyes-js", offset[0], offset[1]);
                panel.set_layer_offset("body-js", x, y);
            }
        }
    };
    look(cursor_position(mtm));
    let _cursor = CursorMonitor::new(mtm, look);
    app.run();
    Ok(())
}
