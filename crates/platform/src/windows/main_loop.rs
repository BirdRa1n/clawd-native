//! The main thread's messages: its loop, timers, work from other threads, and what the system
//! tells every program. A hidden window receives it all, also while a menu or dialog is open.

use super::process::program_path;
use super::window::{Window, wide};
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::marker::PhantomData;
use std::ptr::{null, null_mut};
use std::rc::Rc;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
use windows_sys::Win32::System::Power::{
    POWERBROADCAST_SETTING, RegisterPowerSettingNotification, RegisterSuspendResumeNotification,
};
use windows_sys::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows_sys::Win32::UI::Shell::{ABM_NEW, ABN_FULLSCREENAPP, APPBARDATA, SHAppBarMessage};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Proof of being on the main thread, the first one that asked.
#[derive(Clone, Copy, Debug)]
pub struct MainThreadMarker(PhantomData<*mut ()>);

static MAIN: OnceLock<u32> = OnceLock::new();

impl MainThreadMarker {
    /// `None` on any other thread.
    pub fn new() -> Option<Self> {
        // SAFETY: a plain call.
        let here = unsafe { GetCurrentThreadId() };
        (*MAIN.get_or_init(|| here) == here).then_some(Self(PhantomData))
    }
}

/// A value of the main thread that other threads may hold, but not look into.
pub struct MainThreadBound<T: 'static>(Option<T>);

// SAFETY: the value is only reached with a marker, on the main thread, and dropped there.
unsafe impl<T> Send for MainThreadBound<T> {}
// SAFETY: as above.
unsafe impl<T> Sync for MainThreadBound<T> {}

impl<T> MainThreadBound<T> {
    pub fn new(value: T, _mtm: MainThreadMarker) -> Self {
        Self(Some(value))
    }

    pub fn get(&self, _mtm: MainThreadMarker) -> &T {
        self.0.as_ref().expect("only taken when dropped")
    }
}

impl<T> Drop for MainThreadBound<T> {
    fn drop(&mut self) {
        if MainThreadMarker::new().is_some() {
            return;
        }
        let value = MainThreadBound(self.0.take());
        on_main(move |_| drop(value));
    }
}

type Work = Box<dyn FnOnce(MainThreadMarker) + Send>;

static WAITING: Mutex<VecDeque<Work>> = Mutex::new(VecDeque::new());
/// The hidden window, once there is one.
static HUB: AtomicIsize = AtomicIsize::new(0);

const RUN_WORK: u32 = WM_APP + 1;
const APP_BAR: u32 = WM_APP + 2;
/// The class of the hidden window, by which a second copy of the program finds the first.
const HUB_CLASS: &str = "ClawdNativeHub";
/// Marks the messages from a second copy.
const REOPEN: usize = 0x636c_7764;
/// Marks the messages from an installer.
const LEAVE: usize = 0x636c_7765;

/// Runs `work` soon on the main thread, also while a menu is open.
pub fn on_main(work: impl FnOnce(MainThreadMarker) + Send + 'static) {
    let mut waiting = WAITING.lock().unwrap_or_else(|it| it.into_inner());
    waiting.push_back(Box::new(work));
    drop(waiting);
    let hub = HUB.load(Ordering::Acquire);
    if hub != 0 {
        // SAFETY: a message without pointers; a window that is gone only refuses it.
        unsafe { PostMessageW(hub as HWND, RUN_WORK, 0, 0) };
    }
}

fn run_waiting(mtm: MainThreadMarker) {
    // Only what is there now, so that work that makes work does not hold back everything else.
    let count = WAITING.lock().unwrap_or_else(|it| it.into_inner()).len();
    for _ in 0..count {
        let next = (WAITING.lock().unwrap_or_else(|it| it.into_inner())).pop_front();
        let Some(work) = next else { break };
        work(mtm);
    }
}

