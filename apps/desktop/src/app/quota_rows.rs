//! The rows of *Sessions* made from what is happening: which providers show beside the pet, and
//! the two accounts asked with a key of the owner's, as the original's
//! `src/kimi-quota-runtime.js` and `src/deepseek-balance-runtime.js`.
//!
//! Kimi is asked only when the owner does something here; DeepSeek every 5 minutes while it is
//! on. An answer that comes after the key, the switch or the tool changed is thrown away.

use super::settings_window::{Target, say};
use super::{App, show_alert, with_app};
use crate::accounts::{Answer, fetch};
use crate::extras::{SystemZone, account_quota, clear_quota, now_ms, quota_sources};
use crate::tools;
use ::channels::secrets::account::{DEEPSEEK_KEY, KIMI_KEY};
use extras::accounts::{Account, Ledger, is_key};
use extras::ring;
use platform::native::MainThreadMarker;
use platform::native::{Change, Input, PageRow, PageSection, Timer};
use serde_json::Value;
use std::cell::Cell;
use std::time::Duration;
use ui::Lang;

const EVERY: Duration = Duration::from_secs(5 * 60);

#[derive(Clone)]
pub(super) enum QuotaRow {
    /// Shows this provider beside the pet, or not.
    Provider(String),
    On(Account),
    Key(Account),
    /// Kimi's *Refresh*, or DeepSeek's refused key tried again.
    Ask(Account),
}

/// How the last question went.
#[derive(Clone, Copy, Default, PartialEq)]
enum State {
    #[default]
    Ready,
    Asking,
    /// Answered, at this time.
    Fresh(f64),
    Failed(&'static str),
}

#[derive(Default)]
struct Line {
    state: Cell<State>,
    /// Which question is the last one: the answers to the others no longer count.
    question: Cell<u64>,
}

pub(super) struct Accounts {
    lines: [Line; 2],
    timer: Timer,
    /// DeepSeek is being asked every 5 minutes.
    polling: Cell<bool>,
}

impl Accounts {
    pub(super) fn new(mtm: MainThreadMarker, on_balance: impl Fn() + 'static) -> Self {
        Self {
            lines: Default::default(),
            timer: Timer::new(mtm, on_balance),
            polling: Cell::default(),
        }
    }

    fn line(&self, account: Account) -> &Line {
        &self.lines[account as usize]
    }

    /// No answer under way counts any more.
    fn drop_question(&self, account: Account, state: State) -> u64 {
        let line = self.line(account);
        line.question.set(line.question.get() + 1);
        line.state.set(state);
        line.question.get()
    }
}

fn secret(account: Account) -> &'static str {
    match account {
        Account::Kimi => KIMI_KEY,
        Account::DeepSeek => DEEPSEEK_KEY,
    }
}

/// `14:05`, here.
fn clock(at_ms: f64) -> String {
    let local = extras::recap_time::local(at_ms as i64, &SystemZone);
    format!("{:02}:{:02}", local.hour, local.minute)
}

/// Why it is off, or how the last question went.
fn said(
    lang: Lang,
    account: Account,
    has_key: bool,
    on: bool,
    follows: bool,
    state: State,
) -> String {
    let kimi = account == Account::Kimi;
    let pick = |kimi_word: &'static str, deepseek_word: &'static str| {
        say(lang, if kimi { kimi_word } else { deepseek_word })
    };
    match state {
        // A key being tried is not saved yet.
        State::Asking => pick(
            "kimiQuotaStatusRefreshing",
            "deepseekBalanceStatusRefreshing",
        ),
        State::Failed(why) if kimi => {
            let word = match why {
                "usage-credential-rejected" => "ownKimiRejected",
                "membership-unavailable" => "ownKimiMembership",
                "forbidden" | "access-terminated" => "ownKimiForbidden",
                "rate-limited" => "ownKimiLimited",
                "timeout" => "ownKimiTimeout",
                "network-error" => "ownKimiNetwork",
                "server-error" => "ownKimiServer",
                _ => "ownKimiOther",
            };
            say(lang, "kimiQuotaStatusError").replace("{reason}", &say(lang, word))
        }
        _ if !has_key => pick(
            "kimiQuotaStatusUnconfigured",
            "deepseekBalanceStatusUnconfigured",
        ),
        _ if !on => pick(
            "kimiQuotaStatusConfiguredDisabled",
            "deepseekBalanceStatusConfiguredDisabled",
        ),
        _ if !follows => pick(
            "kimiQuotaStatusAgentDisabled",
            "deepseekBalanceStatusAgentDisabled",
        ),
        State::Fresh(at) => {
            pick("kimiQuotaStatusFresh", "deepseekBalanceStatusFresh").replace("{time}", &clock(at))
        }
        State::Ready => pick("kimiQuotaStatusReady", "deepseekBalanceStatusReady"),
        State::Failed(why) => say(
            lang,
            match why {
                "credential-rejected" => "deepseekBalanceStatusRejected",
                "payment-required" => "deepseekBalanceStatusPaymentRequired",
                "rate-limited" => "deepseekBalanceStatusRateLimited",
                "timeout" => "deepseekBalanceStatusTimeout",
                "network-error" => "deepseekBalanceStatusNetworkError",
                "server-error" => "deepseekBalanceStatusServerError",
                "malformed-response" => "deepseekBalanceStatusMalformedResponse",
                _ => "deepseekBalanceStatusHttpError",
            },
        ),
    }
}

