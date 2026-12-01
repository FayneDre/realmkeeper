# 0033. The launcher in Steam Game Mode

- Status: Proposed
- Date: 2026-12-01

## Context

ADR 0032 puts a realm in the Steam library: the entry starts the launcher
with `--play <realm>`, which plays at once and exits after the clean stop.
The maintainer wants more on the Steam Deck: start the **launcher itself**
from Game Mode and, from its window, start the servers, the game, read the
consoles and change settings, with the Deck's controls only.

Constraints:

- Game Mode (gamescope) shows one focused window full screen; there is no
  keyboard or mouse unless Steam Input makes one. For a non-Steam game the
  default Steam Input layout is "Gamepad": Steam exposes a virtual Xbox
  controller (the browser Gamepad API "standard" mapping) and sends no keys.
  A player can choose a layout with keys instead (desktop-style templates).
- The launcher's pages are made of plain HTML controls (buttons, selects,
  inputs) reachable with Tab; arrow keys do nothing yet. Whether the
  WebKitGTK of the AppImage implements the Gamepad API (it needs
  `libmanette` at build time) is not verified.
- "Exit game" in Steam ends the shortcut's process tree: the launcher, and
  through it worldserver, authserver and MySQL. How (signal, delay before a
  kill) is not documented by Valve; it has to be measured on the Deck.
  worldserver stops cleanly when its stdin closes (ADR 0011) but an
  interrupted save or a MySQL killed mid-write is what principle 5 forbids.
  MySQL was started in the launcher's process group, so a signal sent to the
  group reached it before worldserver had stopped.

## Decision

1. **A launcher entry in the Steam library**, next to the realm entries of
   ADR 0032: same tag `RealmKeeper`, `AppName` "RealmKeeper", the launcher
   program, **no launch options** (that is its identity: a realm entry has
   `--play <realm>`). It opens the launcher normally. Added and removed from
   the launcher Options window (Linux with Steam installed, Steam closed) and
   `rk steam add-launcher|remove-launcher`; the same artwork.
2. **The launcher works with a controller** (`app/src/lib/gamepad.ts`):
   - Arrow keys move the focus to the nearest control in that direction
     (spatial navigation), inside the open modal when there is one; Enter
     and Space press it (native), Escape closes the modal (existing).
     Arrows are left alone in text fields, selects and number fields.
   - The Gamepad API (standard mapping) drives the same navigation: D-pad and
     left stick move (repeat while held), A presses, B is Escape, LB / RB the
     previous / next tab, LT / RT the previous / next game version. Polled
     only while a gamepad is connected and the window has the focus.
   - Either path works alone: with a key-sending Steam Input layout the
     arrows do it, with the default Gamepad layout the Gamepad API does.
   - A focus ring is drawn for controller and keyboard moves; the focused
     control scrolls into view. While a controller is in use, the footer
     line shows its buttons in place of the disclaimer (same line, the
     layout does not move).
   - A on a text field asks for Steam's on-screen keyboard
     (`steam steam://open/keyboard`, else `xdg-open`), only under gamescope
     (`GAMESCOPE_WAYLAND_DISPLAY` or `XDG_CURRENT_DESKTOP`); Steam + X stays
     the fallback (to verify on the Deck).
   - The FAQ has a "Steam Deck and Game Mode" section (`#steam-deck`).
3. **A stop request from outside is a clean stop.** On Linux the app treats
   SIGTERM, SIGINT and SIGHUP like closing the window with servers running
   (players saved, servers stopped, MySQL stopped, then exit). MySQL gets its
   own process group like the other servers, so a signal sent to the
   launcher's group reaches the launcher only, which stops them in order.
4. The realm entries of ADR 0032 stay: Play straight from the library is
   still offered.

## Consequences

- To measure on the Deck: what Steam's "Exit game" sends and how long it
  waits before killing (if it kills the whole tree before the clean stop
  ends, the servers need to leave Steam's tree, e.g. `systemd-run --user`;
  that would be a new decision); Gamepad API in the AppImage's WebKitGTK;
  the game window taking over from the launcher's in gamescope and the
  return to the launcher when the game exits.
- A Steam Input layout shipped by the launcher (menu action set for the
  launcher, game action set with ConsolePortLK) and per-device action bars
  remain the next controller decisions.
- New controls must stay reachable with arrows: no focusable element hidden
  under another one, no keyboard trap other than modals.
