# 0037. Action bars and key bindings per computer

- Status: Proposed
- Date: 2026-12-04

## Context

A realm handed off between a desktop and a Steam Deck (ADR 0028) carries
its characters database. The game keeps a character's action bars on the
server (`character_action`) and syncs key bindings and the interface
layout through the server too (account data, `account_data` and
`character_account_data`, types 0-7 with a time each: the client takes the
server's copy when it is newer than its own). Bars and bindings laid out
for a keyboard (1-0, Shift+1...) are useless with a controller interface
(ConsolePortLK, ADR 0036) and the other way round: every handoff would
undo the player's layout on the other computer.

## Decision

1. The AzerothCore driver keeps, in the characters database, the players'
   action bars and account data types 2 (key bindings), 3 (character key
   bindings) and 6 (interface layout) per computer: tables
   `rk_device_state` (the computer that started the realm last),
   `rk_device_action`, `rk_device_account_data`, made by the driver.
2. In `prepare_start` (before worldserver), with the computer id
   (`DriverContext::device`, the handoff machine id of ADR 0028): when the
   last computer was another one, the current rows are kept as that
   computer's, then this computer's rows, when it has some, replace the
   current ones (per character / account). One transaction; nothing moves
   when the computer is the same. The first start on a new computer keeps
   what is there (the player starts from the other layout).
3. Macros, chat settings and the game settings (types 4, 5, 7, 0, 1) stay
   shared. Bot accounts (`RNDBOT%`) are left out.
4. Rows are saved with their times, so the client of each computer finds
   the server copy as old as its own and does not overwrite either.

## Consequences

- Each computer gets back its own bars and bindings after a handoff; a
  character made on one computer starts on the other with its bars.
- The tables travel with the player data (backups, exports, handoff).
- Only for AzerothCore; another driver may do the same or nothing.
- To check on the Deck (test list): the client does not upload its local
  copy over the restored one (times), and ConsolePortLK keeps its own
  settings in the client's `WTF` (per computer already).
