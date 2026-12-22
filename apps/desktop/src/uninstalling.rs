//! Taking the installed app away, on Windows: `clawd-native uninstall [--quiet]`, as *Installed
//! apps* starts it.
//!
//! A program cannot remove its own file while it runs, so it copies itself to a temporary
//! folder and goes on from there as `uninstall --from <where it was>`. Later versions of the
//! installer and of the app count on these words.

use crate::hooks::Places as Homes;
use crate::settings::Settings;
use crate::{themes, tools, updating};
use channels::secrets::{Keychain, Secrets, account};
use clawd_core::State;
use platform::native::{
    self, MainThreadMarker, Places, SetupBody, SetupEvent, SetupOption, SetupPage, SetupWindow,
    UNINSTALL, close_copies, on_main, prefers_portuguese,
};
use std::cell::{OnceCell, RefCell};
use std::ffi::OsString;
use std::io;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::time::Duration;

const FROM: &str = "--from";
const QUIET: &str = "--quiet";
const COPY: &str = "clawd-uninstall";

/// Where Windows knows the app from, or a test's.
pub fn places() -> Option<Places> {
    #[cfg(feature = "test-updates")]
    if let Some(folder) = test_places() {
        let name = folder.file_name()?.to_string_lossy().into_owned();
        return Some(Places::apart(&folder, &name));
    }
    Places::of_account()
}

/// The places of a test, which must not touch what is the account's.
fn test_places() -> Option<PathBuf> {
    if cfg!(feature = "test-updates") {
        std::env::var_os("CLAWD_TEST_PLACES").map(PathBuf::from)
    } else {
        None
    }
}

/// Whether this process was started for this, and has done it.
pub fn was_asked() -> io::Result<bool> {
    let arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    let [mode, rest @ ..] = &arguments[..] else {
        return Ok(false);
    };
    if mode != UNINSTALL {
        return Ok(false);
    }
    let quiet = rest.iter().any(|it| it == QUIET);
    let from = rest.iter().position(|it| it == FROM);
    let Some(from) = from.and_then(|at| rest.get(at + 1)) else {
        go_on_from_a_copy(quiet)?;
        return Ok(true);
    };
    let from = PathBuf::from(from);
    let result = if quiet {
        let left = Removing::new(&from)?.run(false, |_| ());
        left.map(|left| left.iter().for_each(|it| eprintln!("{it}")))
    } else {
        ask_in_a_window(from);
        Ok(())
    };
    remove_the_copy();
    result.map(|()| true).map_err(io::Error::other)
}

fn go_on_from_a_copy(quiet: bool) -> io::Result<()> {
    let folder = updating::installed();
    let folder = folder.ok_or_else(|| io::Error::other("this copy is not installed"))?;
    let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let unique = time.map_or(0, |it| it.as_nanos());
    let copy = format!("{COPY}-{}-{unique}", std::process::id());
    let copy = std::env::temp_dir().join(copy);
    // It must not exist, so nobody else prepared it.
    std::fs::create_dir(&copy)?;
    let program = copy.join(format!("{COPY}.exe"));
    // `resources/themes` too, by which a copy knows its own resources.
    let pets = [
        Path::new("resources/themes").join(themes::DEFAULT),
        Path::new("resources/bundled").join(themes::PREFERRED),
    ];
    let copy_pets = || -> io::Result<()> {
        for pet in pets.iter().filter(|pet| folder.join(pet).is_dir()) {
            copy_folder(&folder.join(pet), &copy.join(pet))?;
        }
        Ok(())
    };
    let started = std::fs::copy(std::env::current_exe()?, &program)
        .and_then(|_| copy_pets())
        .and_then(|()| {
            let mut command = Command::new(&program);
            command.arg(UNINSTALL).args(quiet.then_some(QUIET));
            command.arg(FROM).arg(&folder);
            // Not in a folder that goes.
            command.current_dir(std::env::temp_dir()).spawn()
        });
    if started.is_err() {
        let _ = std::fs::remove_dir_all(&copy);
    }
    started.map(drop)
}

fn copy_folder(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let to = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_folder(&entry.path(), &to)?;
        } else {
            std::fs::copy(entry.path(), to)?;
        }
    }
    Ok(())
}

