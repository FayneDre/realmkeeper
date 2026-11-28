//! The realm as a non-Steam game in the player's Steam library (ADR 0032):
//! Game Mode, Steam Input and the overlay on a Steam Deck.
//!
//! The shortcut starts the launcher itself with `--play <realm>` (the
//! servers start, then the game through Proton, and everything stops when
//! the game exits), so it is a native program for Steam: no compatibility
//! tool to set. It is written in `userdata/<user>/config/shortcuts.vdf`
//! only while Steam is closed: a running Steam keeps its own copy and
//! writes it back when it exits.

use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::binvdf::{self, Map, Value};

/// Tag of the launcher's shortcuts in the Steam library (also how a
/// player finds them in a collection).
pub const TAG: &str = "RealmKeeper";

#[derive(Debug, Error)]
pub enum SteamError {
    #[error("Steam is not installed for this user")]
    NotInstalled,
    #[error("no Steam account has signed in on this computer yet")]
    NoUser,
    #[error("Steam is running: close it first (it would overwrite the shortcut)")]
    Running,
    #[error("{path} cannot be read: {source}")]
    Damaged {
        path: PathBuf,
        source: binvdf::VdfError,
    },
    #[error("I/O error on {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
}

fn io(path: &Path) -> impl FnOnce(std::io::Error) -> SteamError + '_ {
    move |source| SteamError::Io {
        path: path.to_path_buf(),
        source,
    }
}

/// What the shortcut starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shortcut {
    /// Name in the Steam library (the realm's name).
    pub name: String,
    /// The launcher program (on Linux the AppImage file itself, `$APPIMAGE`).
    pub exe: PathBuf,
    /// The realm it plays: the shortcut's identity (`--play <realm>`), so a
    /// renamed realm or a moved launcher updates the same entry.
    pub realm: String,
    /// Image shown for it, if any.
    pub icon: Option<PathBuf>,
}

impl Shortcut {
    fn launch_options(&self) -> String {
        format!("--play {}", self.realm)
    }

    fn quoted_exe(&self) -> String {
        format!("\"{}\"", self.exe.display())
    }

    fn start_dir(&self) -> String {
        let dir = self.exe.parent().unwrap_or(Path::new("/"));
        format!("\"{}\"", dir.display())
    }
}

