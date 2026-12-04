//! Playing with a controller (ADR 0036): the client manifest's
//! `controller` names add-ons that give the game a controller interface and
//! a program that turns the controller into the keys they expect.
//!
//! - Turned on per computer (`controller` preference): a Steam Deck plays
//!   with its pad, a desktop with keyboard and mouse.
//! - The archives are downloaded from upstream into the store (sha256
//!   verified, never re-hosted) and unpacked into `assets/<sha256>/`, like
//!   module assets, when the player turns it on.
//! - Before each launch the add-ons are copied into the client as tracked
//!   files (removed again once turned off), and the mapper starts the game
//!   in place of its executable (same Proton or Wine prefix on Linux).
//! - With a `setup`, a small add-on written by the launcher gives the
//!   add-ons' settings their first value (matching the mapper's keys), so
//!   neither the controller choice nor the calibration screens show.

use rk_client::MapperRun;
use std::fmt::Write as _;

use rk_core::manifest::{Asset, Controller, ControllerSetup, LuaValue};
use rk_engine::install::assets::UnpackAsset;
use rk_store::{FetchRequest, NoProgress};

use super::*;

/// One archive of a controller set, with where it goes.
struct Archive<'a> {
    asset: &'a Asset,
    url: String,
    dir: PathBuf,
    /// Members that must be unpacked (folders end with `/`).
    members: Vec<String>,
}

/// The files of a ready controller set for one launch.
pub(crate) struct ControllerPlay {
    /// (unpacked file, destination relative to the client add-on folder).
    pub addons: Vec<(PathBuf, String)>,
    pub mapper: MapperRun,
}

fn archives<'a>(layout: &Layout, controller: &'a Controller) -> Result<Vec<Archive<'a>>> {
    controller
        .assets
        .iter()
        .map(|asset| {
            let url = asset.source.standalone_url().ok_or_else(|| {
                LauncherError::Catalog(format!(
                    "download location of the controller asset '{}'",
                    asset.id
                ))
            })?;
            let mut members: Vec<String> = asset
                .addons
                .iter()
                .map(|a| format!("{}/", a.from))
                .collect();
            if controller.mapper.asset == asset.id {
                members.push(controller.mapper.program.clone());
            }
            Ok(Archive {
                asset,
                url,
                dir: layout.assets().join(&asset.source.sha256),
                members,
            })
        })
        .collect()
}

impl Launcher {
    /// The controller set of a client, when its manifest has one.
    pub fn controller_of(&self, client: &str) -> Option<&Controller> {
        self.catalog.clients.get(client)?.controller.as_ref()
    }

    /// Whether the controller set of `client` is downloaded and unpacked.
    pub fn controller_ready(&self, client: &str) -> bool {
        let Some(controller) = self.controller_of(client) else {
            return false;
        };
        archives(&self.layout, controller).is_ok_and(|all| {
            all.iter()
                .all(|a| UnpackAsset::is_unpacked(&a.dir, &a.members))
        })
    }

    /// Downloads and unpacks the controller set of every client that has
    /// one (the player turned controller play on). Resumable: what is
    /// already there is kept.
    pub async fn fetch_controllers(&self) -> Result<()> {
        for manifest in self.catalog.clients.values() {
            let Some(controller) = &manifest.controller else {
                continue;
            };
            for archive in archives(&self.layout, controller)? {
                if UnpackAsset::is_unpacked(&archive.dir, &archive.members) {
                    continue;
                }
                let source = &archive.asset.source;
                let blob = self
                    .store
                    .fetch(
                        &FetchRequest {
                            urls: vec![archive.url.clone()],
                            size: source.size,
                            sha256: source.sha256.clone(),
                        },
                        &NoProgress,
                    )
                    .await?;
                let (dir, members, seven_zip) = (
                    archive.dir.clone(),
                    archive.members.clone(),
                    source.is_seven_zip(),
                );
                tokio::task::spawn_blocking(move || {
                    UnpackAsset::unpack_now(blob, dir, seven_zip, members)
                })
                .await
                .map_err(|e| LauncherError::ControllerFailed(e.to_string()))?
                .map_err(LauncherError::ControllerFailed)?;
            }
        }
        Ok(())
    }

