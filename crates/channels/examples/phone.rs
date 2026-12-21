//! Runs the phone server alone with a made-up session, for trying the page in a browser:
//! `cargo run -p channels --example phone -- <folder for mobile-devices.json>`.

use channels::Lang;
use channels::phone::server::{Options, request_id};
use channels::phone::{Phone, Preview, Shown};
use std::time::Duration;

fn main() {
    let folder = std::env::args()
        .nth(1)
        .expect("a folder for mobile-devices.json");
    let mut options = Options::new(
        std::path::Path::new(&folder).join("mobile-devices.json"),
        Lang::Portuguese,
    );
    options.port = 23434;
    let phone = Phone::start(options).expect("a free port");
    let info = phone.info();
    println!(
        "http://127.0.0.1:{}/mobile/?pair={}",
        phone.port(),
        info.pair_code.replace('-', "")
    );
    phone.set_permissions_shown(true);
    phone.permission_shown(Shown {
        request_id: request_id(),
        agent_id: "claude-code".into(),
        tool_name: "Bash".into(),
        summary: "Run the project tests".into(),
        folder: "clawd-native".into(),
        presented_at: channels::phone::store::now_ms(),
    });
    let states = ["working", "thinking", "attention", "idle"];
    for tick in 0.. {
        let state = states[tick % states.len()];
        phone.sessions(&[Preview {
            session_id: "demo".into(),
            agent_id: "claude-code".into(),
            title: "Fix auth bug".into(),
            basename: "project".into(),
            state: state.into(),
            updated_at: channels::phone::store::now_ms(),
            recent: Vec::new(),
        }]);
        std::thread::sleep(Duration::from_secs(5));
    }
}
