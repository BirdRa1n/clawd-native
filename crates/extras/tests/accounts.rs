//! Kimi's quota and DeepSeek's balance, against the original (`tools/record-accounts.cjs`).

mod common;

use common::{assert_same, cases, temp};
use extras::accounts::{self, Account, Ledger};
use serde_json::Value;

#[test]
fn kimi_answers_are_read_as_the_original() {
    let cases = cases("accounts");
    let now = cases["now"].as_f64().unwrap();
    for case in cases["kimiQuotas"].as_array().unwrap() {
        let got = accounts::kimi_quota(&case["input"], now).unwrap_or(Value::Null);
        assert_same(&got, &case["output"], &case["input"].to_string());
    }
}

#[test]
fn a_balance_is_measured_from_the_last_top_up() {
    let cases = cases("accounts");
    for case in cases["balances"].as_array().unwrap() {
        let got = accounts::deepseek_balance(&case["input"]);
        let got = got.map_or(
            Value::Null,
            |(amount, currency)| serde_json::json!({ "amount": amount, "currency": currency }),
        );
        assert_same(&got, &case["output"], &case["input"].to_string());
    }
    let mut record = None;
    let mut key = String::new();
    for case in cases["spending"].as_array().unwrap() {
        // Another key begins again.
        if case["key"] != *key {
            key = case["key"].as_str().unwrap().to_owned();
            record = None;
        }
        let balance = (
            case["amount"].as_f64().unwrap(),
            case["currency"].as_str().unwrap().to_owned(),
        );
        let now = case["now"].as_f64().unwrap();
        let (quota, next) = accounts::balance_quota(&balance, record.as_ref(), now);
        assert_same(&quota, &case["quota"], &case.to_string());
        record = Some(next);
    }
}

#[test]
fn each_answer_has_the_originals_name() {
    for case in cases("accounts")["statuses"].as_array().unwrap() {
        let status = case["status"].as_u64().unwrap() as u16;
        let body = serde_json::from_str(case["body"].as_str().unwrap()).unwrap_or(Value::Null);
        for (account, name) in [(Account::Kimi, "kimi"), (Account::DeepSeek, "deepseek")] {
            let kind = account.answer(status, &body).err().unwrap_or("success");
            assert_eq!(kind, case[name].as_str().unwrap(), "{name} {case}");
        }
    }
}

#[test]
fn a_key_with_spaces_or_lines_is_not_sent() {
    assert!(accounts::is_key("sk-abc"));
    for wrong in ["", " sk", "sk ", "a\nb", "a\0b", "é", &"x".repeat(2049)] {
        assert!(!accounts::is_key(wrong), "{wrong:?}");
    }
}

#[test]
fn the_ledger_belongs_to_one_key() {
    let folder = temp("ledger");
    let ledger = Ledger(folder.join("deepseek-balance.json"));
    let used = |amount: f64| {
        let quota = ledger.quota(&(amount, "USD".into()), 5.0).unwrap();
        quota["deepseekBalance"]["usedPercent"].as_f64()
    };
    assert_eq!(used(10.0), Some(0.0));
    assert_eq!(used(5.0), Some(50.0));
    ledger.reject();
    assert!(ledger.is_rejected());
    ledger.retry();
    assert!(!ledger.is_rejected());
    assert_eq!(
        used(5.0),
        Some(50.0),
        "the same key goes on from where it was"
    );
    ledger.forget();
    ledger.forget();
    assert_eq!(used(5.0), Some(0.0));
    ledger.forget();
    ledger.reject();
    assert!(ledger.is_rejected(), "even without a balance yet");
}
