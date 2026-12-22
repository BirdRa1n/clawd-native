//! Receives agent events on `127.0.0.1`, and holds permission requests until the app answers
//! them. It never answers one by itself: whatever goes wrong closes the connection unanswered.

mod http;
mod ingress;
mod permission;
mod report;
mod runtime;

pub use ingress::{Ingress, Origin};
pub use permission::{Asked, Permission, Reply, next_id};
pub use report::{Report, Tmux};

use http::{Request, Route, Status};
use permission::Waited;
use runtime::RuntimeFile;
use std::io;
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, PoisonError, RwLock};
use std::thread::JoinHandle;
use std::time::Duration;

pub(crate) const APP: &str = "clawd-native";
/// Apart from the original's 23333 to 23337.
const PORTS: std::ops::RangeInclusive<u16> = 23433..=23437;
const MAX_CLIENTS: usize = 32;
const THREAD_STACK: usize = 128 * 1024;

/// Runs until dropped.
pub struct Server {
    port: u16,
    stopping: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    _runtime: RuntimeFile,
    /// Keeps the callback alive past the server's thread. Destroying it there could wait for the
    /// thread that waits in `drop`.
    _on_report: Arc<dyn Fn(Report) + Send + Sync>,
    _on_permission: Arc<dyn Fn(Permission) + Send + Sync>,
    custom: Custom,
}

type Callbacks = (
    Arc<dyn Fn(Report) + Send + Sync>,
    Arc<dyn Fn(Permission) + Send + Sync>,
    Custom,
);

/// The custom applications the owner registered, by id.
type Custom = Arc<RwLock<Vec<String>>>;

impl Server {
    /// Listens and writes the port to `.clawd-native/runtime.json` in `home`. `on_report` runs
    /// on another thread and before the answer, so the reporting process is still there.
    pub fn start(
        home: &Path,
        on_report: impl Fn(Report) + Send + Sync + 'static,
    ) -> io::Result<Self> {
        // Dropping the request leaves it to the agent.
        Self::start_with_permissions(home, on_report, drop)
    }

    /// As `start`; `on_permission` also runs on another thread, and the agent waits until the
    /// request's [`Reply`] is used or dropped.
    pub fn start_with_permissions(
        home: &Path,
        on_report: impl Fn(Report) + Send + Sync + 'static,
        on_permission: impl Fn(Permission) + Send + Sync + 'static,
    ) -> io::Result<Self> {
        let listener = listen()?;
        let port = listener.local_addr()?.port();
        let runtime = RuntimeFile::write(home, port)?;
        let stopping = Arc::new(AtomicBool::new(false));
        let stop = stopping.clone();
        let on_report: Arc<dyn Fn(Report) + Send + Sync> = Arc::new(on_report);
        let on_permission: Arc<dyn Fn(Permission) + Send + Sync> = Arc::new(on_permission);
        let custom = Custom::default();
        let callbacks = (on_report.clone(), on_permission.clone(), custom.clone());
        let thread = std::thread::Builder::new()
            .name("server".into())
            .stack_size(THREAD_STACK)
            .spawn(move || accept(&listener, port, None, &stop, callbacks))?;
        Ok(Self {
            port,
            stopping,
            thread: Some(thread),
            _runtime: runtime,
            _on_report: on_report,
            _on_permission: on_permission,
            custom,
        })
    }

    /// Events of these custom applications are followed from now on; any other `custom-…`
    /// id is dropped.
    pub fn set_custom_agents(&self, ids: Vec<String>) {
        *self.custom.write().unwrap_or_else(PoisonError::into_inner) = ids;
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// Listens for one other computer. What it reports goes to the same callbacks, without
    /// what would act on this one.
    pub fn open_ingress(&self, origin: Origin) -> io::Result<Ingress> {
        Ingress::start(origin, self._on_report.clone(), self._on_permission.clone())
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stopping.store(true, Ordering::SeqCst);
        // Wakes up `accept`.
        let woken = TcpStream::connect((Ipv4Addr::LOCALHOST, self.port));
        if let Some(thread) = self.thread.take().filter(|_| woken.is_ok()) {
            let _ = thread.join();
        }
    }
}

fn listen() -> io::Result<TcpListener> {
    PORTS
        .chain([0])
        .map(|port| TcpListener::bind((Ipv4Addr::LOCALHOST, port)))
        .find(Result::is_ok)
        .unwrap_or_else(|| Err(io::Error::other("no free port")))
}

fn accept(
    listener: &TcpListener,
    port: u16,
    secret: Option<Arc<str>>,
    stopping: &AtomicBool,
    callbacks: Callbacks,
) {
    let clients = Arc::new(AtomicUsize::new(0));
    for stream in listener.incoming() {
        if stopping.load(Ordering::SeqCst) {
            return;
        }
        let Ok(stream) = stream else {
            // Out of file handles, most likely. Do not spin.
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        let client = Client::new(&clients);
        // Too many: dropping the connection tells the hook to go on.
        if clients.load(Ordering::SeqCst) > MAX_CLIENTS {
            continue;
        }
        let (on_report, on_permission, custom) = callbacks.clone();
        let secret = secret.clone();
        let _ = std::thread::Builder::new()
            .name("client".into())
            .stack_size(THREAD_STACK)
            .spawn(move || {
                let _client = client;
                http::serve(stream, secret.as_deref(), |request, stream| {
                    match request.route {
                        Route::State => Some(respond(request, port, &*on_report, &custom)),
                        Route::Permission => hold(request, stream, &*on_permission),
                    }
                });
            });
    }
}

/// Counts an open connection.
struct Client(Arc<AtomicUsize>);

impl Client {
    fn new(count: &Arc<AtomicUsize>) -> Self {
        count.fetch_add(1, Ordering::SeqCst);
        Self(count.clone())
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

fn respond(
    request: &Request,
    port: u16,
    on_report: &dyn Fn(Report),
    custom: &Custom,
) -> (Status, String) {
    let is_custom = |id: &str| {
        let ids = custom.read().unwrap_or_else(PoisonError::into_inner);
        ids.iter().any(|known| known == id)
    };
    match (request.method.as_str(), request.body.as_deref()) {
        ("GET", _) => (
            Status::Ok,
            format!(r#"{{"ok":true,"app":"{APP}","port":{port}}}"#),
        ),
        (_, Some(body)) => match Report::parse(body, &is_custom) {
            Ok(Some(report)) => {
                on_report(report);
                (Status::Ok, String::new())
            }
            Ok(None) => (Status::NoContent, String::new()),
            Err(()) => (Status::BadRequest, String::new()),
        },
        _ => (Status::BadRequest, String::new()),
    }
}

/// Waits for the app's answer to a permission request. `None` closes the connection unanswered.
fn hold(
    request: &Request,
    stream: &TcpStream,
    on_permission: &dyn Fn(Permission),
) -> Option<(Status, String)> {
    let body = request.body.as_deref().unwrap_or_default();
    let Some(asked) = clawd_core::permission::Request::parse(body) else {
        return Some((Status::BadRequest, String::new()));
    };
    let (asked, answers) = permission::ask(asked);
    let id = asked.id;
    on_permission(Permission::Asked(Box::new(asked)));
    match permission::wait(stream, &answers) {
        Waited::Answer(body) => Some((Status::Ok, body)),
        Waited::Left => None,
        Waited::Withdrawn => {
            on_permission(Permission::Withdrawn(id));
            None
        }
    }
}
