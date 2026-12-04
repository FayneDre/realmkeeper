//! Windows firewall rule for hosting a realm on the local network (ADR 0022,
//! principle 6: the launcher's only elevated action, and an optional one).
//!
//! - One inbound rule per server program of the realm: TCP, that program
//!   only, limited to the port it is waited on (manifest `readiness`), for
//!   private and domain networks. Named `RealmKeeper <realm> <process>
//!   <hash>`, the hash naming the program's path and port: a realm whose
//!   folder moved shows as not allowed until the rule is made again.
//! - Read through the firewall's own API, without elevation; made or
//!   removed by one elevated run of the launcher itself (one UAC prompt),
//!   never by a script (`rk_winfw`, ADR 0034).
//! - Elsewhere than Windows: not supported (nothing to do on most systems).

use std::path::{Path, PathBuf};

use serde::Serialize;
use thiserror::Error;

use rk_winfw::GROUP;

/// A server program other computers connect to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    /// Manifest process id (`worldserver`).
    pub process: String,
    pub path: PathBuf,
    /// The TCP port it listens on, when the manifest tells.
    pub port: Option<u16>,
}

/// Whether other computers of the network can reach a realm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FirewallStatus {
    /// Rules can be made on this system.
    pub supported: bool,
    /// Every server program has its enabled rule.
    pub allowed: bool,
    /// Windows treats the network this computer uses as public: the rules
    /// (private and domain networks only) do not apply there.
    pub public_network: bool,
}

#[derive(Debug, Error)]
pub enum FirewallError {
    #[error("the administrator prompt was declined")]
    Declined,
    #[error("the firewall rule could not be changed: {0}")]
    Failed(String),
    #[error("firewall rules are only made on Windows")]
    Unsupported,
}

/// Display name of the rule of `program` in `realm`.
pub fn rule_name(realm: &str, program: &Program) -> String {
    // The port too: a rule for another port does not let the players in.
    let key = format!(
        "{}|{}",
        program.path.to_string_lossy().to_lowercase(),
        program.port.map(|p| p.to_string()).unwrap_or_default()
    );
    format!(
        "{} {:08x}",
        rule_prefix(realm, &program.process),
        fnv1a(key.as_bytes()) as u32
    )
}

fn rule_prefix(realm: &str, process: &str) -> String {
    format!("{GROUP} {realm} {process}")
}

/// What the firewall has for `realm`. Never asks for elevation.
pub async fn status(realm: &str, programs: &[Program]) -> FirewallStatus {
    if !cfg!(windows) {
        return FirewallStatus {
            supported: false,
            allowed: false,
            public_network: false,
        };
    }
    let prefix = realm_prefix(realm);
    let (names, public_network) = tokio::task::spawn_blocking(move || {
        let names: Vec<String> = rk_winfw::rules(&prefix)
            .unwrap_or_default()
            .into_iter()
            .filter(|rule| rule.enabled)
            .map(|rule| rule.name)
            .collect();
        let public = rk_runtime::lan_ipv4()
            .and_then(|ip| rk_winfw::public_network(ip).ok())
            .unwrap_or(false);
        (names, public)
    })
    .await
    .unwrap_or_default();
    FirewallStatus {
        supported: true,
        allowed: !programs.is_empty()
            && programs
                .iter()
                .all(|p| names.contains(&rule_name(realm, p))),
        public_network,
    }
}

/// Whether the firewall holds any rule of `realm` (enabled or not, current
/// or made for an older path). Without elevation.
pub async fn has_rules(realm: &str) -> bool {
    if !cfg!(windows) {
        return false;
    }
    let prefix = realm_prefix(realm);
    tokio::task::spawn_blocking(move || rk_winfw::rules(&prefix).is_ok_and(|r| !r.is_empty()))
        .await
        .unwrap_or(false)
}

/// Start of the name of every rule of `realm`.
fn realm_prefix(realm: &str) -> String {
    format!("{GROUP} {realm} ")
}

/// Makes the rules of `realm` (old ones of the realm are replaced). Asks for
/// elevation once. `dir`: where the elevated run finds its request.
pub async fn allow(realm: &str, programs: &[Program], dir: &Path) -> Result<(), FirewallError> {
    elevated(allow_change(realm, programs), dir).await
}