/// The command interpreter does it once this process ended.
fn remove_the_copy() {
    let Ok(program) = std::env::current_exe() else {
        return;
    };
    // Only the folder made for it.
    let Some(folder) = program.parent().filter(|folder| {
        let name = folder.file_name().and_then(|name| name.to_str());
        name.is_some_and(|name| name.starts_with(&format!("{COPY}-")))
            && folder
                .parent()
                .is_some_and(|it| native::same_place(it, &std::env::temp_dir()))
    }) else {
        return;
    };
    let Some(system) = std::env::var_os("SystemRoot") else {
        return;
    };
    let system = Path::new(&system).join("System32");
    let mut command = Command::new(system.join("cmd.exe"));
    // The path goes in a variable, as it may have letters that mean something there.
    command.env("CLAWD_LEFT", folder).raw_arg(
        r#"/d /c "for /l %i in (1,1,20) do @if exist "%CLAWD_LEFT%" ("%SystemRoot%\System32\ping.exe" -n 2 127.0.0.1 >nul & rmdir /s /q "%CLAWD_LEFT%")""#,
    );
    agents::without_window(&mut command);
    command
        .current_dir(system)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Err(error) = command.spawn() {
        eprintln!("{error}");
    }
}

#[derive(Clone, Debug)]
enum Step {
    Closing,
    /// From this tool.
    Disconnecting(String),
    Files,
}

#[derive(Clone)]
struct Removing {
    folder: PathBuf,
    homes: Homes,
    places: Places,
    /// Of a test: the saved keys and the other copies are the account's, and stay.
    apart: bool,
}

impl Removing {
    fn new(folder: &Path) -> io::Result<Self> {
        let home = std::env::home_dir().ok_or_else(|| io::Error::other("no home folder"))?;
        let places = places().ok_or_else(|| io::Error::other("no folders of the account"))?;
        Ok(Self {
            folder: folder.to_owned(),
            homes: Homes::new(home),
            places,
            apart: test_places().is_some(),
        })
    }

    /// Gives back what could not be undone though the app is gone. `everything`: what the owner
    /// set, recorded and saved too.
    fn run(&self, everything: bool, tell: impl Fn(Step)) -> Result<Vec<String>, String> {
        tell(Step::Closing);
        let own = self.homes.own();
        // One in another folder would connect the tools again.
        close_copies(&self.folder, !self.apart, Duration::from_secs(5));
        std::fs::create_dir_all(&own).map_err(|error| error.to_string())?;
        let lock = updates::wait_for_end(&own, Duration::from_secs(15));
        let lock = lock.ok_or("Clawd Native is still open.")?;

        let mut left = self.disconnect(&tell);
        tell(Step::Files);
        updates::remove_program(&self.folder)?;
        self.places.forget(&self.folder);
        drop(lock);
        if everything {
            if !self.apart {
                for name in account::ALL {
                    if let Err(error) = Keychain.delete(name) {
                        left.push(format!("{name}: {error}"));
                    }
                }
            }
            if let Err(error) = std::fs::remove_dir_all(&own) {
                left.push(format!("{}: {error}", own.display()));
            }
        }
        Ok(left)
    }

    fn disconnect(&self, tell: impl Fn(Step)) -> Vec<String> {
        let mut left = Vec::new();
        let mut settings = Settings::load(self.homes.own().join("settings.json"));
        let quota = "claudeQuotaCollectionEnabled";
        match agents::claude::uninstall_status_line(&self.homes.claude, &self.homes.home) {
            Err(error) => left.push(format!("Claude Code: {error}")),
            // An app installed again must not say that it is connected.
            Ok(()) if settings.flag(quota) => crate::report(settings.set(quota, false.into())),
            Ok(()) => {}
        }
        left.extend(tools::disconnect_all(&self.homes, |tool| {
            tell(Step::Disconnecting(tool.to_owned()));
        }));
        crate::report(tools::let_codex_start(&self.homes.home, false));
        left
    }
}

thread_local! {
    /// For what the other thread tells the window.
    static FLOW: OnceCell<Rc<Flow>> = const { OnceCell::new() };
}

fn tell_flow(what: impl FnOnce(&Flow) + Send + 'static) {
    on_main(move |_| {
        FLOW.with(|it| {
            if let Some(flow) = it.get() {
                what(flow);
            }
        });
    });
}

#[derive(Clone, Debug)]
enum At {
    Asking,
    Work(Step),
    /// All done; the plants still grow.
    Ending(Vec<String>),
    Failed(String),
    Done(Vec<String>),
}

struct Flow {
    mtm: MainThreadMarker,
    portuguese: bool,
    folder: PathBuf,
    window: OnceCell<SetupWindow>,
    at: RefCell<At>,
    everything: RefCell<bool>,
}

