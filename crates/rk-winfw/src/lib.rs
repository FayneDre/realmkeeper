//! Windows firewall rules through the system's own COM API (ADR 0034).
//!
//! The launcher once drove the firewall through a hidden PowerShell with
//! an `-EncodedCommand` script, the pattern antivirus behaviour shields
//! watch most closely in an unsigned program (players' Avast quarantined
//! the launcher and the servers). Now:
//!
//! - Reading (rules of a realm, the category of the network the LAN
//!   address is on) calls `INetFwPolicy2` and `INetworkListManager` in
//!   process: no child process, no elevation.
//! - Changing needs an administrator: the launcher runs **its own
//!   executable** elevated (one UAC prompt) with [`ELEVATED_FLAG`] and a
//!   request file; that run applies the change through the same API,
//!   writes its error, if any, next to the request and exits. Both entry
//!   points (`realmkeeper`, `rk`) call [`elevated_entry`] first.
//! - The elevated run only removes rules whose name starts with
//!   `RealmKeeper <realm> ` and adds TCP allow rules for programs of the
//!   data root's `instances/` folder, the root being the one whose `state/`
//!   holds the request named on its command line ([`Change::check`]): a
//!   rewritten request file cannot make it do more.
//! - Each change has its own request file: two changes at once (the app
//!   and `rk uninstall`) never read each other's.
//!
//! Elsewhere than Windows every call answers [`Error::Unsupported`].
//! `unsafe` lives only in `sys` (Windows calls, each with a SAFETY comment).
#![cfg_attr(not(windows), forbid(unsafe_code))]
#![cfg_attr(windows, deny(unsafe_code))]
#![cfg_attr(windows, deny(unsafe_op_in_unsafe_fn))]

use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[cfg(windows)]
#[allow(unsafe_code)]
mod sys;

/// Group (Windows' "Group" column) and first word of every rule's name.
pub const GROUP: &str = "RealmKeeper";
/// First argument of the elevated run of the launcher.
pub const ELEVATED_FLAG: &str = "--rk-firewall";

/// Request files: `firewall-request-<unique>.json`, the error of the
/// elevated run next to it as `firewall-request-<unique>.error`.
const REQUEST_PREFIX: &str = "firewall-request-";
const REQUEST_EXTENSION: &str = "json";
const ERROR_EXTENSION: &str = "error";

/// An inbound rule the launcher makes: TCP, allow, private and domain
/// networks, one program, optionally one local port.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    pub name: String,
    pub description: String,
    pub program: PathBuf,
    pub port: Option<u16>,
}

/// One elevated change: remove the rules whose name starts with
/// `remove_prefix`, then add `add`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub remove_prefix: String,
    pub add: Vec<Rule>,
}

impl Change {
    /// What the elevated run accepts: the launcher's own rules only, for
    /// programs inside `instances` (the data root's realms folder).
    pub fn check(&self, instances: &Path) -> Result<(), String> {
        // `RealmKeeper <realm> `: one realm, ended by its space.
        let realm = self
            .remove_prefix
            .strip_prefix(GROUP)
            .and_then(|rest| rest.strip_prefix(' '))
            .and_then(|rest| rest.strip_suffix(' '));
        if !realm.is_some_and(|r| !r.is_empty() && !r.contains(char::is_whitespace)) {
            return Err(format!("not a {GROUP} rule prefix: {}", self.remove_prefix));
        }
        for rule in &self.add {
            if !rule.name.starts_with(&self.remove_prefix) {
                return Err(format!("rule outside the realm: {}", rule.name));
            }
            let plain = rule.program.components().all(|c| {
                !matches!(
                    c,
                    std::path::Component::ParentDir | std::path::Component::CurDir
                )
            });
            if !rule.program.is_absolute()
                || !plain
                || !rule.program.starts_with(instances)
                || rule.program == instances
            {
                return Err(format!(
                    "program outside the realms folder {}: {}",
                    instances.display(),
                    rule.program.display()
                ));
            }
        }
        Ok(())
    }
}

/// A rule found in the firewall.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleState {
    pub name: String,
    pub enabled: bool,
}

#[derive(Debug, Error)]
pub enum Error {
    #[error("the administrator prompt was declined")]
    Declined,
    #[error("the firewall could not be changed: {0}")]
    Failed(String),
    #[error("firewall rules are only made on Windows")]
    Unsupported,
}

