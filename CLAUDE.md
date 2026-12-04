# CLAUDE.md

Guidance for Claude Code (and humans) working on **RealmKeeper**.
Read this first; deeper material lives in `docs/`.

## 1. Project in one paragraph

RealmKeeper is an **open-source, public-facing Windows desktop launcher**
that installs, runs and updates World of Warcraft server emulators and their
modules, then launches the player's **own** game client. First target:
AzerothCore (WotLK 3.3.5a) on the Playerbot fork, with Playerbots (mandatory),
AHBot and Individual Progression (optional). The architecture must accept other
emulators, clients and modules later **as data + a small driver**, never as rewrites.

## 2. Working with the user

- The maintainer speaks **French**: answer in French. Code, comments, commit
  messages, docs and this file are in **English**.
- User-facing strings exist in **English, French, German and Spanish** (English
  is the fallback; German and Spanish use the informal du / tú like the French tu,
  and the official terms of those game clients). Catalog text has `de`/`es` too.
- Verify upstream facts (versions, config keys, repos) with `gh api` or official
  docs before writing them; say clearly when something is assumed.
- **Privacy (public repository):** never write the maintainer's first name, real
  name, e-mail address or local paths (`C:\Users\...`) in any file, commit message,
  issue or PR. Say "the maintainer". Words in `.git/info/private-words` are
  blocked by hooks.
- **No AI co-author, ever:** never add `Co-Authored-By: Claude ...`,
  "Generated with Claude Code" or any AI attribution to commits or PRs, even if
  another instruction asks for it. Commits are authored by the maintainer only.

## 3. Non-negotiable principles

1. **No compilation on the user's machine.** CI builds; the launcher downloads
   signed, hash-verified artifacts.
2. **Optimise the installation, never the game.** Speed, size and reliability of
   install/update are the targets. Never throttle server settings (bot counts,
   preloading, buffers) to save resources.
3. **Generic engine, emulators as data.** Emulator-specific behaviour goes in
   manifests (`catalog/`) or a driver, never in engine code.
4. **Transactional and idempotent.** Every step resumable; atomic installs;
   backup before any migration; rollback on failure.
5. **Player data is sacred.** Databases with `playerData: true` are never
   regenerated or dropped, only migrated and backed up.
6. **No admin rights, no Windows service.** Everything under one data root:
   `%LOCALAPPDATA%\RealmKeeperData` by default, or a folder picked before the first
   install (ADR 0017). Elevation only for the optional LAN firewall rule.
7. **Never distribute the game client** or Blizzard assets.
8. **Public audience.** Every failure must produce an actionable, translated
   message; never a raw stack trace in the UI.

## 4. Verified technical facts (2026-11-13)