    /// Downloads the controller sets again when controller play is on and
    /// one of their folders is gone (removed with the shared downloads of
    /// the last realm, ADR 0017). A folder still there but missing a file
    /// is left alone: the launch reports it (`controller.blocked`).
    pub async fn ensure_controllers(&self) -> Result<()> {
        if !preferences::load(&app_dir()).controller {
            return Ok(());
        }
        let gone = self
            .catalog
            .clients
            .values()
            .filter_map(|client| client.controller.as_ref())
            .any(|controller| {
                archives(&self.layout, controller)
                    .is_ok_and(|all| all.iter().any(|archive| !archive.dir.exists()))
            });
        if gone {
            self.fetch_controllers().await?;
        }
        Ok(())
    }

    /// What a launch of `manifest`'s client needs for controller play:
    /// `None` when the player plays without one (or the client has no
    /// controller set). Fails when it is on but not unpacked.
    pub(crate) fn controller_play(
        &self,
        manifest: &ClientManifest,
    ) -> Result<Option<ControllerPlay>> {
        let Some(controller) = &manifest.controller else {
            return Ok(None);
        };
        if !preferences::load(&app_dir()).controller {
            return Ok(None);
        }
        let all = archives(&self.layout, controller)?;
        let mut addons = Vec::new();
        let mut program = None;
        for archive in &all {
            if !UnpackAsset::is_unpacked(&archive.dir, &archive.members) {
                // The folder appears only once complete (unpacked aside,
                // then renamed): a file gone from it was taken away, most
                // often by an antivirus (the mapper is an unsigned program).
                if archive.dir.is_dir() {
                    return Err(LauncherError::ControllerBlocked(archive.dir.clone()));
                }
                return Err(LauncherError::ControllerMissing);
            }
            addons.extend(install::assets::addon_files_of(
                &archive.dir,
                &archive.asset.addons,
            ));
            if controller.mapper.asset == archive.asset.id {
                program = Some(archive.dir.join(&controller.mapper.program));
            }
        }
        if let Some(setup) = &controller.setup {
            let dir = self
                .layout
                .clients()
                .join(format!("{}.controller", manifest.id))
                .join(&setup.addon);
            for (name, text) in setup_files(setup) {
                let path = dir.join(&name);
                write_if_changed(&path, text.as_bytes()).map_err(|e| {
                    LauncherError::ControllerFailed(format!("{}: {e}", path.display()))
                })?;
                addons.push((path, format!("{}/{name}", setup.addon)));
            }
        }
        let program = program.ok_or_else(|| {
            LauncherError::Catalog(format!(
                "the controller mapper asset '{}' is not in the set",
                controller.mapper.asset
            ))
        })?;
        Ok(Some(ControllerPlay {
            addons,
            mapper: MapperRun {
                program,
                arguments: controller.mapper.arguments.clone(),
            },
        }))
    }
}

fn write_if_changed(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if std::fs::read(path).is_ok_and(|current| current == bytes) {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, bytes)
}

/// The files of the setup add-on: its table of contents and one Lua file
/// that gives each saved variable its first value when it has none.
fn setup_files(setup: &ControllerSetup) -> Vec<(String, String)> {
    let toc = format!(
        "## Interface: {}\r\n## Title: RealmKeeper controller setup\r\n\
         ## Notes: First settings of the controller add-ons, written by RealmKeeper.\r\n\
         Setup.lua\r\n",
        setup.interface
    );
    let mut lua = String::from(
        "-- Written by RealmKeeper (ADR 0036): the first settings of the controller\r\n\
         -- add-ons, matching the keys its controller mapper sends. Loaded before\r\n\
         -- them; their own saved settings replace these once they exist.\r\n",
    );
    for (name, value) in &setup.saved_variables {
        let _ = write!(lua, "if {name} == nil then\r\n  {name} = ");
        lua_value(&mut lua, value, 1);
        lua.push_str("\r\nend\r\n");
    }
    vec![
        (format!("{}.toc", setup.addon), toc),
        ("Setup.lua".to_owned(), lua),
    ]
}

