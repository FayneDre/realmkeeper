# 0032. The realm as a Steam shortcut

- Status: Proposed
- Date: 2026-11-28

## Context

ADR 0031 starts `Wow.exe` through the newest Proton (`proton run`) and
leaves the Steam integration to a later decision. On a Steam Deck, Game
Mode only shows what Steam started: a game launched by the launcher from
desktop mode has no Steam Input layout, no overlay and no Game Mode. The
usual way in is a "non-Steam game": an entry the player adds in Steam's
library, stored by Steam in `userdata/<account>/config/shortcuts.vdf`, a
binary KeyValues file. Steam reads it at start and writes its own copy back
when it exits, so a change made while it runs is lost.

Two targets are possible for that entry:

- **`Wow.exe` with Proton as its compatibility tool.** Steam starts the game
  itself. The compatibility tool lives in another file (`config/config.vdf`,
  `CompatToolMapping`). Nothing starts the servers first or stops them when
  the game exits: the player would start them by hand from desktop mode.
- **The launcher, with `--play <realm>`.** A native program for Steam (no
  compatibility tool). The launcher does what Play does (prepare the client,
  start the servers, launch the game through Proton once they are online,
  stop them when the game exits) and exits after them. The game is a child
  of the shortcut's process, so Steam Input, the overlay and Game Mode
  follow it (to check on the Deck).

## Decision

1. **The shortcut starts the launcher**: `Exe` = the launcher program (on
   Linux the AppImage file itself, `$APPIMAGE`, not its mount point),
   `LaunchOptions` = `--play <realm>`, `AppName` = the realm's name, tag
   `RealmKeeper`. An entry is the launcher's when it has that tag and those
   options: a renamed realm or a moved launcher updates the same entry, and
   its `appid` is kept (Steam keys play time, artwork and controller
   settings by it). A new entry gets the id Steam itself computes, CRC-32 of
   the quoted target and the name with the top bit set.
2. **`shortcuts.vdf` is edited losslessly** (`rk-client` `binvdf`: every
   node kept with its type and order). The other entries and the player's
   own choices on ours (hidden, overlay, desktop configuration, VR) stay as
   they are. A file that cannot be read is never rewritten. The previous
   file is kept as `shortcuts.vdf.rk-previous`; the new one is written to a
   temporary file and renamed.
3. **Only while Steam is closed**: the pid in `~/.steam/steam.pid` alive and
   named `steam` refuses the change (`steam.running`, "close Steam first").
   The user is the one of `config/loginusers.vdf` with `MostRecent`, else
   the only one in `userdata`; several users and none recent refuse it.
4. **`--play <realm>` in the app**: the window opens on that realm and runs
   Play to the end, then the launcher exits once the servers are stopped
   (Steam sees the game end). A launcher already running receives the
   arguments instead of a second instance starting.
5. **Linux first.** The same file exists on Windows, but there Steam is not
   needed to play; the action is offered on Linux only for now.

## Consequences

- Done (2026-11-28): `rk-client` `binvdf` (binary KeyValues, round trip
  tested on Steam's layout) and `steam` (entry upsert and removal, id,
  most recent user, Steam running, file replacement with a backup).
- Done (2026-11-29): `--play <realm>` in the app (`tauri-plugin-single-instance`
  forwards a second start's arguments; the window shows the realm and plays
  it; a launcher started with `--play` exits after the realm's clean stop,
  once the daily backup and handoff send are done; a crash stays on screen,
  a forwarded request leaves the launcher open), the Home action "Add to
  Steam" (Maintenance column, Linux with Steam installed; adding again
  updates the entry) with `error.steam.*` in every locale, removal at
  uninstall, `rk steam show|add|remove`, artwork drawn by
  `tools/steam-artwork.py` (portrait, wide, hero, logo, icon) embedded in
  `rk-launcher` and written to `<app dir>/steam`, copied to
  `config/grid/<id>{p,,_hero,_logo}.png` only where the player has none
  and removed with the entry only when unchanged.
- Next: the controller work (ConsolePortLK, a Steam Input layout).
- To check on the Deck: Steam Input and the overlay in the game started by
  the launcher under Game Mode; the launcher window in gamescope while the
  servers start.
- If Steam Input does not reach the game this way, the fallback is the
  first target (`Wow.exe` + `CompatToolMapping`) with the servers started by
  the launcher beforehand; that would be a new decision.