/// What the system tells every program.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Told {
    /// Displays came, went, moved, or have other work areas or scales.
    Displays,
    /// Colours, animations or another setting changed.
    Settings,
    /// Another window is in front, or an app entered or left fullscreen.
    Front,
    /// To or from battery, or battery saver.
    Power,
    Sleep,
    Wake,
    DisplayOff,
    DisplayOn,
    /// The taskbar started again and lost its icons.
    Taskbar,
    /// The program was opened again, with an address or without.
    Opened(Option<String>),
    /// An installer wants to change the program's files.
    Leave,
}

type Hear = Rc<dyn Fn(&Told)>;

/// The hidden window, from any thread, once the loop is there.
pub(super) fn own_hub() -> Option<HWND> {
    let hub = HUB.load(Ordering::Acquire);
    (hub != 0).then_some(hub as HWND)
}

struct Hub {
    window: Window,
    timers: RefCell<HashMap<usize, Rc<dyn Fn()>>>,
    ears: RefCell<Vec<(usize, Hear)>>,
    next: Cell<usize>,
}

thread_local! {
    static STATE: RefCell<Option<Rc<Hub>>> = const { RefCell::new(None) };
}

/// Makes the hidden window on first use.
fn hub() -> Rc<Hub> {
    if let Some(hub) = STATE.with(|state| state.borrow().clone()) {
        return hub;
    }
    super::prepare_process();
    // SAFETY: a plain call with a string that lives through it.
    let taskbar = unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) };
    let window = Window::hidden(HUB_CLASS, move |_, message, w, l| {
        hear(taskbar, message, w, l)
    });
    let hwnd = window.hwnd();
    let made = Rc::new(Hub {
        window,
        timers: RefCell::default(),
        ears: RefCell::default(),
        next: Cell::new(1),
    });
    STATE.with(|state| state.replace(Some(made.clone())));
    HUB.store(hwnd as isize, Ordering::Release);
    // SAFETY: the window lives as long as the program, and each structure has its size.
    unsafe {
        RegisterPowerSettingNotification(
            hwnd,
            &GUID_CONSOLE_DISPLAY_STATE,
            DEVICE_NOTIFY_WINDOW_HANDLE,
        );
        RegisterSuspendResumeNotification(hwnd, DEVICE_NOTIFY_WINDOW_HANDLE);
        // Takes no room of the desktop: it only says when an app goes fullscreen.
        let mut bar: APPBARDATA = std::mem::zeroed();
        bar.cbSize = size_of::<APPBARDATA>() as u32;
        bar.hWnd = hwnd;
        bar.uCallbackMessage = APP_BAR;
        SHAppBarMessage(ABM_NEW, &mut bar);
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            null_mut(),
            Some(front_changed),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        );
        PostMessageW(hwnd, RUN_WORK, 0, 0);
    }
    made
}

unsafe extern "system" fn front_changed(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _window: HWND,
    _object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    tell(&Told::Front);
}

fn tell(what: &Told) {
    let hub = STATE.with(|state| state.borrow().clone());
    let Some(hub) = hub else { return };
    let ears = hub.ears.borrow().clone();
    for (id, ear) in ears {
        // One may stop listening because of what another did.
        if hub.ears.borrow().iter().any(|(own, _)| *own == id) {
            ear(what);
        }
    }
}