impl App {
    fn ledger(&self) -> Ledger {
        Ledger(self.places.own().join("deepseek-balance.json"))
    }

    /// What the ring may show, as the list of *Sessions* has it, and what was chosen.
    fn ring_providers(&self) -> (Vec<Value>, Value) {
        let settings = self.settings.borrow();
        let shown = settings.get("quotaRingShownProviders").clone();
        if let Some(sources) = quota_sources(settings.flag("quotaMergeSources")) {
            self.quota.replace(sources);
        }
        let hidden = settings.get("quotaRingHiddenProviders");
        let list = ring::providers(&self.quota.borrow(), Some(hidden), Some(&shown));
        (list, shown)
    }

    pub(super) fn quota_sections(&self, lang: Lang, targets: &mut Vec<Target>) -> Vec<PageSection> {
        let mut sections = Vec::new();
        let (list, shown) = self.ring_providers();
        // With one there is nothing to choose.
        if list.len() > 1 {
            let blocked = |entry: &Value| ring::is_blocked(&list, Some(&shown), entry);
            let mut rows = vec![PageRow {
                id: targets.len(),
                label: say(lang, "rowQuotaRingProviders"),
                description: String::new(),
                input: Input::Note(say(
                    lang,
                    if list.iter().any(blocked) {
                        "quotaRingProvidersLimit"
                    } else {
                        "rowQuotaRingProvidersDesc"
                    },
                )),
                enabled: true,
            }];
            targets.push(Target::Nothing);
            for entry in &list {
                let text = |key: &str| entry[key].as_str().unwrap_or_default().to_owned();
                rows.push(PageRow {
                    id: targets.len(),
                    label: text("label"),
                    description: if entry["coinCount"] == 0 {
                        say(lang, "quotaRingProviderNoData")
                    } else {
                        String::new()
                    },
                    input: Input::Switch(ring::is_chosen(entry)),
                    enabled: !blocked(entry),
                });
                targets.push(Target::Quota(QuotaRow::Provider(text("key"))));
            }
            sections.push(PageSection {
                title: String::new(),
                rows,
            });
        }
        sections.extend(Account::ALL.map(|account| self.account_section(lang, account, targets)));
        sections
    }

