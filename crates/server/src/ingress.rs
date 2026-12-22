//! The way in for one other computer, through its SSH tunnel. Anyone there can reach the
//! tunnel, so nothing is taken without the profile's secret, and what comes is never trusted
//! as this computer's own.

use crate::{Callbacks, Custom, Permission, Report, THREAD_STACK, accept};
use std::io;
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

pub struct Origin {
    /// The profile's id.
    pub profile: String,
    /// What the owner calls that computer.
    pub label: String,
    /// The last part of every address: `/state/<secret>`.
    pub secret: String,
}

/// Runs until dropped.
pub struct Ingress {
    port: u16,
    stopping: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    _callbacks: Callbacks,
}

/// Never the same as a local session's.
fn session(profile: &str, id: &str) -> String {
    format!("ssh:{profile}:{id}")
}

impl Ingress {
    pub(crate) fn start(
        origin: Origin,
        on_report: Arc<dyn Fn(Report) + Send + Sync>,
        on_permission: Arc<dyn Fn(Permission) + Send + Sync>,
    ) -> io::Result<Self> {
        if origin.secret.len() < 32 {
            return Err(io::Error::other("the secret is too short"));
        }
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let port = listener.local_addr()?.port();
        let Origin {
            profile,
            label,
            secret,
        } = origin;
        let of = profile.clone();
        let report = move |mut report: Report| {
            report.computer = Some(label.clone());
            // Numbers and folders of the other computer mean something else here.
            report.hook_pid = None;
            report.tmux = None;
            // The limits come by themselves, and are kept as that computer's.
            report.quota = report.quota.filter(|_| report.metadata_only);
            let event = &mut report.event;
            event.session = session(&of, &event.session);
            event.cwd = None;
            event.agent_pid = None;
            event.source_pid = None;
            event.pid_chain.clear();
            event.pane = None;
            event.desktop = false;
            event.folder = Some(match event.folder.take() {
                Some(folder) => format!("{folder} · {label}"),
                None => label.clone(),
            });
            on_report(report);
        };
        let permission = move |permission: Permission| {
            on_permission(match permission {
                Permission::Asked(mut asked) => {
                    asked.request.session = session(&profile, &asked.request.session);
                    Permission::Asked(asked)
                }
                withdrawn => withdrawn,
            });
        };
        let callbacks: Callbacks = (Arc::new(report), Arc::new(permission), Custom::default());
        let stopping = Arc::new(AtomicBool::new(false));
        let (stop, given) = (stopping.clone(), callbacks.clone());
        let thread = std::thread::Builder::new()
            .name("ingress".into())
            .stack_size(THREAD_STACK)
            .spawn(move || accept(&listener, port, Some(secret.into()), &stop, given))?;
        Ok(Self {
            port,
            stopping,
            thread: Some(thread),
            _callbacks: callbacks,
        })
    }

    pub fn port(&self) -> u16 {
        self.port
    }
}

impl Drop for Ingress {
    fn drop(&mut self) {
        self.stopping.store(true, Ordering::SeqCst);
        // Wakes up `accept`.
        let woken = TcpStream::connect((Ipv4Addr::LOCALHOST, self.port));
        if let Some(thread) = self.thread.take().filter(|_| woken.is_ok()) {
            let _ = thread.join();
        }
    }
}
