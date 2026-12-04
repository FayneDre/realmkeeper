//! A whole instance: database, then the emulator's processes in manifest
//! order, each gated by its readiness; stopped in reverse order.

use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::Duration;

use futures_util::stream::{FuturesUnordered, StreamExt};
use regex::Regex;
use rk_core::manifest::{EmulatorManifest, Readiness};
use rk_core::Catalog;
use rk_engine::install::{self, InstanceRecord, Layout, Network};
use tokio::sync::broadcast;

use crate::driver::{DriverContext, EmulatorDriver, NewAccount, Population};
use crate::process::{Exit, LogLine, Process, ProcessConfig, Ready, Stopped};
use crate::RuntimeError;

/// Startup budget of one process. Generous on purpose: a first world start
/// with hundreds of bots takes minutes, and an early exit is caught at once.
const START_TIMEOUT: Duration = Duration::from_secs(20 * 60);

/// Progress of [`Server::start`] / [`Running::stop`], for the UI and CLI.
#[derive(Debug, Clone)]
pub enum ServerEvent {
    DatabaseStarting,
    DatabaseReady,
    Starting {
        process: String,
    },
    Ready {
        process: String,
        after: Duration,
    },
    Stopping {
        process: String,
    },
    Stopped {
        process: String,
        how: Stopped,
    },
    DatabaseStopped,
    /// Something worked around, worth telling the player.
    Warning(String),
}

pub type Observer<'a> = &'a (dyn Fn(ServerEvent) + Send + Sync);

/// An installed instance, ready to be started.
pub struct Server {
    layout: Layout,
    db: rk_db::Instance,
    emulator: EmulatorManifest,
    record: InstanceRecord,
    processes: Vec<ProcessConfig>,
    logs: broadcast::Sender<LogLine>,
    paths_configs: std::path::PathBuf,
    /// NPCs of the enabled modules (ADR 0023).
    spawns: Vec<rk_core::manifest::Spawn>,
    /// Databases of the enabled modules, for the driver.
    module_databases: Vec<rk_core::manifest::Database>,
    /// Module settings kept in tables, written before each start (ADR 0029).
    table_sql: String,
    /// The database started alone beforehand: the start takes its lock over.
    held: std::sync::Mutex<Option<DatabaseHold>>,
    /// This computer, for what players keep per computer (ADR 0037).
    device: Option<String>,
}

/// The database of an instance started alone (to look at it with a SQL
/// tool, or clean it up): the instance lock is held, so no start, change or
/// other process gets in; database work of this process still borrows it.
/// Given to [`Server::take_over`], the servers start on it; otherwise
/// [`Server::release_database`] stops it.
#[derive(Debug)]
pub struct DatabaseHold {
    instance: String,
    _lock: install::InstanceLock,
}

impl DatabaseHold {
    pub fn instance(&self) -> &str {
        &self.instance
    }
}

