//! 🌐 The browser version: tells the web page (web/index.html) when the game
//! has started and when it has crashed, so the page can hide its loading
//! screen or show what went wrong, and sends YusufzaiTube's leaderboard scores.

use bevy::prelude::*;

fn send(name: &str, detail: &str) {
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else { return };
    let init = web_sys::CustomEventInit::new();
    init.set_detail(&wasm_bindgen::JsValue::from_str(detail));
    if let Ok(ev) = web_sys::CustomEvent::new_with_event_init_dict(name, &init) {
        let _ = doc.dispatch_event(&ev);
    }
}

/// Saves `text` as a file in the player's Downloads (a map they export).
pub fn download(name: &str, text: &str) {
    send("hallways-download", &format!("{name}\n{text}"));
}

/// Opens the page's file picker for a map; the page saves the chosen file
/// with the player's maps (see web/index.html).
pub fn pick_map_file() {
    send("hallways-pick-map", "");
}

/// The game crashed: the page shows the message and a "reload" button.
pub fn crashed(message: &str) {
    send("hallways-crash", message);
}

/// The first frame was drawn: the page hides its loading screen.
fn ready(mut frames: Local<u32>) {
    *frames += 1;
    if *frames == 3 {
        send("hallways-ready", env!("CARGO_PKG_VERSION"));
    }
}

/// 🏆 YusufzaiTube's leaderboards: the farthest door reached, the times the game was beaten, and
/// the Lumens banked now. The page passes each one on to the site (when the game is played
/// there); a value is sent when it changes, at most every 2 seconds. A new player's zeros aren't
/// sent (Lumens are, once they've had some: spending them all counts).
#[derive(Default)]
struct Sent {
    far: Option<u32>,
    wins: Option<u32>,
    lumens: Option<u32>,
    at: f64,
}

fn scores(profile: Res<crate::profile::Profile>, mut sent: Local<Sent>, time: Res<Time<Real>>) {
    let sent = &mut *sent;
    let now = time.elapsed_secs_f64();
    if sent.at > 0.0 && now - sent.at < 2.0 {
        return;
    }
    let wanted = [
        ("far", profile.best_room, &mut sent.far),
        ("wins", profile.wins, &mut sent.wins),
        ("lumens", profile.lumens, &mut sent.lumens),
    ];
    let mut any = false;
    for (board, value, last) in wanted {
        if *last == Some(value) || (last.is_none() && value == 0) {
            continue;
        }
        *last = Some(value);
        send("hallways-score", &format!("{board} {value}"));
        any = true;
    }
    if any {
        sent.at = now.max(0.001);
    }
}

pub struct WebPlugin;

impl Plugin for WebPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (ready, scores));
    }
}
