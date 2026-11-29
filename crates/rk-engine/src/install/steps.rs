//! Instance steps: database lifecycle, config rendering, server tools.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;

use sha2::{Digest, Sha256};

use super::config::ConfigFilePlan;
use crate::{fsutil, EngineError, Step, StepContext, StepError, StepFuture};

/// Marker in the database root: which execution created it (undo removes the
/// database only when this execution did, never an existing instance's).
const CREATED_BY: &str = "created-by";

/// `db-init`: initialises the instance's private MySQL (root password, my.ini).
///
/// Refuses a database it did not create. `undo` stops it and deletes it only
/// if this execution created it: a new instance holds no player data yet.
pub struct DbInit {
    pub db: Arc<rk_db::Instance>,
}

impl<C: Sync> Step<C> for DbInit {
    fn id(&self) -> &str {
        "db-init"
    }
    fn kind(&self) -> &str {
        "db-init"
    }
    fn fingerprint(&self) -> String {
        format!(
            "{} port {}",
            self.db.root().display(),
            self.db.settings().port
        )
    }
    fn run<'a>(&'a self, cx: &'a StepContext<'a, C>) -> StepFuture<'a> {
        Box::pin(async move {
            claim(&self.db, cx.run_id())?;
            if self.db.is_initialized() {
                return Ok(()); // ours, finished before an interruption
            }
            Ok(self.db.initialize().await?)
        })
    }
    fn undo<'a>(&'a self, cx: &'a StepContext<'a, C>) -> StepFuture<'a> {
        Box::pin(async move { release(&self.db, cx.run_id()).await })
    }
}

/// Marks the database root as created by `run_id`. Refuses a database (or a
/// root) that another execution created: an existing instance's database,
/// which may hold player data, is never overwritten.
fn claim(db: &rk_db::Instance, run_id: &str) -> Result<(), StepError> {
    let root = db.root();
    let marker = root.join(CREATED_BY);
    if std::fs::read_to_string(&marker).is_ok_and(|r| r == run_id) {
        return Ok(());
    }
    let occupied = db.datadir().exists() || db.is_initialized();
    if occupied {
        return Err(Box::new(EngineError::InvalidOperation(format!(
            "a database already exists in {}; it is never overwritten",
            root.display()
        ))));
    }
    std::fs::create_dir_all(root).map_err(EngineError::io(root))?;
    Ok(fsutil::write_atomic(&marker, run_id.as_bytes())?)
}

/// Undo of [`claim`]: stops and deletes the database only if `run_id`
/// created it (a new instance holds no player data yet).
async fn release(db: &rk_db::Instance, run_id: &str) -> Result<(), StepError> {
    let marker = db.root().join(CREATED_BY);
    if std::fs::read_to_string(&marker).is_ok_and(|r| r == run_id) {
        db.stop().await?;
        fsutil::remove_dir_all(db.root())?;
    }
    Ok(())
}

/// `db-claim`: reserves the database root for a restore from a snapshot
/// (ADR 0009), with the same rule as [`DbInit`]. Comes before the
/// extraction, so a snapshot never replaces an existing database.
pub struct DbClaim {
    pub db: Arc<rk_db::Instance>,
}

impl<C: Sync> Step<C> for DbClaim {
    fn id(&self) -> &str {
        "db-claim"
    }
    fn kind(&self) -> &str {
        "db-claim"
    }
    fn fingerprint(&self) -> String {
        self.db.root().display().to_string()
    }
    fn run<'a>(&'a self, cx: &'a StepContext<'a, C>) -> StepFuture<'a> {
        Box::pin(async move { claim(&self.db, cx.run_id()) })
    }
    fn undo<'a>(&'a self, cx: &'a StepContext<'a, C>) -> StepFuture<'a> {
        Box::pin(async move { release(&self.db, cx.run_id()).await })
    }
}

/// `db-adopt`: takes over the extracted snapshot (new root password, first
/// start with an init file). Leaves MySQL running, like `db-start`.
pub struct DbAdopt {
    pub db: Arc<rk_db::Instance>,
}

