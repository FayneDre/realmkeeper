//! Player preferences of the launcher itself (not of a realm), in
//! `<app dir>/preferences.json` (ADR 0018). A missing or unreadable file
//! gives the defaults: preferences never block the launcher.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const FILE: &str = "preferences.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Preferences {
    /// Back up the player data once a day, when the servers stop.
    pub daily_backup: bool,
    /// Hide the launcher in the notification area while the game runs.
    pub hide_while_playing: bool,
    /// Leave the servers running when the game closes (a LAN realm always
    /// does: other players may still be on it).
    pub keep_servers_running: bool,
    /// Linux: the Proton that starts the game (its folder name, as
    /// `rk_client::protons` lists it); `None`: the newest installed. A
    /// choice no longer installed falls back to the newest.
    pub proton: Option<String>,
    /// Play with a controller (ADR 0036): the client's controller add-ons
    /// are installed and its mapper starts the game.
    pub controller: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            daily_backup: true,
            hide_while_playing: true,
            keep_servers_running: false,
            proton: None,
            controller: false,
        }
    }
}

fn path(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

pub fn load(dir: &Path) -> Preferences {
    std::fs::read(path(dir))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub fn save(dir: &Path, preferences: &Preferences) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let file = path(dir);
    let tmp = file.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(preferences)?)?;
    std::fs::rename(&tmp, &file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_then_saved_values() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load(dir.path()), Preferences::default());
        std::fs::write(dir.path().join(FILE), r#"{"dailyBackup": false}"#).unwrap();
        let read = load(dir.path());
        assert!(!read.daily_backup);
        assert!(read.hide_while_playing, "a missing key keeps its default");
        let changed = Preferences {
            daily_backup: true,
            hide_while_playing: false,
            keep_servers_running: true,
            proton: Some("GE-Proton10-25".into()),
            controller: true,
        };
        save(dir.path(), &changed).unwrap();
        assert_eq!(load(dir.path()), changed);
        std::fs::write(dir.path().join(FILE), "not json").unwrap();
        assert_eq!(load(dir.path()), Preferences::default());
    }
}