    fn account_section(
        &self,
        lang: Lang,
        account: Account,
        targets: &mut Vec<Target>,
    ) -> PageSection {
        let kimi = account == Account::Kimi;
        let has_key = self.channels.has_secret(secret(account));
        let on = self.settings.borrow().flag(account.key());
        let follows = tools::is_followed(account.agent());
        let state = self.accounts.line(account).state.get();
        let mut rows = Vec::new();
        let mut row = |label: &str, description: &str, input: Input, enabled, target| {
            rows.push(PageRow {
                id: targets.len(),
                label: say(lang, label),
                description: say(lang, description),
                input,
                enabled,
            });
            targets.push(target);
        };
        let [title, why, security, placeholder] = if kimi {
            [
                "kimiQuotaTitle",
                "kimiQuotaDesc",
                "kimiQuotaSecurityWarning",
                "kimiQuotaApiKeyPlaceholder",
            ]
        } else {
            [
                "deepseekBalanceTitle",
                "deepseekBalanceDesc",
                "deepseekBalanceSecurity",
                "deepseekBalanceKeyPlaceholder",
            ]
        };
        let target = |row| Target::Quota(row);
        row(
            title,
            why,
            Input::Switch(on),
            has_key || on,
            target(QuotaRow::On(account)),
        );
        row(
            "ownAccountKey",
            security,
            Input::Secret {
                placeholder: say(
                    lang,
                    if has_key {
                        "ownSecretSaved"
                    } else {
                        placeholder
                    },
                ),
                remove: has_key.then(|| say(lang, "ownRemove")),
            },
            true,
            target(QuotaRow::Key(account)),
        );
        row(
            "ownAccountState",
            "",
            Input::Note(said(lang, account, has_key, on, follows, state)),
            true,
            Target::Nothing,
        );
        let ready = has_key && on && follows && state != State::Asking;
        if kimi {
            row(
                "kimiQuotaRefresh",
                "kimiQuotaManualOnly",
                Input::Button(say(lang, "kimiQuotaRefresh")),
                ready,
                target(QuotaRow::Ask(account)),
            );
        } else if state == State::Failed("credential-rejected") {
            row(
                "deepseekBalanceReconnect",
                "",
                Input::Button(say(lang, "deepseekBalanceReconnect")),
                ready,
                target(QuotaRow::Ask(account)),
            );
        }
        PageSection {
            title: if kimi { "Kimi Code" } else { "DeepSeek" }.into(),
            rows,
        }
    }

    pub(super) fn quota_row_changed(&self, row: QuotaRow, change: Change) {
        match (row, change) {
            (QuotaRow::Provider(key), Change::Flag(on)) => {
                let (list, shown) = self.ring_providers();
                if let Some(chosen) = ring::choose(&list, Some(&shown), &key, on) {
                    self.save_setting("quotaRingShownProviders", chosen.into());
                }
            }
            (QuotaRow::On(account), Change::Flag(on)) => {
                if on && !self.channels.has_secret(secret(account)) {
                    let title = say(self.lang(), "ownAccountKey");
                    let why = say(self.lang(), "kimiQuotaKeyRequired");
                    return show_alert(self.mtm, &title, &why);
                }
                if on && account == Account::DeepSeek {
                    self.ledger().retry();
                }
                self.accounts.drop_question(account, State::Ready);
                self.save_setting(account.key(), on.into());
                if on && account == Account::Kimi && tools::is_followed(account.agent()) {
                    self.ask_account(account, None);
                }
            }
            (QuotaRow::Key(account), Change::Text(key)) => self.change_key(account, key.trim()),
            (QuotaRow::Ask(account), Change::Press) => {
                if account == Account::DeepSeek {
                    self.ledger().retry();
                    self.accounts.polling.set(false);
                    self.accounts_changed();
                } else {
                    self.ask_account(account, None);
                }
            }
            _ => {}
        }
    }

    /// Kimi's limits can be asked for from the Dashboard; whether they are being asked now.
    pub(super) fn kimi_can_ask(&self) -> Option<bool> {
        let ready = self.settings.borrow().flag(Account::Kimi.key())
            && tools::is_followed(Account::Kimi.agent())
            && self.channels.has_secret(KIMI_KEY);
        ready.then(|| self.accounts.line(Account::Kimi).state.get() == State::Asking)
    }

    pub(super) fn ask_kimi(&self) {
        self.ask_account(Account::Kimi, None);
    }

    fn change_key(&self, account: Account, key: &str) {
        if key.is_empty() {
            // Off before the key goes: nothing is asked in between.
            self.accounts.drop_question(account, State::Ready);
            self.save_setting(account.key(), false.into());
            if self.save_key(account, "") && account == Account::DeepSeek {
                self.ledger().forget();
            }
            return;
        }
        if !is_key(key) {
            let title = say(self.lang(), "ownAccountKey");
            return show_alert(self.mtm, &title, &say(self.lang(), "ownKeyRefused"));
        }
        if account == Account::Kimi {
            // It takes the place of the one saved only once Kimi accepts it.
            return self.ask_account(account, Some(key.to_owned()));
        }
        self.accounts.drop_question(account, State::Ready);
        clear_quota(account.provider());
        if self.save_key(account, key) {
            self.ledger().forget();
            self.accounts.polling.set(false);
            self.save_setting(account.key(), true.into());
        }
    }