impl Server {
    /// Reads an installed instance and plans its processes from the manifest.
    pub fn open(catalog: &Catalog, layout: &Layout, id: &str) -> Result<Self, RuntimeError> {
        let (record, _) = install::open_existing(layout, id)?;
        let emulator = catalog
            .emulator(&record.emulator)
            .ok_or_else(|| install::PlanError::Unknown(format!("emulator '{}'", record.emulator)))?
            .manifest
            .clone();
        let db = install::database(catalog, layout, &record)?;
        let paths = layout.instance(id);
        let processes = emulator
            .processes
            .iter()
            .map(|spec| {
                let ready = match &spec.readiness {
                    Readiness::Tcp { port } => {
                        Ready::Tcp(*record.ports.get(port).ok_or_else(|| {
                            RuntimeError::UnknownPort {
                                process: spec.id.clone(),
                                port: port.clone(),
                            }
                        })?)
                    }
                    Readiness::LogLine { pattern } => {
                        Ready::LogLine(Regex::new(pattern).map_err(|e| RuntimeError::Pattern {
                            process: spec.id.clone(),
                            message: e.to_string(),
                        })?)
                    }
                };
                Ok(ProcessConfig {
                    id: spec.id.clone(),
                    program: paths.root.join(spec.program()),
                    args: spec.args.clone(),
                    cwd: paths.root.clone(),
                    log_file: paths.logs.join(format!("{}.console.log", spec.id)),
                    ready,
                    stop: spec.stop.clone(),
                    start_timeout: START_TIMEOUT,
                })
            })
            .collect::<Result<Vec<_>, RuntimeError>>()?;
        let enabled = crate::modules::enabled_modules(catalog, &record)?;
        let spawns = enabled
            .iter()
            .filter_map(|m| catalog.module(&record.emulator, m))
            .flat_map(|m| m.spawns.iter().cloned())
            .collect();
        let module_databases = enabled
            .iter()
            .filter_map(|m| catalog.module(&record.emulator, m))
            .flat_map(|m| m.database.extra_databases.iter().cloned())
            .collect();
        let mut writes = Vec::new();
        for module in &enabled {
            if let Some(manifest) = catalog.module(&record.emulator, module) {
                writes.extend(manifest.table_writes(record.options.get(module)));
            }
        }
        let table_sql = table_sql(&emulator, &writes)?;
        let (logs, _) = broadcast::channel(4096);
        Ok(Self {
            layout: layout.clone(),
            db,
            spawns,
            module_databases,
            table_sql,
            emulator,
            paths_configs: layout.instance(&record.id).configs,
            record,
            processes,
            logs,
            held: std::sync::Mutex::new(None),
            device: None,
        })
    }

    /// Names the computer that starts the realm (ADR 0037).
    pub fn with_device(mut self, device: Option<String>) -> Self {
        self.device = device;
        self
    }

    /// Starts the database alone (or adopts one already up) and holds the
    /// instance lock: refused while the servers run or a change works.
    pub async fn hold_database(&self) -> Result<DatabaseHold, RuntimeError> {
        let lock = install::lock_instance(&self.layout, &self.record.id)?;
        self.db.start().await?;
        Ok(DatabaseHold {
            instance: self.record.id.clone(),
            _lock: lock,
        })
    }

    /// Stops a database started alone, cleanly; the lock goes with `hold`.
    pub async fn release_database(&self, hold: DatabaseHold) -> Result<(), RuntimeError> {
        self.check_hold(&hold)?;
        self.db.stop().await?;
        drop(hold);
        Ok(())
    }

    /// The next start runs on this database started alone and takes its
    /// lock over: nothing gets in between. The start stops it as usual.
    pub fn take_over(&self, hold: DatabaseHold) -> Result<(), RuntimeError> {
        self.check_hold(&hold)?;
        *self.held.lock().unwrap_or_else(|e| e.into_inner()) = Some(hold);
        Ok(())
    }

    fn check_hold(&self, hold: &DatabaseHold) -> Result<(), RuntimeError> {
        if hold.instance == self.record.id {
            Ok(())
        } else {
            Err(install::PlanError::Unknown(format!(
                "database of '{}' given to '{}'",
                hold.instance, self.record.id
            ))
            .into())
        }
    }

    pub fn record(&self) -> &InstanceRecord {
        &self.record
    }

    /// The emulator manifest this instance was planned from.
    pub fn emulator(&self) -> &EmulatorManifest {
        &self.emulator
    }

    /// The driver this instance needs (emulator manifest `driver`).
    pub fn driver_id(&self) -> &str {
        &self.emulator.driver
    }

    pub fn db(&self) -> &rk_db::Instance {
        &self.db
    }

    /// Output of every process, line by line.
    pub fn subscribe(&self) -> broadcast::Receiver<LogLine> {
        self.logs.subscribe()
    }

    /// Address the client connects to, and a warning when LAN mode could not
    /// find a LAN address.
    fn realm_address(&self) -> (Ipv4Addr, Option<String>) {
        match self.record.network {
            Network::Solo => (Ipv4Addr::LOCALHOST, None),
            Network::Lan => match crate::network::lan_ipv4() {
                Some(ip) => (ip, None),
                None => (
                    Ipv4Addr::LOCALHOST,
                    Some("no local network address found: only this computer can connect".into()),
                ),
            },
        }
    }

