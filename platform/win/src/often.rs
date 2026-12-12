//! The programs started most often through Bevel95's Start menu and Quick Search (brief 112), for
//! Windows XP's Start menu: `often.txt` in Bevel95's data folder, read and written whole through
//! `state_file` (never replaced unread). It keeps only programs' names and their shortcuts; nothing
//! of it is ever logged. It starts empty.

use bevel_core::xp_start::{often_counted, often_removed, often_top};

use crate::log::data_dir;

fn path() -> std::path::PathBuf {
    data_dir().join("often.txt")
}

/// Program `target` (shown as `name`) was started once more. Counted only under XP's and 7's bar
/// styles: a classic look writes no new file and behaves as before.
pub fn count(name: &str, target: &str) {
    // Programs only, never a document or folder (the review of brief 112, finding 7).
    if name.is_empty() || !bevel_core::xp_start::often_counts(target) || !crate::bar::with_app(|app| app.xp()).unwrap_or(false) {
        return;
    }
    change(|text| often_counted(text, name, target));
}

fn change(update: impl FnOnce(&str) -> String) -> bool {
    match bevel_winkit::state_file::change(&path(), "", update) {
        // The rows of the next Start menu may have changed: their large pictures are asked for
        // now, in the background (brief 125).
        Ok(()) => {
            crate::bar::ask_start_pictures_now();
            true
        }
        Err(e) => {
            if !bevel_winkit::state_file::already_logged(&e) {
                crate::log::log("often.txt could not be saved");
            }
            false
        }
    }
}

/// Forgets this program from the Start menu's own usage history.
pub fn remove(target: &str) -> bool {
    change(|text| often_removed(text, target))
}

/// Forgets all programs in the Start menu's own usage history.
pub fn clear() -> bool {
    change(|_| String::new())
}

/// The `n` programs started most often (name, target).
pub fn top(n: usize) -> Vec<(String, String)> {
    often_top(&bevel_winkit::state_file::read(&path()).text().unwrap_or_default(), n)
}
