//! Stage 1 prototype: one native pet on macOS.

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("The prototype only runs on macOS.");
}

#[cfg(target_os = "macos")]
fn main() -> std::io::Result<()> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
    use platform::{Rect, macos::PetPanel};
    use std::path::Path;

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
    app.run();
    Ok(())
}
