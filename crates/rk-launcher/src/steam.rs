//! The realm as a non-Steam game (ADR 0032): Game Mode, Steam Input and
//! the overlay on a Steam Deck. The entry starts this launcher with
//! `--play <realm>`; the launcher's own entry (ADR 0033) opens it in Game
//! Mode. `rk_client::steam` edits Steam's file.

use std::path::{Path, PathBuf};

use rk_client::steam::{self, Shortcut};
use serde::Serialize;

use super::*;

/// Images of the shortcut (`tools/steam-artwork.py`), copied out of the
/// launcher so Steam can read them: grid suffix, file name, bytes.
const ARTWORK: &[(&str, &str, &[u8])] = &[
    (
        "p.png",
        "portrait.png",
        include_bytes!("../assets/steam/portrait.png"),
    ),
    (
        ".png",
        "wide.png",
        include_bytes!("../assets/steam/wide.png"),
    ),
    (
        "_hero.png",
        "hero.png",
        include_bytes!("../assets/steam/hero.png"),
    ),
    (
        "_logo.png",
        "logo.png",
        include_bytes!("../assets/steam/logo.png"),
    ),
];
const ICON: &[u8] = include_bytes!("../assets/steam/icon.png");

/// What the Home tab shows about a realm's Steam shortcut.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SteamStatus {
    /// Offered here: Linux with Steam installed (ADR 0032, point 5).
    pub supported: bool,
    /// The Steam library has an entry playing this realm.
    pub added: bool,
}

/// The program a shortcut starts: on Linux the AppImage file itself
/// (`$APPIMAGE`; the running file is inside its temporary mount).
pub fn launcher_program() -> Option<PathBuf> {
    std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .or_else(|| std::env::current_exe().ok())
}

/// Writes the images into `<app dir>/steam` (Steam copies nothing: the
/// shortcut's icon is read from there) and lists them for `rk_client::steam`.
fn artwork_files(dir: &Path) -> Result<(Vec<(&'static str, PathBuf)>, PathBuf)> {
    std::fs::create_dir_all(dir).map_err(|e| io_error(dir.to_path_buf(), e))?;
    let write = |name: &str, bytes: &[u8]| -> Result<PathBuf> {
        let path = dir.join(name);
        if std::fs::read(&path).ok().as_deref() != Some(bytes) {
            std::fs::write(&path, bytes).map_err(|e| io_error(path.clone(), e))?;
        }
        Ok(path)
    };
    let mut files = Vec::new();
    for (suffix, name, bytes) in ARTWORK {
        files.push((*suffix, write(name, bytes)?));
    }
    Ok((files, write("icon.png", ICON)?))
}

fn steam_dir() -> PathBuf {
    app_dir().join("steam")
}

impl Launcher {
    pub fn steam_status(&self, id: &str) -> Result<SteamStatus> {
        self.instance(id)?;
        let supported = cfg!(target_os = "linux") && steam::installed();
        let added = supported && steam::find(Some(id))?.is_some();
        Ok(SteamStatus { supported, added })
    }

    /// Adds the realm to the Steam library as `name` (or updates its entry:
    /// a new name, a moved launcher), with its artwork. Steam must be closed.
    /// `exe` is the launcher program the entry starts (default: this one).
    pub fn add_to_steam(&self, id: &str, name: &str, exe: Option<&Path>) -> Result<()> {
        self.instance(id)?;
        let exe = exe
            .map(Path::to_path_buf)
            .or_else(launcher_program)
            .ok_or_else(|| LauncherError::Invalid("the launcher program cannot be found".into()))?;
        let (artwork, icon) = artwork_files(&steam_dir())?;
        let refs: Vec<(&str, &Path)> = artwork.iter().map(|(s, p)| (*s, p.as_path())).collect();
        steam::add(
            &Shortcut {
                name: name.to_owned(),
                exe,
                realm: Some(id.to_owned()),
                icon: Some(icon),
            },
            &refs,
        )?;
        Ok(())
    }

    /// Removes the realm's entry from the Steam library (Steam closed);
    /// whether there was one.
    pub fn remove_from_steam(&self, id: &str) -> Result<bool> {
        remove_shortcut(Some(id))
    }
}

/// Name of the launcher's own entry in the Steam library.
pub const LAUNCHER_ENTRY: &str = "RealmKeeper";

/// Whether the launcher's own entry can be added here, and is.
pub fn launcher_steam_status() -> Result<SteamStatus> {
    let supported = cfg!(target_os = "linux") && steam::installed();
    let added = supported && steam::find(None)?.is_some();
    Ok(SteamStatus { supported, added })
}

/// Adds the launcher itself to the Steam library (ADR 0033: opened from
/// Game Mode, no launch options), or updates its entry. Steam must be
/// closed. `exe` is the launcher program (default: this one).
pub fn add_launcher_to_steam(exe: Option<&Path>) -> Result<()> {
    let exe = exe
        .map(Path::to_path_buf)
        .or_else(launcher_program)
        .ok_or_else(|| LauncherError::Invalid("the launcher program cannot be found".into()))?;
    let (artwork, icon) = artwork_files(&steam_dir())?;
    let refs: Vec<(&str, &Path)> = artwork.iter().map(|(s, p)| (*s, p.as_path())).collect();
    steam::add(
        &Shortcut {
            name: LAUNCHER_ENTRY.to_owned(),
            exe,
            realm: None,
            icon: Some(icon),
        },
        &refs,
    )?;
    Ok(())
}

/// Removes the launcher's own entry (Steam closed); whether there was one.
pub fn remove_launcher_from_steam() -> Result<bool> {
    remove_shortcut(None)
}

/// Removes the entries playing `id` (`None`: the launcher's own entry) and
/// the launcher's artwork of them.
pub(crate) fn remove_shortcut(id: Option<&str>) -> Result<bool> {
    if !cfg!(target_os = "linux") {
        return Ok(false);
    }
    let (artwork, _) = artwork_files(&steam_dir())?;
    let refs: Vec<(&str, &Path)> = artwork.iter().map(|(s, p)| (*s, p.as_path())).collect();
    Ok(steam::delete(id, &refs)?)
}
