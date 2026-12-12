//! Removals from Bevel95's view of Windows' recent documents. A later write to a
//! shortcut makes that document eligible again. The shortcuts themselves stay in Windows.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

use bevel_winkit::state_file;
use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::System::SystemInformation::GetSystemTimeAsFileTime;

pub const FILE: &str = "recent-documents.txt";

#[derive(Default)]
pub struct History {
    cleared: u64,
    dismissed: BTreeMap<String, u64>,
}

impl History {
    pub(super) fn parse(text: &str) -> Self {
        let mut history = Self::default();
        for line in text.lines() {
            let Some((stamp, key)) = line.split_once('\t') else { continue };
            let Ok(stamp) = stamp.parse::<u64>() else { continue };
            if key.is_empty() {
                history.cleared = history.cleared.max(stamp);
            } else {
                history.dismiss_key(key.to_ascii_lowercase(), stamp);
            }
        }
        history
    }

    fn encode(&self) -> String {
        use std::fmt::Write as _;
        let mut text = format!("{}\t\n", self.cleared);
        for (key, stamp) in &self.dismissed {
            if *stamp > self.cleared {
                let _ = writeln!(text, "{stamp}\t{key}");
            }
        }
        text
    }

    fn dismiss_key(&mut self, key: String, stamp: u64) {
        let previous = self.dismissed.entry(key).or_default();
        *previous = (*previous).max(stamp);
    }

    pub fn after_clear(&self, modified: u64) -> bool {
        self.cleared == 0 || modified > self.cleared
    }

    pub fn shows(&self, path: &Path, modified: u64) -> bool {
        self.after_clear(modified)
            && (self.dismissed.is_empty()
                || self.dismissed.get(&path.to_string_lossy().to_ascii_lowercase()).is_none_or(|stamp| modified > *stamp))
    }
}

fn path() -> PathBuf {
    crate::log::data_dir().join(FILE)
}

pub fn read() -> History {
    state_file::read(&path()).text().map(|text| History::parse(&text)).unwrap_or_default()
}

/// Remove an item previously returned by the Start menu's Documents list.
pub fn dismiss(target: &str) -> io::Result<()> {
    let stamp = match fs::metadata(target) {
        Ok(meta) => meta.last_write_time(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    if target.contains(['\r', '\n']) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid recent document path"));
    }
    state_file::change(&path(), "", |text| {
        let mut history = History::parse(text);
        history.dismiss_key(target.to_ascii_lowercase(), stamp);
        history.encode()
    })
}

/// Clear the whole Bevel95 list, including the entries below its display limit.
pub fn clear() -> io::Result<()> {
    let mut now = FILETIME::default();
    // SAFETY: GetSystemTimeAsFileTime writes into one correctly sized FILETIME.
    unsafe { GetSystemTimeAsFileTime(&mut now) };
    let cleared = u64::from(now.dwHighDateTime) << 32 | u64::from(now.dwLowDateTime);
    state_file::change(&path(), "", |_| History { cleared, dismissed: BTreeMap::new() }.encode())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dismissing_a_shortcut_preserves_others_and_allows_a_new_open() {
        let history = History::parse("0\t\n10\tC:\\Recent\\Paper.lnk\n");
        assert!(!history.shows(Path::new("c:\\recent\\paper.lnk"), 10));
        assert!(history.shows(Path::new("c:\\recent\\paper.lnk"), 11));
        assert!(history.shows(Path::new("c:\\recent\\Notes.lnk"), 9));
    }

    #[test]
    fn clearing_hides_older_shortcuts_and_does_not_keep_their_names() {
        let history = History::parse("20\t\n10\tC:\\Recent\\Paper.lnk\n");
        assert!(!history.shows(Path::new("c:\\recent\\Notes.lnk"), 20));
        assert!(history.shows(Path::new("c:\\recent\\Notes.lnk"), 21));
        assert_eq!(history.encode(), "20\t\n");
    }
}
