//! What the screens show, with no I/O and no drawing: tabs, sections and controls, the setting
//! each control changes, when it shows, and its words in English and Portuguese. A renderer
//! (`platform` on macOS) draws it; `apps/desktop` connects the two.

mod agents;
mod animations;
mod channels;
mod companions;
pub mod dashboard;
mod doctor;
pub mod guide;
mod hosts;
mod performance;
mod programs;
mod quota;
mod recap;
mod tabs;
mod updates;
#[cfg_attr(not(windows), allow(dead_code))]
mod windows_words;

pub use animations::THEME_WORDS;
pub use channels::LOOKUP_WORDS;
pub use companions::PET_WORDS;
pub use programs::PROGRAM_WORDS;
pub use quota::{ACCOUNT_WORDS, LINE_WORDS, RING_WORDS};
pub use recap::{GRID_WORDS, METRICS, NOTHING_YET, PERIODS};
pub use tabs::{not_shown, tabs};

/// Keychain accounts the channel tabs save into, as `channels::secrets` names them.
pub use channels::SECRETS;

use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    English,
    Portuguese,
}

impl Lang {
    /// The saved `lang`; a language this version does not speak follows the system's.
    pub fn from_setting(lang: &str, system_portuguese: bool) -> Self {
        match lang {
            "pt-BR" => Self::Portuguese,
            "en" => Self::English,
            _ if system_portuguese => Self::Portuguese,
            _ => Self::English,
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Portuguese => "pt-BR",
        }
    }
}

/// Words of this version that the original does not have: (key, English, Portuguese).
const OWN: &[(&str, &str, &str)] = &[
    (
        "ownThrowAcross",
        "Throw across displays",
        "Arremessar entre telas",
    ),
    (
        "ownThrowAcrossDesc",
        "A thrown pet goes on into the next display, as the system arranges them, \
         instead of hitting the side.",
        "O pet arremessado continua na tela ao lado, conforme a disposição das \
         telas no sistema, em vez de bater na lateral.",
    ),
    (
        "ownGravityOpen",
        "Show the options of Gravity",
        "Mostrar as opções da Gravidade",
    ),
    (
        "ownGravityClose",
        "Hide the options of Gravity",
        "Ocultar as opções da Gravidade",
    ),
    (
        "ownThrowAcrossOff",
        "Turn on Gravity to use this option.",
        "Ligue a Gravidade para usar esta opção.",
    ),
    ("ownTantrums", "Tantrums", "Birra"),
    ("ownPatience", "Patience", "Paciência"),
    (
        "ownPatienceDesc",
        "Clawd Alive only: teased past it, with quick clicks or thrown against the sides of the \
         screen, it loses its temper, each time worse. It may take the mouse for up to 6 \
         seconds.",
        "Só no Clawd Alive: se você passar do limite, com cliques rápidos ou jogando ele contra \
         as laterais da tela, ele se irrita, cada vez mais. Pode pegar o mouse por até 6 \
         segundos.",
    ),
    ("ownPatienceNone", "Never loses it", "Nunca se irrita"),
    ("ownPatienceLong", "Long (24 clicks)", "Muita (24 cliques)"),
    (
        "ownPatienceUsual",
        "Usual (12 clicks)",
        "Normal (12 cliques)",
    ),
    ("ownPatienceShort", "Short (6 clicks)", "Pouca (6 cliques)"),
    (
        "ownBubbleAutoClose",
        "Close stuck bubbles after",
        "Fechar balões travados após",
    ),
    (
        "ownBubbleAutoCloseDesc",
        "For a bubble whose hook connection stays half-alive. 0 never closes it.",
        "Para um balão cuja conexão do hook fica semiviva. 0 nunca o fecha.",
    ),
    ("ownClaudeCode", "Claude Code", "Claude Code"),
    (
        "ownAgentFollow",
        "Follow this tool",
        "Acompanhar esta ferramenta",
    ),
    (
        "ownAgentFollowDesc",
        "Off: the pet no longer reacts to it; its hooks stay installed.",
        "Desligado: o pet deixa de reagir a ela; os hooks continuam instalados.",
    ),
    ("ownRoamArea", "Where the pet roams", "Onde o pet passeia"),
    (
        "ownNotYet",
        "Not available in this version yet.",
        "Ainda não disponível nesta versão.",
    ),
    (
        "ownNotSaved",
        "The setting was not saved",
        "O ajuste não foi salvo",
    ),
    (
        "ownShortcutRefused",
        "This shortcut cannot be used",
        "Este atalho não pode ser usado",
    ),
    (
        "ownShortcutRefusedDesc",
        "Another action already uses it, or the system needs it. The old one stays.",
        "Outra ação já o usa, ou o sistema precisa dele. O anterior continua valendo.",
    ),
    (
        "ownSecretSaved",
        "Saved in the Keychain",
        "Salvo nas Chaves",
    ),
    ("ownRemove", "Remove", "Remover"),
    ("ownCancel", "Cancel", "Cancelar"),
    ("ownStatusOff", "Off", "Desligado"),
    ("ownStatusRunning", "Running", "Funcionando"),
    ("ownStatusConnecting", "Connecting…", "Conectando…"),
    ("ownStatusProblem", "Problem", "Problema"),
    ("ownNoPhones", "No paired phones", "Nenhum celular pareado"),
    ("ownVersion", "Version", "Versão"),
    ("ownOtherTools", "Other tools", "Outras ferramentas"),
    ("ownShownTool", "Tool", "Ferramenta"),
    (
        "ownShownToolDesc",
        "Pick one to see its settings. A check mark means the pet follows it.",
        "Escolha uma para ver os ajustes dela. A marca ✓ indica que o pet a acompanha.",
    ),
    (
        "ownHooksFirst",
        "Install the Claude Code hooks first",
        "Instale primeiro os hooks do Claude Code",
    ),
    (
        "ownHooksFirstDesc",
        "Use Install Claude Code Hooks in the pet's menu, then turn this on.",
        "Use Instalar os hooks do Claude Code no menu do pet e depois ligue este ajuste.",
    ),
    ("ownBasedOn", "Based on", "Baseado em"),
];

