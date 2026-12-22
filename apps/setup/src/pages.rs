//! The steps of the installer, in its window or without one.

use crate::folder::{Around, NAME, Refusal};
use crate::installing::{Installing, Problem, Step, Wanted};
use clawd_core::State;
use platform::Portrait;
use platform::native::{
    self, Installed, MainThreadMarker, Places, SetupBody, SetupEvent, SetupFolder, SetupOption,
    SetupPage, SetupWindow, Shortcut, choose_folder, free_space, on_main, prefers_portuguese,
};
use std::cell::{OnceCell, RefCell};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;
use theme::Theme;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const PACKAGE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/package.zip"));
/// Shown if the package came without Clawd Alive.
const PEBBLE: &str = include_str!("../../../assets/themes/pebble/theme.json");

/// The pet of the pages and the folder with its drawings: Clawd Alive, as the app opens with, or
/// else Pebble.
fn pet_of(app: &Path) -> Option<(Theme, PathBuf)> {
    let resources = app.join("resources");
    let folder = resources.join("bundled").join("clawd-alive");
    let json = std::fs::read_to_string(folder.join("theme.json")).ok();
    let theirs = json.and_then(|json| theme::parse("clawd-alive", &json).ok());
    let ours = || theme::parse("pebble", PEBBLE).ok();
    (theirs.map(|theme| (theme, folder)))
        .or_else(|| Some((ours()?, resources.join("themes").join("pebble"))))
}

/// Everything the installer needs to know before the first page.
struct Source {
    places: Places,
    /// The account's own folder, and `.clawd-native` in it.
    home: PathBuf,
    own: PathBuf,
    /// Where the package was unpacked; it goes at the end.
    unpacked: PathBuf,
    app: PathBuf,
    size: u64,
    everywhere: bool,
    before: Option<Installed>,
}

impl Drop for Source {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.unpacked);
    }
}

/// Those of the account, or of a test, and whether copies in any folder are closed.
fn places() -> Option<(Places, bool)> {
    #[cfg(feature = "test-updates")]
    if let Some(folder) = std::env::var_os("CLAWD_TEST_PLACES").map(PathBuf::from) {
        let name = folder.file_name()?.to_string_lossy().into_owned();
        return Some((Places::apart(&folder, &name), false));
    }
    Some((Places::of_account()?, true))
}

fn size_of(folder: &Path) -> u64 {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    entries
        .map(|entry| match entry.metadata() {
            Ok(it) if it.is_dir() => size_of(&entry.path()),
            Ok(it) => it.len(),
            Err(_) => 0,
        })
        .sum()
}

impl Source {
    fn open() -> Result<Self, String> {
        if PACKAGE.is_empty() {
            return Err("this installer was built without the app".into());
        }
        let (places, everywhere) = places().ok_or("Windows did not say where its folders are")?;
        let home = std::env::home_dir().ok_or("no home folder")?;
        let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        let unique = time.map_or(0, |it| it.as_nanos());
        let unpacked = format!("clawd-setup-{}-{unique}", std::process::id());
        let unpacked = std::env::temp_dir().join(unpacked);
        // It must not exist, so nobody else prepared it.
        updates::unpack_bytes(PACKAGE, &unpacked)?;
        let app = unpacked.join(NAME);
        Ok(Self {
            size: size_of(&app),
            before: places.installed(),
            own: home.join(".clawd-native"),
            places,
            home,
            unpacked,
            app,
            everywhere,
        })
    }

    fn install(&self, wanted: &Wanted, tell: impl Fn(Step)) -> Result<Vec<String>, Problem> {
        let installing = Installing {
            places: &self.places,
            own: &self.own,
            from: &self.app,
            size: self.size,
            everywhere: self.everywhere,
        };
        installing.run(wanted, tell)
    }

    fn around(&self) -> Around {
        let installed = self.before.as_ref().map(|it| it.folder.clone());
        Around::new(self.own.clone(), installed, self.size)
    }

