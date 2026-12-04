//! Manifest types. Each struct mirrors a JSON Schema in `catalog/schema/`.
//! Keep both in sync: a schema change without the matching change here (or
//! the reverse) is a bug. `deny_unknown_fields` makes drift fail loudly.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::text::LocalizedText;

/// A value written to a `.conf` file. Booleans are `0`/`1`, as upstream.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ConfigValue {
    Integer(i64),
    Number(f64),
    Text(String),
}

impl std::fmt::Display for ConfigValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigValue::Integer(v) => write!(f, "{v}"),
            ConfigValue::Number(v) => write!(f, "{v}"),
            ConfigValue::Text(v) => write!(f, "\"{v}\""),
        }
    }
}

/// Config key -> value.
pub type ConfigMap = BTreeMap<String, ConfigValue>;
/// Config file (relative to the instance `conf` dir) -> keys.
pub type ConfigChanges = BTreeMap<String, ConfigMap>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GitSource {
    pub repo: String,
    #[serde(rename = "ref")]
    pub git_ref: String,
    pub commit: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DbConnection {
    pub file: String,
    pub key: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Database {
    pub id: String,
    pub name: String,
    /// Player data is never regenerated, only migrated and backed up.
    pub player_data: bool,
    pub connections: Vec<DbConnection>,
    /// Tables that describe the realm itself, not its players (AzerothCore
    /// `realmlist`): a restore keeps the realm's own copy, whatever the
    /// backup holds (a backup from another server may leave them out).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub realm_tables: Vec<String>,
}

// ---------------------------------------------------------------- emulator

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EmulatorManifest {
    #[serde(rename = "$schema", default, skip_serializing)]
    pub json_schema: Option<String>,
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    pub description: LocalizedText,
    pub homepage: String,
    pub license: String,
    pub driver: String,
    pub client: String,
    pub components: Vec<ComponentRef>,
    pub default_flavor: String,
    pub databases: Vec<Database>,
    /// Values imposed in every instance (ADR 0007).
    pub instance: InstanceSpec,
    pub ports: BTreeMap<String, u16>,
    pub processes: Vec<ProcessSpec>,
    /// Realm settings shown in the launcher (rates, realm type...), by
    /// section. Values live in `instance.json` under [`REALM_OPTIONS`].
    #[serde(default)]
    pub settings: Vec<SettingsSection>,
    /// Ready-made console commands of the GM panel (ADR 0020).
    #[serde(default)]
    pub console_actions: Vec<ConsoleAction>,
    /// How to make the running server write its players to the database
    /// before a backup taken while it runs (ADR 0022). Without it, such a
    /// backup holds what the server last saved by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_players: Option<SavePlayers>,
    /// Not offered to players (ADR 0024): listed and installable only when
    /// `RK_EXPERIMENTAL=1` (development).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub experimental: bool,
    /// Server data made from the player's client instead of the client
    /// manifest's download (ADR 0024).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_extraction: Option<DataExtraction>,
}

/// A console command that saves every player, and the output line that
/// says it is done.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SavePlayers {
    /// Sent to the process that takes console commands.
    pub command: String,
    /// Text of the output line printed once the saves are queued.
    pub done: String,
    /// Longest wait for `done` before the backup goes ahead anyway.
    #[serde(default = "default_save_timeout")]
    pub timeout_seconds: u64,
    /// Extra wait after `done`, for writes the server makes in the
    /// background.
    #[serde(default)]
    pub settle_seconds: u64,
}

fn default_save_timeout() -> u64 {
    30
}

/// A console command with parameters the player fills in (GM panel). Sent
/// to the process that takes console commands, once rendered by
/// [`crate::console::render`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConsoleAction {
    pub id: String,
    pub label: LocalizedText,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<LocalizedText>,
    /// The command, with `{param}` placeholders.
    pub command: String,
    #[serde(default)]
    pub params: Vec<ConsoleParam>,
}

/// `deny_unknown_fields` does not work with `flatten`: the JSON Schema
/// rejects unknown fields of a parameter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsoleParam {
    pub id: String,
    pub label: LocalizedText,
    #[serde(flatten)]
    pub kind: ConsoleParamKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum ConsoleParamKind {
    /// A character name (offered from the characters online).
    Character,
    /// Free text on one line, without double quotes.
    #[serde(rename_all = "camelCase")]
    Text {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_length: Option<u32>,
    },
    /// A whole number.
    Number {
        min: i64,
        max: i64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        default: Option<i64>,
    },
    /// A named place (offered from the driver's teleport locations).
    Location,
    /// One of fixed values.
    Choice { choices: Vec<ConsoleChoice> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConsoleChoice {
    pub value: String,
    pub label: LocalizedText,
}

/// Key of the realm settings in an instance's option values (module ids
/// may not use it).
pub const REALM_OPTIONS: &str = "realm";

/// A group of realm settings (one panel in the UI).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettingsSection {
    pub id: String,
    pub label: LocalizedText,
    pub options: Vec<ModuleOption>,
}

/// Launcher-imposed instance configuration, with `${...}` placeholders
/// (see [`crate::template`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InstanceSpec {
    /// Approximate disk use of one installed instance (server files, SQL
    /// tree, databases), on top of the downloads: free-space check.
    #[serde(rename = "diskSize", default, skip_serializing_if = "Option::is_none")]
    pub disk_size: Option<u64>,
    /// Template of every database connection value (`${db.*}` placeholders).
    pub connection: String,
    /// Config file -> key -> value (Launcher layer, locked).
    pub config: ConfigChanges,
    /// Migration tool run after every install or change (AzerothCore's
    /// dbimport). Without it, the servers migrate their own databases when
    /// they start (built-in updater).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub db_import: Option<ToolSpec>,
    /// Where the files of `sql` module options are found and put for the
    /// migration tool (ADR 0027). Needed by any module with `sql` options.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub optional_sql: Option<OptionalSqlSpec>,
}