/// Original words only the app names, which the recorder looks for here.
pub const APP_WORDS: [&str; 7] = [
    "codexHookHealthNudgeTitle",
    "codexHookHealthNudgeBody",
    "codexHookHealthOptionalNudgeTitle",
    "codexHookHealthOptionalNudgeBody",
    "settingsWindowTitle",
    "shortcutUnassigned",
    "shortcutRecordingHint",
];

type Words = HashMap<String, String>;

/// The original's words, recorded by `tools/record-ui-strings.cjs`.
static RECORDED: LazyLock<HashMap<String, Words>> = LazyLock::new(|| {
    let file: Value = serde_json::from_str(include_str!("strings.json")).expect("recorded");
    let words = |lang: &str| -> Words {
        (file[lang].as_object().into_iter().flatten())
            .map(|(key, text)| (key.clone(), text.as_str().unwrap_or_default().to_owned()))
            .collect()
    };
    ["en", "pt-BR"]
        .into_iter()
        .map(|lang| (lang.to_owned(), words(lang)))
        .collect()
});

fn own_words() -> impl Iterator<Item = &'static (&'static str, &'static str, &'static str)> {
    OWN.iter()
        .chain(channels::OWN)
        .chain(animations::OWN)
        .chain(dashboard::OWN)
        .chain(guide::OWN)
        .chain(hosts::OWN)
        .chain(doctor::OWN)
        .chain(companions::OWN)
        .chain(performance::OWN)
        .chain(programs::OWN)
        .chain(recap::OWN)
        .chain(quota::OWN)
        .chain(updates::OWN)
}

/// The keys of this version's own words, for the test that none is there twice.
pub fn own_keys() -> impl Iterator<Item = &'static str> {
    own_words().map(|(key, ..)| *key)
}