    fn context(&self, realm_address: Ipv4Addr) -> DriverContext<'_> {
        DriverContext {
            db: &self.db,
            emulator: &self.emulator,
            record: &self.record,
            realm_address,
            configs: &self.paths_configs,
            spawns: &self.spawns,
            module_databases: &self.module_databases,
            device: self.device.as_deref(),
        }
    }

    fn check_driver(&self, driver: &dyn EmulatorDriver) -> Result<(), RuntimeError> {
        if driver.id() == self.emulator.driver {
            Ok(())
        } else {
            Err(RuntimeError::Driver {
                driver: driver.id().into(),
                source: format!("this instance needs the '{}' driver", self.emulator.driver).into(),
            })
        }
    }

    /// Starts the database (if needed), lets the driver prepare, then starts
    /// every process in order. On failure, what was started is stopped again.
    pub async fn start(
        self: &Arc<Self>,
        driver: &dyn EmulatorDriver,
        observer: Observer<'_>,
    ) -> Result<Running, RuntimeError> {
        let running = self
            .start_unless(driver, observer, std::future::pending())
            .await?;
        Ok(running.expect("never cancelled"))
    }

    /// Like [`Server::start`], but gives up when `stop` completes first:
    /// what was started (processes and database) is then stopped cleanly
    /// and `None` is returned.
    pub async fn start_unless(
        self: &Arc<Self>,
        driver: &dyn EmulatorDriver,
        observer: Observer<'_>,
        stop: impl std::future::Future<Output = ()>,
    ) -> Result<Option<Running>, RuntimeError> {
        self.check_driver(driver)?;
        let id = &self.record.id;
        let held = self.held.lock().unwrap_or_else(|e| e.into_inner()).take();
        let was_held = held.is_some();
        let lock = match held {
            Some(hold) => hold._lock,
            None => install::lock_instance(&self.layout, id)?,
        };
        // A half-applied install, update or module change is resumed first.
        let finished = install::ensure_finished(
            &self.layout,
            &[
                install::instance_operation_id(id),
                install::modules_operation_id(id),
            ],
        );
        if let Err(error) = finished {
            // A start stops everything it ends: the database started alone too.
            if was_held {
                let _ = self.db.stop().await;
            }
            return Err(error.into());
        }
        observer(ServerEvent::DatabaseStarting);
        self.db.start().await?;
        observer(ServerEvent::DatabaseReady);
        let mut running = Running {
            server: self.clone(),
            processes: Vec::new(),
            _lock: lock,
        };
        // The processes are recorded in `running` as soon as they are
        // spawned, so a stop during a readiness wait stops them too.
        let started = tokio::select! {
            started = self.start_processes(driver, observer, &mut running) => Some(started),
            () = stop => None,
        };
        match started {
            Some(Ok(())) => Ok(Some(running)),
            Some(Err(error)) => {
                running.stop(observer).await;
                Err(error)
            }
            None => {
                running.stop(observer).await;
                Ok(None)
            }
        }
    }

    async fn start_processes(
        &self,
        driver: &dyn EmulatorDriver,
        observer: Observer<'_>,
        running: &mut Running,
    ) -> Result<(), RuntimeError> {
        let (address, warning) = self.realm_address();
        if let Some(warning) = warning {
            observer(ServerEvent::Warning(warning));
        }
        driver
            .prepare_start(&self.context(address))
            .await
            .map_err(|source| RuntimeError::Driver {
                driver: driver.id().into(),
                source,
            })?;
        if !self.table_sql.is_empty() {
            self.db.execute(&self.table_sql).await?;
        }
        for config in &self.processes {
            observer(ServerEvent::Starting {
                process: config.id.clone(),
            });
            let process = Process::spawn(config.clone(), self.logs.clone()).await?;
            running.processes.push(process);
            let process = running.processes.last().expect("just pushed");
            let after = process.wait_ready().await?;
            observer(ServerEvent::Ready {
                process: config.id.clone(),
                after,
            });
        }
        Ok(())
    }

    /// Characters in the world (the servers run): what the driver reports.
    pub async fn population(
        &self,
        driver: &dyn EmulatorDriver,
    ) -> Result<Option<Population>, RuntimeError> {
        self.check_driver(driver)?;
        let (address, _) = self.realm_address();
        driver
            .population(&self.context(address))
            .await
            .map_err(|source| RuntimeError::Driver {
                driver: driver.id().into(),
                source,
            })
    }

    /// The database for short work (accounts) outside a session. With the
    /// instance lock free, the lock is held and the database started when
    /// it is down (stopped again by [`give_back`](Self::give_back)): a
    /// start or a change waits or is refused meanwhile, and never gets its
    /// database pulled away. With the lock held elsewhere (servers or a
    /// change in another process), only a database already up is used, as
    /// it is; down, the instance is busy.
    async fn borrow_database(&self) -> Result<Borrowed, RuntimeError> {
        match install::lock_instance(&self.layout, &self.record.id) {
            Ok(lock) => {
                let started = !self.db.ping().await;
                if started {
                    self.db.start().await?;
                }
                Ok(Borrowed {
                    started,
                    _lock: Some(lock),
                })
            }
            Err(install::PlanError::InstanceBusy(_)) if self.db.ping().await => Ok(Borrowed {
                started: false,
                _lock: None,
            }),
            Err(error) => Err(error.into()),
        }
    }

    /// Stops the database when [`borrow_database`](Self::borrow_database)
    /// started it; the lock goes with `borrowed`.
    async fn give_back(&self, borrowed: Borrowed) -> Result<(), RuntimeError> {
        if borrowed.started {
            self.db.stop().await?;
        }
        Ok(())
    }

    /// Runs `work` on a borrowed database ([`borrow_database`](Self::borrow_database)).
    async fn with_database<T>(
        &self,
        driver: &dyn EmulatorDriver,
        work: impl for<'c> FnOnce(
            &'c dyn EmulatorDriver,
            &'c DriverContext<'c>,
        ) -> crate::DriverFuture<'c, T>,
    ) -> Result<T, RuntimeError> {
        self.check_driver(driver)?;
        let borrowed = self.borrow_database().await?;
        let (address, _) = self.realm_address();
        let cx = self.context(address);
        let result = work(driver, &cx)
            .await
            .map_err(|source| RuntimeError::Driver {
                driver: driver.id().into(),
                source,
            });
        self.give_back(borrowed).await?;
        result
    }

    /// Runs `work` only while the database runs (`None` otherwise: the
    /// servers are stopped).
    async fn while_running<T>(
        &self,
        driver: &dyn EmulatorDriver,
        work: impl for<'c> FnOnce(
            &'c dyn EmulatorDriver,
            &'c DriverContext<'c>,
        ) -> crate::DriverFuture<'c, T>,
    ) -> Result<Option<T>, RuntimeError> {
        self.check_driver(driver)?;
        if !self.db.ping().await {
            return Ok(None);
        }
        let (address, _) = self.realm_address();
        let cx = self.context(address);
        work(driver, &cx)
            .await
            .map(Some)
            .map_err(|source| RuntimeError::Driver {
                driver: driver.id().into(),
                source,
            })
    }

    /// Player accounts (database started for it if needed).
    pub async fn accounts(
        &self,
        driver: &dyn EmulatorDriver,
    ) -> Result<Option<Vec<crate::AccountInfo>>, RuntimeError> {
        self.with_database(driver, |d, cx| d.accounts(cx)).await
    }

    /// Sets an account's GM level (database borrowed for it).
    pub async fn set_gm_level(
        &self,
        driver: &dyn EmulatorDriver,
        username: &str,
        gm_level: u8,
    ) -> Result<(), RuntimeError> {
        self.check_driver(driver)?;
        let borrowed = self.borrow_database().await?;
        let (address, _) = self.realm_address();
        let result = driver
            .set_gm_level(&self.context(address), username, gm_level)
            .await
            .map_err(|source| RuntimeError::Driver {
                driver: driver.id().into(),
                source,
            });
        self.give_back(borrowed).await?;
        result
    }

    /// Characters in the world; `None` while the servers are stopped.
    pub async fn online_characters(
        &self,
        driver: &dyn EmulatorDriver,
        limit: u32,
    ) -> Result<Option<Vec<crate::OnlineCharacter>>, RuntimeError> {
        Ok(self
            .while_running(driver, |d, cx| d.online_characters(cx, limit))
            .await?
            .flatten())
    }

    /// Named teleport places; empty while the servers are stopped.
    pub async fn teleport_locations(
        &self,
        driver: &dyn EmulatorDriver,
    ) -> Result<Vec<String>, RuntimeError> {
        Ok(self
            .while_running(driver, |d, cx| d.teleport_locations(cx))
            .await?
            .unwrap_or_default())
    }

    /// Creates a game account (database borrowed for it).
    pub async fn create_account(
        &self,
        driver: &dyn EmulatorDriver,
        account: &NewAccount,
    ) -> Result<u32, RuntimeError> {
        self.check_driver(driver)?;
        let borrowed = self.borrow_database().await?;
        let (address, _) = self.realm_address();
        let created = driver
            .create_account(&self.context(address), account)
            .await
            .map_err(|source| RuntimeError::Driver {
                driver: driver.id().into(),
                source,
            });
        self.give_back(borrowed).await?;
        created
    }
}

