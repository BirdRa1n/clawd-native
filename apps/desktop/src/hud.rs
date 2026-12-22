//! The session HUD under the pet, the attention badge and the quota ring beside it.

use clawd_core::SessionView;
use clawd_core::bubble_stack::{Bounds, Edges};
use clawd_core::hud::{self, Attention, LOOK_EVERY_MS, Options, Placed, Reminders, Reveal, Unread};
use extras::ring::{Coin, Flashes};
use platform::Rect;
use platform::native::MainThreadMarker;
use platform::native::{AttentionBadge, Hud, HudClick, QuotaRing, RingArc, RingCoin};
use serde_json::{Value, json};

/// What the owner clicked.
#[derive(Clone, Debug)]
pub enum Clicked {
    Session(String),
    Pin,
    Badge,
    /// The line that counts the sessions with no row.
    Others,
}

/// What decides whether and where the HUD shows.
pub struct Scene<'a> {
    pub sessions: &'a [SessionView],
    pub now: u64,
    /// The pet is on screen and not in mini mode.
    pub pet_there: bool,
    /// Where the pet stands, its body there, and where it takes clicks now.
    pub pet: Rect,
    pub body: Rect,
    pub clicks: Rect,
    pub work: Rect,
    pub cursor: [f64; 2],
    pub on_top: bool,
    pub enabled: bool,
    pub pinned: bool,
    pub badge: bool,
    /// Codex's temporary chats to leave out.
    pub hide: hud::Temporary,
    pub options: Options,
    /// The owner's text size, 1 for the usual.
    pub scale: f64,
    /// The quota ring's, none when it is off.
    pub coins: Vec<Coin>,
    /// The ring says what is left instead of what is used.
    pub remaining: bool,
}

#[derive(Default)]
pub struct Huds {
    hud: Option<Hud>,
    badge: Option<AttentionBadge>,
    ring: Option<QuotaRing>,
    flashes: Flashes,
    reveal: Reveal,
    unread: Unread,
    reminders: Reminders,
    /// The session of each row on screen.
    rows: Vec<Option<String>>,
    /// The room both take on screen, for the bubbles to keep clear of.
    covers: Vec<Bounds>,
}

/// What follows from an update.
pub struct Next {
    /// The room taken changed: the bubbles must move.
    pub moved: bool,
    /// When to look again, in milliseconds.
    pub look_after: Option<u64>,
}

impl Huds {
    /// The pet was clicked, or the HUD was unpinned.
    pub fn open(&mut self, now: u64) {
        self.reveal.open(now);
    }

    pub fn covers(&self) -> &[Bounds] {
        &self.covers
    }

    pub fn is_visible(&self) -> bool {
        !self.covers.is_empty()
    }

    /// What a click on the HUD means.
    pub fn clicked(&self, click: HudClick) -> Option<Clicked> {
        match click {
            HudClick::Pin => Some(Clicked::Pin),
            HudClick::Row(row) => {
                let session = self.rows.get(row)?.clone();
                Some(session.map_or(Clicked::Others, Clicked::Session))
            }
        }
    }

    /// The owner saw what this session asked for: the badge says it no more.
    pub fn seen(&mut self, session: &str) {
        self.reminders.seen(session);
    }

    pub fn is_unread(&self, session: &str) -> bool {
        self.unread.contains(session)
    }

    pub fn read(&mut self, session: &str) {
        self.unread.read(session);
    }

    pub fn set_on_top(&self, on_top: bool) {
        if let Some(hud) = &self.hud {
            hud.set_on_top(on_top);
        }
        if let Some(badge) = &self.badge {
            badge.set_on_top(on_top);
        }
        if let Some(ring) = &self.ring {
            ring.set_on_top(on_top);
        }
    }