/// The rules whose name starts with `prefix`. Without elevation.
pub fn rules(prefix: &str) -> Result<Vec<RuleState>, Error> {
    #[cfg(windows)]
    {
        sys::rules(prefix).map_err(|e| Error::Failed(e.to_string()))
    }
    #[cfg(not(windows))]
    {
        let _ = prefix;
        Err(Error::Unsupported)
    }
}

/// Whether Windows treats the network of the interface holding `ip` as
/// public (the launcher's rules, private and domain only, do not apply
/// there). `false` when that interface is not found.
pub fn public_network(ip: Ipv4Addr) -> Result<bool, Error> {
    #[cfg(windows)]
    {
        sys::public_network(ip).map_err(|e| Error::Failed(e.to_string()))
    }
    #[cfg(not(windows))]
    {
        let _ = ip;
        Err(Error::Unsupported)
    }
}

/// Applies `change` in an elevated run of this executable (one UAC prompt)
/// and waits for it. `state`: the data root's `state/` folder (absolute),
/// for the request and error files; the rules' programs must be in its
/// sibling `instances/`. Blocking.
pub fn change_elevated(change: &Change, state: &Path) -> Result<(), Error> {
    change.check(&instances_of(state)).map_err(Error::Failed)?;
    #[cfg(windows)]
    {
        let failed = |e: std::io::Error| Error::Failed(e.to_string());
        std::fs::create_dir_all(state).map_err(failed)?;
        let request = state.join(unique_request_name());
        let error = request.with_extension(ERROR_EXTENSION);
        let json = serde_json::to_vec_pretty(change).map_err(|e| Error::Failed(e.to_string()))?;
        std::fs::write(&request, json).map_err(failed)?;
        let outcome = std::env::current_exe().map_err(failed).and_then(|exe| {
            sys::run_elevated(&exe, &format!("{ELEVATED_FLAG} \"{}\"", request.display()))
        });
        let _ = std::fs::remove_file(&request);
        let reason = std::fs::read_to_string(&error)
            .map(|t| t.trim().to_owned())
            .ok()
            .filter(|t| !t.is_empty());
        let _ = std::fs::remove_file(&error);
        match outcome? {
            0 => Ok(()),
            code => Err(Error::Failed(reason.unwrap_or_else(|| {
                format!("the elevated run ended with code {code}")
            }))),
        }
    }
    #[cfg(not(windows))]
    {
        Err(Error::Unsupported)
    }
}

/// The data root's realms folder, sibling of its `state/` folder: where
/// the programs of a change made from `state` must be.
pub fn instances_of(state: &Path) -> PathBuf {
    state.parent().unwrap_or(Path::new("")).join("instances")
}

/// A request file name no other change uses: process id, time, counter.
#[cfg_attr(not(windows), allow(dead_code))]
fn unique_request_name() -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!(
        "{REQUEST_PREFIX}{}-{nanos}-{}.{REQUEST_EXTENSION}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    )
}

/// The elevated run (Windows): when the command line is `<exe>
/// --rk-firewall <request>`, applies the request and returns the exit code
/// (0 done, 2 failed). The reason of a failure goes next to the request,
/// only once the request was read: never into another folder. `None` for
/// any other command line, and elsewhere than Windows: the program goes on
/// as usual.
pub fn elevated_entry() -> Option<i32> {
    if !cfg!(windows) {
        return None;
    }
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    if args.len() != 2 || args[0] != ELEVATED_FLAG {
        return None;
    }
    let request = PathBuf::from(&args[1]);
    let change = match read_request(&request) {
        Ok(change) => change,
        Err(_) => return Some(2),
    };
    Some(match apply_request(&change, &request) {
        Ok(()) => 0,
        Err(reason) => {
            let _ = std::fs::write(request.with_extension(ERROR_EXTENSION), reason);
            2
        }
    })
}

/// A request file of the launcher: its name, then its content.
fn read_request(request: &Path) -> Result<Change, String> {
    let named = request
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with(REQUEST_PREFIX))
        && request.extension().is_some_and(|e| e == REQUEST_EXTENSION);
    if !named || !request.is_absolute() {
        return Err(format!("not a request file: {}", request.display()));
    }
    let bytes = std::fs::read(request).map_err(|e| format!("{}: {e}", request.display()))?;
    serde_json::from_slice(&bytes).map_err(|e| e.to_string())
}