impl<C: Sync> Step<C> for DbAdopt {
    fn id(&self) -> &str {
        "db-adopt"
    }
    fn kind(&self) -> &str {
        "db-adopt"
    }
    fn fingerprint(&self) -> String {
        format!(
            "{} port {}",
            self.db.root().display(),
            self.db.settings().port
        )
    }
    fn run<'a>(&'a self, _cx: &'a StepContext<'a, C>) -> StepFuture<'a> {
        Box::pin(async move {
            if self.db.is_initialized() {
                return Ok(self.db.start().await?); // adopted before an interruption
            }
            Ok(self.db.adopt().await?)
        })
    }
    fn undo<'a>(&'a self, _cx: &'a StepContext<'a, C>) -> StepFuture<'a> {
        Box::pin(async move { Ok(self.db.stop().await?) })
    }
}

/// `db-start`: starts MySQL; `undo` stops it cleanly.
pub struct DbStart {
    pub db: Arc<rk_db::Instance>,
}

impl<C: Sync> Step<C> for DbStart {
    fn id(&self) -> &str {
        "db-start"
    }
    fn kind(&self) -> &str {
        "db-start"
    }
    fn run<'a>(&'a self, _cx: &'a StepContext<'a, C>) -> StepFuture<'a> {
        Box::pin(async move { Ok(self.db.start().await?) })
    }
    fn undo<'a>(&'a self, _cx: &'a StepContext<'a, C>) -> StepFuture<'a> {
        Box::pin(async move { Ok(self.db.stop().await?) })
    }
}

/// `db-provision`: creates the databases and the service account.
pub struct DbProvision {
    pub db: Arc<rk_db::Instance>,
    pub databases: Vec<String>,
    pub user: String,
    pub password: String,
}

impl<C: Sync> Step<C> for DbProvision {
    fn id(&self) -> &str {
        "db-provision"
    }
    fn kind(&self) -> &str {
        "db-provision"
    }
    fn fingerprint(&self) -> String {
        // The password is not part of the plan identity (and never journaled).
        format!("{} as {}", self.databases.join(","), self.user)
    }
    fn run<'a>(&'a self, _cx: &'a StepContext<'a, C>) -> StepFuture<'a> {
        Box::pin(async move {
            for name in &self.databases {
                self.db.create_database(name).await?;
            }
            let names: Vec<&str> = self.databases.iter().map(String::as_str).collect();
            Ok(self
                .db
                .ensure_user(&self.user, &self.password, &names)
                .await?)
        })
    }
}

/// `db-stop`: clean shutdown at the end of the operation.
pub struct DbStop {
    pub db: Arc<rk_db::Instance>,
}

impl<C: Sync> Step<C> for DbStop {
    fn id(&self) -> &str {
        "db-stop"
    }
    fn kind(&self) -> &str {
        "db-stop"
    }
    fn run<'a>(&'a self, _cx: &'a StepContext<'a, C>) -> StepFuture<'a> {
        Box::pin(async move { Ok(self.db.stop().await?) })
    }
}

/// `db-backup`: dumps the instance's databases before a migration
/// (principle 4). The dump is kept after success (it holds player data).
///
/// `undo` puts every database back as it was: each one is dropped, then the
/// dump recreates it (dropping first also removes tables a newer migration
/// created). Resumable: a finished dump is not made again.
pub struct DbBackup {
    pub db: Arc<rk_db::Instance>,
    pub databases: Vec<String>,
    pub out: PathBuf,
}

