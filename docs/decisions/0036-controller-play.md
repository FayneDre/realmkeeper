# 0036. Playing with a controller: ConsolePortLK and WoWpadX

- Status: Proposed
- Date: 2026-12-04

## Context

The 3.3.5a client has no controller support. On a Steam Deck the player
either plays with a Steam Input layout made for keyboard and mouse
(trackpads as mouse, buttons as keys), or uses a controller interface
add-on. The launcher itself is driven with the pad (ADR 0033): the goal
is one Steam controller layout (the standard gamepad one) for the launcher
and the game.

- **ConsolePortLK** (leoaviana, Artistic-2.0): the ConsolePort add-on
  back-ported to 3.3.5a: radial menus, action bars, interface cursor. It
  expects key presses for the pad buttons.
- **WoWpadX** (leoaviana, MIT, SDL3): turns the controller into those key
  presses and the mouse moves ConsolePortLK expects. `-l <game> -n` starts
  the game headless and exits with it. It is a Windows program: under
  Proton or Wine it must run in the game's prefix (it sends input to the
  game's window), which `-l` does.
- Neither is published by Blizzard; both are downloaded from their authors'
  GitHub pages (principle 7 and ADR 0006: never re-hosted).

## Decision

1. The client manifest gets an optional `controller` section: `assets`
   (archives, module asset format: `repository` + `commit`, or a new
   release `url` source, size and sha256 pinned) and a `mapper` (`asset`,
   `program` inside it, `arguments` with `{game}`, `license`). 3.3.5a:
   ConsolePortLK at commit `9947937` (the `1.5.0-rc2` tag, its eight add-on
   folders) and WoWpadX `1.0.0` (`WoWpadX/WoWpadX.exe -l {game} -n`).
2. A per-computer preference `controller` (Options, game section; `rk
   client controller on|off|show`). Turning it on downloads and unpacks the
   archives into `assets/<sha256>/` first (store, resumable); they are
   never pruned (ADR 0022) since any realm may use them.
3. Before each launch (realm or LAN join), with the preference on, the
   add-ons are copied into the client as tracked files (removed once it is
   off), and the mapper starts the game in place of its executable: the
   same Proton or Wine prefix on Linux, `{game}` as a `Z:\` path there.
   The game process is still watched by its executable name.
4. On, but its files gone: `controller.missing` (turn it off and on).
5. **Nothing to set up by hand.** WoWpadX runs on its built-in defaults
   (no `settings.json`: modifier style 0, LB = Shift, LT = Ctrl, RB = F7,
   RT = F8, right buttons F9-F12, D-pad F1-F4, Back/Start F5/F6, Guide
   Numpad *, paddles Numpad 0-3, stick W/A/S/D + H/V). ConsolePortLK's
   setup (controller choice, then button calibration) shows only while
   `ConsolePortSettings` is nil, and its calibration is
   `ConsolePortSettings.calibration` (button -> key, bound with
   `SetBinding` at each load). WoWpadX does not export it (its
   `exportBindings` setting is unused; ConsolePortLK no longer loads
   WoWmapper's `Controllers/WoWmapper.lua`). So the manifest's optional
   `setup` makes the launcher write a small add-on, `!RealmKeeperController`
   (the `!` sorts it before ConsolePort, so it loads first), whose only line
   gives `ConsolePortSettings` a first value when it is nil: ConsolePortLK's
   own defaults, type `XBOX` (the Deck has the same buttons), the keys
   above as calibration, `stickRadialType = 1` (16-way, WoWpadX's H/V),
   `skipGuideBtn` (the Steam / Xbox button belongs to the system).
   ConsolePortLK's own saved settings, once written at the first logout,
   replace it; the other ConsolePort add-ons take their defaults silently.

## Consequences

- One Steam layout for the launcher and the game; the player can still use
  their own Steam layout with the preference off.
- One more unsigned upstream program on the player's computer (WoWpadX,
  only when chosen), which sends key presses to another program: antivirus
  programs may remove it (ADR 0034). It sits in the data folder, so the
  exclusion the FAQ (`#antivirus`) already asks for covers it; a file gone
  from its unpacked folder (which only appears complete) gives
  `controller.blocked` with the folder and the antivirus help, and the
  release summary lists its pinned archive for a one-time false positive
  submission (valid until the pin moves). It is never re-signed or
  re-hosted.
- ConsolePortLK starts ready to play; its settings then live in the
  client's `WTF` like any add-on's (per computer). A player who already
  used ConsolePortLK keeps their own settings.
- WoWpadX runs in the game folder (the game needs it as working folder):
  it writes its `log.txt` there, rewritten at each start.
- To check on the Deck (test list): SDL3 sees the Steam virtual pad under
  Proton, the game window gets the keys, WoWpadX ends with the game, and
  that ConsolePortLK opens without its setup screens (add-on load order:
  `!` first) and that every button does what its icon says. Fallback if WoWpadX
  does not work under Proton: a community keyboard layout on the realm's
  Steam shortcut.