/// Paths of optional module SQL, relative to the instance SQL tree
/// (`dir.sql`): `{module}` is the module id, `{file}` the option's file,
/// `{database}` the catalog database id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptionalSqlSpec {
    /// Where the server artifact keeps the file (`modules/{module}/{file}`).
    pub source: String,
    /// Directory the migration tool reads, owned by the launcher: only the
    /// chosen files are left in it.
    pub target: String,
}

impl ProcessSpec {
    /// The executable on this platform.
    pub fn program(&self) -> String {
        program_path(&self.executable)
    }
}

impl ExtractionStep {
    /// The executable on this platform.
    pub fn program(&self) -> String {
        program_path(&self.executable)
    }
}

impl OptionalSqlSpec {
    pub fn source_path(&self, module: &str, file: &str) -> String {
        self.source
            .replace("{module}", module)
            .replace("{file}", file)
    }
    pub fn target_dir(&self, module: &str, database: &str) -> String {
        self.target
            .replace("{module}", module)
            .replace("{database}", database)
    }
}

/// Path of a program of the server build on this platform: manifests name
/// programs without extension (`bin/worldserver`) and the platform's
/// executable suffix is added (`.exe` on Windows, nothing on Linux; ADR 0031).
pub fn program_path(executable: &str) -> String {
    format!("{executable}{}", std::env::consts::EXE_SUFFIX)
}

/// Directory of the OpenSSL 3 providers (`legacy.so`) bundled next to the
/// programs of a Linux server build (`lib/ossl-modules`, ADR 0031). The
/// bundled `libcrypto` would look in the build machine's module directory,
/// so the servers get it as `OPENSSL_MODULES` when it exists.
pub fn openssl_modules_dir(program: &std::path::Path) -> std::path::PathBuf {
    program
        .parent()
        .unwrap_or_else(|| std::path::Path::new(""))
        .join("lib")
        .join("ossl-modules")
}

/// A command-line tool shipped with the server build.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ToolSpec {
    /// Relative to the instance root, without extension ([`program_path`]).
    pub executable: String,
    pub config_file: String,
}

impl ToolSpec {
    /// The executable on this platform.
    pub fn program(&self) -> String {
        program_path(&self.executable)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComponentRef {
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProcessSpec {
    pub id: String,
    /// Relative to the instance root, without extension ([`program_path`]).
    pub executable: String,
    pub config_file: String,
    pub readiness: Readiness,
    /// Command-line arguments; the working directory is the instance root.
    #[serde(default)]
    pub args: Vec<String>,
    pub stop: StopMethod,
    /// Log lines that mark how far the start went (start progress bar,
    /// ADR 0020), in order; lines that never come are skipped.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub startup: Vec<StartupMilestone>,
}

/// A start phase: when an output line contains `match`, the start is
/// `progress` (0 to 1) of the way.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StartupMilestone {
    #[serde(rename = "match")]
    pub pattern: String,
    pub progress: f32,
    pub label: LocalizedText,
}

impl Eq for StartupMilestone {}

/// How a server process is stopped cleanly (ADR 0011).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum StopMethod {
    /// Close stdin: the process saves and exits at end of input. This also
    /// happens when the launcher dies, since the pipe closes with it.
    #[serde(rename_all = "camelCase")]
    CloseStdin {
        /// Time the shutdown may print nothing before the process is killed
        /// (default 300 s); a shutdown that still logs is never killed.
        #[serde(default)]
        timeout_seconds: Option<u64>,
    },
    /// Kill: only for processes that keep no unsaved state. The process is
    /// killed with the launcher too (Job Object).
    Terminate,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Readiness {
    /// Ready when the named port accepts TCP connections.
    Tcp { port: String },
    /// Ready when a stdout line matches the regular expression.
    LogLine { pattern: String },
}

// ------------------------------------------------------------------ flavor

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FlavorManifest {
    #[serde(rename = "$schema", default, skip_serializing)]
    pub json_schema: Option<String>,
    pub schema_version: u32,
    pub id: String,
    pub emulator: String,
    pub name: LocalizedText,
    pub description: LocalizedText,
    pub source: GitSource,
    pub required_modules: Vec<String>,
}

// ------------------------------------------------------------------ module

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModuleManifest {
    #[serde(rename = "$schema", default, skip_serializing)]
    pub json_schema: Option<String>,
    pub schema_version: u32,
    pub id: String,
    pub emulator: String,
    pub name: LocalizedText,
    pub description: LocalizedText,
    pub category: ModuleCategory,
    pub homepage: String,
    pub license: String,
    pub source: GitSource,
    pub compatible_flavors: Vec<String>,
    #[serde(default)]
    pub requires: Vec<String>,
    #[serde(default)]
    pub conflicts: Vec<String>,
    pub removable: bool,
    pub activation: Activation,
    pub database: ModuleDatabase,
    pub config: ModuleConfig,
    #[serde(default)]
    pub options: Vec<ModuleOption>,
    /// Headings that gather options in the UI (a long list); options in no
    /// group come first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub option_groups: Vec<OptionGroup>,
    #[serde(default)]
    pub assets: Vec<Asset>,
    #[serde(default)]
    pub post_install: Vec<PostInstallStep>,
    /// NPCs the module only defines (a template, placed in game with a GM
    /// command): the launcher places them while the module is enabled
    /// (ADR 0023).
    #[serde(default)]
    pub spawns: Vec<Spawn>,
    /// Bot party the launcher forms for a player in the world through this
    /// module's console commands (ADR 0025).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub party: Option<Party>,
    /// Cleanups the player runs by hand on a stopped realm, after a
    /// confirmation and an automatic backup (ADR 0030).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub maintenance: Vec<MaintenanceAction>,
}

/// A cleanup run by hand (ADR 0030): what it empties, never free SQL.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MaintenanceAction {
    pub id: String,
    pub label: LocalizedText,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub help: Option<LocalizedText>,
    /// What is lost, shown in the confirmation.
    pub warning: LocalizedText,
    pub clear: ClearTable,
}

/// Every row of one table, and the rows of other tables they point to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClearTable {
    /// Emulator database id (`characters`).
    pub database: String,
    pub table: String,
    /// Rows the cleared ones own (the items of auctions), deleted first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub with: Vec<ClearDependent>,
}

