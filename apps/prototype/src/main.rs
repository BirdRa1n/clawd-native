//! Stage 1 prototype: one native pet on macOS.
//!
//! `prototype [asleep|hidden]` starts in that state, for `tools/measure.sh`. With the `gpui`
//! feature, `prototype cycle <wait> <stay> <times>` opens and closes the test screen; times in seconds.

#[cfg(target_os = "macos")]
mod pet;
#[cfg(all(target_os = "macos", feature = "gpui"))]
mod screen;

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("The prototype only runs on macOS.");
}

#[cfg(target_os = "macos")]
fn start(
    mtm: objc2::MainThreadMarker,
    open_screen: Option<Box<dyn Fn()>>,
) -> std::io::Result<std::rc::Rc<pet::Pet>> {
    let pet = pet::Pet::start(mtm, open_screen)?;
    match std::env::args().nth(1).as_deref() {
        Some("asleep") => pet.sleep()?,
        Some("hidden") => pet.hide(),
        _ => {}
    }
    Ok(pet)
}

#[cfg(all(target_os = "macos", not(feature = "gpui")))]
fn main() -> std::io::Result<()> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};

    let mtm = MainThreadMarker::new().expect("main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let _pet = start(mtm, None)?;
    app.run();
    Ok(())
}

#[cfg(all(target_os = "macos", feature = "gpui"))]
fn main() {
    use std::time::Duration;

    let args: Vec<String> = std::env::args().skip(1).collect();
    let cycles = match args.as_slice() {
        [name, numbers @ ..] if name == "cycle" => {
            let numbers: Vec<u32> = numbers.iter().flat_map(|text| text.parse()).collect();
            let seconds = |n: u32| Duration::from_secs(n.into());
            match numbers[..] {
                [wait, stay, times] => Some((seconds(wait), seconds(stay), times)),
                _ => None,
            }
        }
        _ => None,
    };
    let start_pet = |open_screen| {
        let mtm = objc2::MainThreadMarker::new().expect("main thread");
        match start(mtm, Some(open_screen)) {
            // Lives as long as the application.
            Ok(pet) => std::mem::forget(pet),
            Err(error) => eprintln!("{error}"),
        }
    };
    screen::run(start_pet, cycles);
}
