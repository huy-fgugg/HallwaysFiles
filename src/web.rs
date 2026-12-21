//! 🌐 The browser version: tells the web page (web/index.html) when the game
//! has started and when it has crashed, so the page can hide its loading
//! screen or show what went wrong.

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

pub struct WebPlugin;

impl Plugin for WebPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, ready);
    }
}
