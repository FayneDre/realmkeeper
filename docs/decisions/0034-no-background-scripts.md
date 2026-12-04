# 0034. No background scripts: the firewall through its API, antivirus reputation

- Status: Accepted
- Date: 2026-12-04

## Context

A player's Avast quarantined the launcher and `authserver.exe` when they
made a second realm, with exceptions set on both folders, and its
CyberCapture held the launcher after each update. The launcher is not
signed (SignPath was not set up, ADR 0015), but signing is not the only
cause: behaviour shields score what a program does.

- For the LAN firewall rule (ADR 0022) the launcher started a hidden
  `powershell.exe -NonInteractive -EncodedCommand <base64>`. It did that
  each time a LAN realm's Home tab showed, at uninstall, and to change
  the rule: a hidden PowerShell started an elevated, hidden PowerShell
  with another encoded script. A hidden, encoded PowerShell started by an
  unsigned program is one of the patterns behaviour shields watch most
  closely (MITRE ATT&CK T1059.001, T1027).
- An unsigned program downloads, unpacks and starts other unsigned
  programs that listen on ports (the servers). That is how an installer
  works, but it also looks like malware that drops other programs. It is
  what the launcher does, so it stays.
- Antivirus clouds judge unsigned files one hash at a time: each launcher
  version starts with no reputation until it has been seen or cleared.

## Decision

1. **No script in the background.** The launcher never runs PowerShell or
   another script interpreter behind the player's back. The firewall goes
   through Windows' own COM API, in a new crate `rk-winfw` (the only
   library crate allowed `unsafe`, Windows calls only, each with a SAFETY
   comment):
   - reading (the realm's rules, whether the LAN address is on a network
     Windows treats as public) calls `INetFwPolicy2`, `INetworkListManager`
     and `GetAdaptersAddresses` in the launcher's process, without
     elevation;
   - a change runs **the launcher's own executable** elevated
     (`ShellExecuteExW` `runas`, one UAC prompt naming RealmKeeper) with
     `--rk-firewall <request>`, from a thread of its own in a
     single-threaded apartment (as `ShellExecuteEx` asks). `realmkeeper`
     and `rk` handle that command line before anything else, on Windows
     only. Each change writes its own request file
     (`state/firewall-request-<pid>-<time>-<n>.json`), so two changes at
     once never read each other's. The elevated run reads only a file of
     that name. It removes only rules named `RealmKeeper <realm> …`, each
     name until none is left (several rules may share one), and adds only
     TCP allow rules for programs inside the `instances/` folder next to
     the request's `state/` (`Change::check`). A request rewritten by
     another program before the UAC click therefore cannot open the
     firewall to any other program. The run writes its error next to the
     request (`.error`) and only once it has read the request.
   Rule names, group and profiles are the same as ADR 0022's, so rules
   made by older versions are still read and replaced.
2. **Reputation per release.** `release-app.yml` ends with a checklist in
   the run summary (installer sha256, Avast/AVG and Microsoft false
   positive forms). The maintainer sends those forms, since they ask for
   the submitter's e-mail.
3. **Player help.** FAQ `#antivirus` (four languages): exclusions for
   both folders (program `%LOCALAPPDATA%\RealmKeeper`, data root),
   restoring from Avast's Virus Chest, and CyberCapture.

## Consequences

- Showing a LAN realm no longer starts any process. `netstat`/`tasklist`
  still run, hidden, only when a port is already taken (to name the
  program holding it).
- The elevated run is the full launcher binary: it must stay fast to
  reach (`elevated_entry` comes first in both `main` functions, before
  Tauri, the single-instance plugin or logging).
- Code signing remains the real fix for reputation (ADR 0015). It is
  still not set up.
- Not verified yet: the elevated change on a real machine (needs a UAC
  click), and whether Avast stops flagging this version.