/// The words for `key`, or `None` when there are none.
pub fn text(lang: Lang, key: &str) -> Option<&'static str> {
    #[cfg(windows)]
    if let Some(found) = windows_words::text(lang, key) {
        return Some(found);
    }
    if let Some((_, en, pt)) = own_words().find(|(own, ..)| *own == key) {
        return Some(if lang == Lang::Portuguese { pt } else { en });
    }
    if let Some(found) = RECORDED[lang.id()].get(key) {
        return Some(found);
    }
    // An agent's name, the title of its card.
    (::agents::registry::all().iter())
        .find(|agent| agent.name == key)
        .map(|agent| agent.name.as_str())
}

/// The key itself, when it has words; lets a description name `…Desc` only when it exists.
fn word(key: &str) -> Option<&'static str> {
    if let Some((own, ..)) = own_words().find(|(own, ..)| *own == key) {
        return Some(own);
    }
    RECORDED["en"]
        .get_key_value(key)
        .map(|(key, _)| key.as_str())
}

pub struct Tab {
    pub id: &'static str,
    pub title: &'static str,
    pub subtitle: Option<&'static str>,
    pub sections: Vec<Section>,
}

pub struct Section {
    pub title: Option<&'static str>,
    pub rows: Vec<Row>,
}

/// A setting's value, for a rule.
#[derive(Debug)]
pub struct When {
    pub key: &'static str,
    pub is: Value,
}

#[derive(Debug)]
pub struct Row {
    pub label: &'static str,
    pub description: Option<&'static str>,
    pub control: Control,
    /// Shown only while every rule holds.
    pub shows_when: Vec<When>,
    /// Can be changed only while every rule holds.
    pub enabled_when: Vec<When>,
}

impl Row {
    pub fn visible(&self, get: &dyn Fn(&str) -> Value) -> bool {
        self.shows_when.iter().all(|when| get(when.key) == when.is)
    }

    pub fn enabled(&self, get: &dyn Fn(&str) -> Value) -> bool {
        self.enabled_when
            .iter()
            .all(|when| get(when.key) == when.is)
    }
}

/// How a number is shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scale {
    /// As it is saved.
    Same,
    /// A share from 0 to 1, shown in percent.
    Percent,
    /// Milliseconds, shown in minutes.
    Minutes,
    /// Milliseconds, shown in seconds.
    Seconds,
    /// The pet's size, `"P:n"` for n% of the display, shown from 1 to 100 for 0.3% to 30%.
    SizeShare,
}

/// The original's largest share, and the size slider's top.
const SIZE_MAX_SHARE: f64 = 30.0;
const SIZE_UI_MAX: f64 = 100.0;

impl Scale {
    pub fn shown(self, value: &Value) -> f64 {
        let number = value.as_f64().unwrap_or_default();
        match self {
            Self::Same => number,
            Self::Percent => (number * 100.0).round(),
            Self::Minutes => (number / 60_000.0).round(),
            Self::Seconds => (number / 1000.0).round(),
            Self::SizeShare => {
                let share = (value.as_str().and_then(|s| s.strip_prefix("P:")))
                    .and_then(|n| n.parse::<f64>().ok())
                    .unwrap_or(SIZE_MAX_SHARE * 0.3);
                (share * SIZE_UI_MAX / SIZE_MAX_SHARE).round()
            }
        }
    }