    /// Shows, moves or hides them. A click on the badge or the ring opens the Dashboard. `waiting` gives a session's newest unanswered request.
    pub fn update(
        &mut self,
        mtm: MainThreadMarker,
        scene: &Scene,
        waiting: impl Fn(&str) -> Option<u64>,
        on_hud: impl Fn(HudClick) + 'static,
        on_dashboard: impl Fn() + Clone + 'static,
    ) -> Next {
        let Scene { now, options, .. } = scene;
        let sessions = hud::visible(scene.sessions);
        let sessions =
            hud::without_temporary(sessions, scene.hide, |session| waiting(session).is_some());
        self.unread.update(&sessions, *now);
        if scene.badge {
            self.reminders.update(&sessions, waiting, *now);
        } else {
            self.reminders = Reminders::default();
        }

        let work = bounds(scene.work);
        let rows = hud::rows(&sessions, &self.unread, options, *now);
        let size = [hud::width(options), hud::height(rows.len())];
        let size = hud::scaled(size, scene.scale);
        let place = hud::place(edges(scene.pet), work, size, scene.scale);
        let badge_place = hud::place_badge(edges(scene.body), work);
        let shown = |reminders: &Reminders| reminders.current().filter(|_| scene.pet_there);

        // Each has its own switch; a click on the pet opens both.
        let has_rows = scene.enabled && !rows.is_empty();
        let has_ring = !scene.coins.is_empty();
        let eligible = scene.pet_there && (has_rows || has_ring);
        let mut near = vec![bounds(scene.clicks), place.content];
        near.extend(shown(&self.reminders).map(|_| badge_place.content));
        let mut avoid = Vec::new();
        if has_rows {
            avoid.push(place.content);
        }
        avoid.extend(shown(&self.reminders).map(|_| badge_place.content));
        let ring_place = place_ring(scene, &avoid);
        near.extend(ring_place.map(|it| it.content));
        let is_near = hud::in_hot_zone(scene.cursor, &near);
        let show = (self.reveal).look(eligible, scene.pinned, is_near, *now);

        let mut covers = Vec::new();
        if show && has_rows {
            let hud = self.hud.get_or_insert_with(|| {
                let hud = Hud::new(mtm, on_hud);
                hud.set_on_top(scene.on_top);
                hud
            });
            let tooltip = match (scene.pinned, options.portuguese) {
                (false, false) => "Pin HUD",
                (false, true) => "Fixar o HUD",
                (true, false) => "Unpin HUD",
                (true, true) => "Desafixar o HUD",
            };
            hud.show(&rows, rect(place.content), scene.pinned, tooltip);
            covers.push(place.outer);
            // Only the sessions with a line of their own were seen.
            let seen = rows.iter().filter_map(|row| row.session.as_deref());
            seen.for_each(|id| self.reminders.seen(id));
        } else if let Some(hud) = &self.hud {
            hud.hide();
        }
        self.rows = rows.into_iter().map(|row| row.session).collect();

        match shown(&self.reminders) {
            Some(kind) => {
                let badge = self.badge.get_or_insert_with(|| {
                    let badge = AttentionBadge::new(mtm, on_dashboard.clone());
                    badge.set_on_top(scene.on_top);
                    badge
                });
                let Placed { content, outer } = badge_place;
                badge.show(kind, rect(content), badge_tooltip(kind, options.portuguese));
                covers.push(outer);
            }
            None => {
                if let Some(badge) = &self.badge {
                    badge.hide();
                }
            }
        }

        let mut coins = scene.coins.clone();
        let flash_ends = (self.flashes).look(
            &mut coins,
            show && ring_place.is_some(),
            crate::extras::now_ms(),
        );
        match ring_place.filter(|_| show) {
            Some(place) => {
                let ring = self.ring.get_or_insert_with(|| {
                    let ring = QuotaRing::new(mtm, on_dashboard);
                    ring.set_on_top(scene.on_top);
                    ring
                });
                let (coins, tooltip) = ring_coins(&coins, scene.remaining, options.portuguese);
                ring.show(&coins, rect(place.content), place.left, &tooltip);
                covers.push(place.outer);
            }
            None => {
                if let Some(ring) = &self.ring {
                    ring.hide();
                }
            }
        }

        let moved = self.covers != covers;
        self.covers = covers;
        let look_after = match show {
            true if !scene.pinned => Some(LOOK_EVERY_MS),
            true if has_rows && options.elapsed => Some(1_000),
            // For a window that ends or a report that gets old.
            true if has_ring => Some(30_000),
            _ => None,
        };
        let flash_ends = flash_ends.map(|left| left as u64 + 30);
        let look_after = [look_after, flash_ends].into_iter().flatten().min();
        Next { moved, look_after }
    }
}

#[derive(Clone, Copy)]
struct RingPlace {
    content: Bounds,
    outer: Bounds,
    /// At the pet's left.
    left: bool,
}

