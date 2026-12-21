//! Saved files (settings, profile, presets, maps).
//!
//! On computers and phones these are ordinary files. In the browser version
//! there is no file system, so the same paths are kept in the browser's
//! local storage instead (one entry per file, keyed by its path).

use std::io;
use std::path::{Path, PathBuf};

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use super::*;

    pub fn read_to_string(p: &Path) -> io::Result<String> {
        std::fs::read_to_string(p)
    }
    pub fn write(p: &Path, text: &str) -> io::Result<()> {
        std::fs::write(p, text)
    }
    pub fn rename(from: &Path, to: &Path) -> io::Result<()> {
        std::fs::rename(from, to)
    }
    pub fn copy(from: &Path, to: &Path) -> io::Result<()> {
        std::fs::copy(from, to).map(|_| ())
    }
    pub fn remove_file(p: &Path) -> io::Result<()> {
        std::fs::remove_file(p)
    }
    pub fn create_dir_all(p: &Path) -> io::Result<()> {
        std::fs::create_dir_all(p)
    }
    pub fn is_file(p: &Path) -> bool {
        p.is_file()
    }
    pub fn list_dir(p: &Path) -> io::Result<Vec<PathBuf>> {
        Ok(std::fs::read_dir(p)?.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_file()).collect())
    }
}

#[cfg(target_arch = "wasm32")]
mod imp {
    use super::*;

    const PREFIX: &str = "hallways:";

    fn storage() -> io::Result<web_sys::Storage> {
        web_sys::window()
            .and_then(|w| w.local_storage().ok().flatten())
            .ok_or_else(|| io::Error::new(io::ErrorKind::Unsupported, "this browser doesn't let the game save (private browsing?)"))
    }
    fn key(p: &Path) -> String {
        format!("{PREFIX}{}", p.to_string_lossy().replace('\\', "/"))
    }
    fn js_err(_: wasm_bindgen::JsValue) -> io::Error {
        io::Error::other("the browser's storage is full")
    }

    pub fn read_to_string(p: &Path) -> io::Result<String> {
        storage()?.get_item(&key(p)).ok().flatten().ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
    }
    pub fn write(p: &Path, text: &str) -> io::Result<()> {
        storage()?.set_item(&key(p), text).map_err(js_err)
    }
    pub fn rename(from: &Path, to: &Path) -> io::Result<()> {
        let text = read_to_string(from)?;
        write(to, &text)?;
        remove_file(from)
    }
    pub fn copy(from: &Path, to: &Path) -> io::Result<()> {
        let text = read_to_string(from)?;
        write(to, &text)
    }
    pub fn remove_file(p: &Path) -> io::Result<()> {
        storage()?.remove_item(&key(p)).map_err(js_err)
    }
    pub fn create_dir_all(_: &Path) -> io::Result<()> {
        Ok(())
    }
    pub fn is_file(p: &Path) -> bool {
        read_to_string(p).is_ok()
    }
    pub fn list_dir(p: &Path) -> io::Result<Vec<PathBuf>> {
        let s = storage()?;
        let dir = format!("{}/", key(p).trim_end_matches('/'));
        let mut out = Vec::new();
        for i in 0..s.length().unwrap_or(0) {
            if let Ok(Some(k)) = s.key(i)
                && let Some(name) = k.strip_prefix(&dir)
                && !name.is_empty()
                && !name.contains('/')
            {
                out.push(p.join(name));
            }
        }
        Ok(out)
    }
}

pub use imp::*;

/// Writes through a temporary file then renames it, so a crash mid-write
/// can't leave a half-written save.
pub fn write_safely(path: &Path, text: &str) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        let _ = create_dir_all(dir);
    }
    let tmp = path.with_extension(format!("{}.tmp", path.extension().and_then(|e| e.to_str()).unwrap_or("")));
    write(&tmp, text)?;
    rename(&tmp, path)
}

/// Seconds since 1970 (the browser has no system clock for `SystemTime`).
pub fn unix_secs() -> u64 {
    unix_nanos() / 1_000_000_000
}

/// Nanoseconds since 1970 (millisecond precision in the browser).
pub fn unix_nanos() -> u64 {
    #[cfg(target_arch = "wasm32")]
    {
        (js_sys::Date::now() * 1_000_000.0) as u64
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7)
    }
}

/// The web page's address query, e.g. `lowend=1&graphics=low` (empty elsewhere).
pub fn page_query() -> String {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window().and_then(|w| w.location().search().ok()).unwrap_or_default().trim_start_matches('?').to_string()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        String::new()
    }
}

/// True if the page address has `name` (`?name`, `?name=1`, `?name=yes`; not `=0`).
pub fn page_flag(name: &str) -> bool {
    page_query().split('&').any(|kv| {
        let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
        k.eq_ignore_ascii_case(name) && v != "0" && !v.eq_ignore_ascii_case("false")
    })
}

/// The value of `name` in the page address (`?graphics=low` → `low`).
pub fn page_value(name: &str) -> Option<String> {
    page_query().split('&').find_map(|kv| {
        let (k, v) = kv.split_once('=')?;
        k.eq_ignore_ascii_case(name).then(|| v.to_string())
    })
}

/// A phone or tablet: the Android/iPhone apps, or the browser version opened
/// on a touch screen (`?touch=1` / `?touch=0` in the page address forces it).
pub fn touch_device() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(v) = page_value("touch") {
            return v != "0";
        }
        let Some(nav) = web_sys::window().map(|w| w.navigator()) else { return false };
        let ua = nav.user_agent().unwrap_or_default();
        let mobile = ["Android", "iPhone", "iPad", "iPod", "Mobile"].iter().any(|m| ua.contains(m));
        // iPads say they're Macs; they're the Macs with a touch screen
        nav.max_touch_points() > 0 && (mobile || ua.contains("Macintosh"))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        cfg!(any(target_os = "android", target_os = "ios"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_write_round_trips() {
        let dir = std::env::temp_dir().join(format!("hallways-disk-{}", std::process::id()));
        let path = dir.join("x.ron");
        write_safely(&path, "hello").unwrap();
        assert_eq!(read_to_string(&path).unwrap(), "hello");
        assert!(list_dir(&dir).unwrap().contains(&path));
        assert!(!is_file(&path.with_extension("ron.tmp")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
