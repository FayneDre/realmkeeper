# 0035. Players saved before the computer sleeps

- Status: Proposed
- Date: 2026-12-04

## Context

A Steam Deck sleeps when its power button is pressed, often with the game
and the servers still running. Sleep itself loses nothing (the processes
are frozen and go on after waking), but a Deck asleep in a bag may run out
of battery: the servers then die without saving, and the players lose what
they did since the last automatic save (worldserver saves each player every
few minutes, the bots too).

The launcher already keeps the computer awake while an install or an update
works (a logind `block` lock, ADR 0020/0031), and it can save every player
of a running realm without stopping it: `saveall` on the console, then
wait for `All players saved.` (manifest `savePlayers`, ADR 0022).

logind announces sleep with the `PrepareForSleep(true)` signal and waits for
the programs holding a `delay` lock (at most `InhibitDelayMaxUSec`, 5 s by
default) before it sleeps; `PrepareForSleep(false)` after waking.

## Decision

1. On Linux the app holds a logind `delay` lock on `sleep` for its whole
   lifetime ("Saving the players of the running realms"), through the
   system bus (`zbus`, already in Tauri's dependency tree), on a thread of
   its own.
2. On `PrepareForSleep(true)` every running realm saves its players the way
   a live backup does (`SessionControl::while_running`, players saved
   first, nothing else run), within the time logind grants minus half a
   second (never more than 20 s), then the lock is dropped and the computer
   sleeps. A realm starting or stopping is skipped.
3. On `PrepareForSleep(false)` the lock is taken again. Nothing else: the
   supervisor already reports a server that died meanwhile (crashed status).
4. Without a system bus or logind the launcher works as before (a message
   on stderr).
5. Windows is unchanged: a desktop rarely sleeps with the servers running
   (the launcher keeps it awake only during operations), and Modern
   Standby announces sleep differently. To revisit if players ask.

## Consequences

- A sleep with realms running takes up to a few seconds longer.
- Players lose at most what they did in the last seconds before sleep, even
  if the battery runs out later.
- To measure on the Deck (test list): `InhibitDelayMaxUSec`, the time
  `saveall` takes with 500 bots, and that the servers and the game go on
  after waking (time jumps, the client's connection).