/// Id Steam gives a non-Steam game, from its target and name (as Steam
/// ROM Manager and Steam itself compute it): the CRC-32 of both, top bit
/// set. Artwork files and controller settings are keyed by it.
pub fn shortcut_id(exe: &str, name: &str) -> u32 {
    crc32(format!("{exe}{name}").as_bytes()) | 0x8000_0000
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffff_u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// Adds the shortcut to a `shortcuts.vdf` (`None`: no file yet), or updates
/// the entry already playing that realm (its id kept: Steam keys play time
/// and controller settings by it). Every other entry is left as it was.
/// Returns the new file and the shortcut id.
pub fn upsert(
    file: Option<&[u8]>,
    shortcut: &Shortcut,
) -> Result<(Vec<u8>, u32), binvdf::VdfError> {
    let mut root = binvdf::parse(file.unwrap_or_default())?;
    let mut list = match binvdf::get(&root, "shortcuts") {
        Some(Value::Map(list)) => list.clone(),
        _ => Map::new(),
    };
    let options = shortcut.launch_options();
    let mine = list.iter().position(|(_, entry)| plays(entry, &options));
    let mut entry = match mine {
        Some(index) => match &list[index].1 {
            Value::Map(entry) => entry.clone(),
            _ => unreachable!("plays() matched a map"),
        },
        None => Map::new(),
    };
    let id = match binvdf::get(&entry, "appid") {
        Some(Value::Int(id)) => *id as u32,
        _ => shortcut_id(&shortcut.quoted_exe(), &shortcut.name),
    };
    let icon = shortcut
        .icon
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    let fields = [
        ("appid", Value::Int(id as i32)),
        ("AppName", Value::Str(shortcut.name.clone())),
        ("Exe", Value::Str(shortcut.quoted_exe())),
        ("StartDir", Value::Str(shortcut.start_dir())),
        ("icon", Value::Str(icon)),
        ("ShortcutPath", Value::Str(String::new())),
        ("LaunchOptions", Value::Str(options)),
        ("IsHidden", Value::Int(0)),
        ("AllowDesktopConfig", Value::Int(1)),
        ("AllowOverlay", Value::Int(1)),
        ("OpenVR", Value::Int(0)),
        ("Devkit", Value::Int(0)),
        ("DevkitGameID", Value::Str(String::new())),
        ("DevkitOverrideAppID", Value::Int(0)),
    ];
    for (name, value) in fields {
        // A player's own choices on an existing entry stay (hidden, overlay...).
        let player_choice = mine.is_some()
            && matches!(
                name,
                "IsHidden" | "AllowDesktopConfig" | "AllowOverlay" | "OpenVR"
            );
        if !(player_choice && binvdf::get(&entry, name).is_some()) {
            binvdf::set(&mut entry, name, value);
        }
    }
    if binvdf::get(&entry, "LastPlayTime").is_none() {
        binvdf::set(&mut entry, "LastPlayTime", Value::Int(0));
    }
    let mut tags = match binvdf::get(&entry, "tags") {
        Some(Value::Map(tags)) => tags.clone(),
        _ => Map::new(),
    };
    if !tags.iter().any(|(_, v)| *v == Value::Str(TAG.into())) {
        tags.push((tags.len().to_string(), Value::Str(TAG.into())));
    }
    binvdf::set(&mut entry, "tags", Value::Map(tags));
    match mine {
        Some(index) => list[index].1 = Value::Map(entry),
        None => list.push((list.len().to_string(), Value::Map(entry))),
    }
    binvdf::set(&mut root, "shortcuts", Value::Map(renumbered(list)));
    Ok((binvdf::write(&root), id))
}

/// Removes the entries playing `realm`; `None` when there is none.
pub fn remove(file: &[u8], realm: &str) -> Result<Option<Vec<u8>>, binvdf::VdfError> {
    let mut root = binvdf::parse(file)?;
    let Some(Value::Map(list)) = binvdf::get(&root, "shortcuts") else {
        return Ok(None);
    };
    let options = format!("--play {realm}");
    let kept: Map = list
        .iter()
        .filter(|(_, entry)| !plays(entry, &options))
        .cloned()
        .collect();
    if kept.len() == list.len() {
        return Ok(None);
    }
    binvdf::set(&mut root, "shortcuts", Value::Map(renumbered(kept)));
    Ok(Some(binvdf::write(&root)))
}

fn plays(entry: &Value, options: &str) -> bool {
    let Value::Map(entry) = entry else {
        return false;
    };
    let tagged = matches!(binvdf::get(entry, "tags"), Some(Value::Map(tags))
        if tags.iter().any(|(_, v)| *v == Value::Str(TAG.into())));
    tagged && binvdf::get(entry, "LaunchOptions") == Some(&Value::Str(options.to_owned()))
}

/// Steam names the entries "0", "1", ... in order.
fn renumbered(list: Map) -> Map {
    list.into_iter()
        .enumerate()
        .map(|(index, (_, value))| (index.to_string(), value))
        .collect()
}

/// Account id (the `userdata` folder name) of the Steam user who signed in
/// last, from `config/loginusers.vdf` (64-bit ids, `MostRecent`).
pub fn most_recent_user(loginusers: &str) -> Option<u32> {
    const BASE: u64 = 76_561_197_960_265_728;
    let mut current: Option<u64> = None;
    for line in loginusers.lines() {
        let parts: Vec<&str> = line.split('"').collect();
        // `"7656..."` alone opens a user; `"MostRecent" "1"` marks it.
        if parts.len() == 3 {
            if let Ok(id) = parts[1].parse::<u64>() {
                current = Some(id);
            }
        } else if parts.len() >= 5 && parts[1].eq_ignore_ascii_case("MostRecent") && parts[3] == "1"
        {
            if let Some(id) = current.and_then(|id| id.checked_sub(BASE)) {
                return u32::try_from(id).ok();
            }
        }
    }
    None
}

/// The `shortcuts.vdf` of the Steam user of `root` who signed in last, or
/// of its only user.
pub fn shortcuts_file(root: &Path) -> Result<PathBuf, SteamError> {
    let userdata = root.join("userdata");
    let users: Vec<String> = std::fs::read_dir(&userdata)
        .map_err(|_| SteamError::NoUser)?
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| name != "0" && name.bytes().all(|b| b.is_ascii_digit()))
        .collect();
    let recent = std::fs::read_to_string(root.join("config/loginusers.vdf"))
        .ok()
        .and_then(|text| most_recent_user(&text))
        .map(|id| id.to_string());
    let user = match recent {
        Some(id) if users.contains(&id) => id,
        _ if users.len() == 1 => users[0].clone(),
        _ => return Err(SteamError::NoUser),
    };
    Ok(userdata.join(user).join("config/shortcuts.vdf"))
}