fn hear(taskbar: u32, message: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
    match message {
        RUN_WORK => {
            run_waiting(MainThreadMarker::new().expect("the hidden window is on the main thread"));
            // Work that came meanwhile gets its own turn.
            if !(WAITING.lock().unwrap_or_else(|it| it.into_inner())).is_empty() {
                // SAFETY: as in `on_main`.
                unsafe { PostMessageW(HUB.load(Ordering::Acquire) as HWND, RUN_WORK, 0, 0) };
            }
            Some(0)
        }
        WM_TIMER => {
            let hub = hub();
            let react = hub.timers.borrow().get(&w).cloned();
            if let Some(react) = react {
                react();
            }
            Some(0)
        }
        WM_DISPLAYCHANGE => {
            tell(&Told::Displays);
            None
        }
        WM_SETTINGCHANGE => {
            if w == SPI_SETWORKAREA as usize {
                tell(&Told::Displays);
            } else {
                tell(&Told::Settings);
            }
            None
        }
        WM_THEMECHANGED | WM_SYSCOLORCHANGE | WM_DWMCOLORIZATIONCOLORCHANGED => {
            tell(&Told::Settings);
            None
        }
        WM_POWERBROADCAST => {
            match w as u32 {
                PBT_APMSUSPEND => tell(&Told::Sleep),
                PBT_APMRESUMEAUTOMATIC => tell(&Told::Wake),
                PBT_APMPOWERSTATUSCHANGE => tell(&Told::Power),
                PBT_POWERSETTINGCHANGE if l != 0 => {
                    // SAFETY: the system passes this structure with this event; the state of
                    // the display is the first byte of its data.
                    let on = unsafe {
                        let setting = &*(l as *const POWERBROADCAST_SETTING);
                        setting.DataLength == 0 || setting.Data[0] != 0
                    };
                    tell(if on {
                        &Told::DisplayOn
                    } else {
                        &Told::DisplayOff
                    });
                }
                _ => {}
            }
            Some(1)
        }
        APP_BAR => {
            if w as u32 == ABN_FULLSCREENAPP {
                tell(&Told::Front);
            }
            Some(0)
        }
        WM_COPYDATA if l != 0 => {
            // SAFETY: the system passes this structure and keeps its data through the message.
            let link = unsafe {
                let data = &*(l as *const COPYDATASTRUCT);
                if data.dwData == LEAVE {
                    // Later, as below.
                    on_main(|_| tell(&Told::Leave));
                    return Some(1);
                }
                if data.dwData != REOPEN || data.cbData > 64 * 1024 {
                    return Some(0);
                }
                let bytes = if data.cbData == 0 || data.lpData.is_null() {
                    &[][..]
                } else {
                    std::slice::from_raw_parts(data.lpData.cast::<u8>(), data.cbData as usize)
                };
                String::from_utf8(bytes.to_vec()).ok()
            };
            // Later: the copy that sent it waits for the answer.
            if let Some(link) = link {
                on_main(move |_| tell(&Told::Opened(Some(link).filter(|link| !link.is_empty()))));
            }
            Some(1)
        }
        _ if message == taskbar && taskbar != 0 => {
            tell(&Told::Taskbar);
            Some(0)
        }
        _ => None,
    }
}

/// Listens until dropped.
pub(super) struct Listener(usize);

pub(super) fn listen(_mtm: MainThreadMarker, hear: impl Fn(&Told) + 'static) -> Listener {
    let hub = hub();
    let id = hub.next.replace(hub.next.get() + 1);
    hub.ears.borrow_mut().push((id, Rc::new(hear)));
    Listener(id)
}

impl Drop for Listener {
    fn drop(&mut self) {
        let hub = STATE
            .try_with(|state| state.borrow().clone())
            .ok()
            .flatten();
        if let Some(hub) = hub {
            // Out of the list first: dropping what it holds may drop other listeners.
            let mut ears = hub.ears.borrow_mut();
            let gone: Vec<_> = ears.extract_if(.., |(id, _)| *id == self.0).collect();
            drop(ears);
            drop(gone);
        }
    }
}

/// The hidden windows of all copies of the program that run, this one too, with their
/// processes.
fn all_hubs() -> Vec<(HWND, u32)> {
    let class = wide(HUB_CLASS);
    let mut found = Vec::new();
    let mut hub = null_mut();
    loop {
        // SAFETY: plain questions, with a name that lives through them and a place for the
        // result.
        unsafe {
            hub = FindWindowExW(null_mut(), hub, class.as_ptr(), null());
            if hub.is_null() {
                return found;
            }
            let mut owner = 0;
            GetWindowThreadProcessId(hub, &mut owner);
            found.push((hub, owner));
        }
    }
}

/// Whether the copy with this window took it. Waits a second at most.
fn send_to(hub: HWND, what: usize, text: &str) -> bool {
    let data = COPYDATASTRUCT {
        dwData: what,
        cbData: text.len() as u32,
        lpData: text.as_ptr().cast_mut().cast(),
    };
    let mut answer = 0;
    // SAFETY: the structure and the text live through the call.
    let heard = unsafe {
        SendMessageTimeoutW(
            hub,
            WM_COPYDATA,
            0,
            (&raw const data) as LPARAM,
            SMTO_ABORTIFHUNG,
            1000,
            &mut answer,
        )
    };
    heard != 0 && answer != 0
}