/// Removes every rule of `realm`. Asks for elevation once.
pub async fn remove(realm: &str, dir: &Path) -> Result<(), FirewallError> {
    elevated(
        rk_winfw::Change {
            remove_prefix: realm_prefix(realm),
            add: Vec::new(),
        },
        dir,
    )
    .await
}

fn allow_change(realm: &str, programs: &[Program]) -> rk_winfw::Change {
    rk_winfw::Change {
        remove_prefix: realm_prefix(realm),
        add: programs
            .iter()
            .map(|program| rk_winfw::Rule {
                name: rule_name(realm, program),
                description: format!(
                    "Lets the other computers of the local network play on the RealmKeeper realm '{realm}'."
                ),
                program: program.path.clone(),
                port: program.port,
            })
            .collect(),
    }
}

async fn elevated(change: rk_winfw::Change, dir: &Path) -> Result<(), FirewallError> {
    if !cfg!(windows) {
        return Err(FirewallError::Unsupported);
    }
    let dir = dir.to_path_buf();
    tokio::task::spawn_blocking(move || rk_winfw::change_elevated(&change, &dir))
        .await
        .map_err(|e| FirewallError::Failed(e.to_string()))?
        .map_err(|e| match e {
            rk_winfw::Error::Declined => FirewallError::Declined,
            rk_winfw::Error::Unsupported => FirewallError::Unsupported,
            rk_winfw::Error::Failed(reason) => FirewallError::Failed(reason),
        })
}

/// FNV-1a: a stable short hash (not for security).
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &b| {
        (hash ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(process: &str, path: &str, port: Option<u16>) -> Program {
        Program {
            process: process.into(),
            path: PathBuf::from(path),
            port,
        }
    }

    #[test]
    fn rule_names_follow_the_program_path() {
        let a = program(
            "worldserver",
            r"D:\Realms\instances\one\bin\worldserver.exe",
            Some(8085),
        );
        let moved = program(
            "worldserver",
            r"E:\Realms\instances\one\bin\worldserver.exe",
            Some(8085),
        );
        let name = rule_name("one", &a);
        assert!(name.starts_with("RealmKeeper one worldserver "));
        assert_eq!(name.len(), "RealmKeeper one worldserver ".len() + 8);
        assert_ne!(name, rule_name("one", &moved));
        let other_port = program(
            "worldserver",
            r"D:\Realms\instances\one\bin\worldserver.exe",
            Some(8086),
        );
        assert_ne!(name, rule_name("one", &other_port));
        let upper = program(
            "worldserver",
            r"D:\REALMS\instances\one\bin\worldserver.exe",
            Some(8085),
        );
        assert_eq!(name, rule_name("one", &upper), "Windows paths ignore case");
    }

    #[test]
    fn the_allow_change_replaces_the_realms_rules_with_one_per_program() {
        let programs = [
            program(
                "authserver",
                r"C:\It's here\instances\one\bin\authserver.exe",
                Some(3724),
            ),
            program(
                "worldserver",
                r"C:\It's here\instances\one\bin\worldserver.exe",
                None,
            ),
        ];
        let change = allow_change("one", &programs);
        assert_eq!(change.remove_prefix, "RealmKeeper one ");
        assert_eq!(change.add.len(), 2);
        assert_eq!(change.add[0].name, rule_name("one", &programs[0]));
        assert_eq!(change.add[0].port, Some(3724));
        assert_eq!(change.add[1].port, None);
        assert_eq!(change.add[1].program, programs[1].path);
        #[cfg(windows)]
        assert_eq!(
            change.check(Path::new(r"C:\It's here\instances")),
            Ok(()),
            "what the elevated run accepts"
        );
    }

    /// The paths `realm_firewall` builds (instance root and state folder,
    /// both made absolute) pass the elevated run's check, also for a
    /// relative data root such as the CLI's default.
    #[test]
    fn realm_programs_are_inside_the_folder_the_elevated_run_accepts() {
        let layout = rk_engine::install::Layout::new(Path::new(".local").join("rk"));
        let state = std::path::absolute(layout.state()).unwrap();
        let root = std::path::absolute(layout.instance("one").root).unwrap();
        let programs = [program(
            "worldserver",
            &root.join("bin").join("worldserver.exe").to_string_lossy(),
            Some(8085),
        )];
        let change = allow_change("one", &programs);
        assert_eq!(change.check(&rk_winfw::instances_of(&state)), Ok(()));
    }
}