    pub fn saved(self, shown: f64) -> Value {
        let number = |n: f64| {
            if n.fract() == 0.0 && n.abs() < 1e15 {
                Value::from(n as i64)
            } else {
                Value::from(n)
            }
        };
        match self {
            Self::Same => number(shown),
            Self::Percent => number((shown).round() / 100.0),
            Self::Minutes => number((shown * 60_000.0).round()),
            Self::Seconds => number((shown * 1000.0).round()),
            Self::SizeShare => {
                let share = (shown * SIZE_MAX_SHARE / SIZE_UI_MAX * 10.0).round() / 10.0;
                Value::from(format!("P:{share}"))
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    ReplayGuide,
    /// Brings the settings of clawd-on-desk, after asking.
    ImportOriginal,
    /// Takes this app out of every tool and the login items, after asking.
    DisconnectAll,
    OpenDashboard,
    ResetSessionCleanup,
    ChooseRoamArea,
    ResetRoamArea,
    /// Installs or repairs an agent's hooks or plugin.
    Connect(&'static str),
    /// Removes them.
    Disconnect(&'static str),
    /// Channels (`channels.rs`): each sends its test, the phone renews its code or forgets
    /// every device.
    TestTelegram,
    TestFeishu,
    TestSlack,
    RefreshPairingCode,
    ResetPhoneAccess,
    /// Deletes what Footprints recorded, after asking.
    ClearRecap,
    TestNotification,
}

/// One field of an object setting, as `enabled` of `tgApproval`.
#[derive(Debug)]
pub enum Field {
    Flag,
    /// `mirror` gets the same text, as the Telegram recipient's session key.
    Text {
        placeholder: Option<&'static str>,
        mirror: Option<&'static str>,
    },
    Choice(Vec<(Value, &'static str)>),
}

/// What the app draws itself, from its own state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    /// A channel's state line: running, missing a secret, failed.
    Status(&'static str),
    /// The phone's link, code and QR code.
    Pairing,
    /// The paired phones, each with *Revoke*.
    Devices,
}

#[derive(Debug)]
pub enum Control {
    Switch {
        key: &'static str,
        /// On means `false`, as *Enable sound effects* for `soundMuted`.
        inverted: bool,
    },
    Choice {
        key: &'static str,
        options: Vec<(Value, &'static str)>,
    },
    Slider {
        key: &'static str,
        scale: Scale,
        min: f64,
        max: f64,
        step: f64,
        unit: Option<&'static str>,
    },
    Number {
        key: &'static str,
        scale: Scale,
        min: f64,
        max: f64,
        unit: &'static str,
        /// What 0 is called, when 0 turns it off.
        zero: Option<&'static str>,
    },
    /// One entry of `shortcuts`.
    Shortcut {
        action: &'static str,
    },
    /// A flag of an agent's entry in `agents`; a missing flag is on, as the original.
    AgentSwitch {
        agent: &'static str,
        flag: &'static str,
    },
    Button {
        command: Command,
        label: &'static str,
    },
    /// One field of an object setting; the others are kept.
    Field {
        key: &'static str,
        field: &'static str,
        kind: Field,
    },
    /// A secret kept in the Keychain under `account`, never in the settings; the app saves it.
    Secret {
        account: &'static str,
        placeholder: &'static str,
    },
    Panel(Panel),
}

/// What a control shows.
#[derive(Clone, Debug, PartialEq)]
pub enum Shown {
    Flag(bool),
    /// Which option.
    Pick(usize),
    Amount(f64),
    /// An accelerator as the original writes it; empty is none.
    Keys(String),
    Text(String),
}

impl Control {
    /// The settings it reads and writes.
    pub fn keys(&self) -> Vec<&'static str> {
        match self {
            Self::Switch { key, .. }
            | Self::Choice { key, .. }
            | Self::Slider { key, .. }
            | Self::Number { key, .. } => vec![key],
            Self::Shortcut { .. } => vec!["shortcuts"],
            Self::AgentSwitch { .. } => vec!["agents"],
            Self::Field { key, .. } => vec![key],
            Self::Button { .. } | Self::Secret { .. } | Self::Panel(_) => vec![],
        }
    }

    /// Its own words: option labels, units, button labels.
    pub fn words(&self) -> Vec<&'static str> {
        match self {
            Self::Choice { options, .. } => options.iter().map(|(_, label)| *label).collect(),
            Self::Slider { unit, .. } => unit.iter().copied().collect(),
            Self::Number { unit, zero, .. } => [Some(*unit), *zero].into_iter().flatten().collect(),
            Self::Button { label, .. } => vec![label],
            Self::Field {
                kind: Field::Choice(options),
                ..
            } => options.iter().map(|(_, label)| *label).collect(),
            Self::Field {
                kind: Field::Text { placeholder, .. },
                ..
            } => placeholder.iter().copied().collect(),
            Self::Secret { placeholder, .. } => vec![placeholder],
            Self::Switch { .. }
            | Self::Shortcut { .. }
            | Self::AgentSwitch { .. }
            | Self::Field { .. }
            | Self::Panel(_) => {
                vec![]
            }
        }
    }

    /// What it shows for the settings `get` reads; `None` for a button.
    pub fn shown(&self, get: &dyn Fn(&str) -> Value) -> Option<Shown> {
        Some(match self {
            Self::Switch { key, inverted } => Shown::Flag(get(key).as_bool() == Some(!inverted)),
            Self::Choice { key, options } => {
                let value = get(key);
                Shown::Pick(options.iter().position(|(v, _)| *v == value).unwrap_or(0))
            }
            Self::Slider { key, scale, .. } | Self::Number { key, scale, .. } => {
                Shown::Amount(scale.shown(&get(key)))
            }
            Self::Shortcut { action } => {
                let saved = get("shortcuts");
                Shown::Keys(saved[*action].as_str().unwrap_or_default().to_owned())
            }
            Self::AgentSwitch { agent, flag } => {
                Shown::Flag(get("agents")[*agent][*flag].as_bool() != Some(false))
            }
            Self::Field { key, field, kind } => {
                let value = get(key).get(field).cloned().unwrap_or(Value::Null);
                match kind {
                    Field::Flag => Shown::Flag(value == Value::Bool(true)),
                    Field::Text { .. } => Shown::Text(value.as_str().unwrap_or_default().into()),
                    Field::Choice(options) => {
                        Shown::Pick(options.iter().position(|(v, _)| *v == value).unwrap_or(0))
                    }
                }
            }
            Self::Button { .. } | Self::Secret { .. } | Self::Panel(_) => return None,
        })
    }

    /// The settings to save for what it shows now.
    pub fn changes(
        &self,
        shown: &Shown,
        get: &dyn Fn(&str) -> Value,
    ) -> Vec<(&'static str, Value)> {
        match (self, shown) {
            (Self::Switch { key, inverted }, Shown::Flag(on)) => {
                vec![(key, (on != inverted).into())]
            }
            (Self::Choice { key, options }, Shown::Pick(at)) => {
                (options.get(*at)).map_or_else(Vec::new, |(value, _)| vec![(*key, value.clone())])
            }
            (
                Self::Slider {
                    key,
                    scale,
                    min,
                    max,
                    step,
                    ..
                },
                Shown::Amount(amount),
            ) => {
                let stepped = min + ((amount - min) / step).round() * step;
                vec![(key, scale.saved(stepped.clamp(*min, *max)))]
            }
            (
                Self::Number {
                    key,
                    scale,
                    min,
                    max,
                    ..
                },
                Shown::Amount(amount),
            ) => vec![(key, scale.saved(amount.round().clamp(*min, *max)))],
            (Self::Shortcut { action }, Shown::Keys(keys)) => {
                let mut saved = get("shortcuts")
                    .as_object()
                    .cloned()
                    .unwrap_or_else(Map::new);
                let value = if keys.is_empty() {
                    Value::Null
                } else {
                    keys.as_str().into()
                };
                saved.insert((*action).into(), value);
                vec![("shortcuts", Value::Object(saved))]
            }
            (Self::AgentSwitch { agent, flag }, Shown::Flag(on)) => {
                let mut saved = get("agents").as_object().cloned().unwrap_or_default();
                let entry = saved
                    .entry(*agent)
                    .or_insert_with(|| Value::Object(Map::new()));
                if !entry.is_object() {
                    *entry = Value::Object(Map::new());
                }
                entry[*flag] = (*on).into();
                vec![("agents", Value::Object(saved))]
            }
            (Self::Field { key, field, kind }, shown) => {
                let mut saved = get(key).as_object().cloned().unwrap_or_else(Map::new);
                let value = match (kind, shown) {
                    (Field::Flag, Shown::Flag(on)) => Value::Bool(*on),
                    (Field::Text { mirror, .. }, Shown::Text(text)) => {
                        if let Some(mirror) = mirror {
                            saved.insert((*mirror).into(), text.trim().into());
                        }
                        text.trim().into()
                    }
                    (Field::Choice(options), Shown::Pick(at)) => match options.get(*at) {
                        Some((value, _)) => value.clone(),
                        None => return vec![],
                    },
                    _ => return vec![],
                };
                saved.insert((*field).into(), value);
                vec![(*key, Value::Object(saved))]
            }
            _ => vec![],
        }
    }
}