/// Tells the copy that runs already that the program was opened again. Whether there was one.
/// It may be this process, which tells itself the address it was opened with.
pub fn tell_running_copy(link: Option<&str>) -> bool {
    // An installer has such a window too, but is another program.
    let name = |pid| {
        program_path(pid)?
            .file_name()
            .map(|it| it.to_ascii_lowercase())
    };
    let this = std::process::id();
    let own = name(this);
    let hubs = all_hubs();
    let copy = (hubs.iter().find(|(_, owner)| *owner == this))
        .or_else(|| hubs.iter().find(|(_, owner)| name(*owner) == own));
    let Some((hub, owner)) = copy.or(hubs.first()) else {
        return false;
    };
    // SAFETY: a plain call. It may bring its window to the front: the owner has just opened it.
    unsafe { AllowSetForegroundWindow(*owner) };
    send_to(*hub, REOPEN, link.unwrap_or_default())
}

/// Asks the copies whose process is `wanted` to close, as from their menu. Returns the
/// processes that said they will; versions before 0.1.2 do not know the question.
pub(super) fn ask_copies_to_leave(wanted: impl Fn(u32) -> bool) -> Vec<u32> {
    let others = all_hubs().into_iter();
    let hubs = others.filter(|(_, owner)| *owner != std::process::id() && wanted(*owner));
    hubs.filter(|(hub, _)| send_to(*hub, LEAVE, ""))
        .map(|(_, owner)| owner)
        .collect()
}

/// The longest the system waits for at once.
const LONGEST: Duration = Duration::from_millis(0x7FFF_FFF0);

/// A timer of the hidden window. `repeats` keeps it going, with no tolerance.
fn start_timer(id: usize, after: Duration, repeats: bool) {
    let ms = after.min(LONGEST).as_micros().div_ceil(1000) as u32;
    // Lets the system group wake-ups.
    let tolerance = if repeats || ms < 1000 {
        TIMERV_NO_COALESCING
    } else {
        (ms / 20).min(1000)
    };
    // SAFETY: a timer of our own window, without a function.
    unsafe { SetCoalescableTimer(hub().window.hwnd(), id, ms, None, tolerance) };
}

fn stop_timer(id: usize) {
    let hub = STATE
        .try_with(|state| state.borrow().clone())
        .ok()
        .flatten();
    if let Some(hub) = hub {
        // SAFETY: a timer of our own window; one that is not set does nothing.
        unsafe { KillTimer(hub.window.hwnd(), id) };
        let gone = hub.timers.borrow_mut().remove(&id);
        drop(gone);
    }
}

fn new_id() -> usize {
    let hub = hub();
    hub.next.replace(hub.next.get() + 1)
}

/// Fires once each time it is set. Costs nothing while it waits.
pub struct Timer {
    id: usize,
    on_fire: Rc<dyn Fn()>,
}

impl Timer {
    pub fn new(_mtm: MainThreadMarker, on_fire: impl Fn() + 'static) -> Self {
        Self {
            id: new_id(),
            on_fire: Rc::new(on_fire),
        }
    }

    /// Replaces the time it was set to. `None` stops it.
    pub fn set(&self, after: Option<Duration>) {
        let Some(after) = after else {
            return stop_timer(self.id);
        };
        let (id, on_fire, due) = (self.id, self.on_fire.clone(), Instant::now() + after);
        let react = move || {
            let left = due.saturating_duration_since(Instant::now());
            // The system may be early, and does not wait for weeks at once.
            if left > Duration::from_millis(1) {
                return start_timer(id, left, false);
            }
            stop_timer(id);
            on_fire();
        };
        let old = hub().timers.borrow_mut().insert(id, Rc::new(react));
        drop(old);
        start_timer(id, after, false);
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        stop_timer(self.id);
    }
}