/// `value` as a Lua literal (tables with sorted keys: stable output).
fn lua_value(out: &mut String, value: &LuaValue, depth: usize) {
    match value {
        LuaValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        LuaValue::Integer(n) => {
            let _ = write!(out, "{n}");
        }
        LuaValue::Text(text) => lua_string(out, text),
        LuaValue::Table(table) => {
            out.push_str("{\r\n");
            for (key, item) in table {
                out.push_str(&"  ".repeat(depth + 1));
                out.push('[');
                lua_string(out, key);
                out.push_str("] = ");
                lua_value(out, item, depth + 1);
                out.push_str(",\r\n");
            }
            out.push_str(&"  ".repeat(depth));
            out.push('}');
        }
    }
}

fn lua_string(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str(r#"\""#),
            '\\' => out.push_str(r"\\"),
            '\n' => out.push_str(r"\n"),
            '\r' => out.push_str(r"\r"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, r"\{:03}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_setup_addon_gives_first_values_only() {
        let setup = ControllerSetup {
            addon: "!Setup".into(),
            interface: "30300".into(),
            saved_variables: BTreeMap::from([(
                "AddonSettings".to_owned(),
                LuaValue::Table(BTreeMap::from([
                    ("type".to_owned(), LuaValue::Text("XBOX".into())),
                    ("style".to_owned(), LuaValue::Integer(4)),
                    ("skip".to_owned(), LuaValue::Bool(true)),
                    ("pool".to_owned(), LuaValue::Text("a\"b\\c\n%d$".into())),
                    (
                        "keys".to_owned(),
                        LuaValue::Table(BTreeMap::from([(
                            "CP_R_UP".to_owned(),
                            LuaValue::Text("F9".into()),
                        )])),
                    ),
                ])),
            )]),
        };
        let files = setup_files(&setup);
        assert_eq!(files[0].0, "!Setup.toc");
        assert!(files[0].1.starts_with("## Interface: 30300\r\n"));
        assert!(files[0].1.ends_with("\r\nSetup.lua\r\n"));
        assert_eq!(files[1].0, "Setup.lua");
        let lua = files[1].1.replace("\r\n", "\n");
        let body = lua.split_once("if ").unwrap().1;
        let expected = r#"AddonSettings == nil then
  AddonSettings = {
    ["keys"] = {
      ["CP_R_UP"] = "F9",
    },
    ["pool"] = "a\"b\\c\n%d$",
    ["skip"] = true,
    ["style"] = 4,
    ["type"] = "XBOX",
  }
end
"#;
        assert_eq!(body, expected);
    }

    /// The 3.3.5a set: ConsolePortLK gets a controller type, the stick
    /// type and a key for every button it would otherwise calibrate.
    #[test]
    fn the_catalog_setup_calibrates_every_button() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../catalog/clients/wow-3-3-5a.json");
        let manifest: ClientManifest =
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let setup = manifest.controller.unwrap().setup.unwrap();
        let Some(LuaValue::Table(settings)) = setup.saved_variables.get("ConsolePortSettings")
        else {
            panic!("no ConsolePortSettings table");
        };
        assert_eq!(settings.get("type"), Some(&LuaValue::Text("XBOX".into())));
        assert_eq!(settings.get("stickRadialType"), Some(&LuaValue::Integer(1)));
        let Some(LuaValue::Table(calibration)) = settings.get("calibration") else {
            panic!("no calibration");
        };
        // The buttons ConsolePortLK checks (its XBOX bindings, stick clicks
        // aside: they are mouse buttons).
        for button in [
            "CP_R_UP",
            "CP_R_DOWN",
            "CP_R_LEFT",
            "CP_R_RIGHT",
            "CP_L_UP",
            "CP_L_DOWN",
            "CP_L_LEFT",
            "CP_L_RIGHT",
            "CP_T1",
            "CP_T2",
            "CP_T3",
            "CP_T4",
            "CP_T5",
            "CP_T6",
            "CP_X_LEFT",
            "CP_X_RIGHT",
            "CP_X_CENTER",
        ] {
            assert!(calibration.contains_key(button), "{button} not calibrated");
        }
        let keys: BTreeSet<_> = calibration
            .values()
            .map(|key| match key {
                LuaValue::Text(key) => key.as_str(),
                other => panic!("key {other:?} is not text"),
            })
            .collect();
        assert_eq!(keys.len(), calibration.len(), "one key per button");
    }
}