fn place_ring(scene: &Scene, avoid: &[Bounds]) -> Option<RingPlace> {
    let sides =
        |it: Bounds| json!({ "x": it.x, "y": it.y, "width": it.width, "height": it.height });
    let pet = edges(scene.pet);
    let place = extras::ring::bounds(&json!({
        "hitRect": { "left": pet.left, "top": pet.top, "right": pet.right, "bottom": pet.bottom },
        "workArea": sides(bounds(scene.work)),
        "coinCount": scene.coins.len(),
        "scale": scene.scale,
        "avoidRects": avoid.iter().map(|it| sides(*it)).collect::<Vec<_>>(),
    }));
    let read = |it: &Value| {
        Some(Bounds {
            x: it["x"].as_f64()?,
            y: it["y"].as_f64()?,
            width: it["width"].as_f64()?,
            height: it["height"].as_f64()?,
        })
    };
    Some(RingPlace {
        content: read(&place["contentBounds"])?,
        outer: read(&place["bounds"])?,
        left: place["side"] == "left",
    })
}

/// The coins as they are drawn, and all their numbers in words.
fn ring_coins(from: &[Coin], remaining: bool, portuguese: bool) -> (Vec<RingCoin>, String) {
    let lang = language(portuguese);
    let word = |key: &'static str| ui::text(lang, key).unwrap_or(key).to_string();
    let mut lines = Vec::new();
    let mut coins = Vec::new();
    for coin in from {
        let headline = &coin.windows[coin.headline];
        let note = if coin.amount.is_some() {
            word("quotaRingBalance")
        } else if headline.reset {
            word("quotaRingReset")
        } else {
            headline.label.clone()
        };
        let host = (coin.host.clone()).unwrap_or_else(|| word("dashboardQuotaSourceLocal"));
        let name = if coin.names_host {
            format!("{} ({host})", coin.label)
        } else {
            coin.label.to_string()
        };
        let foot = if remaining && coin.amount.is_none() {
            Some(word("quotaRingRemainingWord"))
        } else {
            coin.names_host.then_some(host)
        };
        let said: Vec<String> = match &coin.amount {
            Some(amount) => vec![format!("{note} {amount}")],
            None => (coin.windows.iter())
                .map(|it| {
                    let used = if remaining { 100.0 - it.used } else { it.used };
                    let ended = if it.reset {
                        format!(" ({})", word("quotaRingReset"))
                    } else {
                        String::new()
                    };
                    format!("{} {}%{ended}", it.label, used.round())
                })
                .collect(),
        };
        let left = foot
            .as_deref()
            .filter(|_| remaining && coin.amount.is_none());
        let left = left.map_or_else(String::new, |word| format!(" {word}"));
        lines.push(format!("{name}: {}{left}", said.join(" · ")));
        coins.push(RingCoin {
            // Not a logo: those belong to their owners.
            mark: coin
                .label
                .chars()
                .take(if coin.label == "Codex" { 2 } else { 1 })
                .collect(),
            arcs: (coin.windows.iter())
                .map(|it| {
                    let arc = coin.arc(it, remaining);
                    RingArc {
                        bed: arc.bed,
                        dashed: arc.dashed,
                        fill: arc.fill,
                        breathes: coin.is_near(it),
                    }
                })
                .collect(),
            number: coin.number(remaining),
            note,
            foot,
            faded: coin.is_stale(),
        });
    }
    (coins, lines.join("\n"))
}

fn language(portuguese: bool) -> ui::Lang {
    if portuguese {
        ui::Lang::Portuguese
    } else {
        ui::Lang::English
    }
}

fn badge_tooltip(kind: Attention, portuguese: bool) -> &'static str {
    let lang = language(portuguese);
    let key = match kind {
        Attention::Waiting => "sessionHudStatusAttention",
        Attention::Done => "sessionStatusBadgeDoneTooltip",
    };
    ui::text(lang, key).unwrap_or(key)
}

fn edges(Rect { x, y, w, h }: Rect) -> Edges {
    Edges {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}

fn bounds(Rect { x, y, w, h }: Rect) -> Bounds {
    Bounds {
        x,
        y,
        width: w,
        height: h,
    }
}

fn rect(bounds: Bounds) -> Rect {
    Rect {
        x: bounds.x,
        y: bounds.y,
        w: bounds.width,
        h: bounds.height,
    }
}