fn ask_in_a_window(folder: PathBuf) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    native::prepare(mtm);
    let system = prefers_portuguese();
    let settings = std::env::home_dir().map(|home| home.join(".clawd-native/settings.json"));
    let settings = settings.filter(|file| file.is_file()).map(Settings::load);
    let flow = Rc::new(Flow {
        mtm,
        portuguese: settings.map_or(system, |it| it.portuguese(system)),
        folder,
        window: OnceCell::new(),
        at: RefCell::new(At::Asking),
        everything: RefCell::new(false),
    });
    let steps = [
        flow.say("Goodbye", "Despedida"),
        flow.say("Removal", "Remoção"),
        flow.say("Done", "Pronto"),
    ];
    let title = flow.say("Remove Clawd Native", "Remover o Clawd Native");
    let own = Rc::downgrade(&flow);
    let window = SetupWindow::new(mtm, &title, &steps, move |event| {
        if let Some(flow) = own.upgrade() {
            flow.hear(event);
        }
    });
    let _ = flow.window.set(window);
    FLOW.with(|it| it.set(flow.clone()).ok());
    flow.show();
    flow.window.get().inspect(|window| window.open());
    native::run(mtm);
}

impl Flow {
    fn say(&self, english: &str, portuguese: &str) -> String {
        (if self.portuguese { portuguese } else { english }).to_owned()
    }

    fn close(&self) {
        self.window.get().inspect(|window| window.close());
    }

    fn set(&self, at: At) {
        self.at.replace(at);
        self.show();
    }

    fn hear(&self, event: SetupEvent) {
        let at = self.at.borrow().clone();
        match (event, at) {
            (SetupEvent::Closed, _) => native::quit(self.mtm),
            (SetupEvent::Next, At::Asking | At::Failed(_)) => self.begin(),
            (SetupEvent::Next, At::Done(_)) | (SetupEvent::Other, _) => self.close(),
            (SetupEvent::Option(_, on), At::Asking) => {
                self.everything.replace(on);
            }
            (SetupEvent::Grown, At::Ending(left)) => self.set(At::Done(left)),
            _ => {}
        }
    }

    fn begin(&self) {
        let removing = match Removing::new(&self.folder) {
            Ok(removing) => removing,
            Err(error) => return self.set(At::Failed(error.to_string())),
        };
        self.set(At::Work(Step::Closing));
        let everything = *self.everything.borrow();
        std::thread::spawn(move || {
            let done = removing.run(everything, |step| {
                tell_flow(move |flow| flow.set(At::Work(step)));
            });
            tell_flow(move |flow| {
                flow.set(match done {
                    Ok(left) => At::Ending(left),
                    Err(why) => At::Failed(why),
                });
            });
        });
    }

    fn show(&self) {
        let page = self.page();
        self.window.get().inspect(|window| window.show(&page));
    }

