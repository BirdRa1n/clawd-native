//! Multiple pets against the original (`tools/record-companions.cjs`).

mod common;

use common::{assert_same, cases, temp};
use extras::companions::{self, Catalog, Facts, Op, Recent, Session};
use serde_json::{Value, json};

/// Pet ids are random: number them by first appearance, on both sides.
fn renumber(value: &Value, ids: &mut Vec<String>) -> Value {
    match value {
        Value::String(s) if s.len() == 8 && s.bytes().all(|b| b.is_ascii_hexdigit()) => {
            if !ids.contains(s) {
                ids.push(s.clone());
            }
            json!(format!("pet{}", ids.iter().position(|i| i == s).unwrap()))
        }
        Value::Array(items) => Value::Array(items.iter().map(|v| renumber(v, ids)).collect()),
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| (k.clone(), renumber(v, ids)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn op(step: &Value, pets: &Value) -> Option<Op> {
    let id = match &step["id"] {
        Value::Number(n) => pets
            .get(n.as_u64().unwrap() as usize)
            .map_or("ffffffff".to_owned(), |p| {
                p["id"].as_str().unwrap().to_owned()
            }),
        Value::String(s) => s.clone(),
        _ => String::new(),
    };
    let s = |k: &str| step[k].as_str().unwrap_or_default().to_owned();
    Some(match step["op"].as_str()? {
        "enable" => Op::Enable(step["enabled"] == true),
        "create" => Op::Create(s("name")),
        "assign" => Op::Assign {
            agent: s("agentId"),
            pet: (id != "primary").then_some(id),
        },
        "delete" => Op::Delete(id),
        "visibility" => Op::Visibility(id, step["visible"] == true),
        "rename" => Op::Rename(id, s("name")),
        "theme" => Op::Theme(id, s("theme")),
        "size" => Op::Size(id, s("size")),
        "position" => {
            let p = &step["position"];
            Op::Position {
                pet: id,
                x: p["x"].as_f64()?,
                y: p["y"].as_f64()?,
                display: p["positionDisplay"].clone(),
            }
        }
        _ => return None,
    })
}

#[test]
fn catalog_stories() {
    for story in cases("companions")["stores"].as_array().unwrap() {
        let name = story["name"].as_str().unwrap();
        let dir = temp("pets");
        for (file, text) in story["files"].as_object().unwrap() {
            let text = text
                .as_str()
                .map_or_else(|| text.to_string(), str::to_owned);
            std::fs::write(dir.join(file), text).unwrap();
        }
        let mut catalog = Catalog::open(&dir);
        let (mut mine, mut theirs) = (Vec::new(), Vec::new());
        for (at, step) in story["steps"].as_array().unwrap().iter().enumerate() {
            let label = format!("{name}, step {at}");
            let want = &step["result"];
            let got = if step["op"]["op"] == "open" {
                json!({ "ok": catalog.snapshot() })
            } else {
                let pets = catalog.snapshot()["pets"].clone();
                let Some(op) = op(&step["op"], &pets) else {
                    assert!(want.get("error").is_some(), "{label}");
                    continue;
                };
                match catalog.update(op) {
                    Ok(data) => json!({ "ok": data }),
                    Err(error) => json!({ "error": error }),
                }
            };
            assert_same(
                &renumber(&got, &mut mine),
                &renumber(want, &mut theirs),
                &label,
            );
        }
        if !story["saved"].is_null() {
            let saved: Value =
                serde_json::from_slice(&std::fs::read(dir.join("companion-pets.json")).unwrap())
                    .unwrap();
            assert_same(
                &renumber(&saved, &mut mine),
                &renumber(&story["saved"], &mut theirs),
                name,
            );
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn the_state_each_pet_shows() {
    let cases = cases("companions");
    let catalog = &cases["catalog"];
    for case in cases["states"].as_array().unwrap() {
        let scene = &case["scene"];
        let sessions: Vec<Session> = (scene["sessions"].as_array().into_iter().flatten())
            .map(|pair| {
                let s = &pair[1];
                Session {
                    agent: s["agentId"].as_str().unwrap().into(),
                    state: s["state"].as_str().unwrap().into(),
                    headless: s["headless"] == true,
                    recent: (s["recentEvents"].as_array().unwrap().iter())
                        .map(|r| Recent {
                            event: r["event"].as_str().map(Into::into),
                            state: r["state"].as_str().map(Into::into),
                            at: r["at"].as_f64(),
                        })
                        .collect(),
                    awaiting_input_since_stop: s["awaitingInputSinceStop"] == true,
                    last_stop_at: s["lastStopAt"].as_f64(),
                }
            })
            .collect();
        let waiting: Vec<String> = (scene["pendingPermissions"].as_array().into_iter().flatten())
            .map(|p| p["agentId"].as_str().unwrap().into())
            .collect();
        let muted = scene["notificationsMuted"] == true;
        let enabled = move |_: &str| !muted;
        let facts = Facts {
            sessions: &sessions,
            waiting_permissions: &waiting,
            quiet: scene["quiet"] == true,
            main_sleeping: scene["mainSleeping"] == true,
            notifications_enabled: &enabled,
        };
        let now = scene["now"].as_f64().unwrap_or(1_750_000_000_000.0);
        let (state, until) =
            companions::project(case["petId"].as_str().unwrap(), catalog, &facts, now);
        let got = json!({ "state": state, "expiresAt": until });
        assert_same(
            &got,
            &case["output"],
            &format!("{} {}", case["name"], case["petId"]),
        );
    }
    for case in cases["displayed"].as_array().unwrap() {
        let got = companions::displayed_on(catalog, case["agentId"].as_str().unwrap());
        assert_eq!(got.as_deref(), case["output"].as_str(), "{case}");
    }
}

#[test]
fn hit_margins() {
    let cases = cases("companions");
    let r = &cases["rect"];
    let rect = [
        r["left"].as_f64().unwrap(),
        r["top"].as_f64().unwrap(),
        r["right"].as_f64().unwrap(),
        r["bottom"].as_f64().unwrap(),
    ];
    for case in cases["hits"].as_array().unwrap() {
        let got = companions::pointer_on_body(
            Some(rect),
            case["x"].as_f64().unwrap(),
            case["y"].as_f64().unwrap(),
            case["inside"] == true,
        );
        assert_eq!(got, case["output"] == true, "{case}");
    }
}