/// Whether the Steam client runs: the pid in `~/.steam/steam.pid` is alive
/// and is Steam's.
pub fn running(home: &Path) -> bool {
    let Ok(pid) = std::fs::read_to_string(home.join(".steam/steam.pid")) else {
        return false;
    };
    let pid = pid.trim();
    !pid.is_empty()
        && std::fs::read_to_string(Path::new("/proc").join(pid).join("comm"))
            .is_ok_and(|comm| comm.trim().starts_with("steam"))
}

/// Writes the shortcut for the most recent Steam user of this computer
/// (refused while Steam runs). The previous file is kept next to it as
/// `shortcuts.vdf.rk-previous`. Returns the shortcut id.
pub fn add(shortcut: &Shortcut) -> Result<u32, SteamError> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or(SteamError::NotInstalled)?;
    let root = crate::runner::steam_roots()
        .into_iter()
        .next()
        .ok_or(SteamError::NotInstalled)?;
    if running(&home) {
        return Err(SteamError::Running);
    }
    let path = shortcuts_file(&root)?;
    let previous = match std::fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(io(&path)(e)),
    };
    let (bytes, id) =
        upsert(previous.as_deref(), shortcut).map_err(|source| SteamError::Damaged {
            path: path.clone(),
            source,
        })?;
    if previous.as_deref() != Some(bytes.as_slice()) {
        replace(&path, previous.as_deref(), &bytes)?;
    }
    Ok(id)
}

/// Removes the shortcuts playing `realm` (refused while Steam runs);
/// whether one was there.
pub fn delete(realm: &str) -> Result<bool, SteamError> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or(SteamError::NotInstalled)?;
    let Some(root) = crate::runner::steam_roots().into_iter().next() else {
        return Ok(false);
    };
    let Ok(path) = shortcuts_file(&root) else {
        return Ok(false);
    };
    let previous = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(io(&path)(e)),
    };
    let Some(bytes) = remove(&previous, realm).map_err(|source| SteamError::Damaged {
        path: path.clone(),
        source,
    })?
    else {
        return Ok(false);
    };
    if running(&home) {
        return Err(SteamError::Running);
    }
    replace(&path, Some(&previous), &bytes)?;
    Ok(true)
}