impl<C: Sync> Step<C> for DbBackup {
    fn id(&self) -> &str {
        "db-backup"
    }
    fn kind(&self) -> &str {
        "db-backup"
    }
    fn fingerprint(&self) -> String {
        format!("{:?} {:?}", self.databases, self.out)
    }
    /// `out` only exists while the operation is in flight: `finalize` renames
    /// it with a timestamp and a successful `undo` deletes it. A file found
    /// here is therefore this operation's own dump (written atomically, so
    /// complete), never a stale one that would lose later play on rollback.
    fn run<'a>(&'a self, _cx: &'a StepContext<'a, C>) -> StepFuture<'a> {
        Box::pin(async move {
            if self.out.is_file() {
                return Ok(());
            }
            if let Some(dir) = self.out.parent() {
                std::fs::create_dir_all(dir).map_err(EngineError::io(dir))?;
            }
            let databases: Vec<&str> = self.databases.iter().map(String::as_str).collect();
            Ok(self.db.backup(&databases, &self.out).await?)
        })
    }
    fn undo<'a>(&'a self, _cx: &'a StepContext<'a, C>) -> StepFuture<'a> {
        Box::pin(async move {
            if !self.out.is_file() {
                return Ok(()); // nothing was changed after a missing dump
            }
            self.db.start().await?;
            for name in &self.databases {
                rk_db::validate_identifier(name)?;
                self.db
                    .execute(&format!("DROP DATABASE IF EXISTS `{name}`;"))
                    .await?;
            }
            self.db.restore(&self.out).await?;
            // The databases now hold exactly this dump: drop it, so that a
            // later attempt dumps the state of that time.
            std::fs::remove_file(&self.out).map_err(EngineError::io(&self.out))?;
            Ok(())
        })
    }
    /// Keeps the dump under a unique name (`<name>-<unix seconds>.sql`).
    fn finalize<'a>(&'a self, _cx: &'a StepContext<'a, C>) -> StepFuture<'a> {
        Box::pin(async move {
            if !self.out.is_file() {
                return Ok(()); // finalize resumed after the rename
            }
            let secs = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            let stem = self
                .out
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let kept = self.out.with_file_name(format!("{stem}-{secs}.sql"));
            std::fs::rename(&self.out, &kept).map_err(EngineError::io(&self.out))?;
            Ok(())
        })
    }
}

/// `db-restore`: puts the player databases back as a dump holds them
/// (backup restore). Each one is dropped, created empty and refilled with
/// its own statements of the dump; the content databases are left alone,
/// the following dbimport migrates the result to the current build.
///
/// Only the databases the dump really contains are touched, so a dump
/// without one never empties it. The dump may come from another computer:
/// it is replayed as the realm's service account (`user`), never as root
/// (see [`rk_db::Instance::restore_database`]). Rerunning it from the
/// start is the resume; `undo` is the job of the `db-backup` made before it.
///
/// The realm's own tables (`keep`, manifest `realmTables`: the realm list)
/// are saved first and put back after: they describe this realm, not the
/// players, and a backup from another server may lack them (ADR 0026). The
/// saved copy outlives an interruption, so a resume puts back the realm's
/// tables, not the half-restored ones.
pub struct DbRestore {
    pub db: Arc<rk_db::Instance>,
    pub databases: Vec<String>,
    pub dump: PathBuf,
    pub user: String,
    pub password: String,
    /// Database name -> its realm tables.
    pub keep: Vec<(String, Vec<String>)>,
    /// Where the realm tables wait during the restore.
    pub scratch: PathBuf,
}

impl<C: Sync> Step<C> for DbRestore {
    fn id(&self) -> &str {
        "db-restore"
    }
    fn kind(&self) -> &str {
        "db-restore"
    }
    fn fingerprint(&self) -> String {
        format!("{:?} {:?}", self.databases, self.dump)
    }
    fn run<'a>(&'a self, _cx: &'a StepContext<'a, C>) -> StepFuture<'a> {
        Box::pin(async move {
            let held = rk_db::dump_databases(&self.dump)?;
            let missing: Vec<&String> = self
                .databases
                .iter()
                .filter(|d| !held.contains(d))
                .collect();
            if !missing.is_empty() {
                return Err(format!(
                    "the backup {} does not contain {missing:?}",
                    self.dump.display()
                )
                .into());
            }
            for name in &self.databases {
                rk_db::validate_identifier(name)?;
                let tables = self
                    .keep
                    .iter()
                    .find(|(db, _)| db == name)
                    .map(|(_, tables)| tables.as_slice())
                    .unwrap_or_default();
                let saved = self.scratch.join(format!("realm-tables-{name}.sql"));
                if !tables.is_empty() && !saved.exists() {
                    std::fs::create_dir_all(&self.scratch)?;
                    self.db.dump_tables(name, tables, &saved).await?;
                }
                self.db
                    .execute(&format!("DROP DATABASE IF EXISTS `{name}`;"))
                    .await?;
                self.db.create_database(name).await?;
                self.db
                    .restore_database(&self.dump, name, &self.user, &self.password)
                    .await?;
                if !tables.is_empty() {
                    for table in tables {
                        rk_db::validate_identifier(table)?;
                        self.db
                            .execute(&format!("DROP TABLE IF EXISTS `{name}`.`{table}`;"))
                            .await?;
                    }
                    self.db.restore_tables(&saved, name).await?;
                    std::fs::remove_file(&saved)?;
                }
            }
            // Left only when empty.
            let _ = std::fs::remove_dir(&self.scratch);
            Ok(())
        })
    }
    /// The databases come back with the `db-backup` undo; a saved copy of
    /// the realm tables must not outlive this attempt (a later restore
    /// would put back a stale one).
    fn undo<'a>(&'a self, _cx: &'a StepContext<'a, C>) -> StepFuture<'a> {
        Box::pin(async move {
            match std::fs::remove_dir_all(&self.scratch) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
                _ => Ok(()),
            }
        })
    }
}