    /// What the owner has, or the usual for a first time.
    fn first_choice(&self) -> (String, bool, bool) {
        let Some(before) = &self.before else {
            let programs = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
            let programs = programs.unwrap_or_else(|| self.home.join(r"AppData\Local"));
            let folder = programs.join("Programs").join(NAME);
            return (folder.to_string_lossy().into_owned(), true, false);
        };
        let folder = &before.folder;
        (
            folder.to_string_lossy().into_owned(),
            self.places.has_shortcut(Shortcut::Desktop, folder),
            self.places.starts_with_windows(folder),
        )
    }
}

/// The installer, to its end.
pub fn run() -> Result<(), String> {
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    if arguments.iter().any(|it| it == "--quiet") {
        return run_quietly(&arguments);
    }
    let mtm = MainThreadMarker::new().ok_or("not the main thread")?;
    native::prepare(mtm);
    let flow = Flow::new(mtm);
    FLOW.with(|it| it.set(flow.clone()).ok());
    flow.window().open();
    native::run(mtm);
    Ok(())
}

fn run_quietly(arguments: &[std::ffi::OsString]) -> Result<(), String> {
    let source = Source::open()?;
    let (mut folder, mut desktop, with_windows) = source.first_choice();
    let mut arguments = arguments.iter();
    while let Some(argument) = arguments.next() {
        match argument.to_str() {
            Some("--quiet") => {}
            Some("--no-desktop-icon") => desktop = false,
            Some("--folder") => {
                let given = arguments.next().ok_or("--folder needs a folder")?;
                folder = given.to_string_lossy().into_owned();
            }
            _ => return Err(format!("unknown: {}", argument.to_string_lossy())),
        }
    }
    let folder = source.around().look_at(&folder);
    let wanted = Wanted {
        folder: folder.map_err(|why| format!("the app cannot be in this folder: {why:?}"))?,
        desktop,
        with_windows,
    };
    let done = source.install(&wanted, |_| ());
    let missing = done.map_err(|why| format!("{why:?}"))?;
    missing.iter().for_each(|it| eprintln!("{it}"));
    Ok(())
}