fn replace(path: &Path, previous: Option<&[u8]>, bytes: &[u8]) -> Result<(), SteamError> {
    let dir = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir).map_err(io(dir))?;
    if let Some(previous) = previous {
        let backup = path.with_extension("vdf.rk-previous");
        std::fs::write(&backup, previous).map_err(io(&backup))?;
    }
    let tmp = path.with_extension("vdf.rk-tmp");
    std::fs::write(&tmp, bytes).map_err(io(&tmp))?;
    std::fs::rename(&tmp, path).map_err(io(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn realm(name: &str, realm: &str) -> Shortcut {
        Shortcut {
            name: name.into(),
            exe: PathBuf::from("/home/deck/Applications/RealmKeeper.AppImage"),
            realm: realm.into(),
            icon: None,
        }
    }

    fn entries(bytes: &[u8]) -> Map {
        match binvdf::get(&binvdf::parse(bytes).unwrap(), "shortcuts") {
            Some(Value::Map(list)) => list.clone(),
            other => panic!("no shortcuts: {other:?}"),
        }
    }

    fn field<'a>(entry: &'a Value, name: &str) -> &'a Value {
        match entry {
            Value::Map(map) => binvdf::get(map, name).unwrap(),
            _ => panic!("not a map"),
        }
    }

    #[test]
    fn crc32_matches_the_standard_check_value() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        assert!(shortcut_id("\"/a\"", "b") >= 0x8000_0000);
    }

    #[test]
    fn a_first_shortcut_creates_the_file() {
        let (bytes, id) = upsert(None, &realm("Azeroth", "solo")).unwrap();
        let list = entries(&bytes);
        assert_eq!(list.len(), 1);
        let entry = &list[0].1;
        assert_eq!(list[0].0, "0");
        assert_eq!(field(entry, "appid"), &Value::Int(id as i32));
        assert_eq!(
            field(entry, "LaunchOptions"),
            &Value::Str("--play solo".into())
        );
        assert_eq!(
            field(entry, "Exe"),
            &Value::Str("\"/home/deck/Applications/RealmKeeper.AppImage\"".into())
        );
        assert_eq!(
            field(entry, "StartDir"),
            &Value::Str("\"/home/deck/Applications\"".into())
        );
    }

    #[test]
    fn the_same_realm_updates_its_entry_and_keeps_its_id_and_the_players_choices() {
        let (first, id) = upsert(None, &realm("Azeroth", "solo")).unwrap();
        // The player hides it in Steam, and plays once.
        let mut root = binvdf::parse(&first).unwrap();
        if let Some((_, Value::Map(list))) = root.iter_mut().find(|(n, _)| n == "shortcuts") {
            if let Value::Map(entry) = &mut list[0].1 {
                binvdf::set(entry, "IsHidden", Value::Int(1));
                binvdf::set(entry, "LastPlayTime", Value::Int(1_764_000_000));
            }
        }
        let edited = binvdf::write(&root);
        let (second, again) = upsert(Some(&edited), &realm("Azeroth (renamed)", "solo")).unwrap();
        assert_eq!(again, id);
        let list = entries(&second);
        assert_eq!(list.len(), 1);
        assert_eq!(
            field(&list[0].1, "AppName"),
            &Value::Str("Azeroth (renamed)".into())
        );
        assert_eq!(field(&list[0].1, "IsHidden"), &Value::Int(1));
        assert_eq!(
            field(&list[0].1, "LastPlayTime"),
            &Value::Int(1_764_000_000)
        );
        // Nothing to change: the same bytes.
        assert_eq!(
            upsert(Some(&second), &realm("Azeroth (renamed)", "solo"))
                .unwrap()
                .0,
            second
        );
    }

    #[test]
    fn other_games_are_left_as_they_are() {
        let other: Map = vec![(
            "shortcuts".into(),
            Value::Map(vec![(
                "0".into(),
                Value::Map(vec![
                    ("appid".into(), Value::Int(-42)),
                    ("AppName".into(), Value::Str("Emulator".into())),
                    // Same options, but not ours (no tag): never touched.
                    ("LaunchOptions".into(), Value::Str("--play solo".into())),
                ]),
            )]),
        )];
        let bytes = binvdf::write(&other);
        let (with_ours, _) = upsert(Some(&bytes), &realm("Azeroth", "solo")).unwrap();
        let list = entries(&with_ours);
        assert_eq!(list.len(), 2);
        assert_eq!(
            list[0].1,
            binvdf::get(&other, "shortcuts")
                .map(|v| match v {
                    Value::Map(l) => l[0].1.clone(),
                    _ => unreachable!(),
                })
                .unwrap()
        );
        // Removing ours gives the file back.
        assert_eq!(remove(&with_ours, "solo").unwrap().unwrap(), bytes);
        assert_eq!(remove(&bytes, "solo").unwrap(), None);
    }

    #[test]
    fn removal_renumbers_the_remaining_entries() {
        let (a, _) = upsert(None, &realm("A", "a")).unwrap();
        let (ab, _) = upsert(Some(&a), &realm("B", "b")).unwrap();
        let list = entries(&remove(&ab, "a").unwrap().unwrap());
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].0, "0");
        assert_eq!(field(&list[0].1, "AppName"), &Value::Str("B".into()));
    }

    #[test]
    fn the_most_recent_steam_user_is_found() {
        let text = r#""users"
{
	"76561197960265729"
	{
		"AccountName"		"first"
		"MostRecent"		"0"
	}
	"76561198000000000"
	{
		"AccountName"		"second"
		"MostRecent"		"1"
	}
}
"#;
        assert_eq!(most_recent_user(text), Some(39_734_272));
        assert_eq!(most_recent_user("\"users\"\n{\n}\n"), None);
    }

    #[test]
    fn the_shortcuts_file_of_the_only_or_most_recent_user() {
        let root = tempfile::tempdir().unwrap();
        assert!(matches!(
            shortcuts_file(root.path()),
            Err(SteamError::NoUser)
        ));
        std::fs::create_dir_all(root.path().join("userdata/0")).unwrap();
        std::fs::create_dir_all(root.path().join("userdata/111")).unwrap();
        assert_eq!(
            shortcuts_file(root.path()).unwrap(),
            root.path().join("userdata/111/config/shortcuts.vdf")
        );
        std::fs::create_dir_all(root.path().join("userdata/39734272")).unwrap();
        assert!(matches!(
            shortcuts_file(root.path()),
            Err(SteamError::NoUser)
        ));
        std::fs::create_dir_all(root.path().join("config")).unwrap();
        std::fs::write(
            root.path().join("config/loginusers.vdf"),
            "\"users\"\n{\n\t\"76561198000000000\"\n\t{\n\t\t\"MostRecent\"\t\t\"1\"\n\t}\n}\n",
        )
        .unwrap();
        assert_eq!(
            shortcuts_file(root.path()).unwrap(),
            root.path().join("userdata/39734272/config/shortcuts.vdf")
        );
    }
}