/// `regenerate-<database>`: empties a content database (never one with
/// `playerData`) so that the following dbimport rebuilds it from the base
/// SQL and the remaining modules' SQL (ADR 0003, module removal).
///
/// The tables are moved, not dropped: one atomic `RENAME TABLE` into
/// `<name>_rk_previous`, which is instant whatever their size. `undo` puts
/// them back (after dropping what dbimport wrote), `finalize` drops the old
/// copy. Resumable: the state of the two schemas tells how far it went.
pub struct DbRegenerate {
    pub db: Arc<rk_db::Instance>,
    pub database: String,
    id: String,
}

impl DbRegenerate {
    pub fn new(db: Arc<rk_db::Instance>, database: impl Into<String>) -> Self {
        let database = database.into();
        Self {
            id: format!("regenerate-{database}"),
            db,
            database,
        }
    }

    fn previous(&self) -> String {
        format!("{}_rk_previous", self.database)
    }

    async fn tables(&self, schema: &str) -> Result<Vec<String>, StepError> {
        let out = self
            .db
            .execute(&format!(
                "SELECT TABLE_NAME FROM information_schema.TABLES \
                 WHERE TABLE_SCHEMA = '{schema}' ORDER BY TABLE_NAME;"
            ))
            .await?;
        let tables: Vec<String> = out.lines().map(str::to_owned).collect();
        if let Some(bad) = tables.iter().find(|t| t.contains('`')) {
            return Err(format!("unexpected table name {bad:?} in {schema}").into());
        }
        Ok(tables)
    }

    /// One statement, so all tables move or none does.
    async fn move_tables(&self, from: &str, to: &str) -> Result<(), StepError> {
        let tables = self.tables(from).await?;
        if tables.is_empty() {
            return Ok(());
        }
        let pairs: Vec<String> = tables
            .iter()
            .map(|t| format!("`{from}`.`{t}` TO `{to}`.`{t}`"))
            .collect();
        self.db
            .execute(&format!(
                "SET FOREIGN_KEY_CHECKS = 0;\nRENAME TABLE {};\n",
                pairs.join(", ")
            ))
            .await?;
        Ok(())
    }
}

impl<C: Sync> Step<C> for DbRegenerate {
    fn id(&self) -> &str {
        &self.id
    }
    fn kind(&self) -> &str {
        "db-regenerate"
    }
    fn fingerprint(&self) -> String {
        self.database.clone()
    }
    fn run<'a>(&'a self, _cx: &'a StepContext<'a, C>) -> StepFuture<'a> {
        Box::pin(async move {
            rk_db::validate_identifier(&self.database)?;
            let (name, previous) = (&self.database, self.previous());
            let kept = self.tables(&previous).await?;
            let current = self.tables(name).await?;
            match (kept.is_empty(), current.is_empty()) {
                // Moved before a crash; dbimport has not run yet (a later
                // step, so it only runs once this one is done).
                (false, true) => Ok(()),
                // A copy left by an earlier, completed regeneration whose
                // cleanup failed: older than the live tables, drop it.
                (false, false) => {
                    self.db
                        .execute(&format!("DROP DATABASE `{previous}`;"))
                        .await?;
                    self.db.create_database(&previous).await?;
                    self.move_tables(name, &previous).await
                }
                (true, _) => {
                    self.db.create_database(&previous).await?;
                    self.move_tables(name, &previous).await
                }
            }
        })
    }
    fn undo<'a>(&'a self, _cx: &'a StepContext<'a, C>) -> StepFuture<'a> {
        Box::pin(async move {
            let (name, previous) = (&self.database, self.previous());
            // A rollback may resume after a restart, with MySQL stopped.
            self.db.start().await?;
            if self.tables(&previous).await?.is_empty() {
                return Ok(()); // never moved
            }
            // What dbimport rebuilt goes; the original tables come back.
            self.db.execute(&format!("DROP DATABASE `{name}`;")).await?;
            self.db.create_database(name).await?;
            self.move_tables(&previous, name).await?;
            self.db
                .execute(&format!("DROP DATABASE `{previous}`;"))
                .await?;
            Ok(())
        })
    }
    fn finalize<'a>(&'a self, _cx: &'a StepContext<'a, C>) -> StepFuture<'a> {
        Box::pin(async move {
            // Runs after db-stop: start MySQL for the cleanup, stop it again.
            let was_running = self.db.ping().await;
            self.db.start().await?;
            let dropped = self
                .db
                .execute(&format!("DROP DATABASE IF EXISTS `{}`;", self.previous()))
                .await;
            if !was_running {
                self.db.stop().await?;
            }
            dropped?;
            Ok(())
        })
    }
}