/// Rows of `table` whose `column` equals the cleared row's `from` column.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClearDependent {
    pub table: String,
    pub column: String,
    pub from: String,
}

impl ClearTable {
    /// Every name of the cleanup (tables and columns).
    pub fn names(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.table.as_str()).chain(
            self.with
                .iter()
                .flat_map(|d| [d.table.as_str(), d.column.as_str(), d.from.as_str()]),
        )
    }

    /// A plain SQL name: lower-case letters, digits and `_`.
    pub fn plain_name(name: &str) -> bool {
        (1..=64).contains(&name.len())
            && name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    }

    /// The statements, in one transaction, for the database named
    /// `database`: the row count first (its output), then the deletes.
    /// `None` when a name is not plain.
    pub fn sql(&self, database: &str) -> Option<String> {
        if !Self::plain_name(database) || !self.names().all(Self::plain_name) {
            return None;
        }
        let main = format!("`{database}`.`{}`", self.table);
        let mut sql = format!("START TRANSACTION;\nSELECT COUNT(*) FROM {main};\n");
        for dependent in &self.with {
            sql.push_str(&format!(
                "DELETE FROM `{database}`.`{}` WHERE `{}` IN (SELECT `{}` FROM {main});\n",
                dependent.table, dependent.column, dependent.from
            ));
        }
        sql.push_str(&format!("DELETE FROM {main};\nCOMMIT;\n"));
        Some(sql)
    }
}

/// A party of bots: console commands and the classes they accept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Party {
    /// Characters in a party, the player included.
    pub size: u32,
    pub commands: PartyCommands,
    pub classes: Vec<PartyClass>,
}

/// Console command templates; `{player}`, `{class}`, `{spec}` and
/// `{level}` are replaced by checked values.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PartyCommands {
    pub add: String,
    pub remove: String,
    pub list: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PartyClass {
    /// Launcher class id, as in the online character list (`death-knight`).
    pub id: String,
    /// The emulator's class number, as the `MEMBER` replies give it.
    pub class_id: u8,
    /// Class word of the add command.
    pub token: String,
    pub name: LocalizedText,
    /// Lowest level a bot of this class can have.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub min_level: u32,
    pub specs: Vec<PartySpec>,
}

fn one() -> u32 {
    1
}