/// Checks `change` against the data root of `request` (its `state/`
/// folder's parent), then applies it.
fn apply_request(change: &Change, request: &Path) -> Result<(), String> {
    let state = request.parent().unwrap_or(Path::new(""));
    change.check(&instances_of(state))?;
    #[cfg(windows)]
    {
        sys::apply(change).map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    {
        Err(Error::Unsupported.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(name: &str, program: &Path) -> Rule {
        Rule {
            name: name.into(),
            description: String::new(),
            program: program.to_path_buf(),
            port: Some(8085),
        }
    }

    /// A data root: `state/` and `instances/one/bin/worldserver.exe`.
    fn root() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let state = dir.path().join("state");
        std::fs::create_dir_all(&state).unwrap();
        let program = dir
            .path()
            .join("instances")
            .join("one")
            .join("bin")
            .join("worldserver.exe");
        (dir, state, program)
    }

    fn change(prefix: &str, name: &str, program: &Path) -> Change {
        Change {
            remove_prefix: prefix.into(),
            add: vec![rule(name, program)],
        }
    }

    #[test]
    fn only_the_launchers_own_rules_are_accepted() {
        let (_dir, state, program) = root();
        let instances = instances_of(&state);
        let name = "RealmKeeper one worldserver 0badcafe";
        assert_eq!(
            change("RealmKeeper one ", name, &program).check(&instances),
            Ok(())
        );
        for prefix in [
            "RealmKeeper ",
            "RealmKeeper one",
            "RealmKeeper  ",
            "Remote Desktop ",
        ] {
            let only_remove = Change {
                remove_prefix: prefix.into(),
                add: vec![],
            };
            assert!(only_remove.check(&instances).is_err(), "{prefix:?}");
        }
        let other_realm = change(
            "RealmKeeper one ",
            "RealmKeeper two worldserver 0badcafe",
            &program,
        );
        assert!(other_realm.check(&instances).is_err());
    }

    #[test]
    fn rules_only_allow_programs_of_the_realms_folder() {
        let (dir, state, program) = root();
        let instances = instances_of(&state);
        let name = "RealmKeeper one worldserver 0badcafe";
        let elsewhere = dir.path().join("tools").join("worldserver.exe");
        let escaping = instances.join("one").join("..").join("..").join("x.exe");
        for bad in [
            PathBuf::from("bin/worldserver.exe"),
            elsewhere,
            escaping,
            instances.clone(),
        ] {
            assert!(
                change("RealmKeeper one ", name, &bad)
                    .check(&instances)
                    .is_err(),
                "{}",
                bad.display()
            );
        }
        assert_eq!(
            change("RealmKeeper one ", name, &program).check(&instances),
            Ok(())
        );
    }

    #[test]
    fn each_change_has_its_own_request_file() {
        let a = unique_request_name();
        let b = unique_request_name();
        assert_ne!(a, b);
        assert!(a.starts_with(REQUEST_PREFIX) && a.ends_with(".json"));
    }

    #[test]
    fn a_request_is_read_back_from_its_file_only() {
        let (_dir, state, program) = root();
        let wanted = change(
            "RealmKeeper one ",
            "RealmKeeper one worldserver 0badcafe",
            &program,
        );
        let file = state.join(unique_request_name());
        std::fs::write(&file, serde_json::to_vec(&wanted).unwrap()).unwrap();
        assert_eq!(read_request(&file), Ok(wanted));
        let renamed = state.join("settings.json");
        std::fs::copy(&file, &renamed).unwrap();
        assert!(read_request(&renamed).is_err(), "not a request file name");
    }

    #[test]
    fn a_tampered_request_is_refused_before_any_change() {
        let (dir, state, _) = root();
        let file = state.join(unique_request_name());
        let tampered = change(
            "RealmKeeper one ",
            "RealmKeeper one worldserver 0badcafe",
            &dir.path().join("evil.exe"),
        );
        assert!(apply_request(&tampered, &file)
            .unwrap_err()
            .contains("outside the realms folder"));
        let other = Change {
            remove_prefix: "Core Networking ".into(),
            add: vec![],
        };
        assert!(apply_request(&other, &file)
            .unwrap_err()
            .contains("not a RealmKeeper"));
    }

    /// The read side works without elevation (CI runners and players).
    #[cfg(windows)]
    #[test]
    fn rules_and_network_category_are_read_without_elevation() {
        let all = rules("").expect("the firewall rules are readable");
        assert!(!all.is_empty(), "Windows ships rules of its own");
        assert!(all.iter().any(|r| r.enabled));
    }

    #[cfg(windows)]
    #[test]
    fn the_loopback_is_not_on_a_public_network() {
        assert!(
            !public_network(Ipv4Addr::LOCALHOST).unwrap(),
            "no network behind the loopback"
        );
    }
}