    fn save_key(&self, account: Account, key: &str) -> bool {
        let saved = (self.channels).save_secret(secret(account), key, &Value::Null);
        if !saved {
            show_alert(
                self.mtm,
                &say(self.lang(), "ownNotSaved"),
                ::channels::secrets::STORE,
            );
        }
        saved
    }

    /// A switch, a key or a followed tool changed: DeepSeek is asked from now
    /// on, or no more, and what is off shows nothing.
    pub(super) fn accounts_changed(&self) {
        let wants = |account: Account| {
            self.settings.borrow().flag(account.key()) && tools::is_followed(account.agent())
        };
        for account in Account::ALL {
            if !wants(account) {
                self.accounts.drop_question(account, State::Ready);
                clear_quota(account.provider());
            }
        }
        if !wants(Account::DeepSeek) {
            self.accounts.polling.set(false);
            self.accounts.timer.set(None);
        } else if !self.accounts.polling.replace(true) {
            self.check_balance();
        }
        self.update_hud();
    }

    /// DeepSeek's turn, and the next one.
    pub(super) fn check_balance(&self) {
        let account = Account::DeepSeek;
        self.accounts.timer.set(None);
        if self.ledger().is_rejected() {
            (self.accounts).drop_question(account, State::Failed("credential-rejected"));
            return self.refresh_settings();
        }
        self.accounts.timer.set(Some(EVERY));
        self.ask_account(account, None);
    }

    /// Asks with the key saved, or with a new one that is saved if it is accepted.
    fn ask_account(&self, account: Account, new_key: Option<String>) {
        let Some(key) = (new_key.clone()).or_else(|| self.channels.secret(secret(account))) else {
            self.accounts.drop_question(account, State::Ready);
            return;
        };
        let question = self.accounts.drop_question(account, State::Asking);
        self.refresh_settings();
        let remote = self.remote();
        std::thread::spawn(move || {
            let answer = fetch(account, &key);
            with_app(remote, move |app| {
                if app.accounts.line(account).question.get() == question {
                    app.account_answered(account, answer, new_key);
                    app.update_hud();
                    app.refresh_settings();
                }
            });
        });
    }

    fn account_answered(
        &self,
        account: Account,
        answer: Result<Answer, &'static str>,
        new_key: Option<String>,
    ) {
        let set = |state| self.accounts.line(account).state.set(state);
        let answer = match answer {
            Ok(answer) => answer,
            Err(why) => {
                if why == "credential-rejected" {
                    self.ledger().reject();
                    self.accounts.timer.set(None);
                }
                return set(State::Failed(why));
            }
        };
        if let Some(key) = new_key {
            // Nothing of the last account stays under the new key.
            clear_quota(account.provider());
            if !self.save_key(account, &key) {
                return set(State::Ready);
            }
            self.save_setting(account.key(), true.into());
            if !tools::is_followed(account.agent()) {
                return;
            }
        }
        let now = now_ms();
        let quota = match answer {
            Answer::Quota(quota) => Some(quota),
            Answer::Balance(balance) => self.ledger().quota(&balance, now),
        };
        let shown = quota.is_some_and(|quota| account_quota(&quota));
        set(if shown {
            State::Fresh(now)
        } else {
            State::Failed("http-error")
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_state_says_what_stops_it_first() {
        let say = |account, has_key, on, follows, state| {
            said(Lang::English, account, has_key, on, follows, state)
        };
        let ready = State::Ready;
        assert_eq!(
            say(Account::Kimi, false, false, true, ready),
            "Not connected."
        );
        assert!(say(Account::DeepSeek, true, false, true, ready).starts_with("Disconnected"));
        assert!(say(Account::DeepSeek, true, true, false, ready).contains("DeepSeek Harness"));
        assert!(say(Account::Kimi, true, true, true, State::Fresh(0.0)).contains(':'));
        // A new key that was refused is told even though none is saved.
        let refused = State::Failed("usage-credential-rejected");
        assert_eq!(
            say(Account::Kimi, false, false, true, refused),
            "Kimi quota: the key was refused"
        );
    }

    #[test]
    fn every_word_is_there_in_both_languages() {
        for word in ui::ACCOUNT_WORDS {
            for lang in [Lang::English, Lang::Portuguese] {
                assert!(ui::text(lang, word).is_some(), "{word}");
            }
        }
    }
}