    fn page(&self) -> SetupPage {
        let skin = themes::Skin::of_package();
        let mut page = SetupPage {
            step: 0,
            title: String::new(),
            text: String::new(),
            pet: None,
            tall: true,
            body: SetupBody::Facts(Vec::new()),
            back: None,
            other: None,
            next: None,
            ready: true,
            busy: false,
        };
        let close = self.say("Close", "Fechar");
        match &*self.at.borrow() {
            At::Asking => {
                page.pet = skin.portrait(State::Idle);
                page.title = self.say("Is it goodbye?", "É uma despedida?");
                page.text = self.say(
                    "Clawd Native leaves this computer and disconnects from every tool. No other program is touched.",
                    "O Clawd Native sai deste computador e se desconecta de todas as ferramentas. Nenhum outro programa muda.",
                );
                page.body = SetupBody::Choices {
                    folder: None,
                    options: vec![SetupOption {
                        label: self.say(
                            "Delete my settings and themes too",
                            "Apagar também minhas configurações e temas",
                        ),
                        about: self.say(
                            "Also the history and the saved keys. It cannot be undone.",
                            "E também o histórico e as chaves salvas. Não dá para desfazer.",
                        ),
                        on: *self.everything.borrow(),
                    }],
                };
                page.other = Some(self.say("Keep it", "Manter o app"));
                page.next = Some(self.say("Remove", "Remover"));
            }
            at @ (At::Work(_) | At::Ending(_)) => {
                page.step = 1;
                page.busy = true;
                page.pet = skin.portrait(State::Sweeping);
                page.title = self.say("Tidying up", "Arrumando tudo");
                page.text = self.say(
                    "Some tools take a little to let go.",
                    "Algumas ferramentas demoram um pouco para soltar.",
                );
                let (share, line) = match at {
                    At::Work(Step::Closing) => {
                        (0.15, self.say("Closing the app", "Fechando o app"))
                    }
                    At::Work(Step::Disconnecting(tool)) => (
                        0.5,
                        self.say(
                            &format!("Disconnecting from {tool}"),
                            &format!("Desconectando: {tool}"),
                        ),
                    ),
                    At::Work(Step::Files) => (
                        0.85,
                        self.say("Removing the files", "Removendo os arquivos"),
                    ),
                    _ => (1.0, self.say("Almost there", "Quase lá")),
                };
                page.body = SetupBody::Progress { share, line };
            }
            At::Failed(why) => {
                page.step = 1;
                page.pet = skin.portrait(State::Error);
                page.title = self.say("It was not removed", "Não deu para remover");
                page.text = self.say(
                    "Close Clawd Native, if it is open, and try again.",
                    "Feche o Clawd Native, se estiver aberto, e tente de novo.",
                );
                page.body = SetupBody::Facts(vec![[
                    self.say("What happened", "O que aconteceu"),
                    why.clone(),
                ]]);
                page.other = Some(close);
                page.next = Some(self.say("Try again", "Tentar de novo"));
            }
            At::Done(left) => {
                page.step = 2;
                page.pet = skin.portrait(State::Sleeping);
                page.title = self.say("See you", "Até mais");
                page.text = self.say(
                    "Clawd Native is no longer on this computer.",
                    "O Clawd Native não está mais neste computador.",
                );
                let kept = if *self.everything.borrow() {
                    self.say(
                        "They were deleted, with the saved keys.",
                        "Foram apagados, junto com as chaves salvas.",
                    )
                } else {
                    self.say(
                        "They stay in .clawd-native, in your folder, if you come back.",
                        "Ficam em .clawd-native, na sua pasta, caso você volte.",
                    )
                };
                let mut facts = vec![[
                    self.say("Settings and themes", "Configurações e temas"),
                    kept,
                ]];
                if !left.is_empty() {
                    facts.push([self.say("What was left", "O que ficou"), left.join("; ")]);
                }
                page.body = SetupBody::Facts(facts);
                page.next = Some(close);
            }
        }
        page
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_with_its_hooks_and_the_settings_only_when_asked() {
        let name = format!("clawd-uninstalling-{}", std::process::id());
        let root = std::env::temp_dir().join(&name);
        let home = root.join("home");
        let app = root.join("app");
        let removing = Removing {
            folder: app.clone(),
            homes: Homes {
                claude: home.join(".claude"),
                home: home.clone(),
            },
            places: Places::apart(&root, &name),
            apart: true,
        };
        let own = removing.homes.own();
        let install = || {
            std::fs::create_dir_all(app.join("resources")).unwrap();
            std::fs::write(app.join("clawd-native.exe"), "the app").unwrap();
            removing.places.add_entry(&app, "0.1.2", 1).unwrap();
        };
        install();
        std::fs::create_dir_all(own.join("hooks")).unwrap();
        std::fs::write(own.join("codex-start"), "the app").unwrap();
        std::fs::create_dir_all(home.join(".claude")).unwrap();
        let script = agents::claude::script_path(&home);
        let hook =
            |command: &str| serde_json::json!({"hooks": [{"type": "command", "command": command}]});
        let ours = hook(&format!("node \"{}\" Stop", script.display()));
        let settings = serde_json::json!({"hooks": {"Stop": [ours, hook("echo mine")]}});
        let file = home.join(".claude/settings.json");
        std::fs::write(&file, settings.to_string()).unwrap();

        assert_eq!(removing.run(false, |_| ()), Ok(Vec::new()));
        assert!(!app.exists() && removing.places.installed().is_none());
        assert!(own.is_dir() && !own.join("codex-start").exists());
        let left = std::fs::read_to_string(&file).unwrap();
        assert!(
            left.contains("echo mine") && !left.contains("clawd"),
            "{left}"
        );

        install();
        assert_eq!(removing.run(true, |_| ()), Ok(Vec::new()));
        assert!(!app.exists() && !own.exists());
        assert!(file.is_file(), "it is of Claude Code");
        removing.places.clean();
        std::fs::remove_dir_all(&root).unwrap();
    }
}