fn is_one(value: &u32) -> bool {
    *value == 1
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PartySpec {
    /// Premade spec number of the add command.
    pub number: u32,
    pub role: PartyRole,
    pub name: LocalizedText,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PartyRole {
    Tank,
    Healer,
    Dps,
}

/// One NPC of a module, placed at named places of the world.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Spawn {
    /// Creature template id the module's SQL defines.
    pub creature: u32,
    /// Teleport place names of the emulator's world database (AzerothCore
    /// `game_tele.name`, e.g. `Stormwind`): the NPC stands there.
    pub places: Vec<String>,
}

impl Spawn {
    /// A place name safe to quote in SQL: ASCII letters and digits only.
    pub fn valid_place(place: &str) -> bool {
        (1..=64).contains(&place.len()) && place.bytes().all(|b| b.is_ascii_alphanumeric())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ModuleCategory {
    Bots,
    Economy,
    Progression,
    Gameplay,
    QualityOfLife,
    Cosmetic,
    Administration,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Activation {
    /// Active whenever compiled in. Only valid for non-removable modules.
    Always,
    /// Toggled through config keys; CI proves `disable` makes the module inert.
    Config {
        enable: ConfigChanges,
        disable: ConfigChanges,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModuleDatabase {
    /// Name used in dbimport `Updates.AllowedModules`.
    pub dbimport_id: String,
    /// SQL applied even when the module is not chosen: it reads its own
    /// tables while disabled (ADR 0008).
    #[serde(default)]
    pub apply_when_disabled: bool,
    pub touches: Vec<String>,
    #[serde(default)]
    pub extra_databases: Vec<Database>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModuleConfig {
    pub files: Vec<ModuleConfigFile>,
    #[serde(default)]
    pub core_overrides: ConfigChanges,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModuleConfigFile {
    pub file: String,
    pub dist: String,
    #[serde(default)]
    pub defaults: ConfigMap,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfigTarget {
    pub file: String,
    pub key: String,
}

/// Where a boolean or integer option's value goes: a key of a config file,
/// or a column of one row of a content database table, written before each
/// start (ADR 0029).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum OptionTarget {
    Config(ConfigTarget),
    Table(TableTarget),
}

impl OptionTarget {
    pub fn config(&self) -> Option<&ConfigTarget> {
        match self {
            OptionTarget::Config(target) => Some(target),
            OptionTarget::Table(_) => None,
        }
    }
}

/// One column of the row of `table` (in the catalog database `database`)
/// whose columns hold the `where` values.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableTarget {
    pub database: String,
    pub table: String,
    pub column: String,
    #[serde(rename = "where")]
    pub row: BTreeMap<String, i64>,
}

/// Columns a choice sets in one row of a content database table (ADR 0029).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableChange {
    pub database: String,
    pub table: String,
    #[serde(rename = "where")]
    pub row: BTreeMap<String, i64>,
    pub set: BTreeMap<String, i64>,
}

/// One row update the effective option values make (ADR 0029).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableWrite {
    /// Catalog database id.
    pub database: String,
    pub table: String,
    pub row: BTreeMap<String, i64>,
    pub set: BTreeMap<String, i64>,
}

/// A simplified setting shown in the launcher UI. Applied after activation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ModuleOption {
    Boolean {
        id: String,
        label: LocalizedText,
        #[serde(default)]
        help: Option<LocalizedText>,
        target: OptionTarget,
        default: bool,
    },
    Integer {
        id: String,
        label: LocalizedText,
        #[serde(default)]
        help: Option<LocalizedText>,
        target: OptionTarget,
        default: i64,
        #[serde(default)]
        min: Option<i64>,
        #[serde(default)]
        max: Option<i64>,
    },
    /// A decimal value (rates: `1` = upstream speed).
    Number {
        id: String,
        label: LocalizedText,
        #[serde(default)]
        help: Option<LocalizedText>,
        target: ConfigTarget,
        default: f64,
        #[serde(default)]
        min: Option<f64>,
        #[serde(default)]
        max: Option<f64>,
    },
    Choice {
        id: String,
        label: LocalizedText,
        #[serde(default)]
        help: Option<LocalizedText>,
        default: String,
        choices: Vec<OptionChoice>,
    },
    /// An optional SQL file of the module, applied to a content database by
    /// the migration tool while on; turning it off rebuilds that database
    /// (ADR 0027). Its value is a boolean.
    Sql {
        id: String,
        label: LocalizedText,
        #[serde(default)]
        help: Option<LocalizedText>,
        /// Catalog database id (a content database the module touches).
        database: String,
        /// Path in the module repository (packaged in the server artifact).
        file: String,
        default: bool,
        /// Another option of the module that must hold one of some values
        /// for this file to apply (a client patch it needs).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        requires: Option<OptionRequirement>,
    },
}

/// A heading over some options of a module, in that order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptionGroup {
    pub id: String,
    pub label: LocalizedText,
    pub options: Vec<String>,
}

/// `option` (of the same module) must be one of `values` (choice ids, or
/// `true` / `false` for a boolean).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptionRequirement {
    pub option: String,
    pub values: Vec<String>,
}

impl ModuleOption {
    pub fn id(&self) -> &str {
        match self {
            ModuleOption::Boolean { id, .. }
            | ModuleOption::Integer { id, .. }
            | ModuleOption::Number { id, .. }
            | ModuleOption::Choice { id, .. }
            | ModuleOption::Sql { id, .. } => id,
        }
    }

    pub fn default_value(&self) -> OptionValue {
        match self {
            ModuleOption::Boolean { default, .. } | ModuleOption::Sql { default, .. } => {
                OptionValue::Bool(*default)
            }
            ModuleOption::Integer { default, .. } => OptionValue::Integer(*default),
            ModuleOption::Number { default, .. } => OptionValue::Number(*default),
            ModuleOption::Choice { default, .. } => OptionValue::Choice(default.clone()),
        }
    }

    /// Parses a value typed by the player (`true`/`false`/`1`/`0`, a number
    /// in range, or a choice id) and checks it.
    pub fn parse_value(&self, text: &str) -> Result<OptionValue, String> {
        match self {
            ModuleOption::Boolean { .. } | ModuleOption::Sql { .. } => match text {
                "true" | "1" | "on" => Ok(OptionValue::Bool(true)),
                "false" | "0" | "off" => Ok(OptionValue::Bool(false)),
                _ => Err(format!("'{text}' is not true or false")),
            },
            ModuleOption::Integer { min, max, .. } => {
                let n: i64 = text
                    .parse()
                    .map_err(|_| format!("'{text}' is not a whole number"))?;
                if min.is_some_and(|m| n < m) || max.is_some_and(|m| n > m) {
                    return Err(format!(
                        "{n} is out of range ({} to {})",
                        min.map_or("-".into(), |m| m.to_string()),
                        max.map_or("-".into(), |m| m.to_string())
                    ));
                }
                Ok(OptionValue::Integer(n))
            }
            ModuleOption::Number { min, max, .. } => {
                let n: f64 = text
                    .trim()
                    .replace(',', ".")
                    .parse()
                    .ok()
                    .filter(|n: &f64| n.is_finite())
                    .ok_or_else(|| format!("'{text}' is not a number"))?;
                if min.is_some_and(|m| n < m) || max.is_some_and(|m| n > m) {
                    return Err(format!(
                        "{n} is out of range ({} to {})",
                        min.map_or("-".into(), |m| m.to_string()),
                        max.map_or("-".into(), |m| m.to_string())
                    ));
                }
                Ok(OptionValue::Number(n))
            }
            ModuleOption::Choice { choices, .. } => {
                if choices.iter().any(|c| c.id == text) {
                    Ok(OptionValue::Choice(text.to_owned()))
                } else {
                    let ids: Vec<&str> = choices.iter().map(|c| c.id.as_str()).collect();
                    Err(format!("'{text}' is not one of: {}", ids.join(", ")))
                }
            }
        }
    }

    /// The value in force: the chosen one when it fits this option, else
    /// the default (an option whose type or choices changed upstream).
    pub fn effective(&self, chosen: Option<&OptionValue>) -> OptionValue {
        match chosen.and_then(|v| self.fit(v)) {
            Some(v) => v,
            None => self.default_value(),
        }
    }

    /// `value` as a value of this option, if it is one (a whole number is
    /// also a decimal one).
    pub fn fit(&self, value: &OptionValue) -> Option<OptionValue> {
        match (self, value) {
            (ModuleOption::Boolean { .. } | ModuleOption::Sql { .. }, OptionValue::Bool(_)) => {
                Some(value.clone())
            }
            (ModuleOption::Integer { min, max, .. }, OptionValue::Integer(n)) => {
                (!(min.is_some_and(|m| *n < m) || max.is_some_and(|m| *n > m)))
                    .then(|| value.clone())
            }
            (
                ModuleOption::Number { min, max, .. },
                OptionValue::Number(_) | OptionValue::Integer(_),
            ) => {
                let n = match value {
                    OptionValue::Number(n) => *n,
                    OptionValue::Integer(n) => *n as f64,
                    _ => unreachable!(),
                };
                (n.is_finite() && !(min.is_some_and(|m| n < m) || max.is_some_and(|m| n > m)))
                    .then_some(OptionValue::Number(n))
            }
            (ModuleOption::Choice { choices, .. }, OptionValue::Choice(c)) => {
                choices.iter().any(|x| &x.id == c).then(|| value.clone())
            }
            _ => None,
        }
    }
}

/// A module option value chosen by the player (`instance.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum OptionValue {
    Bool(bool),
    Integer(i64),
    Number(f64),
    Choice(String),
}

impl TableTarget {
    fn write(&self, value: i64) -> TableWrite {
        TableWrite {
            database: self.database.clone(),
            table: self.table.clone(),
            row: self.row.clone(),
            set: BTreeMap::from([(self.column.clone(), value)]),
        }
    }
}

impl ModuleManifest {
    /// Assets selected by the effective option values, in manifest order.
    pub fn selected_assets(
        &self,
        values: Option<&std::collections::BTreeMap<String, OptionValue>>,
    ) -> Vec<&Asset> {
        let mut ids: Vec<&str> = Vec::new();
        for option in &self.options {
            if let ModuleOption::Choice { choices, .. } = option {
                let value = option.effective(values.and_then(|v| v.get(option.id())));
                if let OptionValue::Choice(chosen) = value {
                    if let Some(choice) = choices.iter().find(|c| c.id == chosen) {
                        ids.extend(choice.assets.iter().map(String::as_str));
                    }
                }
            }
        }
        self.assets
            .iter()
            .filter(|a| ids.contains(&a.id.as_str()))
            .collect()
    }

    /// The table rows the effective option values set before each start
    /// (ADR 0029), in manifest order; a later write of the same column wins.
    pub fn table_writes(
        &self,
        values: Option<&std::collections::BTreeMap<String, OptionValue>>,
    ) -> Vec<TableWrite> {
        let mut out = Vec::new();
        for option in &self.options {
            let value = option.effective(values.and_then(|v| v.get(option.id())));
            match (option, &value) {
                (
                    ModuleOption::Boolean {
                        target: OptionTarget::Table(t),
                        ..
                    },
                    OptionValue::Bool(b),
                ) => out.push(t.write(i64::from(*b))),
                (
                    ModuleOption::Integer {
                        target: OptionTarget::Table(t),
                        ..
                    },
                    OptionValue::Integer(n),
                ) => out.push(t.write(*n)),
                (ModuleOption::Choice { choices, .. }, OptionValue::Choice(chosen)) => {
                    if let Some(choice) = choices.iter().find(|c| &c.id == chosen) {
                        out.extend(choice.tables.iter().map(|c| TableWrite {
                            database: c.database.clone(),
                            table: c.table.clone(),
                            row: c.row.clone(),
                            set: c.set.clone(),
                        }));
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// The optional SQL files turned on by the effective option values, as
    /// `(database, file)`, in manifest order (ADR 0027). A file whose
    /// requirement is not met is not selected.
    pub fn selected_sql(
        &self,
        values: Option<&std::collections::BTreeMap<String, OptionValue>>,
    ) -> Vec<(&str, &str)> {
        self.options
            .iter()
            .filter_map(|option| match option {
                ModuleOption::Sql {
                    database,
                    file,
                    requires,
                    ..
                } => {
                    let value = option.effective(values.and_then(|v| v.get(option.id())));
                    let met = requires
                        .as_ref()
                        .is_none_or(|r| self.requirement_met(r, values));
                    (value == OptionValue::Bool(true) && met)
                        .then_some((database.as_str(), file.as_str()))
                }
                _ => None,
            })
            .collect()
    }

    /// Whether the effective value of the required option is one of the
    /// required values.
    pub fn requirement_met(
        &self,
        requirement: &OptionRequirement,
        values: Option<&std::collections::BTreeMap<String, OptionValue>>,
    ) -> bool {
        let Some(option) = self.options.iter().find(|o| o.id() == requirement.option) else {
            return false;
        };
        let value = match option.effective(values.and_then(|v| v.get(option.id()))) {
            OptionValue::Bool(b) => b.to_string(),
            OptionValue::Choice(c) => c,
            OptionValue::Integer(n) => n.to_string(),
            OptionValue::Number(n) => n.to_string(),
        };
        requirement.values.contains(&value)
    }

    /// Options turned on (away from their default) while their requirement
    /// is not met, as `(option, required option)`.
    pub fn unmet_requirements(
        &self,
        values: Option<&std::collections::BTreeMap<String, OptionValue>>,
    ) -> Vec<(&str, &str)> {
        self.options
            .iter()
            .filter_map(|option| match option {
                ModuleOption::Sql {
                    requires: Some(requirement),
                    ..
                } => {
                    let value = option.effective(values.and_then(|v| v.get(option.id())));
                    (value != option.default_value() && !self.requirement_met(requirement, values))
                        .then_some((option.id(), requirement.option.as_str()))
                }
                _ => None,
            })
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptionChoice {
    pub id: String,
    pub label: LocalizedText,
    #[serde(default)]
    pub help: Option<LocalizedText>,
    #[serde(default)]
    pub assets: Vec<String>,
    #[serde(default)]
    pub config: ConfigChanges,
    /// Table rows this choice sets before each start (ADR 0029).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tables: Vec<TableChange>,
}

/// Optional files a module ships in its own repository (client MPQ patches,
/// server DBC overrides). Downloaded from the module's pinned commit and
/// verified by sha256, never re-hosted (like server data, ADR 0006).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Asset {
    pub id: String,
    pub source: AssetSource,
    /// Archive members copied into the client patch directory (tracked,
    /// removed again when the choice changes).
    #[serde(default)]
    pub client: Vec<AssetFile>,
    /// Archive members overlaid on the instance's server data directory.
    #[serde(default)]
    pub server: Vec<AssetFile>,
    /// Archive folders installed as client add-ons (`from` = a folder of
    /// the archive, `to` = the add-on's folder name), ADR 0020.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub addons: Vec<AssetFile>,
}

/// An archive (`.zip` or `.7z`): a file of the module repository at its
/// pinned commit (`path`), the archive GitHub makes of another
/// repository at a pinned commit (`repository` + `commit`, a `.zip`), or
/// a `.zip` attached to a GitHub release (`url`, ADR 0036).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssetSource {
    /// Path in the module repository.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Another GitHub repository (`https://github.com/<owner>/<repo>`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
    /// Full commit of `repository`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// A GitHub release file (`https://github.com/<owner>/<repo>/releases/download/...`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    pub size: u64,
    pub sha256: String,
}

impl AssetSource {
    /// Download URL; `module` is the repository of the module declaring it.
    pub fn url(&self, module: &GitSource) -> Option<String> {
        match (&self.path, &self.repository, &self.commit, &self.url) {
            (Some(path), None, None, None) => module.raw_url(path),
            _ => self.standalone_url(),
        }
    }

    /// Download URL of an asset that needs no module repository (a
    /// client's controller set, ADR 0036): `repository` + `commit` or a
    /// release `url`.
    pub fn standalone_url(&self) -> Option<String> {
        match (&self.path, &self.repository, &self.commit, &self.url) {
            (None, None, None, Some(url)) => Self::release_url(url),
            (None, Some(repo), Some(commit), None) => {
                let repo = repo.strip_prefix("https://github.com/")?;
                let repo = repo.trim_end_matches('/').trim_end_matches(".git");
                Some(format!("https://github.com/{repo}/archive/{commit}.zip"))
            }
            _ => None,
        }
    }

    /// Only GitHub release files.
    fn release_url(url: &str) -> Option<String> {
        let rest = url.strip_prefix("https://github.com/")?;
        let parts: Vec<&str> = rest.split('/').collect();
        let ok = parts.len() == 6
            && parts[2] == "releases"
            && parts[3] == "download"
            && parts.iter().all(|p| !p.is_empty() && *p != "..")
            && parts[5].ends_with(".zip");
        ok.then(|| url.to_string())
    }

    /// Whether the archive is a 7-Zip one (else a ZIP).
    pub fn is_seven_zip(&self) -> bool {
        self.path.as_deref().is_some_and(|p| p.ends_with(".7z"))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssetFile {
    /// Member of the archive.
    pub from: String,
    /// Destination, relative to the client patch directory or the server
    /// data directory (`/` separators).
    pub to: String,
}

impl GitSource {
    /// Download URL of one file of the repository at the pinned commit.
    /// Only GitHub repositories are supported.
    pub fn raw_url(&self, path: &str) -> Option<String> {
        let repo = self.repo.strip_prefix("https://github.com/")?;
        let repo = repo.trim_end_matches('/').trim_end_matches(".git");
        Some(format!(
            "https://raw.githubusercontent.com/{repo}/{}/{path}",
            self.commit
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "step", rename_all = "kebab-case", deny_unknown_fields)]
pub enum PostInstallStep {
    #[serde(rename_all = "camelCase")]
    CreateAccount {
        #[serde(rename = "as")]
        binding: String,
        username: String,
        #[serde(default)]
        gm_level: u8,
    },
    CreateCharacter {
        #[serde(rename = "as")]
        binding: String,
        account: String,
        name: String,
        #[serde(default)]
        race: Option<String>,
        #[serde(default)]
        class: Option<String>,
    },
    SetConfig {
        values: ConfigChanges,
    },
}

// ------------------------------------------------------------------ client

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClientManifest {
    #[serde(rename = "$schema", default, skip_serializing)]
    pub json_schema: Option<String>,
    pub schema_version: u32,
    pub id: String,
    pub name: LocalizedText,
    pub game: Game,
    pub branding: Branding,
    pub version: String,
    pub build: u32,
    pub detection: ClientDetection,
    pub locales: Vec<String>,
    pub realmlist: Realmlist,
    /// The settings line that picks the game's language among the installed
    /// ones (3.3.5a: `SET locale "frFR"` in `WTF/Config.wtf`), written
    /// before every launch with the language the player chose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale_setting: Option<LocaleSetting>,
    pub patches: DirectoryRef,
    #[serde(default)]
    pub cache: Option<DirectoryRef>,
    /// Where add-ons go (`Interface/AddOns`), when the client has them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub addons: Option<DirectoryRef>,
    /// Playing with a controller (ADR 0036): add-ons and a mapper program,
    /// turned on per computer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub controller: Option<Controller>,
    /// Pre-extracted data for the emulators of this client, unless an
    /// emulator extracts its own (`dataExtraction`, ADR 0024).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_data: Option<ServerData>,
}

/// Controller play of a client (ADR 0036): add-on archives and the program
/// that turns the controller into the keys the add-ons expect. The program
/// starts the game (`{game}` in its arguments) and ends with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Controller {
    pub assets: Vec<Asset>,
    pub mapper: Mapper,
    /// The add-ons' first-start settings, matching the mapper's keys.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<ControllerSetup>,
}

/// A small add-on the launcher writes (ADR 0036): loaded before the
/// controller add-ons (its folder name sorts first), it gives their saved
/// settings a value when they have none yet, so they skip their setup
/// screens. A player's own settings, once saved, replace it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ControllerSetup {
    /// Folder name of the add-on (e.g. `!RealmKeeperController`).
    pub addon: String,
    /// The client's add-on interface version (`## Interface:`).
    pub interface: String,
    /// Saved variable (a Lua global) -> its first value.
    pub saved_variables: BTreeMap<String, LuaValue>,
}

/// A value written into a Lua file: what add-on settings hold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum LuaValue {
    Bool(bool),
    Integer(i64),
    Text(String),
    Table(BTreeMap<String, LuaValue>),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Mapper {
    /// The asset holding the program.
    pub asset: String,
    /// The program inside that archive (`/` separators).
    pub program: String,
    /// Its arguments; `{game}` = the game executable as the program sees it.
    pub arguments: Vec<String>,
    pub license: String,
}

/// Presentation of a client in the launcher. Emblems are original artwork
/// bundled with the launcher, never Blizzard logos.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Branding {
    pub short_name: LocalizedText,
    pub emblem: String,
    pub accent: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Game {
    Wow,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClientDetection {
    pub executable: String,
    pub build: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Realmlist {
    /// Path template; `{locale}` is replaced.
    pub file: String,
    /// Line template; `{address}` is replaced.
    pub line: String,
    /// A settings file where the client also saves the address: its lines
    /// starting with `prefix` (any case) are rewritten when the file exists.
    #[serde(default)]
    pub saved: Option<SavedSetting>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedSetting {
    pub file: String,
    pub prefix: String,
    /// Line template; `{address}` is replaced.
    pub line: String,
}

/// A settings line written whether or not the file already has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocaleSetting {
    pub file: String,
    pub prefix: String,
    /// Line template; `{locale}` is replaced.
    pub line: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DirectoryRef {
    pub directory: String,
}

/// Pre-extracted server data, downloaded from the pinned upstream release and
/// verified by sha256. Never re-hosted by the project (ADR 0006).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServerData {
    pub url: String,
    pub version: String,
    pub size: u64,
    /// Approximate size once unpacked (free-space check).
    #[serde(
        rename = "unpackedSize",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub unpacked_size: Option<u64>,
    pub sha256: String,
    pub contents: Vec<String>,
}

/// Server data made on the player's machine from their own client, by
/// tools of the server build (ADR 0024): nothing derived from the game is
/// ever downloaded or shared. Each step runs in the output directory, so the
/// client folder is only read.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DataExtraction {
    /// Format of the extracted files: a new value (new extractor output)
    /// makes a new folder in the store; realms keep the one they use.
    pub version: String,
    /// The client must have this locale (the server reads its DBC files).
    pub locale: String,
    /// Longest client path the tools accept (fixed-size buffers).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_client_path: Option<usize>,
    /// Approximate size of the result (free-space check).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unpacked_size: Option<u64>,
    /// Run in order; each one is resumable as a whole.
    pub steps: Vec<ExtractionStep>,
    /// Intermediate directories removed once every step is done.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub remove: Vec<String>,
    /// Top-level directories of the result (what `DataDir` must hold).
    pub contents: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExtractionStep {
    pub id: String,
    /// Relative to the instance root (a tool of the server build), without
    /// extension ([`program_path`]).
    pub executable: String,
    /// `${client.root}`, `${client.data}` (its `Data` folder) and
    /// `${cpu.count}` are replaced; paths are relative to the output.
    #[serde(default)]
    pub args: Vec<String>,
    /// Directories to create in the output before the step runs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub create: Vec<String>,
    /// Share of the whole extraction time, for the progress bar.
    pub weight: f64,
    pub label: LocalizedText,
}

/// Placeholders an [`ExtractionStep`] may use.
pub const EXTRACTION_PLACEHOLDERS: &[&str] = &["client.root", "client.data", "cpu.count"];

/// Where an emulator's server data comes from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ServerDataSource<'a> {
    /// Downloaded from the client manifest's pinned release (ADR 0006).
    Download(&'a ServerData),
    /// Made from the player's client (ADR 0024).
    Extract(&'a DataExtraction),
}

impl ServerDataSource<'_> {
    /// Folder name under `server-data/<client>/` in the store.
    pub fn folder(&self, emulator: &str) -> String {
        match self {
            Self::Download(data) => data.version.clone(),
            Self::Extract(extraction) => format!("extract-{emulator}-{}", extraction.version),
        }
    }

    /// Approximate unpacked size, when known.
    pub fn unpacked_size(&self) -> Option<u64> {
        match self {
            Self::Download(data) => data.unpacked_size,
            Self::Extract(extraction) => extraction.unpacked_size,
        }
    }
}

// --------------------------------------------------------------- component

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComponentManifest {
    #[serde(rename = "$schema", default, skip_serializing)]
    pub json_schema: Option<String>,
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    pub kind: ComponentKind,
    pub version: String,
    #[serde(default)]
    pub channel: Option<String>,
    pub license: String,
    pub homepage: String,
    /// Keyed by `<os>-<arch>`, e.g. `windows-x86_64`.
    pub platforms: BTreeMap<String, PlatformBuild>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ComponentKind {
    Database,
    Runtime,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlatformBuild {
    pub upstream: String,
    pub size: u64,
    /// Approximate size once unpacked (free-space check).
    #[serde(
        rename = "unpackedSize",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub unpacked_size: Option<u64>,
    pub sha256: String,
    pub executables: BTreeMap<String, String>,
    /// Libraries the download expects from the system but some systems lack
    /// (ADR 0031), copied into the unpacked component.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extras: Vec<ComponentExtra>,
}

/// An official package of another distribution whose files complete a
/// component (ADR 0031): downloaded from its permanent upstream URL, never
/// re-hosted, verified by size and sha256.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComponentExtra {
    pub upstream: String,
    pub size: u64,
    pub sha256: String,
    pub format: PackageFormat,
    /// Regular file in the package (no leading `./`) -> destination relative
    /// to the component root.
    pub files: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PackageFormat {
    /// `ar` archive holding `data.tar.{xz,zst,gz}`.
    Deb,
}

#[cfg(test)]
mod maintenance_tests {
    use super::*;

    fn auctions() -> ClearTable {
        ClearTable {
            database: "characters".into(),
            table: "auctionhouse".into(),
            with: vec![ClearDependent {
                table: "item_instance".into(),
                column: "guid".into(),
                from: "itemguid".into(),
            }],
        }
    }

    #[test]
    fn clear_table_counts_then_deletes_dependents_first_in_one_transaction() {
        let sql = auctions().sql("acore_characters").unwrap();
        assert_eq!(
            sql,
            "START TRANSACTION;\n\
             SELECT COUNT(*) FROM `acore_characters`.`auctionhouse`;\n\
             DELETE FROM `acore_characters`.`item_instance` WHERE `guid` IN (SELECT `itemguid` FROM `acore_characters`.`auctionhouse`);\n\
             DELETE FROM `acore_characters`.`auctionhouse`;\n\
             COMMIT;\n"
        );
    }

    #[test]
    fn clear_table_refuses_names_that_are_not_plain() {
        let mut bad = auctions();
        bad.with[0].column = "guid`; DROP DATABASE x; --".into();
        assert!(bad.sql("acore_characters").is_none());
        assert!(auctions().sql("acore characters").is_none());
    }
}