/// Calls back this often while it runs. Costs nothing while stopped.
pub struct FrameClock {
    id: usize,
    every: Duration,
    on_frame: Rc<dyn Fn()>,
    running: Cell<bool>,
}

/// One tick of the system's own clock: a little over 60 frames per second.
pub(super) const FRAME: Duration = Duration::from_millis(15);

impl FrameClock {
    pub(super) fn new(every: Duration, on_frame: impl Fn() + 'static) -> Self {
        Self {
            id: new_id(),
            every,
            on_frame: Rc::new(on_frame),
            running: Cell::new(false),
        }
    }

    pub fn is_running(&self) -> bool {
        self.running.get()
    }

    pub fn start(&self) {
        if !self.running.replace(true) {
            (hub().timers.borrow_mut()).insert(self.id, self.on_frame.clone());
            start_timer(self.id, self.every, true);
        }
    }

    pub fn stop(&self) {
        if self.running.replace(false) {
            stop_timer(self.id);
        }
    }
}

impl Drop for FrameClock {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Sees a key before the window it is for, with the message and that window. Whether it took it.
pub(super) type KeyFilter = Rc<dyn Fn(&MSG) -> bool>;

thread_local! {
    static KEYS: RefCell<HashMap<isize, KeyFilter>> = RefCell::default();
}

/// Keys in this top-level window go through `filter` first.
pub(super) fn filter_keys(window: HWND, filter: Option<KeyFilter>) {
    let old = KEYS.with(|keys| match filter {
        Some(filter) => keys.borrow_mut().insert(window as isize, filter),
        None => keys.borrow_mut().remove(&(window as isize)),
    });
    drop(old);
}

fn dispatch(message: &MSG) {
    // SAFETY: the message came from the queue, and the windows it names are checked by the system.
    unsafe {
        if (WM_KEYFIRST..=WM_KEYLAST).contains(&message.message) {
            let root = GetAncestor(message.hwnd, GA_ROOT);
            let filter = KEYS.with(|keys| keys.borrow().get(&(root as isize)).cloned());
            if let Some(filter) = filter
                && filter(message)
            {
                return;
            }
        }
        TranslateMessage(message);
        DispatchMessageW(message);
    }
}

/// Before any window. Nothing else is needed on Windows.
pub fn prepare(_mtm: MainThreadMarker) {
    hub();
}

/// Runs until [`quit`].
pub fn run(_mtm: MainThreadMarker) {
    hub();
    // SAFETY: an ordinary message loop on the main thread.
    unsafe {
        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            dispatch(&message);
        }
    }
}

/// Runs for about this long, for tests.
pub fn run_for(_mtm: MainThreadMarker, time: Duration) {
    hub();
    let end = Instant::now() + time;
    // SAFETY: as in `run`; the wait has no handles.
    unsafe {
        let mut message: MSG = std::mem::zeroed();
        loop {
            while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                dispatch(&message);
            }
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return;
            }
            let ms = left.as_millis().clamp(1, 20) as u32;
            MsgWaitForMultipleObjectsEx(0, null(), ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        }
    }
}

/// Ends [`run`], after what is being done now.
pub fn quit(_mtm: MainThreadMarker) {
    // SAFETY: a plain call.
    unsafe { PostQuitMessage(0) };
}

/// Runs `work`; only macOS has something to clean after it.
pub fn pool<T>(work: impl FnOnce() -> T) -> T {
    work()
}

/// The hidden window, for what needs one of the program's windows.
pub(super) fn hub_window(_mtm: MainThreadMarker) -> HWND {
    hub().window.hwnd()
}

thread_local! {
    static LATER: RefCell<HashMap<usize, Box<dyn Any>>> = RefCell::default();
}

/// Keeps something of the main thread for work that another thread sends back with [`take`].
pub(super) fn keep(value: Box<dyn Any>) -> usize {
    let id = new_id();
    LATER.with(|later| later.borrow_mut().insert(id, value));
    id
}

/// What was kept under this number, on the main thread.
pub(super) fn take(id: usize) -> Option<Box<dyn Any>> {
    LATER.with(|later| later.borrow_mut().remove(&id))
}
