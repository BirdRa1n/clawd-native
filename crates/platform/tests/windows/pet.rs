use anim::{Clip, ImageRef, Layer, Pose};
use platform::windows::*;
use platform::{MenuItem, PetInput, Rect};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

fn wait(mtm: MainThreadMarker, ms: u64) {
    run_for(mtm, Duration::from_millis(ms));
}

const AREA: Rect = Rect {
    x: 100.0,
    y: 100.0,
    w: 20.0,
    h: 20.0,
};
const INSIDE: Rect = Rect {
    x: 0.0,
    y: 0.0,
    w: 20.0,
    h: 20.0,
};

pub fn pet(mtm: MainThreadMarker) {
    let pet = PetPanel::new(mtm, AREA);
    pet.show();
    // SAFETY: questions about our own window.
    unsafe {
        let window = pet.window() as HWND;
        assert_ne!(IsWindowVisible(window), 0);
        assert_ne!(GetForegroundWindow(), window, "it never takes the keyboard");
        let style = GetWindowLongW(window, GWL_EXSTYLE) as u32;
        assert_ne!(style & WS_EX_TRANSPARENT, 0, "clicks go through");
    }
    assert!(is_topmost(pet.window()));
    pet.set_on_top(false);
    assert!(!is_topmost(pet.window()));
    pet.set_on_top(true);
    assert!(is_topmost(pet.window()));

    let clip = |image: Option<&str>| Clip {
        version: 1,
        anchors: Default::default(),
        view_box: [0.0, 0.0, 10.0, 10.0],
        duration_ms: 0.0,
        root: Layer {
            id: None,
            image: image.map(|file| ImageRef {
                file: file.into(),
                rect: [0.0, 0.0, 10.0, 10.0],
            }),
            origin: [0.0; 2],
            base: Pose::IDENTITY,
            tracks: Vec::new(),
            children: Vec::new(),
        },
    };
    let folder = std::env::temp_dir().join(format!("clawd-pet-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    // Two by two, all (200, 100, 0).
    const ORANGE_PNG: [u8; 74] = [
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 2, 0, 0, 0, 2, 8, 6,
        0, 0, 0, 114, 182, 13, 36, 0, 0, 0, 17, 73, 68, 65, 84, 120, 156, 99, 56, 145, 194, 240,
        31, 132, 25, 96, 12, 0, 77, 156, 8, 173, 86, 214, 232, 190, 0, 0, 0, 0, 73, 69, 78, 68,
        174, 66, 96, 130,
    ];
    std::fs::write(folder.join("orange.png"), ORANGE_PNG).unwrap();
    let orange = clip(Some("orange.png"));
    let slow = Fade {
        before: 300.0,
        after: 200.0,
    };
    let fading = || pet.doing().0;

    pet.load(&orange, &folder, INSIDE, Fade::default()).unwrap();
    assert!(!fading(), "at once without a fade");
    wait(mtm, 60);
    assert_eq!(pet.shown([10.0, 10.0]), Some([200, 100, 0, 255]));
    assert!(
        pet.load(&clip(Some("missing.png")), &folder, INSIDE, slow)
            .is_err()
    );
    assert_eq!(
        pet.first_pixel(),
        Some([200, 100, 0, 255]),
        "the old drawing stays"
    );

    if !reduce_motion() {
        pet.load(&clip(None), &folder, INSIDE, slow).unwrap();
        assert!(fading(), "the old one fades out");
        wait(mtm, 120);
        let [.., alpha] = pet.shown([10.0, 10.0]).unwrap();
        assert!(alpha > 0 && alpha < 255, "{alpha}");
        wait(mtm, 600);
        assert!(!fading(), "gone after the fade");
        assert_eq!(pet.shown([10.0, 10.0]), Some([0; 4]));
    }

    // A colour goes into the pixels of the pictures loaded after it.
    let swap = [
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [1.0, 0.0, 0.0, 0.0],
    ];
    pet.set_tint(&[swap]);
    pet.load(&orange, &folder, INSIDE, Fade::default()).unwrap();
    assert_eq!(pet.first_pixel(), Some([0, 100, 200, 255]));
    pet.set_tint(&[]);
    pet.load(&orange, &folder, INSIDE, Fade::default()).unwrap();

    pet.set_paused(true);
    pet.load(&clip(None), &folder, INSIDE, slow).unwrap();
    assert!(!fading(), "nothing moves while paused");

    // A thrown pet turns clockwise around a point of its body, which stays in place.
    let near = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9;
    pet.set_turn(90.0, [15.0, 5.0]);
    assert!(near(pet.turned([15.0, 5.0]), [15.0, 5.0]));
    assert!(near(pet.turned([10.0, 10.0]), [10.0, 0.0]));
    pet.set_turn(0.0, [15.0, 5.0]);
    assert!(near(pet.turned([3.0, 4.0]), [3.0, 4.0]));
    pet.set_mirrored(Some(Vec::new()));
    assert!(near(pet.turned([3.0, 4.0]), [17.0, 4.0]));
    pet.set_mirrored(None);

    let squash = || pet.doing().1;
    pet.squash(0.0, [10.0, 19.0]);
    assert_eq!(squash(), None, "a soft landing does not squash");
    pet.squash(1.0, [10.0, 19.0]);
    assert_eq!(squash(), Some(360.0));
    pet.squash(0.25, [10.0, 19.0]);
    assert_eq!(squash(), Some(240.0), "a new one replaces it");
    pet.end_squash();
    assert_eq!(squash(), None);

    if !reduce_motion() {
        pet.shake([10.0, 19.0]);
        pet.confetti();
        assert!(pet.doing().2 && pet.doing().3);
        wait(mtm, 1700);
        assert!(!pet.doing().2 && !pet.doing().3, "both end by themselves");
    }
    // Eyes glide to where they look, from where they are seen; a new drawing starts there.
    pet.set_paused(false);
    if !reduce_motion() {
        let mut eyes = orange.clone();
        eyes.root.id = Some("eyes".into());
        pet.load(&eyes, &folder, INSIDE, Fade::default()).unwrap();
        let seen = |y: f64| pet.shown([10.0, y]).unwrap()[3] > 0;
        pet.set_layer_offset("eyes", 0.0, 2.0);
        wait(mtm, 60);
        assert!(!seen(2.0) && seen(8.0), "there at once");
        pet.set_layer_offset("eyes", 0.0, 8.0);
        wait(mtm, 60);
        assert!(!seen(5.0) && seen(14.0), "on its way");
        wait(mtm, 300);
        assert!(!seen(14.0) && seen(18.0), "it got there");
        // Nothing glides while it stands still.
        pet.set_paused(true);
        pet.set_layer_offset("eyes", 0.0, 0.0);
        wait(mtm, 30);
        assert!(seen(2.0));
        pet.set_paused(false);
    }
    // Walks have about 60 frames a second.
    let frames = Rc::new(std::cell::Cell::new(0));
    let count = frames.clone();
    let clock = pet.frame_clock(move || count.set(count.get() + 1));
    clock.start();
    wait(mtm, 1000);
    clock.stop();
    assert!((45..=70).contains(&frames.get()), "{}", frames.get());

    // Only a part of the window.
    pet.load(&orange, &folder, INSIDE, Fade::default()).unwrap();
    pet.set_visible_part(Some([0.0, 10.0]));
    wait(mtm, 60);
    assert_eq!(pet.shown([5.0, 10.0]), Some([200, 100, 0, 255]));
    assert_eq!(pet.shown([15.0, 10.0]), Some([0; 4]));
    pet.hide();
    std::fs::remove_dir_all(&folder).unwrap();
}

pub fn hit(mtm: MainThreadMarker) {
    let inputs = Rc::new(RefCell::new(Vec::new()));
    let hear = inputs.clone();
    let hit = HitPanel::new(mtm, AREA, move |input| hear.borrow_mut().push(input));
    hit.show();
    let window = hit.window() as HWND;
    let send = |message: u32, x: i32, y: i32| {
        // SAFETY: mouse messages to our own window.
        unsafe { SendMessageW(window, message, 0, ((y << 16) | x) as isize) };
    };
    let taken = || std::mem::take(&mut *inputs.borrow_mut());
    let mut inside = windows_sys::Win32::Foundation::RECT::default();
    // SAFETY: our own window.
    unsafe { GetClientRect(window, &mut inside) };
    let scale = f64::from(inside.right) / AREA.w;
    let pixels = |points: f64| (points * scale).round() as i32;

    send(WM_LBUTTONDOWN, pixels(5.0), pixels(6.0));
    send(WM_LBUTTONUP, pixels(5.0), pixels(6.0));
    match taken().as_slice() {
        [PetInput::Click([x, y])] => {
            assert!(
                (x - 105.0).abs() < 1.0 && (y - 106.0).abs() < 1.0,
                "{x}, {y}"
            );
        }
        other => panic!("{other:?}"),
    }
    send(WM_LBUTTONDOWN, 5, 5);
    send(WM_MOUSEMOVE, 5 + pixels(10.0), 5);
    send(WM_LBUTTONUP, 5 + pixels(10.0), 5);
    match taken().as_slice() {
        [
            PetInput::DragStart,
            PetInput::DragMove([x, y]),
            PetInput::DragEnd { let_go: true },
        ] => {
            assert!((x - 10.0).abs() < 1.0 && y.abs() < 1.0, "{x}, {y}");
        }
        other => panic!("{other:?}"),
    }
    // Something else takes the mouse in the middle of a drag.
    send(WM_LBUTTONDOWN, 5, 5);
    send(WM_MOUSEMOVE, 5 + pixels(10.0), 5);
    hit.end_press();
    let last = taken().last().copied();
    assert_eq!(last, Some(PetInput::DragEnd { let_go: false }));
    send(WM_LBUTTONUP, 5, 5);
    send(WM_RBUTTONDOWN, 5, 5);
    send(WM_RBUTTONUP, 5, 5);
    assert_eq!(taken(), [PetInput::RightClick]);
}

/// What floats stays behind a menu that is open, however often it goes to the front.
pub fn behind(mtm: MainThreadMarker) {
    fn order(find: impl Fn(HWND) -> bool) -> Option<usize> {
        // SAFETY: questions about the windows of the screen, from the front one down.
        unsafe {
            let mut window = GetTopWindow(std::ptr::null_mut());
            let mut at = 0;
            while !window.is_null() {
                if find(window) {
                    return Some(at);
                }
                window = GetWindow(window, GW_HWNDNEXT);
                at += 1;
            }
        }
        None
    }
    fn is_open_menu(window: HWND) -> bool {
        let mut name = [0_u16; 16];
        let mut process = 0;
        // SAFETY: a buffer of the size given and a place for the result.
        unsafe {
            let length = GetClassNameW(window, name.as_mut_ptr(), 16);
            GetWindowThreadProcessId(window, &mut process);
            process == std::process::id()
                && IsWindowVisible(window) != 0
                && String::from_utf16_lossy(&name[..length as usize]) == "#32768"
        }
    }

    let pet = Rc::new(PetPanel::new(mtm, AREA));
    pet.show();
    let hit = HitPanel::new(mtm, AREA, |_| {});
    let seen = Rc::new(RefCell::new(Vec::new()));
    let (own, out) = (pet.clone(), seen.clone());
    let timer = Timer::new(mtm, move || {
        for raise in [&(|| {}) as &dyn Fn(), &|| own.set_on_top(true), &|| {
            own.show()
        }] {
            raise();
            let menu = order(is_open_menu);
            let pet = order(|it| it as isize == own.window());
            out.borrow_mut().push((menu, pet));
        }
        // SAFETY: closes the menu of this thread.
        unsafe { EndMenu() };
    });
    timer.set(Some(Duration::from_millis(300)));
    let chosen = hit.popup_menu(vec![MenuItem::Action {
        title: "One".into(),
        checked: false,
    }]);
    assert_eq!(chosen, None);
    let seen = seen.borrow();
    assert_eq!(seen.len(), 3, "the menu was open");
    for (menu, pet) in seen.iter() {
        assert!(menu.is_some() && menu < pet, "{seen:?}");
    }
    assert!(is_topmost(pet.window()), "above the other apps as before");
}