/// `render-config`: renders every config file into `configs/`.
///
/// Reads each `.conf.dist` from the build (`dist_dir`), applies the layers
/// with `rk_conf::render` into `configs.rk-staging/`, then replaces the
/// files of `configs/` one by one (each atomically) and removes those no
/// longer rendered. The directory itself is never renamed: on Windows that
/// fails while anything holds a handle inside it (an editor, a terminal or
/// an Explorer window in the folder, an antivirus), which players do when
/// they read their configs. A copy of `configs/` from before this execution
/// (`configs.rk-previous/`, owner `configs.rk-owner`) brings it back on
/// undo. A copy of what was written is kept in `configs/.rk-rendered/`, the
/// reference for importing hand edits later (`rk_conf::manual_changes`).
pub struct RenderConfigs {
    pub dist_dir: PathBuf,
    pub target: PathBuf,
    pub files: Vec<ConfigFilePlan>,
    /// `bindings.json` of the instance: expands `set-config` placeholders
    /// at run time (they are only known once post-install steps have run).
    pub bindings: Option<PathBuf>,
    /// A file whose `.conf.dist` the build lacks keeps its current copy
    /// instead of failing: the realm's build is older than the catalog (a
    /// module it does not have yet). Only for a restore, which must work
    /// before a server update; other changes need the matching build.
    pub keep_missing: bool,
}

impl RenderConfigs {
    fn sibling(&self, suffix: &str) -> PathBuf {
        let mut name = self.target.file_name().unwrap_or_default().to_owned();
        name.push(suffix);
        self.target.with_file_name(name)
    }

    /// The copy from before this execution belongs to run `run`.
    fn owned(&self, run: &str) -> bool {
        std::fs::read_to_string(self.sibling(".rk-owner")).is_ok_and(|owner| owner == run)
    }

    /// Keeps a copy of `configs/` for undo, once per execution. A copy left
    /// by another execution is settled first: dropped, or put back if
    /// `configs/` is missing (never lose both).
    fn keep_previous(&self, run: &str) -> Result<(), StepError> {
        let (previous, owner) = (self.sibling(".rk-previous"), self.sibling(".rk-owner"));
        if self.owned(run) && previous.is_dir() {
            return Ok(());
        }
        self.settle()?;
        let partial = self.sibling(".rk-previous-partial");
        fsutil::remove_dir_all(&partial)?;
        std::fs::create_dir_all(&partial).map_err(EngineError::io(&partial))?;
        if self.target.is_dir() {
            copy_tree(&self.target, &partial)?;
        } else {
            fsutil::write_atomic(&partial.join(".rk-created"), b"")?;
        }
        fsutil::rename(&partial, &previous)?;
        fsutil::write_atomic(&owner, run.as_bytes())?;
        Ok(())
    }

    fn settle(&self) -> Result<(), StepError> {
        let previous = self.sibling(".rk-previous");
        if previous.is_dir() && !self.target.exists() && !previous.join(".rk-created").exists() {
            std::fs::create_dir_all(&self.target).map_err(EngineError::io(&self.target))?;
            sync_tree(&previous, &self.target)?;
        }
        fsutil::remove_dir_all(&previous)?;
        fsutil::remove_dir_all(&self.sibling(".rk-previous-partial"))?;
        fsutil::remove_file(&self.sibling(".rk-owner"))?;
        Ok(())
    }

