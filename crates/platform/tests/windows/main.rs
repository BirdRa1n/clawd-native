//! The real windows of Windows, on the main thread, one part after another.
//!
//! `cargo test -p platform --test windows -- pet menu` only runs these parts.

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
mod beside;
#[cfg(windows)]
mod look;
#[cfg(windows)]
mod pet;
#[cfg(windows)]
mod screens;
#[cfg(windows)]
mod setup;
#[cfg(windows)]
mod system;

#[cfg(windows)]
fn main() {
    use platform::windows::{MainThreadMarker, prepare};

    let mtm = MainThreadMarker::new().expect("main thread");
    prepare(mtm);
    type Part = (&'static str, fn(MainThreadMarker));
    let parts: [Part; 22] = [
        ("loop", system::the_loop),
        ("keys", system::hot_keys),
        ("menu", system::menu),
        ("process", system::processes),
        ("awake", system::awake),
        ("pet", pet::pet),
        ("hit", pet::hit),
        ("behind", pet::behind),
        ("bubble", beside::bubble),
        ("form", beside::form),
        ("hud", beside::hud),
        ("ring", beside::ring),
        ("picker", beside::picker),
        ("dashboard", screens::dashboard),
        ("settings", screens::settings),
        ("switch", screens::switch),
        ("segments", screens::segments),
        ("tabs", screens::tabs),
        ("slider", screens::slider),
        ("guide", screens::guide),
        ("setup", setup::setup),
        ("installed", setup::installed),
    ];
    let wanted: Vec<String> = std::env::args()
        .skip(1)
        .filter(|it| !it.starts_with('-'))
        .collect();
    for (name, part) in parts {
        if wanted.is_empty() || wanted.iter().any(|it| it == name) {
            part(mtm);
            println!("{name} ok");
        }
    }
}