/// A database lent by [`Server::borrow_database`].
struct Borrowed {
    /// Started for the work: stopped when given back.
    started: bool,
    _lock: Option<install::InstanceLock>,
}

/// A started instance. Dropping it without [`stop`](Self::stop) still ends
/// the servers (stdin closes, job objects kill), but leaves MySQL running
/// until the next start or stop adopts it.
pub struct Running {
    server: Arc<Server>,
    processes: Vec<Process>,
    /// Released once the processes are stopped (dropped after them).
    _lock: install::InstanceLock,
}

impl Running {
    pub fn server(&self) -> &Arc<Server> {
        &self.server
    }

    pub fn process(&self, id: &str) -> Option<&Process> {
        self.processes.iter().find(|p| p.id() == id)
    }

    /// The process that takes console commands: the first one stopped by
    /// closing stdin, since its stdin is a command line.
    pub fn console(&self) -> Option<&Process> {
        self.processes.iter().find(|p| p.takes_console())
    }

    /// Makes the servers write every player to the database (emulator
    /// `savePlayers`, ADR 0022) and waits until they say so. `false` when
    /// the emulator cannot, the console refused the line or the `done` line
    /// did not come in time: a backup then holds what the server last saved
    /// by itself.
    pub async fn save_players(&self) -> bool {
        let Some(save) = self.server.emulator.save_players.as_ref() else {
            return false;
        };
        let Some(console) = self.console() else {
            return false;
        };
        // Subscribed before the command is sent, so the answer is not missed.
        let mut lines = self.server.subscribe();
        if console.send_line(&save.command).await.is_err() {
            return false;
        }
        let answered = async {
            loop {
                match lines.recv().await {
                    Ok(line) if line.process == console.id() && line.text.contains(&save.done) => {
                        return true
                    }
                    Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                    Err(broadcast::error::RecvError::Closed) => return false,
                }
            }
        };
        let done = tokio::time::timeout(Duration::from_secs(save.timeout_seconds), answered)
            .await
            .unwrap_or(false);
        if done && save.settle_seconds > 0 {
            tokio::time::sleep(Duration::from_secs(save.settle_seconds)).await;
        }
        done
    }