thread_local! {
    /// For what other threads tell the window.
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum At {
    Hello,
    Choices,
    Work,
    Failed,
    Done,
}

struct Now {
    at: At,
    typed: String,
    folder: Result<PathBuf, Refusal>,
    desktop: bool,
    with_windows: bool,
    step: Step,
    /// How it ended.
    done: Option<Result<Vec<String>, Problem>>,
}

struct Flow {
    mtm: MainThreadMarker,
    portuguese: bool,
    /// Why there is nothing to install, when so.
    source: Result<std::sync::Arc<Source>, String>,
    pet: Option<(Theme, PathBuf)>,
    window: OnceCell<SetupWindow>,
    now: RefCell<Now>,
}

/// The language of an app that is here already, or that of the system.
fn is_portuguese(own: &Path) -> bool {
    let system = prefers_portuguese();
    let file = own.join("settings.json");
    if !file.is_file() {
        return system;
    }
    let saved = settings::Store::load(file);
    if !saved.is_saved("lang") {
        return system;
    }
    ui::Lang::from_setting(saved.text("lang"), system) == ui::Lang::Portuguese
}

/// Whether `one` is a later version than `other`.
fn is_newer(one: &str, other: &str) -> bool {
    let numbers = |version: &str| -> Vec<u32> {
        let parts = version.split('.');
        parts.map(|part| part.parse().unwrap_or(0)).collect()
    };
    numbers(one) > numbers(other)
}

impl Flow {
    fn new(mtm: MainThreadMarker) -> Rc<Self> {
        let source = Source::open().map(std::sync::Arc::new);
        let own = source.as_ref().ok().map(|it| it.own.clone());
        let first = source.as_ref().map(|it| it.first_choice());
        let (typed, desktop, with_windows) = first.unwrap_or_default();
        let folder = source.as_ref().map(|it| it.around().look_at(&typed));
        let flow = Rc::new(Self {
            mtm,
            portuguese: own.map_or_else(prefers_portuguese, |own| is_portuguese(&own)),
            pet: source.as_ref().ok().and_then(|it| pet_of(&it.app)),
            window: OnceCell::new(),
            now: RefCell::new(Now {
                at: if source.is_ok() {
                    At::Hello
                } else {
                    At::Failed
                },
                folder: folder.unwrap_or(Err(Refusal::NotWhole)),
                typed,
                desktop,
                with_windows,
                step: Step::Closing,
                done: None,
            }),
            source,
        });
        let steps = [
            flow.say("Welcome", "Boas-vindas"),
            flow.say("Choices", "Escolhas"),
            flow.say("Installation", "Instalação"),
            flow.say("Ready", "Pronto"),
        ];
        let title = flow.say("Install Clawd Native", "Instalar o Clawd Native");
        let own = Rc::downgrade(&flow);
        let window = SetupWindow::new(mtm, &title, &steps, move |event| {
            if let Some(flow) = own.upgrade() {
                flow.hear(event);
            }
        });
        let _ = flow.window.set(window);
        flow.show();
        flow
    }

    fn window(&self) -> &SetupWindow {
        self.window.get().expect("made with the flow")
    }

    fn say(&self, english: &str, portuguese: &str) -> String {
        (if self.portuguese { portuguese } else { english }).to_owned()
    }

    fn portrait(&self, state: State) -> Option<Portrait> {
        let (theme, folder) = self.pet.as_ref()?;
        let file = theme.files_for(state.into()).first()?;
        Some(Portrait {
            dir: folder.join(file),
            canvas: theme.canvas_rect(state, file, theme::WINDOW),
            body: theme.standing(theme::WINDOW).1,
        })
    }

    fn hear(&self, event: SetupEvent) {
        let at = self.now.borrow().at;
        match (event, at) {
            (SetupEvent::Closed, _) => return native::quit(self.mtm),
            (SetupEvent::Next, At::Hello) => self.go(At::Choices),
            (SetupEvent::Next, At::Choices) => self.begin(),
            (SetupEvent::Next, At::Failed) if self.source.is_ok() => self.begin(),
            (SetupEvent::Next, At::Done) => return self.open_app(),
            (SetupEvent::Next, At::Failed) | (SetupEvent::Other, _) => {
                return self.window().close();
            }
            (SetupEvent::Back, At::Choices) | (SetupEvent::Step(0), At::Choices) => {
                self.go(At::Hello);
            }
            (SetupEvent::Back, At::Failed) | (SetupEvent::Step(1), At::Hello | At::Failed)
                if self.source.is_ok() =>
            {
                self.go(At::Choices);
            }
            (SetupEvent::Folder(typed), _) => self.set_folder(typed),
            (SetupEvent::Option(0, on), _) => self.now.borrow_mut().desktop = on,
            (SetupEvent::Option(_, on), _) => self.now.borrow_mut().with_windows = on,
            (SetupEvent::Browse, _) => return self.browse(),
            (SetupEvent::Grown, At::Work) => {
                self.go(At::Done);
                self.show();
                return self.window().celebrate();
            }
            _ => return,
        }
        self.show();
    }

    fn go(&self, at: At) {
        self.now.borrow_mut().at = at;
    }

    fn set_folder(&self, typed: String) {
        let Ok(source) = &self.source else { return };
        let mut now = self.now.borrow_mut();
        now.folder = source.around().look_at(&typed);
        now.typed = typed;
    }

    fn browse(&self) {
        let start = {
            let now = self.now.borrow();
            now.folder
                .clone()
                .unwrap_or_else(|_| now.typed.clone().into())
        };
        let title = self.say(
            "Where should Clawd Native be?",
            "Onde o Clawd Native deve ficar?",
        );
        let owner = self.window().window();
        choose_folder(self.mtm, owner, &title, &start, |path| {
            FLOW.with(|it| {
                if let Some(flow) = it.get() {
                    // The whole place, so that the owner sees where it ends.
                    let given = path.to_string_lossy().into_owned();
                    flow.set_folder(given);
                    let whole = flow.now.borrow().folder.clone();
                    if let Ok(whole) = whole {
                        flow.now.borrow_mut().typed = whole.to_string_lossy().into_owned();
                    }
                    flow.show();
                }
            });
        });
    }

    fn begin(&self) {
        let Ok(source) = &self.source else { return };
        let wanted = {
            let mut now = self.now.borrow_mut();
            // The disk may have changed since it was looked at.
            now.folder = source.around().look_at(&now.typed);
            let Ok(folder) = now.folder.clone() else {
                now.at = At::Choices;
                return;
            };
            (now.at, now.step, now.done) = (At::Work, Step::Closing, None);
            Wanted {
                folder,
                desktop: now.desktop,
                with_windows: now.with_windows,
            }
        };
        let source = source.clone();
        std::thread::spawn(move || {
            let done = source.install(&wanted, |step| {
                tell_flow(move |flow| {
                    flow.now.borrow_mut().step = step;
                    flow.show();
                });
            });
            tell_flow(move |flow| {
                if done.is_err() {
                    flow.now.borrow_mut().at = At::Failed;
                }
                flow.now.borrow_mut().done = Some(done);
                flow.show();
            });
        });
    }

    fn open_app(&self) {
        if let (Ok(source), Ok(folder)) = (&self.source, &self.now.borrow().folder) {
            let opened = Command::new(folder.join("clawd-native.exe"))
                .current_dir(&source.home)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
            if let Err(error) = opened {
                eprintln!("{error}");
            }
        }
        self.window().close();
    }

    fn show(&self) {
        let page = self.page();
        self.window().show(&page);
    }

    fn page(&self) -> SetupPage {
        let now = self.now.borrow();
        let mut page = SetupPage {
            step: 0,
            title: String::new(),
            text: String::new(),
            pet: None,
            tall: true,
            body: SetupBody::Facts(Vec::new()),
            back: None,
            other: None,
            next: Some(self.say("Continue", "Continuar")),
            ready: true,
            busy: false,
        };
        let fact = |title: (&str, &str), about: (&str, &str)| {
            [self.say(title.0, title.1), self.say(about.0, about.1)]
        };
        match now.at {
            At::Hello => {
                page.pet = self.portrait(State::Idle);
                let before = self.source.as_ref().ok().and_then(|it| it.before.as_ref());
                (page.title, page.text) = self.greeting(before);
                page.body = SetupBody::Facts(vec![
                    fact(
                        ("Only for you", "Só para você"),
                        (
                            "It goes in your account and needs no administrator.",
                            "Fica na sua conta e não precisa de administrador.",
                        ),
                    ),
                    fact(
                        ("Always up to date", "Sempre em dia"),
                        (
                            "It tells you of new versions and changes itself when you agree.",
                            "Avisa quando sai uma versão nova e se atualiza quando você aceita.",
                        ),
                    ),
                    fact(
                        ("Easy to take away", "Fácil de remover"),
                        (
                            "Windows Settings, Installed apps, and nothing is left connected.",
                            "Em Configurações, Aplicativos instalados, e nada fica conectado.",
                        ),
                    ),
                ]);
            }
            At::Choices => {
                page.step = 1;
                page.tall = false;
                page.pet = self.portrait(State::Thinking);
                page.title = self.say("As you like it", "Do seu jeito");
                page.text = self.say(
                    "Where it goes and how you open it. The usual is already chosen.",
                    "Onde ele fica e como você abre. O mais comum já está escolhido.",
                );
                page.back = Some(self.say("Back", "Voltar"));
                page.next = Some(self.install_word());
                page.ready = now.folder.is_ok();
                let option = |label: (&str, &str), about: (&str, &str), on| SetupOption {
                    label: self.say(label.0, label.1),
                    about: self.say(about.0, about.1),
                    on,
                };
                page.body = SetupBody::Choices {
                    folder: Some(SetupFolder {
                        label: self.say("Folder", "Pasta"),
                        path: now.typed.clone(),
                        browse: self.say("Browse…", "Procurar…"),
                        note: self.note(&now),
                        wrong: now.folder.is_err(),
                    }),
                    options: vec![
                        option(
                            ("Icon on the desktop", "Ícone na área de trabalho"),
                            (
                                "It is always in the Start menu.",
                                "No menu Iniciar ele sempre fica.",
                            ),
                            now.desktop,
                        ),
                        option(
                            ("Open with Windows", "Abrir com o Windows"),
                            (
                                "The pet is there as soon as you sign in.",
                                "O pet aparece assim que você entra na conta.",
                            ),
                            now.with_windows,
                        ),
                    ],
                };
            }
            At::Work => {
                page.step = 2;
                page.pet = self.portrait(State::Working);
                page.title = self.say("Planting the garden", "Plantando o jardim");
                page.text = self.say("It takes a few seconds.", "Leva poucos segundos.");
                page.next = None;
                page.busy = true;
                let (share, line) = match (&now.done, now.step) {
                    (Some(_), _) => (1.0, self.say("Almost there", "Quase lá")),
                    (None, Step::Closing) => (
                        0.15,
                        self.say(
                            "Closing the app, if it is open",
                            "Fechando o app, se estiver aberto",
                        ),
                    ),
                    (None, Step::Copying) => {
                        (0.6, self.say("Copying the files", "Copiando os arquivos"))
                    }
                    (None, Step::Telling) => {
                        (0.9, self.say("Making the shortcuts", "Criando os atalhos"))
                    }
                };
                page.body = SetupBody::Progress { share, line };
            }
            At::Failed => {
                page.step = 2;
                page.pet = self.portrait(State::Error);
                page.title = self.say("It was not installed", "Não deu para instalar");
                page.text = self.say(
                    "Nothing that was here changed.",
                    "Nada do que já estava aqui mudou.",
                );
                page.next = Some(self.say("Try again", "Tentar de novo"));
                page.other = Some(self.say("Close", "Fechar"));
                page.back = Some(self.say("Back", "Voltar"));
                let why = match (&self.source, &now.done) {
                    (Err(why), _) => {
                        (page.next, page.back) = (None, None);
                        why.clone()
                    }
                    (_, Some(Err(Problem::Running))) => self.say(
                        "Clawd Native is still open. Close it in its menu, beside the clock, and try again.",
                        "O Clawd Native ainda está aberto. Feche pelo menu dele, perto do relógio, e tente de novo.",
                    ),
                    (_, Some(Err(Problem::Files(why)))) => why.clone(),
                    _ => String::new(),
                };
                page.body =
                    SetupBody::Facts(vec![[self.say("What happened", "O que aconteceu"), why]]);
            }
            At::Done => {
                page.step = 3;
                page.pet = self.portrait(State::Attention);
                page.title = self.say("Clawd Native is home", "O Clawd Native chegou");
                page.text = self.say(
                    "Open it, and it shows you the rest.",
                    "Abra, e ele mostra o resto.",
                );
                page.next = Some(self.say("Open Clawd Native", "Abrir o Clawd Native"));
                page.other = Some(self.say("Close", "Fechar"));
                let mut facts = vec![fact(
                    ("Where to find it", "Onde encontrar"),
                    if now.desktop {
                        (
                            "In the Start menu and on the desktop.",
                            "No menu Iniciar e na área de trabalho.",
                        )
                    } else {
                        ("In the Start menu.", "No menu Iniciar.")
                    },
                )];
                if let Ok(folder) = &now.folder {
                    facts.push([
                        self.say("Folder", "Pasta"),
                        folder.to_string_lossy().into_owned(),
                    ]);
                }
                if let Some(Ok(missing)) = &now.done
                    && !missing.is_empty()
                {
                    facts.push([
                        self.say("What is missing", "O que faltou"),
                        missing.join("; "),
                    ]);
                }
                page.body = SetupBody::Facts(facts);
            }
        }
        page
    }

    fn greeting(&self, before: Option<&Installed>) -> (String, String) {
        let Some(before) = before else {
            return (
                self.say("Hello!", "Olá!"),
                self.say(
                    "Clawd Native lives on your desktop and shows what your coding agents do.",
                    "O Clawd Native mora na sua tela e mostra o que os seus agentes de código estão fazendo.",
                ),
            );
        };
        let there = &before.version;
        if is_newer(there, VERSION) {
            (
                self.say("You have a newer one", "Você já tem um mais novo"),
                self.say(
                    &format!("Version {there} is installed, and this is {VERSION}. You can close this window."),
                    &format!("A versão {there} está instalada, e esta é a {VERSION}. Pode fechar esta janela."),
                ),
            )
        } else if is_newer(VERSION, there) {
            (
                self.say("Good to see you again", "Que bom ver você de novo"),
                self.say(
                    &format!("Version {there} becomes {VERSION}. Your settings and themes stay."),
                    &format!(
                        "A versão {there} vira a {VERSION}. Suas configurações e temas ficam."
                    ),
                ),
            )
        } else {
            (
                self.say("Good to see you again", "Que bom ver você de novo"),
                self.say(
                    &format!("Version {VERSION} is installed already. You can put it in order or move it to another folder."),
                    &format!("A versão {VERSION} já está instalada. Dá para reinstalar ou mudar de pasta."),
                ),
            )
        }
    }

    fn install_word(&self) -> String {
        let before = self.source.as_ref().ok().and_then(|it| it.before.as_ref());
        match before {
            Some(it) if is_newer(VERSION, &it.version) => self.say("Update", "Atualizar"),
            Some(_) => self.say("Install again", "Reinstalar"),
            None => self.say("Install", "Instalar"),
        }
    }

    /// What is under the folder.
    fn note(&self, now: &Now) -> String {
        let size = self.source.as_ref().map_or(0, |it| it.size);
        let megabytes = size.div_ceil(1 << 20);
        let folder = match &now.folder {
            Ok(folder) => folder,
            Err(why) => {
                return match why {
                    Refusal::NotWhole => self.say(
                        r"Write the whole path, such as C:\Apps\Clawd Native.",
                        r"Escreva o caminho inteiro, como C:\Apps\Clawd Native.",
                    ),
                    Refusal::Letters => self.say(
                        "A folder's name cannot have these letters.",
                        "O nome de uma pasta não pode ter esses caracteres.",
                    ),
                    Refusal::NoDrive => {
                        self.say("There is no such drive.", "Essa unidade não existe.")
                    }
                    Refusal::Protected => self.say(
                        "Windows protects this folder, and the app could not update itself there.",
                        "O Windows protege essa pasta, e o app não conseguiria se atualizar nela.",
                    ),
                    Refusal::Taken => self.say(
                        "This folder is in one the app already uses. Choose another.",
                        "Essa pasta fica dentro de uma que o app já usa. Escolha outra.",
                    ),
                    Refusal::CannotWrite => self.say(
                        "Your account cannot write in this folder.",
                        "Sua conta não pode gravar nessa pasta.",
                    ),
                    Refusal::NoRoom => self.say(
                        &format!("There is no room: it takes {} MB.", megabytes * 2),
                        &format!("Falta espaço: são necessários {} MB.", megabytes * 2),
                    ),
                };
            }
        };
        let free = free_space(folder).unwrap_or(0) >> 30;
        let mut note = self.say(
            &format!("It takes {megabytes} MB, and {free} GB are free."),
            &format!("Ocupa {megabytes} MB, e há {free} GB livres."),
        );
        // When a folder of its own is made in the chosen one.
        if folder.as_os_str() != Path::new(now.typed.trim()).components().as_path() {
            let made = folder.display();
            note = self.say(
                &format!("It goes in {made}. {note}"),
                &format!("Vai ficar em {made}. {note}"),
            );
        }
        note
    }
}

#[cfg(test)]
mod tests {
    use super::is_newer;

    #[test]
    fn versions_are_numbers() {
        assert!(is_newer("0.10.0", "0.9.9") && !is_newer("0.1.1", "0.1.1"));
        assert!(!is_newer("", "0.1.1"));
    }
}