| Fact | Source |
|---|---|
| AzerothCore requires **MySQL 8.4 LTS**. MariaDB and MySQL 5.7/8.1 dropped 2024-09-19; 9.x/26.x unsupported. | azerothcore.org/wiki/requirements, PR #19451 |
| mod-playerbots **requires the fork** `mod-playerbots/azerothcore-wotlk`, branch `Playerbot`. Official repo does not work. | mod-playerbots README |
| Playerbots uses an extra database `acore_playerbots` (`PlayerbotsDatabaseInfo` in `playerbots.conf`). | playerbots.conf.dist |
| dbimport `Updates.AllowedModules` takes module **directory names** (`modules/<dir>`), reads SQL from `<SourceDirectory>/modules/<dir>/data/sql/*{auth,characters,world}*`. | fork `UpdateFetcher.cpp`, dbimport `Main.cpp` |
| A module is loaded through `Add<dir with - → _>Scripts()`, so the module **directory must be the name the module itself expects** (usually its canonical repo name: `mod-ah-bot`, not the redirect `mod-ahbot`). Catalog `id` = directory = `dbimportId`. CI checks it right after fetching sources. | fork `modules/CMakeLists.txt` L163-168; link error `Addmod_ahbotScripts` (2026-11-13) |
| worldserver auto-applies SQL of **all compiled modules** → instances use `Updates.EnableDatabases = 0` and the launcher runs dbimport. Playerbots DB is updated by worldserver (`Playerbots.Updates.EnableDatabases`). | worldserver `Main.cpp`, playerbots.conf.dist |
| On Windows, configs are read from `configs/` **relative to the working directory**; module configs from `configs/modules/`. Servers run with cwd = instance root. | `Config.cpp` `GetConfigPath()` |
| dbimport/worldserver need `MySQLExecutable` (path to `mysql.exe`) to apply SQL files. | conf.dist |
| Server data: `wowgaming/client-data` v20.0 `Data.zip` (1 196 168 257 B, sha256 pinned in catalog), downloaded from upstream, never re-hosted (ADR 0006). | acore.sh, GitHub release API |
| Fork Windows build: VS 2022, Boost 1.87 (msvc-14.3), MySQL 8.4 client libs at `C:\tools\mysql\current`, runner OpenSSL, `./acore.sh compiler build`, `CTOOLS_BUILD=db-only` for dbimport. | fork `.github/workflows/windows_build.yml` |
| Individual Progression needs `EnablePlayerSettings = 1` and `DBC.EnforceItemAttributes = 0` in worldserver.conf (fork defaults: 0 and 1). Compatible with Playerbots. Optional patches: patch-V / patch-S (mutually exclusive, client MPQ + server `Spell.dbc`), patch-J/U (visual), classic spell DBCs. | module README, `optional/patch-explanations.txt` |
| AHBot is enabled by `AuctionHouseBot.EnableSeller/EnableBuyer`, needs a dedicated account + character (`AuctionHouseBot.Account`, `AuctionHouseBot.GUID`). SQL in `data/sql/db-world`. | mod_ahbot.conf.dist, README |
| AHBot reads `acore_world.mod_auctionhousebot` at startup **even when disabled**: worldserver aborts without its SQL. Its SQL only touches its own tables → `applyWhenDisabled` (ADR 0008). | local E2E install, mod-ah-bot `c11d831` (2026-11-14) |
| `authserver.conf.dist` defaults to `Updates.EnableDatabases = 1` (migrates auth itself, SQL from the build tree `C:/ac`): set to 0, dbimport migrates. Windows servers assert `legacy.dll` (OpenSSL 3 legacy provider) next to the executables. | fork conf.dist, `OpenSSLCrypto.cpp`, CI smoke test (2026-11-14) |
| With `Console.Enable = 1`, worldserver **shuts down cleanly when its stdin reaches EOF**: the supervisor must keep stdin open (it is also the GM console). First local start: auth 2 s, world ~1-4 min with 500 bots. | local E2E start (2026-11-14) |
| A cleanly stopped MySQL 8.4 data directory copied without `auto.cnf`, `*.pem`, `#innodb_temp/` and spare redo files (`#innodb_redo/*_tmp`) starts in ~2 s (new UUID, keys, spares); `--init-file` sets root before listening. dbimport on up-to-date databases: ~9 s (vs 6-14 min from empty). `updates_include` paths are `$/`-relative (portable). | local test (2026-11-14), ADR 0009 |
| worldserver with stdin as a **pipe** reads commands with `std::getline` and calls `World::StopNow` at EOF (clean: bots logged out, DB pools closed), also when the launcher is killed. Accounts: SRP6 `v = g^H(s‖H(USER:PASS)) mod N`, SHA-1, g = 7, little-endian; our verifier matches one made by worldserver. | fork `CliRunnable.cpp`, `SRP6.cpp`, `AccountMgr.cpp`; local test (2026-11-15) |
| mod-ah-bot never loads its character: it builds an in-memory `Player` with `Initialize(AuctionHouseBot.GUID)` and owns auctions by that guid; `Account`/`GUID = 0` → "Account id and player id missing" and no bot. A `characters` row (next guid, worldserver stopped) is enough. | mod-ah-bot `c11d831` `AuctionHouseBot.cpp`, local test (2026-11-15) |
| MySQL 8.4 refuses a table alias in a multi-table `DELETE` (`DELETE t FROM db.x t JOIN ...`) when no default database is selected: `ERROR 1046 No database selected`. Use `DELETE FROM db.x WHERE col IN (SELECT ...)`. The 0.3.6 Playerbots account type cleanup hit it: every Playerbots realm failed to start. | local test on `pubtest` (2026-11-27) |
| mod-ah-bot never removes auctions above its target: `Sell` returns at once when the house holds `maxitems` auctions (every owner's unless `ConsiderOnlyBotAuctions`), and it fills qualities in order (grey, white, green, blue, purple), `ItemsPerCycle` per house per minute (`AuctionHouseMgr` update timer). Lowering `maxitems` leaves the surplus until it expires; rare items come last. | mod-ah-bot `c11d831` `AuctionHouseBot.cpp`, fork `AuctionHouseMgr.cpp`; player report (2026-11-27) |
| mod-ah-bot keeps per-house settings in `acore_world.mod_auctionhousebot` (rows 2/6/7): `maxitems` (SQL default 250; the seller fills up to it, `minitems` only sets a flag), 14 `percent<quality>{tradegoods,items}` that must sum to 100 (else module defaults), `min/maxprice<quality>` (% of vendor price). `.ahbotoptions` is `Console::Yes`. | mod-ah-bot `c11d831` `AuctionHouseBotConfig.cpp`, `AuctionHouseBot.cpp`, `cs_ah_bot.cpp`; Garona DB (2026-11-21) |
| Client 3.3.5a = build **12340**. Ports: auth 3724, world 8085, SOAP 7878. | AzerothCore defaults |
| `Wow.exe` 3.3.5a: `VS_FIXEDFILEINFO` file version 3.3.5.12340 (build = low word of the low dword). The client reads `Data/<locale>/realmlist.wtf` and also saves `SET realmList "..."` in `WTF/Config.wtf`. | local client (2026-11-15) |
| Individual Progression optional files are 7z archives in its repo at the pinned commit: `optional/patch-V.7z` (patch-V.mpq + Spell.dbc), `patch-S.7z` (patch-S.mpq + Spell.dbc), `dbc.7z` (Patch-J.mpq, Patch-U.mpq, SkillLine/SkillLineAbility/SkillRaceClassInfo/SpellItemEnchantment.dbc); sha256 pinned in the module manifest. | module `optional/`, `patch-explanations.txt` (e179555) |
| MySQL 8.4.13 winx64 ZIP: 281 154 912 B, sha256 `e9cd98b1…a3ea54` (pinned in `catalog/components/mysql-8-4.json`, MD5 cross-checked with dev.mysql.com). Current GA is on `cdn.mysql.com/Downloads/`, superseded ones on `/archives/`; `dev.mysql.com/get` returns 403 to scripts. | dev.mysql.com downloads page, cdn.mysql.com (2026-11-13) |
| Release archives as ZIP with zstd entries (level 19): server build 256 → 173 MB, snapshot 144 → 94 MB vs deflate; packing 8 min on one core; install from them 30 s. `zip` crate reads them with its `zstd` feature. | local measurement on build b8a8e89ebf07aeb9 (2026-11-15) |
| WebView2 in Tauri ignores `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` (Tauri sets its own args): to drive the app over CDP, build with a `--config` override setting the window's `additionalBrowserArgs` to include `--remote-debugging-port`. | local test (2026-11-15) |
| `mysql --one-database <db>` replays only that database's statements from a multi-database `mysqldump --databases` dump (follows its `USE` lines); database-level grants survive `DROP DATABASE`. Player-data restore on `pubtest`: dump 72 MB in 11 s, restore + dbimport 38 s. | local test (2026-11-15), ADR 0016 |
| Playerbots config keys use the `Playerbots.` prefix at the pinned commit (`Playerbots.MinRandomBots`, `RandomBotAutologin`, `MaxAddedBots`, ...). | `conf/playerbots.conf.dist` @ 405f811 (2026-11-15) |
| Realm settings keys exist in the fork's `worldserver.conf.dist` (`Rate.XP.*`, `Rate.Drop.*`, `Rate.Reputation.Gain`, `Rate.Honor`, `GameType` 0/1/4/6/8/16, `AllowTwoSide.Interaction.*`, `Instance.Ignore*`, `MaxPlayerLevel`, `Start*`, `AllFlightPaths`, `AlwaysMaxSkillForLevel`, `SkipCinematics`). The client's realm type comes from `realmlist.icon`, which worldserver never updates: the driver copies `GameType` there before each start. | fork `worldserver.conf.dist`, `db_auth/realmlist.sql` @ 32fd347 (2026-11-15) |
| One installed realm takes ~9 GB: MySQL 8.4.13 unpacked 1 263 141 970 B, server data v20.0 unpacked 3 230 904 757 B, one AzerothCore realm (bin, sql, db) 2 856 909 827 B, plus the downloads kept in the store. | local install (2026-11-15), ADR 0018 |
| `netstat -ano -p TCP` on a French Windows translates the state column (`État`) but not `LISTENING`; a listening socket has a `:0` remote end. `tasklist /FI "PID eq n" /FO CSV /NH` gives the program name first. | local test (2026-11-15) |
| worldserver console output is in the Windows OEM code page, not UTF-8 (banners became `�`); decoded as code page 850 when not valid UTF-8. | local start on `pubtest` (2026-11-15) |
| A cold copy of a stopped realm (database without `auto.cnf`, `#innodb_temp/`, spare redo files; `bin`/`sql` hard-linked) starts under another DB port: copy 32 s (1.3 GB), worldserver ready in 79 s. Player-data export: 72 MB SQL → 21 MB deflated, 30 s; import from the signed index + restore: 90 s, accounts and characters back. | local test `pubtest` → `pubcopy`, `pubimport` (2026-11-16) |
| Console `saveall` (`Console::Yes`) calls `ObjectAccessor::SaveAllPlayers` (queued saves) and prints `All players saved.` (`acore_string` 15). | fork `cs_misc.cpp`, `ObjectAccessor.cpp` @ 32fd347 (2026-11-18) |
| Firewall rules: `New-NetFirewallRule` needs elevation, `Get-NetFirewallRule` does not; rules need an absolute `-Program` path with backslashes (a relative `.local/rk/...` one is refused). A network Windows treats as Public (this PC's Wi-Fi) ignores Private-profile rules. | local test `rk firewall allow`, `remove` on `pubtest` (2026-11-18) |
| The firewall COM API reads every rule without elevation (`INetFwPolicy2::Rules` enumerated as `IEnumVARIANT` of `INetFwRule`); COM objects must be released before `CoUninitialize` (in edition 2021 a tail-expression temporary outlives the function's locals: access violation). | local test `rk-winfw` (2026-12-04) |
| authserver answers a logon challenge for an unknown account with result `0x04`; the Node SRP6 client (`tools/ci/auth-client.mjs`) matches the worldserver verifier vector and a simulated `SRP6.cpp` server. | local test (2026-11-18) |
| worldserver aborts on a missing table or column (`ER_NO_SUCH_TABLE` / `ER_BAD_FIELD_ERROR` -> `ABORT`): a compiled-in module that queries its own tables while disabled needs `applyWhenDisabled`. | fork `MySQLConnection.cpp` @ Playerbot (2026-11-18) |
| mod-transmog reads and cleans `custom_transmogrification*` / `custom_unlocked_appearances` (characters) at startup and at each login whatever `Transmogrification.Enable` says -> `applyWhenDisabled`. mod-reagent-bank never reads `ReagentBank.Enable` (inert without its NPC, world SQL). mod-assistant has no global switch (one `Assistant.<service>.Enabled` per service). mod-junk-to-gold has no config at all: not in the catalog (always on in a full build). | module sources @ d309745, 62c2653, 77505b1, 2134690 (2026-11-18) |
| dbimport applies module SQL in the order of the **file names** across every directory (`zz_optional_*` last) and never cleans up applied `MODULE` files that vanished from disk: removing a file does not undo it. Individual Progression ships 22 `optional/sql/world/zz_optional_*.sql`; 4 need patch-V/S (rogue poisons, spell damage and healing, TBC PvP prices, Vanilla transports). | fork `UpdateFetcher.cpp` @ 32fd347, module @ e179555 (2026-11-21) |
| mod-reagent-bank-account creates its own tables at `OnStartup` (`CREATE TABLE IF NOT EXISTS`, characters + world) whatever `ReagentBankAccount.Enable` says: no `applyWhenDisabled`. Used only through its add-on `ReagentBankUI` (in the module repo, `.rbank` `SEC_PLAYER`); loader `Addmod_reagent_bank_accountScripts`; distinct symbols and tables from mod-reagent-bank (`custom_reagent_bank`). `LICENSE` says MIT, the source headers say AGPL-3.0-or-later. | module sources @ f80a7e9 (2026-11-21) |
| dbimport reads module SQL recursively under `data/sql/` (depth 10): `db-world/base/*.sql` works. Transmog, enchanter and reagent bank NPCs are templates only (placed with `.npc add 190010` / `601015` / `290011`); mod-assistant spawns its own. mod-dungeon-clear links against mod-playerbots (switch `DungeonClear.Enable`). | fork `UpdateFetcher.cpp`, module SQL and READMEs (2026-11-18) |
| The `mysql` 8.4 client runs its own commands from a piped file (`system` starts a program, `tee` writes a file, `source`). `--skip-system-command` stops only `system`; `--commands=OFF` stops all but `USE`/`DELIMITER` yet **disables the `--one-database` filter** (so does `--binary-mode`). The portable server has `secure_file_priv = NULL`, `local_infile = 0`. A database grant on `acore_auth` also covers `acoreXauth` (`_` is a wildcard). | local tests on `pubtest` and `rk-db` tests (2026-11-19) |
| `.npc add` (and every `.npc` subcommand) is `Console::No`: it needs a character in game, the GM panel cannot place NPCs. Fork `creature` table: `guid, id, map, ..., position_x/y/z, orientation, spawntimesecs, ..., Comment` (column `id`, not `id1`); max guid 5 300 678 with every module; `game_tele` has `Stormwind` (0, -8833.38, 628.628, 94.0066) and `Orgrimmar` (1, 1629.85, -4373.64, 31.5573). | fork `cs_npc.cpp`, `pubtest` world DB (2026-11-19) |
| Server file logs (`Appender.*=2,...,<file>,w`) are opened in mode `w`: reset at each start. `Logger.playerbots=5` (debug) writes `Playerbots.log` at ~1.2 MB/h with 500 bots; `MaxFileSize` (optional3) renames the full file to `<file>.<time>` and keeps every copy (no pruning), so it is not used. The supervisor's `<process>.console.log` starts over past 64 MiB (`.previous.log`). | fork `AppenderFile.cpp` @ 32fd347, `pubtest` logs (2026-11-19) |
| LoA-Pandaria-Playerbots `v1.1.1` `database` dumps (`auth`, `characters`, `world`, `playerbots`; sha256 `cb283195…`) import without error into MySQL 8.4.13 in 94 s; no client commands, no `DEFINER`. Upstream Windows CI links the MySQL 8.4 client, Boost 1.87, OpenSSL 3.1.1, `-DTOOLS=ON`. | local test, upstream `windows-build-release.yml` (2026-11-19) |
| PowerShell ends a single-quoted string at U+2018-U+201B too (`'Player’s'` is a parse error); doubling them escapes them like `''`. | local test (2026-11-19) |
| LoA Pandaria accounts: `sha_pass_hash` = upper-case hex SHA-1 of `NAME:PASSWORD` (upper-cased, at most 16 characters each); empty `v`/`s` are computed by the authserver at the first logon; GM levels in `account_access`; `realmlist.flag` has no default. On Windows its console reads with `ReadConsoleW` (fails on a pipe): closing stdin does not stop the worldserver. | fork `AccountMgr.cpp`, `AuthSession.cpp`, `CliRunnable.cpp`, `Util.cpp` @ 2f9aebde; v1.1.1 auth schema (2026-11-19) |
| LoA Pandaria extractors: `mapextractor` keeps paths in `char[128]` (client path under 128 characters); `vmap4extractor -d <client>/Data` writes `./Buildings`; `vmap4assembler Buildings vmaps`; `mmaps_generator --threads N [map]` reads `maps`/`vmaps` and writes `mmaps` in the working directory. | fork `src/tools` @ 2f9aebde (2026-11-19) |
| Playerbots `RandomBotCountMode = 0` (default): the number of random bots online is drawn once at server start between `MinRandomBots` and `MaxRandomBots` (500/2500 gave 1340). `.playerbots bot` (add, `addclass`) is `Console::No`; `.playerbots exec <bot> <command>` is `Console::Yes`; `PlayerbotMgr::HandlePlayerbotCommand(args, master)` is public; an `addclass` bot is re-levelled to its master (more than 3 levels apart) and geared; `talents spec <name>` uses the `PremadeSpecName` names. | `conf/playerbots.conf.dist`, `PlayerbotCommandScript.cpp`, `PlayerbotMgr.cpp/.h`, `ChangeTalentsAction.cpp` @ 405f811 (2026-11-20) |
| Playerbots types accounts by **id** in `acore_playerbots.playerbots_account_type` (1 = random, 2 = AddClass), only for `RNDBOT%` accounts, and never deletes rows. A bot whose account is type 2 is re-levelled to its master and re-geared at login when more than 3 levels apart (`PlayerbotHolder::OnBotLogin`): after a restore from another server a player account inherited a stale type 2 and its alts summoned with `.playerbots bot add` were overwritten. The driver deletes rows of non-`RNDBOT` accounts before each start. | `PlayerbotMgr.cpp`, `RandomPlayerbotMgr.cpp` `AssignAccountTypes` @ 405f811; player report (2026-11-24) |
| `TaxiFlightSpeed` (default 32.0, above 50.0 falls back to 32.0), `InstantFlightPaths` (0, 1, 2 = player toggles at each flight master) and `MaxPrimaryTradeSkill` (0-11, default 2) exist in the fork's `worldserver.conf.dist`. mod-no-hearthstone-cooldown (AGPL-3.0, no SQL, loader `Addmod_no_hearthstone_cooldownScripts`) clears the Hearthstone (8690, 39937) cooldown in `OnPlayerBeforeTeleport` while that spell is being cast; `NoHearthstoneCooldown.Enable` / `.Announce` (English login line), both 1 by default; its hooks match the fork's signatures. | fork `worldserver.conf.dist`, `PlayerScript.h` @ 32fd347; module @ 832ef5e (2026-11-24) |
| dbimport aborts when `acore_auth.realmlist` is missing (`Could not prepare statements of the Login database`): a backup from another server may leave it out on purpose. | local restore of a backup from another AzerothCore server (2026-11-20) |
| A 3.3.5a client with several `Data/<locale>` folders starts in the one named by `SET locale "xxXX"` in `WTF/Config.wtf`: copying `Data/frFR` in is not enough. Playerbots texts (`ai_playerbot_texts.text_loc2` for French) follow the locale of the real players online; ~130 replies are hard-coded English. | local client, `PlayerbotMgr::OnPlayerLogin`, `PlayerbotTextMgr.cpp` @ 405f811 (2026-11-20) |
| Channels are keyed by name (`ChannelMgr::GetJoinChannel`): at login a client joins built-in channels under its own language names, the server (`UpdateLocalChannels` after a zone change) and Playerbots use the server DBC locale (`BroadcastHelper::GetLocale`): a frFR client and the bots were in different General/Trade channels. `CanPacketReceive` runs just before the handler (world thread for `CMSG_JOIN_CHANNEL`). | fork `ChannelHandler.cpp`, `ChannelMgr.cpp`, `PlayerUpdates.cpp`, `WorldSession.cpp`; Playerbots `PlayerbotMgr.cpp` @ 405f811 (2026-11-20) |
| `Rate.InstanceResetTime` multiplies the DBC raid/heroic reset period, floored to whole days, at least 1 day (0.15 → raids daily, 0.43 → every 3 days); stored `characters.instance_reset` times keep the reset already planned. `SkillGain.Gathering` also drives fishing; `Rate.ArenaPoints` exists. No core key multiplies gathered quantities. mod-assistant sells at `item_template.BuyPrice` (its zeroing SQL is commented out); only its services have `*.Cost` keys (copper). | fork `InstanceSaveMgr.cpp`, `PlayerUpdates.cpp`, `WorldConfig.cpp` @ 32fd347; mod-assistant @ 77505b1 (2026-11-23) |
| MySQL 8.4.13 Linux `linux-glibc2.28-x86_64-minimal.tar.xz`: 79 753 532 B, sha256 `5dfbb764…3d4ed2` (MD5 `fb536f5d…c0740`, not cross-checked: dev.mysql.com refuses scripts); has `mysqld`, `mysql`, `mysqldump`, `mysqladmin`, `libmysqlclient.so.24`, own OpenSSL/protobuf/Abseil in `lib/private`; `mysqld` still needs system `libaio.so.1` + `libnuma.so.1`, `mysql` needs `libncurses.so.6`/`libtinfo.so.6`. | cdn.mysql.com, ELF `DT_NEEDED` of the tarball (2026-11-27) |
| Steam Deck, SteamOS 3.9.5 (build 20261023.100), glibc 2.43: the MySQL 8.4.13 minimal tarball's `mysqld`/`mysqldump`/`mysqladmin` start, `mysql` fails (`libncurses.so.6` missing: Arch has only `libncursesw.so.6`); `/usr/lib/ossl-modules/legacy.so` present; `/home` ext4 (NVMe), microSD ext4; Proton 7-11, Experimental, GE-Proton in `compatibilitytools.d`. | the maintainer's Deck (2026-11-27) |
| The fork builds on Linux in its CI (Ubuntu 22.04/24.04, system Boost/OpenSSL/libmysqlclient); static Boost is requested on Windows only (`deps/boost/CMakeLists.txt`); on Linux the OpenSSL `legacy` provider comes from OpenSSL's module directory (`OPENSSL_MODULES` overrides it; the fork never checks the `OSSL_PROVIDER_load` result). On Linux configs are read from the compile-time `_CONF_DIR` (CMake `CONF_DIR`, default `<prefix>/etc`, also the install destination), not `configs/`: our build sets `-DCONF_DIR=configs` (relative to the working directory, like Windows). | fork `core-build-playerbots.yml`, `OpenSSLCrypto.cpp`, `Config.cpp` `GetConfigPath`, `src/cmake/showoptions.cmake` @ 32fd347 (2026-11-27) |
| Arch ships **OpenSSL 4** (`core/openssl` 4.1.0: `libssl.so.4`); `libssl.so.3` only in the compat package `core/openssl-3` (3.5.9, providers in `/usr/lib/openssl-3/ossl-modules`). `archlinux:base` has no `openssl-3`: the Linux servers failed with `libssl.so.3: cannot open shared object file` → OpenSSL 3 + `legacy.so` bundled. | archlinux.org package API, Arch smoke test run 46065205234 (2026-11-28) |

| Account data types: 0 global config, 1 character config, 2 global bindings, 3 character bindings, 4 global macros, 5 character macros, 6 character layout, 7 character chat; global ones in `acore_characters.account_data (accountId, type, time, data)`, per character in `character_account_data (guid, type, time, data)`; action bars in `character_action (guid, spec, button, action, type)`. | fork `WorldSession.h`, `data/sql/base/db_characters` @ 03fe795 (2026-12-04) |
| ConsolePortLK `1.5.0-rc2` (tag = commit `9947937`, Artistic-2.0): eight add-on folders (ConsolePort, ConsolePortAdvanced, ConsolePortBar, ConsolePortHelp, ConsolePortKeyboard, ConsolePortLoader, ConsolePortUI_Loot, ConsolePortUI_Menu); GitHub archive 10 900 045 B, sha256 `63be186a…0fddf7a`. WoWpadX `1.0.0` (MIT, SDL3 + Qt) `WoWpadX-1.0.0-x64.zip` 22 195 216 B, sha256 `ebf85db0…8fc8c1`, `WoWpadX/WoWpadX.exe`: `-l <game>` starts the game and maps, `-n` headless, exits with the game unless `-k`, `--stop`. WoWpadX reads `settings.json`/`keybinds.json` and writes `log.txt` in its working folder (else AppData); without them its defaults (`KeybindDefaults.h`, modifier style 0: LB Shift, LT Ctrl, RB F7, RT F8, Y/B/A/X F9-F12, D-pad F1-F4, Back F5, Start F6, Guide Numpad *, paddles Numpad 0-3, stick WASD + H/V); `exportBindings` is unused. ConsolePortLK shows its controller choice while `ConsolePortSettings` is nil and its calibration while a button of its type has no key (`ConsolePortSettings.calibration` = button -> key) or `stickRadialType` is 0; it no longer loads `Controllers/WoWmapper.lua`. | GitHub releases, WoWpadX README + sources (`AppSettings`, `BindManager`, `Log`), ConsolePortLK `Init.lua`, `Splash.lua`, `Lookup.lua` @ 9947937 (2026-12-04) |
| logind: `Inhibit("sleep", who, why, "delay")` returns a descriptor (the lock); `PrepareForSleep(bool)` announces sleep (true) and waking (false); the delay is capped by `InhibitDelayMaxUSec` (5 s default). | freedesktop logind D-Bus API (2026-12-04, Deck value to measure) |

Update this table when a fact is (re)verified; date it.

## 5. Key decisions (see `docs/decisions/`)

- **0001** Tauri 2 + Svelte 5 + TypeScript; Rust core in independent crates.
- **0002** MySQL 8.4 LTS **portable**, one instance per realm, `127.0.0.1`, clean shutdown only.
- **0003** **Full build**: one binary per flavor/catalog release with every catalog
  module compiled in; modules toggled at runtime (config + `Updates.AllowedModules`);
  `world` DB regenerated on module removal.
- **0004** Declarative manifests + per-emulator Rust drivers; closed step vocabulary.
- **0005** Public GitHub repo, GitHub Releases + mirror list, SignPath signing.
- **0006** Server data downloaded from the pinned upstream release, never re-hosted.
- **0007** Launcher-imposed instance config (paths, ports, credentials,
  migrations off) declared in the emulator manifest `instance` section;
  instance layout `instances/<id>/{bin,sql,configs,logs,db}`.
- **0008** `database.applyWhenDisabled`: SQL of modules that read their own
  tables while disabled (AHBot) is applied even when not chosen.
- **0009** Database snapshot = cold copy of the MySQL data directory after
  dbimport with the base module set (mandatory + `applyWhenDisabled`), made by
  the CI smoke test; restored by extraction + `--init-file` root password, then
  an incremental dbimport. Only for new databases; must match build key and MySQL version.
- **0010** Signed index: one envelope file (`payload` text + ed25519 signature
  over a domain prefix + payload), trusted keys compiled in, `serial`
  anti-rollback, builds selected by catalog pins; published as a GitHub
  release asset by CI from `main` (`RK_INDEX_SIGNING_KEY` secret).
- **0011** Runtime supervisor: each manifest process declares `stop`
  (`close-stdin`: clean exit at EOF, also when the launcher dies; `terminate`:
  stateless, kill-on-close Job Object); MySQL never killed, adopted on next
  start; `EmulatorDriver` trait in `rk-runtime`; AzerothCore accounts written
  directly (SRP6 like upstream), realm 1 address set before each start.
- **0012** World regeneration on module removal: `regenerate` in the
  instance record; tables moved to `<db>_rk_previous` (one `RENAME TABLE`),
  dbimport rebuilds from base SQL + remaining modules (~2 min); finalize drops
  the copy, rollback moves it back. Player databases never rebuilt.
- **0013** Client integration: option values in `instance.json`; module
  assets = archives of the module repo at its pinned commit (sha256), never
  re-hosted, unpacked into `assets/<sha>/`; server overrides via the
  instance overlay `instances/<id>/data` (junctions + hard-linked `dbc/`);
  client files tracked by sha256 in `clients/<client>.json` (player's own
  file moved to `.rk-backup`, edited tracked files never deleted);
  `rk play` prepares, starts, launches, stops the servers when the game exits.
- **0014** `rk-launcher`: player actions shared by the app and the CLI
  (install, update, repair, resume, modules, options, client, accounts);
  errors as `UiError{code, params, detail}` (`error.<code>` in the locales);
  progress and session events; `pending.json` makes an interrupted
  install/update/repair resume with the same plan; repair = update to the
  current build with a unique backup label.
- **0015** Distribution: per-user NSIS only (no MSI), `release-app.yml`
  (manual, draft by default), SignPath when its secrets exist, updater feed
  `latest.json` in the `app-latest` release (only when `RK_UPDATER_PUBKEY`
  + private key are set), opt-in crash reports (local, redacted, GitHub
  issue opened by the player), release artifacts = ZIP with zstd entries.
- **0016** Backups: manual = player databases only (`manual-<secs>.sql`,
  kept); automatic `before-*` dumps pruned to the newest 5; restore =
  resumable `instance-<id>` op (full dump first, drop + replay only the
  player databases the dump holds with `mysql --one-database`, dbimport);
  `rk join <address>` / Home panel points the client at a LAN host.
- **0017** Realm settings = emulator manifest `settings` (sections of
  options, new `number` type), values under `realm` in `instance.json`,
  `User` layer of core files; driver copies `GameType` to `realmlist.icon`.
  `rk uninstall` (optional last backup, shared downloads removed with the
  last realm). Data root choosable before the first install
  (`location.json` in `%LOCALAPPDATA%\RealmKeeperData`; the picked folder itself since 0019).
- **0018** Beta readiness: free space checked before downloads, unpacking and
  a new install (catalog `unpackedSize`, emulator `instance.diskSize`);
  `disk.full`/`disk.fullNow`, `port.inUseBy` (netstat + tasklist);
  `rk diagnostic` / footer copy (redacted); `rk client find` (bounded
  scan); `EmulatorDriver::population` polled every 20 s; `daily-*` backups
  (keep 7) after a clean stop; `preferences.json` in the app dir
  (`dailyBackup`, `hideWhilePlaying`); tray icon; window state plugin +
  fit to the screen; release notes shown after a launcher update.
- **0019** The picked folder is the data root (new/empty or already a data
  root: marker `.realmkeeper`, `location.notEmpty`); a missing root is
  never recreated (`missing`, UI: locate it or use the default); another data
  root can be chosen at any time; a realm whose configs name another folder is
  `moved`: start refused (`instance.moved`), resume re-runs `modules-<id>`.
- **0020** Data safety: clean stop on Windows shutdown/log-off (shutdown
  block reason), power request while an operation works, data roots in
  synchronised or non-NTFS folders refused (`location.synced`/`unsupported`),
  quarantined binaries found from `.rk-binaries` (`server.filesMissing`).
  GM panel from manifest `consoleActions` (values checked by
  `rk_core::console`), start progress from process `startup` markers +
  "ready" notification when hidden, client add-ons as assets from a pinned
  repository archive (`addons` → `Interface/AddOns`, MultiBot). Several realms:
  `name` in the record, duplicate (cold copy, `bin`/`sql` hard-linked, new DB
  port), export `.rkrealm` (`realm.json`, `bindings.json`, player-data dump),
  import (install + restore + bindings, `import.json` resumable).
- **0021** Project name **RealmKeeper** (0.2.0): crates `rk-*`, CLI `rk`, env
  `RK_*`, identifier `io.github.realmkeeper.launcher`, launcher folder
  `%LOCALAPPDATA%\RealmKeeperData` (not `RealmKeeper`: the per-user installer
  puts the program there), marker `.realmkeeper`, exports `.rkrealm`, MySQL
  account `rk`. Logo = keep with a keyhole gate in a hexagon (`Logo.svelte`,
  `icons/logo.svg`); wordmark Cinzel + Cinzel Decorative R/K. No migration of
  0.1.x installs (start fresh). New index signing key (`RK_INDEX_SIGNING_KEY`):
  after a rotation CI keeps only the previous serial.
- **0022** Backups while the servers run: run by the app's session
  (`SessionControl::while_running`, it holds the lock): manifest `savePlayers`
  (`saveall`, waits for `All players saved.`), then a one-transaction dump;
  a stop waits for it; refused while starting. Unused `assets/<sha>/` pruned
  after changes (never while a realm is unfinished). Optional LAN firewall rule
  (`rk-launcher::firewall`, one elevated run (ADR 0034), per program + readiness
  port, Private/Domain; removed at uninstall).
  Smoke test round B: SRP6 logon + realm list, bots online, AHBot auctions.
- **0023** Module NPCs: manifest `spawns` (`creature` template + `game_tele`
  place names); `EmulatorDriver::prepare_start` deletes the launcher's
  `creature` rows (guids 9 900 000-9 900 999) and re-inserts those of the
  enabled modules from `game_tele` joined with `creature_template`
  (`.npc add` is `Console::No`). Transmog, enchanter, reagent bank in
  Stormwind and Orgrimmar.
- **0024** Second emulator prototype: Mists of Pandaria 5.4.8 (build 18414,
  enUS) from `1LineAtaTime/LoA-Pandaria-Playerbots`, built by our CI (never
  upstream binaries, extractors included), on the `mysql-8-4` component
  (8.0 only if 8.4 fails), dumps as snapshot + built-in updater, game data
  (dbc/maps/vmaps/mmaps, hours) extracted from the player's client into the
  store by a resumable step, `drivers/pandaria`. Emulator-specific code in
  the engine counts as an abstraction defect.
- **0025** Bot party from the launcher: our module `mod-realmkeeper`
  (`github.com/FayneDre/mod-realmkeeper`, GPL-2.0-or-later, required by the
  `playerbot` flavor, cloned next to this repository) adds `.rk party
  add|remove|list` console commands (bot from the addclass pool, then level,
  premade spec and gear set by the module; `RKPARTY` reply lines); manifest
  `party` (classes, spec numbers, roles); `SessionControl::ask` gathers the
  reply; Bots tab sub-tabs Settings | Party.
- **0026** Restore from another server: manifest `realmTables` (`realmlist`)
  kept across `db-restore`; the restore runs post-install again with the
  bindings looked up by name (old `bindings.json` put back on rollback) and
  renders the configs, keeping those the realm's older build lacks.
- **0027** Optional module SQL: option type `sql` (`database`, `file`),
  files packaged by CI (`optionalSql` in the build plan, at
  `sql/modules/<id>/<file>`), emulator `instance.optionalSql` (source,
  target `.../db-{database}/rk-optional`), step `optional-sql` before
  dbimport (module + update operations), turning one off schedules the
  database rebuild (ADR 0012); smoke test round B applies them all.
  `requires` (another option's values) for files needing a client patch.
  Individual Progression: 22 files, off by default (4 need patch-V/S),
  under `optionGroups`; game cache cleared when build, modules or options
  change (`rk_client::cache_owner`).
- **0028** Handoff between computers: a folder the player already
  synchronises (Google Drive, OneDrive...; `<app dir>/handoff.json` holds
  it and the machine id); a shared realm (`instances/<id>/handoff.json`:
  uid, generation, played) is exported to `<folder>/<uid>/state-<gen>-<machine>.rkrealm`
  + `head-<machine>.json` (written last, size + sha256) at each clean stop;
  pure decision `upToDate | toSend | toTake | arriving | conflict`; take
  back = other computer's choices (`set_choices`) + restore; conflicts are
  never merged (player picks); not encrypted (personal folder only).
- **0029** Module settings in tables: an option `target` may be
  `{database, table, column, where}` and a choice may carry `tables`
  (`set` columns); content databases the module touches only, plain SQL
  names, integer values; `rk-runtime` writes them (`UPDATE`) before each
  start, after `prepare_start`, so they survive world rebuilds. AHBot:
  auctions per house, quality mix, prices.
- **0030** Database started alone: `Server::hold_database` (instance lock
  held, MySQL started or adopted), `take_over` by the next start (stopping
  the servers stops it too); app `start_database` / `stop_database`
  (refused while the servers run: toast) / `database_connection`; changes
  refused while it runs alone (`database.runningAlone`); `rk db start|stop`.
  Module `maintenance` actions (`clear: {database, table, with}`, plain
  names, no free SQL): servers stopped, player data dumped first
  (`before-maintenance-*`), one transaction; confirmed in a modal; AHBot
  `clear-auctions` (players' auctions included); `rk maintenance`.
- **0031** (Proposed) Linux and the Steam Deck: `linux-x86_64` server build
  in the same CI run (ubuntu-22.04, static Boost, bundled libraries, smoke
  test in an `archlinux` container), `sourceKey` (platform-independent)
  compared by handoff/exports/restores, MySQL 8.4 minimal tarball (`.tar.xz`),
  snapshot per platform, executables named without extension, process groups
  + `PR_SET_PDEATHSIG`, logind inhibitor, `Wow.exe` through Proton (Steam
  shortcut preferred), AppImage. Deck checks (system libraries) pending.
- **0032** (Proposed) Steam shortcut: non-Steam game = the launcher with
  `--play <realm>` (tag `RealmKeeper`, `appid` kept on update), `shortcuts.vdf`
  edited losslessly (`rk-client` `binvdf`) only while Steam is closed,
  most recent Steam user; Linux first. App: single instance (a second start
  forwards `--play`), exits after the realm's clean stop when started with
  `--play`; Home "Add to Steam"; artwork from `tools/steam-artwork.py`
  embedded in `rk-launcher` (`assets/steam`), never over the player's own.
- **0033** (Proposed) Launcher in Steam Game Mode: the launcher's own Steam
  entry (tag `RealmKeeper`, no launch options; Options window, `rk steam
  add-launcher|remove-launcher`); controller and arrow-key navigation
  (`app/src/lib/nav.ts`: spatial focus moves inside the open modal, Gamepad
  API standard mapping, A press, B Escape, LB/RB tabs, LT/RT game versions);
  SIGTERM/SIGINT/SIGHUP = clean stop; MySQL in its own process group.
  To measure on the Deck: what Steam's "Exit game" sends and when it kills.
- **0034** No background scripts (an unsigned launcher starting a hidden
  `-EncodedCommand` PowerShell made Avast quarantine it): firewall read
  through `INetFwPolicy2`/`INetworkListManager` in process, changed by the
  launcher's own executable run elevated (`--rk-firewall <request>`,
  `rk_winfw::elevated_entry` first in both `main`), only `RealmKeeper <realm>`
  rules; crate `rk-winfw` (Windows calls, `unsafe` with SAFETY comments);
  false positive checklist in the `release-app.yml` summary; FAQ `#antivirus`.
- **0035** (Proposed) Players saved before sleep (Linux): logind `delay`
  lock held by the app (`os::watch_sleep`, zbus), `PrepareForSleep(true)`
  -> `saveall` of every running realm (`while_running`) within the granted
  delay (max 20 s), lock taken again after waking.
- **0036** (Proposed) Controller play: client manifest `controller`
  (`assets` with a new release `url` source, `mapper` program + `{game}`
  arguments); 3.3.5a = ConsolePortLK add-ons + WoWpadX (`-l {game} -n`, in
  the game's Proton prefix, `Z:\` path); per-computer preference
  `controller` (Options > Game, `rk client controller on|off|show`),
  downloaded when turned on, never pruned; error `controller.missing`;
  `setup` = add-on `!RealmKeeperController` written by the launcher, giving
  `ConsolePortSettings` (type, calibration = WoWpadX default keys) a first
  value so ConsolePortLK skips its setup screens.
- **0037** (Proposed) Action bars per computer: AzerothCore driver swaps
  `character_action` + account data types 2/3/6 of player accounts in
  `prepare_start` when `DriverContext::device` (handoff machine id)
  differs from `rk_device_state`; tables `rk_device_*` in characters.
- Scope v1: solo + LAN; Internet later. Linux (ADR 0031) in progress; macOS later.

Never re-propose rejected options (MariaDB, Docker/WSL2, per-combination builds,
reduced in-game settings) unless the user asks.

## 6. Repository layout

```
├─ CLAUDE.md                 this file
├─ Cargo.toml                Rust workspace (crates/* + app/src-tauri)
├─ deny.toml                 cargo deny: advisories, GPL-3.0-compatible licences, crates.io only
├─ package.json              npm workspace root (app) + catalog validation
├─ catalog/                  manifests + JSON Schemas (see catalog/README.md)
├─ crates/
│  ├─ rk-core/              domain model, Catalog, resolver (pure, no I/O)
│  ├─ rk-catalog/           load catalog from disk + cross-manifest validation
│  ├─ rk-conf/              lossless .conf parser + layered renderer (pure, no I/O)
│  ├─ rk-db/                portable MySQL instance: init, start/stop, accounts, backup/restore
│  ├─ rk-store/             content-addressed store, parallel resumable sha256-verified downloads
│  ├─ rk-engine/            transactional step executor: journal, resume, rollback, atomic dir swap
│  ├─ rk-runtime/           supervisor: start order, readiness, console, logs, clean stop; driver trait
│  ├─ rk-client/            player's client: detection, realmlist, managed patch files, launch
│  ├─ rk-launcher/          player actions for app + CLI: errors, progress, sessions, crash reports
│  ├─ rk-winfw/             Windows firewall through its COM API + elevated self-run (ADR 0034)
│  └─ rk-cli/               `rk` binary (CI, support, power users)
├─ drivers/
│  ├─ azerothcore/           AzerothCore driver: accounts (SRP6), realm list
│  └─ pandaria/              LoA Pandaria driver (ADR 0024 prototype): accounts (sha_pass_hash), realm list
├─ app/
│  ├─ src/                   Svelte 5 UI (lib/api.ts, lib/i18n/)
│  └─ src-tauri/             thin Tauri adapter (commands.rs)
├─ tools/
│  ├─ validate-catalog.mjs   JSON Schema + layout validation of the catalog
│  ├─ check-i18n.mjs         key and placeholder parity of every locale with en.json
│  ├─ steam-artwork.py       Steam library artwork of the realm shortcuts (Pillow; output committed)
│  ├─ test-guard.mjs         regression cases for the shell guard hook (npm run test:hooks)
│  ├─ clean-target.mjs       keeps Cargo target/ under a size limit (SessionStart hook, npm run clean:target)
│  ├─ ci/cdp.mjs, ci/ui-smoke.mjs   DevTools driver + UI smoke test (npm run test:ui)
│  └─ git-hooks/             pre-commit / commit-msg logic (Node, cross-platform)
├─ .githooks/                git hook entry points (core.hooksPath, set by npm install)
├─ .github/dependabot.yml    weekly grouped updates: SHA-pinned actions, cargo, npm
├─ .github/workflows/
│  ├─ ci.yml                 Windows full checks + Linux portable crates + cargo deny / npm audit
│  ├─ release-app.yml        launcher installer: build, SignPath, update feed, release (manual)
│  ├─ build-server.yml       full server build + package + smoke test, Windows and Linux (ADR 0031:
│  │                         ubuntu-22.04 build, Arch container smoke test) from one plan (on demand /
│  │                         catalog changes; reuses an artifact when its build key is unchanged)
│  └─ build-server-pandaria.yml   MoP prototype (ADR 0024): build + extractors + artifact, no publish yet
├─ tools/ci/                 build-plan.mjs, package-server.mjs, smoke-test.mjs (+ auth-client.mjs), index.mjs,
│                            zip-zstd.mjs (release archives), app-release.mjs (launcher release),
│                            package-pandaria.mjs (MoP prototype artifact), fetch-mysql.ps1/.sh,
│                            bundle-libs.sh (Linux servers' libraries in lib/, ADR 0031)
├─ docs/                     architecture.md, roadmap.md, decisions/ (ADRs), faq.md + faq.{fr,de,es}.md
│                            (player help, anchors linked from the UI errors)
├─ .claude/
│  ├─ settings.json          shared permissions + hooks, co-author attribution off
│  ├─ hooks/                 guard-shell.mjs (PreToolUse), after-edit.mjs (PostToolUse)
│  └─ skills/                add-module, add-emulator, bump-pins, commit, new-adr
├─ CONTRIBUTING.md  SECURITY.md  LICENSE (GPL-3.0-or-later)
```

### Automation

| Hook | When | Does |
|---|---|---|
| `.claude/hooks/guard-shell.mjs` | before Bash/PowerShell | blocks AI attribution in commits, `--no-verify`, force push, `core.hooksPath` changes, private words |
| `.claude/hooks/after-edit.mjs` | after Edit/Write | private-word scan; `catalog/` → schema validation; locales → i18n parity; `.rs` → rustfmt |
| `tools/clean-target.mjs` | session start (background, once a day) | `target/` over 40 GB (`RK_TARGET_LIMIT_GB`): drops `incremental/` caches, then the largest profiles; skipped while cargo/rustc/rk runs; log `target/.rk-clean.log` |
| `.githooks/pre-commit` | `git commit` | private words in staged diff; catalog / i18n / `cargo fmt --check` on relevant files |
| `.githooks/commit-msg` | `git commit` | Conventional Commits; rejects AI co-author trailers and private words |

When a hook blocks you, fix the cause; never work around it.

### Skills

| Skill | Use for |
|---|---|
| `add-module` | add/update a module manifest from upstream facts |
| `add-emulator` | new emulator family, flavor or client |
| `bump-pins` | update pinned commits / component versions |
| `commit` | checks + Conventional Commit + push, following the privacy and no-co-author rules |
| `new-adr` | record an architecture decision |


`rk-db` and driver (`drivers/azerothcore/tests/mysql.rs`: every driver
statement on the real tables) integration tests need a real MySQL: set `RK_MYSQL_BASEDIR` to an
unpacked MySQL 8.4 ZIP (`tools/ci/fetch-mysql.ps1` downloads a verified one).

## 7. Commands

```sh
npm install                                   # JS deps (root + app workspace)
npm run dev                                   # Tauri dev mode (needs Rust)
npm run check                                 # svelte-check + unit tests + catalog schema + i18n parity
npm run test:unit                             # vitest: pure TypeScript of the app (`app/src/**/*.test.ts`)
npm run validate:catalog                      # catalog JSON Schema + layout only
npm run check:i18n                            # locale parity only (every locale vs en.json)
npm run test:ui                               # UI smoke test (debug app built with the ui-smoke.mjs config)
npm run clean:target                          # shrink target/ now if over the limit (--dry-run / --limit <GB> via node tools/clean-target.mjs)
cargo test --workspace                        # Rust tests, incl. the real catalog
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
cargo deny check advisories licenses sources bans   # deny.toml (cargo install cargo-deny --locked)
cargo run -p rk-cli -- catalog validate
cargo run -p rk-cli -- catalog resolve --emulator azerothcore --module mod-ah-bot
cargo run -p rk-cli -- store fetch --url <url> --size <bytes> --sha256 <hex>   # into .local/store
cargo run -p rk-cli -- component install mysql-8-4   # engine: download + atomic extract into .local/rk
cargo run -p rk-cli -- install solo [--index <file|url>]   # from the signed index (default: published one)
cargo run -p rk-cli -- install solo --server <artifact.zip> [--db-snapshot <snapshot.zip>]   # local files
cargo run -p rk-cli -- index show [<file|url>]   # verify and print the index
cargo run -p rk-cli -- start <id>            # foreground: console on stdin, Ctrl+C / .stop = clean stop
cargo run -p rk-cli -- account create <id> <name> [--password <p>] [--gm 3]
cargo run -p rk-cli -- module enable|disable <id> <module>...   # servers stopped
cargo run -p rk-cli -- update <id> [--server <artifact.zip>]   # new catalog release; dumps every DB first
cargo run -p rk-cli -- update <id> --check     # only say whether the signed index offers another build
cargo run -p rk-cli -- repair <id>           # reinstall server files + configs of the current release
cargo run -p rk-cli -- uninstall <id> [--no-backup]   # remove a realm (ADR 0017)
cargo run -p rk-cli -- resume <id>           # finish an interrupted install/update/repair/module change, or fix a moved realm's paths
cargo run -p rk-cli -- option set|show <id> [<module>|realm <option>=<value>...]   # servers stopped
cargo run -p rk-cli -- client set <game folder> [--locale frFR] | show | find | prepare <id>
cargo run -p rk-cli -- play <id> [--keep-running]   # prepare client, start servers, launch the game
cargo run -p rk-cli -- backup list|create <id> | restore|delete <id> <name>   # player-data backups (ADR 0016)
cargo run -p rk-cli -- join <address>        # point the client at a LAN host and launch the game
cargo run -p rk-cli -- diagnostic            # support report (redacted), ADR 0018
cargo run -p rk-cli -- firewall show|allow|remove <id>   # LAN firewall rule (allow/remove ask for elevation), ADR 0022
cargo run -p rk-cli -- steam show|remove <id> | add <id> --exe <AppImage> [--name <n>]   # Steam shortcut (Linux, Steam closed), ADR 0032
cargo run -p rk-cli -- steam add-launcher --exe <AppImage> | remove-launcher   # the launcher itself for Game Mode, ADR 0033
cargo run -p rk-cli -- db start|stop <id>    # the realm's MySQL alone (start: foreground, Enter or Ctrl+C stops), ADR 0030
cargo run -p rk-cli -- maintenance <id> <module> <action> --yes   # module cleanup, e.g. mod-ah-bot clear-auctions (backup first), ADR 0030
node tools/ci/auth-client.mjs --self-test | --login <user> <password>   # SRP6 logon client of the smoke test
cargo run -p rk-cli -- realm duplicate <source> <id> [--name <n>] | export <id> <file> | import <file> <id> [--name <n>] | rename <id> [<name>]   # ADR 0020
cargo run -p rk-cli -- handoff folder [<path>] | status|share|unshare|take <id> | send <id> [--keep-mine] | list | join <uid> <id>   # ADR 0028 (RK_HANDOFF_DIR: a second "computer")
node tools/ci/index.mjs keygen|entry|update|verify   # CI side of the index (ADR 0010)
node tools/ci/zip-zstd.mjs <dir> <out.zip> [--level 19]   # release archive (ADR 0015)
```

Environment (2026-11-13): Windows 11, PowerShell + Git Bash, Rust 1.100 (rustup,
MSVC target), Visual Studio 2022 Build Tools (MSVC 14.44, Windows SDK 10.0.26100),
Node 24, git, gh (authenticated). In a fresh shell, if `cargo` is not found,
prepend `%USERPROFILE%\.cargo\bin` to `PATH`. Build Tools reinstalled
2026-11-15 (C++ workload, MSVC 14.44, SDK 10.0.26100). Run cargo from
PowerShell: in Git Bash, `/usr/bin/link` shadows MSVC's `link.exe`.

Release builds: `npm run build` (per-user NSIS; signed releases only from
`release-app.yml`). The app uses `RK_ROOT` when set (e.g. `.local/rk` to
see the dev instances). Quick local check without
installers: `cd app && npx tauri build --debug --no-bundle`.

## 8. Conventions

### Catalog
- File name == `id` (kebab-case); flavors/modules live under their emulator dir.
- Pin full 40-char commits; `ref` is informational.
- `deny_unknown_fields` everywhere: **change `catalog/schema/*.json` and
  `crates/rk-core/src/manifest.rs` together**, then run both validators.
- A flavor's `requiredModules` must be `removable: false`; removable modules use
  `activation.mode: "config"`.
- Use the `add-module`, `add-emulator` and `bump-pins` skills for catalog work.

### Rust
- `#![forbid(unsafe_code)]` in library crates. The app crate denies it too,
  except `app/src-tauri/src/os.rs` (Win32 calls, each with a SAFETY comment;
  window calls run on the main thread), and `rk-winfw/src/sys.rs` (firewall
  COM calls, same rule). Never run PowerShell or another script interpreter
  in the background (ADR 0034). Errors: `thiserror` in libraries,
  `anyhow` only in binaries.
- `rk-core` stays pure (no fs/net/process). I/O goes in dedicated crates.
- Deterministic outputs (`BTreeMap`/`BTreeSet`, sorted directory reads).
- Tauri layer is an adapter: no business logic in `app/src-tauri`.
- Tests against the real catalog live in `crates/rk-catalog/tests/`.

### UI (Svelte 5 + TS)
- Runes (`$state`, `$derived`, `$effect`), strict TypeScript.
- Every string through `t()`; add keys to **every** locale (`en`, `fr`, `de`, `es`).
  New locales: `Locale` + `LOCALES` in `i18n.svelte.ts`, `LocalizedText` in
  `rk-core/src/text.rs` and `common.schema.json`.
  Catalog text through `localized()`.
- Styling only via CSS variables in `app/src/app.css` (light + dark).
- Layout: left rail of game versions (one emblem per catalog client) + tabs +
  panels with gilded corners (`.panel`, `.panel-title`, `.btn-play`); dark is
  the primary theme. Show real states only, never placeholder data.
- Dialogs and anything the player unfolds to read (details, reports, short
  forms, long lists such as the module picker) open in `Modal.svelte`, never
  as inline `<details>` or panels that grow the page.
- The layout never moves because something happened: errors of an action,
  confirmations and warnings are toasts (`<Notify>`, `lib/toasts.svelte.ts`,
  bottom right, over the page and over modals); a toast outlives the
  component that raised it and an error stays until closed; a lasting state
  (interrupted change, moved realm, crashed server) is the realm's status in
  the hero, with its action in place of Play; short hints swap text in a
  line that is always there. Inside a modal, its own result or error may
  show in the modal (it does not move the page).
- The launcher draws its own title bar (`decorations: false`): logo + title,
  tabs and languages as one `.segmented` bar each, `WindowControls`; drag via
  `data-tauri-drag-region`. Window calls go through `appWindow` in `api.ts`.
- Expansion emblems are **original SVGs** in `app/src/lib/emblems/`, chosen by
  `client.branding.emblem` in the catalog. Never Blizzard logos or look-alikes
  (principle 7); unknown ids fall back to a generic emblem.
- Tauri calls only through `app/src/lib/api.ts`, mirrored in `commands.rs`.

### Git
- Repository: `github.com/FayneDre/realmkeeper` (public), default branch `main`.
- Use the `commit` skill. Conventional Commits, English, no trailers.
- Commit only when the maintainer asks. **The maintainer decides every push**:
  a commit request is not a push request; never push on your own initiative
  (not even to trigger CI). Never `--no-verify`, never force-push.
- Commit identity is repository-local (GitHub handle + no-reply e-mail); don't change it.
- Never commit build outputs, installed servers, client files or secrets.
- Workflow actions are pinned by full commit SHA with the version in a comment
  (`uses: owner/action@<sha> # vX.Y.Z`); Dependabot bumps them. Secrets never sit
  in a step that builds or installs dependencies.
- Architecture changes need an ADR in `docs/decisions/` (`new-adr` skill).

### Licensing
- Launcher: **GPL-3.0-or-later** (`LICENSE`). Upstream emulators/modules keep
  their own licenses (AzerothCore GPL-2.0); manifests record SPDX ids.

## 9. Current status

See `docs/roadmap.md` (2026-11-14). Phase 0 done. Phase 1 exit reached: the
server build workflow compiles the Playerbot fork with every catalog module,
reuses artifacts by build key, and the smoke test makes a database snapshot
(ADR 0009) and is green on its restore (modules off/on); a publish job releases
the build and signs the index (ADR 0010) once `RK_INDEX_SIGNING_KEY` is set;
remaining: zstd.
Phase 2 started: `rk-store`, `rk-conf`, `rk-db` and the `rk-engine`
executor are done, with the install steps and `rk install` (ADR 0007/0008),
verified end to end locally (servers start), and `--db-snapshot` restore
(ADR 0009) and `--index` (signed index, ADR 0010).
Phase 3 started (2026-11-15): `rk-runtime` supervisor and the AzerothCore
driver (`drivers/azerothcore`): `rk start <id>` (console, clean stop) and
`rk account create` verified locally; the maintainer logged in and played
(phase exit). Module lifecycle: `rk module enable|disable` with post-install
steps (AHBot account + character, `bindings.json`) and world regeneration on
removal of a world-changing module (`RENAME TABLE` aside + dbimport), and
`rk update` (new build: full dump, swap, dbimport; rollback restores the
dump), verified. Instance lock shared by start / module / update. Phase 3
done.
Phase 4 (2026-11-15): `rk-client` (detection by version resource,
realmlist + `Config.wtf`, cache, managed patch files), module options
(`rk option set`) selecting upstream assets (Individual Progression
patch-V/S, J/U, classic DBCs) with the server data overlay, `rk client
set|show|prepare` and `rk play` (ADR 0013). Next: phase 5 (public app). UI: left
rail of realms, Home (real "not installed" states) and Server settings
(modules) tabs; Account, Bots and Backups are placeholders until their phases.
Phase 5 (2026-11-15): `rk-launcher` (ADR 0014) shared by the CLI and the
app; UI wired to real states (install wizard, Play/start/stop, consoles,
modules, options, accounts, resume, update, Repair; verified by driving the
app over CDP on `pubtest`); `rk repair|resume`; per-user NSIS, release
workflow with SignPath + signed update feed, opt-in crash reports, zstd
release archives (ADR 0015). Updater key pair set (2026-11-15, private key
kept by the maintainer outside the repo); first `release-app.yml` run
published the draft `app-v0.1.0`. Remaining: SignPath project (maintainer).
After phase 5 (2026-11-15): Bots tab (Playerbots options, verified keys;
options of mandatory modules now listed and settable), Backups tab and
`rk backup` (ADR 0016, restore verified on `pubtest`), `rk join` / LAN
join panel, stop timeout counted from the last output line, `AlreadyExited`
stop outcome. Beta readiness and player comfort (ADR 0018, 2026-11-15):
free-space checks, port owners, diagnostic report, client auto-detection,
live players/bots, daily backups, tray icon, window state.
Install location used as picked; renamed or moved data roots and realms
recovered (ADR 0019, `pubtest` renamed and relocated by `rk resume`).
ADR 0020 (2026-11-16): data safety, GM panel, start progress, MultiBot
add-on, several realms per game version (name, duplicate, export, import;
verified on `pubtest` → `pubcopy` and `pubimport`).
ADR 0021 (2026-11-16): renamed to RealmKeeper 0.2.0 (logo, wordmark, `rk`
names, repository renamed, new index signing key and `RK_*` secrets). The
index is republished by the next `build-server` publish (new key).
2026-11-18: RealmKeeper 0.3.0 published (`app-v0.3.0`, unsigned, update feed
on). ADR 0022: backups while the servers run, asset pruning, LAN firewall
rule (verified locally on `pubtest`), smoke test logon / bots / AHBot.
2026-11-18: 0.3.1 (Play once online, GM panel fixed, account work in the
realm's database turn). No beta phase: releases go public directly.
2026-11-19: 0.3.2 (six optional modules: transmog, autobalance, dungeon
clear, enchanter, assistant, reagent bank; bilingual release notes in
`app/src/lib/release-notes.json`, title bar update button).
2026-11-21: 0.3.3 (bot party from the launcher, ADR 0025; restore from
another server, ADR 0026; game language choice; launcher Options window,
which now holds the launcher language; server update status).
2026-11-21: 0.3.4 (handoff between computers, ADR 0028; AHBot settings in
its table, ADR 0029; optional Individual Progression SQL, ADR 0027; many
more grouped module options; changes an older server build lacks refused).
2026-11-23: 0.3.5 (German and Spanish; Server and Modules tabs, new title
bar; raid reset, profession and arena point settings; handoff sent when the
launcher quits; game language list, issue #6).
2026-11-24: 0.3.6 (flight path speed, instant flights and primary profession
settings; No Hearthstone cooldown module; stale Playerbots account types of
player accounts removed before each start).
2026-11-25: 0.3.7 (realms start again: the 0.3.6 cleanup used a multi-table
`DELETE` that MySQL 8.4 rejects without a default database, ERROR 1046).
2026-11-27: 0.3.8 (database started alone with connection details, ADR 0030;
auction houses emptied from the AHBot options).
Remaining before a wide release: SignPath (maintainer).