    /// Sends `line` to the console and gathers the console lines that hold
    /// `marker` until one of them satisfies `last` (ADR 0025). `None` when
    /// there is no console, the line could not be sent or the last line did
    /// not come within `timeout`.
    pub async fn ask(
        &self,
        line: &str,
        marker: &str,
        last: fn(&str) -> bool,
        timeout: Duration,
    ) -> Option<Vec<String>> {
        let console = self.console()?;
        // Subscribed before the command is sent, so the answer is not missed.
        let mut lines = self.server.subscribe();
        console.send_line(line).await.ok()?;
        let answer = async {
            let mut kept = Vec::new();
            loop {
                match lines.recv().await {
                    Ok(seen) if seen.process == console.id() && seen.text.contains(marker) => {
                        let done = last(&seen.text);
                        kept.push(seen.text);
                        if done {
                            return Some(kept);
                        }
                    }
                    Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                    Err(broadcast::error::RecvError::Closed) => return None,
                }
            }
        };
        tokio::time::timeout(timeout, answer).await.ok().flatten()
    }

    /// Waits until any process exits (a crash, or a shutdown typed in its
    /// console) and returns which one.
    pub async fn wait_any_exit(&self) -> (String, Exit) {
        let mut exits: FuturesUnordered<_> = self
            .processes
            .iter()
            .map(|p| async move { (p.id().to_owned(), p.wait().await) })
            .collect();
        match exits.next().await {
            Some(exit) => exit,
            None => std::future::pending().await,
        }
    }