    fn render_into(&self, staging: &Path) -> Result<(), StepError> {
        let bindings = match &self.bindings {
            Some(path) => super::bindings::Bindings::load(path)?,
            None => Default::default(),
        };
        for plan in &self.files {
            let layers = bindings.resolve(&plan.layers)?;
            let dist = self.dist_dir.join(&plan.dist);
            let text = match std::fs::read_to_string(&dist) {
                Ok(text) => text,
                Err(e) if self.keep_missing && e.kind() == std::io::ErrorKind::NotFound => {
                    for file in [
                        PathBuf::from(&plan.file),
                        Path::new(".rk-rendered").join(&plan.file),
                    ] {
                        let (from, to) = (self.target.join(&file), staging.join(&file));
                        if from.exists() {
                            if let Some(parent) = to.parent() {
                                std::fs::create_dir_all(parent).map_err(EngineError::io(parent))?;
                            }
                            std::fs::copy(&from, &to).map_err(EngineError::io(&from))?;
                        }
                    }
                    continue;
                }
                Err(e) => {
                    return Err(EngineError::io(&dist)(std::io::Error::new(
                        e.kind(),
                        format!("missing from the server build: {e}"),
                    ))
                    .into())
                }
            };
            let rendered = rk_conf::render(&text, &layers)?;
            for out in [
                staging.join(&plan.file),
                staging.join(".rk-rendered").join(&plan.file),
            ] {
                if let Some(parent) = out.parent() {
                    std::fs::create_dir_all(parent).map_err(EngineError::io(parent))?;
                }
                fsutil::write_atomic(&out, rendered.text.as_bytes())?;
            }
        }
        Ok(())
    }
}

impl<C: Sync> Step<C> for RenderConfigs {
    fn id(&self) -> &str {
        "render-config"
    }
    fn kind(&self) -> &str {
        "render-config"
    }
    /// Hash of the layers (they contain the service password: never stored raw).
    fn fingerprint(&self) -> String {
        let plan = format!("{:?} {:?} {:?}", self.target, self.files, self.bindings);
        hex::encode(Sha256::digest(plan.as_bytes()))
    }
    fn run<'a>(&'a self, cx: &'a StepContext<'a, C>) -> StepFuture<'a> {
        Box::pin(async move {
            let staging = self.sibling(".rk-staging");
            fsutil::remove_dir_all(&staging)?;
            std::fs::create_dir_all(&staging).map_err(EngineError::io(&staging))?;
            self.render_into(&staging)?;
            self.keep_previous(cx.run_id())?;
            std::fs::create_dir_all(&self.target).map_err(EngineError::io(&self.target))?;
            sync_tree(&staging, &self.target)?;
            fsutil::remove_dir_all(&staging)?;
            Ok(())
        })
    }
    fn undo<'a>(&'a self, cx: &'a StepContext<'a, C>) -> StepFuture<'a> {
        Box::pin(async move {
            fsutil::remove_dir_all(&self.sibling(".rk-staging"))?;
            let previous = self.sibling(".rk-previous");
            if self.owned(cx.run_id()) && previous.is_dir() {
                if previous.join(".rk-created").exists() {
                    fsutil::remove_dir_all(&self.target)?;
                } else {
                    std::fs::create_dir_all(&self.target).map_err(EngineError::io(&self.target))?;
                    sync_tree(&previous, &self.target)?;
                }
                fsutil::remove_dir_all(&previous)?;
                fsutil::remove_file(&self.sibling(".rk-owner"))?;
                return Ok(());
            }
            self.settle()
        })
    }
    fn finalize<'a>(&'a self, _cx: &'a StepContext<'a, C>) -> StepFuture<'a> {
        Box::pin(async move {
            fsutil::remove_dir_all(&self.sibling(".rk-staging"))?;
            // Leftovers of the directory swap used before 0.4.0.
            for suffix in [".rk-ready", ".rk-trash", ".rk-created"] {
                let path = self.sibling(suffix);
                if path.is_dir() {
                    fsutil::remove_dir_all(&path)?;
                } else {
                    fsutil::remove_file(&path)?;
                }
            }
            fsutil::remove_dir_all(&self.sibling(".rk-previous"))?;
            fsutil::remove_dir_all(&self.sibling(".rk-previous-partial"))?;
            fsutil::remove_file(&self.sibling(".rk-owner"))?;
            Ok(())
        })
    }
}

