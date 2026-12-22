//! The installer's window, and what Windows is told of an installed program.

use crate::look::{photo, place_at};
use platform::windows::*;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

fn page(step: usize, body: SetupBody) -> SetupPage {
    SetupPage {
        step,
        title: "Install Clawd Native".into(),
        text: "What this step is for".into(),
        pet: None,
        tall: step != 1,
        body,
        back: (step == 1).then(|| "Back".into()),
        other: (step == 3).then(|| "Close".into()),
        next: (step != 2).then(|| "Continue".into()),
        ready: true,
        busy: step == 2,
    }
}

fn choices(path: &str, on: bool) -> SetupBody {
    let option = |label: &str, on| SetupOption {
        label: label.into(),
        about: "What it does".into(),
        on,
    };
    SetupBody::Choices {
        folder: Some(SetupFolder {
            label: "Folder".into(),
            path: path.into(),
            browse: "Browse…".into(),
            note: "It takes 20 MB".into(),
            wrong: path.is_empty(),
        }),
        options: vec![option("Desktop icon", on), option("With Windows", false)],
    }
}

pub fn setup(mtm: MainThreadMarker) {
    let seen: Rc<RefCell<Vec<SetupEvent>>> = Rc::default();
    let heard = seen.clone();
    let steps = ["Hello", "Choices", "Install", "Done"].map(String::from);
    let window = SetupWindow::new(mtm, "Setup", &steps, move |event| {
        heard.borrow_mut().push(event);
    });
    let fact = |title: &str| [title.to_owned(), "Something worth knowing of it".into()];
    let facts = SetupBody::Facts(vec![fact("One"), fact("Two"), fact("Three")]);
    window.show(&page(0, facts));
    window.open();
    run_for(mtm, Duration::from_millis(2300));
    photo(window.window(), "setup-hello");
    // One size: minimise, close, and nothing between them.
    let [caption, smaller, close] = [2, 8, 20];
    let mut area = windows_sys::Win32::Foundation::RECT::default();
    // SAFETY: a question about our own window.
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect;
        GetWindowRect(window.window() as _, &mut area);
    }
    let wide = f64::from(area.right - area.left) / crate::look::scale(window.window());
    let from_right = |x: f64| place_at(window.window(), [wide - x, 16.0]);
    assert_eq!(
        [30.0, 80.0, 124.0].map(from_right),
        [close, smaller, caption]
    );
    assert!(!window.act(&SetupEvent::Back), "nothing is before it");
    assert!(window.act(&SetupEvent::Next));
    assert_eq!(seen.take(), [SetupEvent::Next]);

    window.show(&page(1, choices(r"C:\Apps", true)));
    run_for(mtm, Duration::from_millis(1100));
    photo(window.window(), "setup-choices");
    window.act(&SetupEvent::Folder(r"D:\".into()));
    assert!(window.act(&SetupEvent::Option(0, false)));
    assert!(!window.act(&SetupEvent::Option(0, false)), "it is off");
    let typed = SetupEvent::Folder(r"D:\".into());
    assert_eq!(seen.take(), [typed, SetupEvent::Option(0, false)]);
    let mut refused = page(1, choices("", false));
    refused.ready = false;
    window.show(&refused);
    assert!(!window.act(&SetupEvent::Next), "not with this folder");
    assert_eq!(seen.take(), [], "what the program writes is not reported");

    let progress = |share| SetupBody::Progress {
        share,
        line: "Copying the files".into(),
    };
    window.show(&page(2, progress(0.6)));
    run_for(mtm, Duration::from_millis(1500));
    photo(window.window(), "setup-progress");
    window.close();
    assert!(window.is_visible(), "not while it works");
    assert_eq!(seen.take(), [], "there is more to come");
    window.show(&page(2, progress(1.0)));
    let until = Instant::now() + Duration::from_secs(5);
    while seen.borrow().is_empty() && Instant::now() < until {
        run_for(mtm, Duration::from_millis(50));
    }
    run_for(mtm, Duration::from_millis(200));
    assert_eq!(seen.take(), [SetupEvent::Grown], "once");
    window.show(&page(3, SetupBody::Facts(Vec::new())));
    window.celebrate();
    run_for(mtm, Duration::from_millis(600));
    photo(window.window(), "setup-done");
    window.close();
    assert_eq!(seen.take(), [SetupEvent::Closed]);
}

/// Takes the test's files and key away, also when it fails.
struct Apart(PathBuf, Places);

impl Drop for Apart {
    fn drop(&mut self) {
        self.1.clean();
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn installed(_: MainThreadMarker) {
    let name = format!("clawd-installed-{}", std::process::id());
    // Not only plain letters, as in many names of accounts.
    let folder = std::env::temp_dir().join(format!("{name} é"));
    let places = Places::apart(&folder, &name);
    let apart = Apart(folder, places);
    let Apart(folder, places) = &apart;
    let (first, second) = (folder.join("One"), folder.join("Two"));
    for copy in [&first, &second] {
        std::fs::create_dir_all(copy).unwrap();
        std::fs::write(copy.join("clawd-native.exe"), "a program").unwrap();
        std::fs::write(copy.join("setup.ps1"), "of an older version").unwrap();
    }
    assert_eq!(places.installed(), None);
    places.add_entry(&first, "0.1.1", 20 << 20).unwrap();
    let found = places.installed().unwrap();
    assert_eq!((found.folder, &*found.version), (first.clone(), "0.1.1"));

    // Another copy changes nothing of it.
    places.updated(&second, "9.9.9");
    assert_eq!(places.installed().unwrap().version, "0.1.1");
    assert!(second.join("setup.ps1").exists());
    places.updated(&first, "0.1.2");
    assert_eq!(places.installed().unwrap().version, "0.1.2");
    assert!(!first.join("setup.ps1").exists(), "nothing calls it now");

    for which in [Shortcut::Desktop, Shortcut::StartMenu] {
        assert!(!places.has_shortcut(which, &first));
        places.add_shortcut(which, &first).unwrap();
        assert!(places.has_shortcut(which, &first));
        assert!(!places.has_shortcut(which, &second));
    }
    places.set_starts_with_windows(&first, true).unwrap();
    places.set_starts_with_windows(&second, false).unwrap();
    assert!(places.starts_with_windows(&first), "of the other copy");

    // What belongs to another copy stays.
    places.forget(&second);
    assert!(places.installed().is_some() && places.starts_with_windows(&first));
    assert!(places.has_shortcut(Shortcut::Desktop, &first));
    places.forget(&first);
    assert!(places.installed().is_none() && !places.starts_with_windows(&first));
    let links = ["Desktop", "Programs"].map(|it| folder.join(it).join("Clawd Native.lnk"));
    assert!(links.iter().all(|link| !link.exists()));
    assert!(free_space(&folder.join("not/there")).is_some_and(|free| free > 0));
}