    /// Stops the processes in reverse order, then the database.
    pub async fn stop(mut self, observer: Observer<'_>) {
        while let Some(process) = self.processes.pop() {
            observer(ServerEvent::Stopping {
                process: process.id().into(),
            });
            let how = process.stop().await;
            observer(ServerEvent::Stopped {
                process: process.id().into(),
                how,
            });
        }
        match self.server.db.stop().await {
            Ok(()) => observer(ServerEvent::DatabaseStopped),
            Err(error) => observer(ServerEvent::Warning(format!(
                "the database did not stop cleanly: {error}"
            ))),
        }
    }
}

/// The `UPDATE` statements of module settings kept in tables (ADR 0029).
/// Names are plain identifiers (checked by the catalog validation, again
/// here) and values integers: nothing to escape.
fn table_sql(
    emulator: &EmulatorManifest,
    writes: &[rk_core::manifest::TableWrite],
) -> Result<String, RuntimeError> {
    let plain = |name: &str| {
        !name.is_empty()
            && name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    };
    let mut sql = String::new();
    for write in writes {
        let database = emulator
            .databases
            .iter()
            .find(|d| d.id == write.database)
            .map(|d| d.name.as_str())
            .ok_or_else(|| install::PlanError::Unknown(format!("database '{}'", write.database)))?;
        let names = std::iter::once(write.table.as_str())
            .chain(write.row.keys().map(String::as_str))
            .chain(write.set.keys().map(String::as_str));
        if write.set.is_empty() || write.row.is_empty() {
            return Err(install::PlanError::Unknown(format!(
                "table write on '{}' without columns or row",
                write.table
            ))
            .into());
        }
        if let Some(bad) = names.clone().find(|n| !plain(n)) {
            return Err(install::PlanError::Unknown(format!("table name '{bad}'")).into());
        }
        let set: Vec<String> = write
            .set
            .iter()
            .map(|(column, value)| format!("`{column}` = {value}"))
            .collect();
        let row: Vec<String> = write
            .row
            .iter()
            .map(|(column, value)| format!("`{column}` = {value}"))
            .collect();
        sql.push_str(&format!(
            "UPDATE `{database}`.`{}` SET {} WHERE {};\n",
            write.table,
            set.join(", "),
            row.join(" AND ")
        ));
    }
    Ok(sql)
}

#[cfg(test)]
mod table_tests {
    use super::*;

    #[test]
    fn module_tables_become_updates() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog");
        let catalog = rk_catalog::load_dir(&root).unwrap();
        let entry = catalog.emulator("azerothcore").unwrap();
        let write = rk_core::manifest::TableWrite {
            database: "world".into(),
            table: "mod_auctionhousebot".into(),
            row: [("auctionhouse".to_string(), 2)].into(),
            set: [
                ("maxitems".to_string(), 3000),
                ("minitems".to_string(), 2000),
            ]
            .into(),
        };
        assert_eq!(
            table_sql(&entry.manifest, std::slice::from_ref(&write)).unwrap(),
            "UPDATE `acore_world`.`mod_auctionhousebot` SET `maxitems` = 3000, `minitems` = 2000 WHERE `auctionhouse` = 2;\n"
        );
        let mut bad = write.clone();
        bad.table = "x`; DROP".into();
        assert!(table_sql(&entry.manifest, &[bad]).is_err());
        let mut empty = write.clone();
        empty.row.clear();
        assert!(table_sql(&entry.manifest, &[empty]).is_err());
        let mut unknown = write;
        unknown.database = "nowhere".into();
        assert!(table_sql(&entry.manifest, &[unknown]).is_err());
    }
}