/// Every file under `dir`, as paths relative to it (sorted).
fn files_under(dir: &Path) -> Result<Vec<PathBuf>, EngineError> {
    let mut out = Vec::new();
    let mut pending = vec![PathBuf::new()];
    while let Some(rel) = pending.pop() {
        let here = dir.join(&rel);
        for entry in std::fs::read_dir(&here).map_err(EngineError::io(&here))? {
            let entry = entry.map_err(EngineError::io(&here))?;
            let kind = entry.file_type().map_err(EngineError::io(&entry.path()))?;
            let path = rel.join(entry.file_name());
            if kind.is_dir() {
                pending.push(path);
            } else {
                out.push(path);
            }
        }
    }
    out.sort();
    Ok(out)
}

fn copy_tree(from: &Path, to: &Path) -> Result<(), EngineError> {
    for rel in files_under(from)? {
        let (src, dst) = (from.join(&rel), to.join(&rel));
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent).map_err(EngineError::io(parent))?;
        }
        std::fs::copy(&src, &dst).map_err(EngineError::io(&src))?;
    }
    Ok(())
}

/// Makes the files of `to` those of `from`: each changed file replaced
/// atomically, extra files removed; `to` itself stays in place.
fn sync_tree(from: &Path, to: &Path) -> Result<(), EngineError> {
    let wanted = files_under(from)?;
    for rel in &wanted {
        if rel == Path::new(".rk-created") {
            continue;
        }
        let (src, dst) = (from.join(rel), to.join(rel));
        let bytes = std::fs::read(&src).map_err(EngineError::io(&src))?;
        if std::fs::read(&dst).ok().as_deref() == Some(bytes.as_slice()) {
            continue;
        }
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent).map_err(EngineError::io(parent))?;
        }
        fsutil::write_atomic(&dst, &bytes)?;
    }
    let wanted: std::collections::BTreeSet<_> = wanted.into_iter().collect();
    for rel in files_under(to)? {
        if !wanted.contains(&rel) {
            fsutil::remove_file(&to.join(rel))?;
        }
    }
    Ok(())
}

/// `run-tool`: runs a server tool (dbimport...) with cwd = instance root,
/// output appended to a log file. A non-zero exit fails the step with the end
/// of the log.
pub struct RunTool {
    pub id: String,
    pub executable: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub log: PathBuf,
}

#[derive(Debug, thiserror::Error)]
#[error("{tool} exited with {code}; end of {log}:\n{tail}")]
pub struct ToolFailed {
    pub tool: String,
    pub code: String,
    pub log: PathBuf,
    pub tail: String,
}

impl<C: Sync> Step<C> for RunTool {
    fn id(&self) -> &str {
        &self.id
    }
    fn kind(&self) -> &str {
        "run-tool"
    }
    fn fingerprint(&self) -> String {
        format!(
            "{} {:?} in {}",
            self.executable.display(),
            self.args,
            self.cwd.display()
        )
    }
    fn run<'a>(&'a self, _cx: &'a StepContext<'a, C>) -> StepFuture<'a> {
        Box::pin(async move {
            if let Some(dir) = self.log.parent() {
                std::fs::create_dir_all(dir).map_err(EngineError::io(dir))?;
            }
            let open = || {
                std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&self.log)
                    .map_err(EngineError::io(&self.log))
            };
            let (out, err) = (open()?, open()?);
            let mut command = tokio::process::Command::new(&self.executable);
            command
                .args(&self.args)
                .current_dir(&self.cwd)
                .stdin(Stdio::null())
                .stdout(out)
                .stderr(err);
            #[cfg(unix)]
            {
                let modules = rk_core::manifest::openssl_modules_dir(&self.executable);
                if modules.is_dir() {
                    command.env("OPENSSL_MODULES", modules);
                }
            }
            let status = command
                .status()
                .await
                .map_err(EngineError::io(&self.executable))?;
            if status.success() {
                return Ok(());
            }
            let text = std::fs::read_to_string(&self.log).unwrap_or_default();
            let lines: Vec<&str> = text.lines().collect();
            let tail = lines[lines.len().saturating_sub(30)..].join("\n");
            Err(Box::new(ToolFailed {
                tool: self.executable.display().to_string(),
                code: status
                    .code()
                    .map_or_else(|| "no exit code".to_owned(), |c| format!("code {c}")),
                log: self.log.clone(),
                tail,
            }) as StepError)
        })
    }
}
