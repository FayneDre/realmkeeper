#!/usr/bin/env node
// Keeps the Cargo `target/` folder from growing without bound.
//
// Cargo never prunes stale artifacts: every dependency version, feature set and
// incremental session stays in `target/<profile>`, and a debug folder reached
// 139 GB unnoticed. This script measures `target/` and, when it exceeds a limit:
//   1. removes every profile's `incremental/` cache (rebuilt on demand);
//   2. if still over the limit, removes whole profile folders, largest first.
// Everything removed is a build output that `cargo build` regenerates.
//
// Usage:
//   node tools/clean-target.mjs [--dry-run] [--force] [--limit <GB>] [--background]
//   --force       ignore the once-a-day throttle
//   --background  return at once and clean in a detached process (SessionStart hook)
// Environment: RK_TARGET_LIMIT_GB overrides the default limit (40).
// Never runs while cargo, rustc or a built RealmKeeper program is running.

import { existsSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync, appendFileSync } from "node:fs";
import { spawn, spawnSync } from "node:child_process";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const target = join(root, "target");
const stamp = join(target, ".rk-clean-stamp");
const logFile = join(target, ".rk-clean.log");
const DAY_MS = 24 * 60 * 60 * 1000;
const GB = 1024 ** 3;

const args = process.argv.slice(2);
const flag = (name) => args.includes(name);
const option = (name) => {
  const index = args.indexOf(name);
  return index >= 0 ? args[index + 1] : undefined;
};
const dryRun = flag("--dry-run");
const force = flag("--force");
const limitGb = Number(option("--limit") ?? process.env.RK_TARGET_LIMIT_GB ?? 40);
const background = flag("--background");

if (!existsSync(target)) process.exit(0);
if (!Number.isFinite(limitGb) || limitGb <= 0) {
  console.error(`clean-target: invalid limit ${limitGb}`);
  process.exit(1);
}

if (!force && !dryRun) {
  try {
    const last = Number(readFileSync(stamp, "utf8"));
    if (Date.now() - last < DAY_MS) process.exit(0);
  } catch {
    // No stamp yet: first run.
  }
}

if (background) {
  const rest = args.filter((a) => a !== "--background");
  const child = spawn(process.execPath, [fileURLToPath(import.meta.url), ...rest], {
    cwd: root,
    detached: true,
    stdio: "ignore",
    windowsHide: true,
  });
  child.unref();
  process.exit(0);
}

const quiet = !process.stdout.isTTY;
const log = (line) => {
  const text = `${new Date().toISOString()} ${line}`;
  if (!quiet) console.log(line);
  try {
    appendFileSync(logFile, text + "\n");
  } catch {
    // The log is a convenience only.
  }
};

/** True while something may be writing into or running from target/. */
function buildBusy() {
  const names = ["cargo", "rustc", "rk", "rk-cli", "realmkeeper", "rust-analyzer-proc-macro-srv"];
  if (process.platform === "win32") {
    const out = spawnSync("tasklist", ["/FO", "CSV", "/NH"], { encoding: "utf8", windowsHide: true }).stdout ?? "";
    const running = new Set(out.split(/\r?\n/).map((l) => l.split('","')[0].replace(/^"/, "").toLowerCase()));
    return names.some((n) => running.has(`${n}.exe`));
  }
  return names.some((n) => spawnSync("pgrep", ["-x", n]).status === 0);
}

/** Size in bytes of a folder; hard links counted once (cargo links deps/ outputs into the profile root). */
function folderSize(dir, seen = new Set()) {
  let total = 0;
  let entries;
  try {
    entries = readdirSync(dir, { withFileTypes: true });
  } catch {
    return 0;
  }
  for (const entry of entries) {
    const path = join(dir, entry.name);
    if (entry.isSymbolicLink()) continue;
    if (entry.isDirectory()) {
      total += folderSize(path, seen);
    } else {
      try {
        const st = statSync(path, { bigint: true });
        const key = `${st.dev}:${st.ino}`;
        if (st.ino !== 0n && seen.has(key)) continue;
        seen.add(key);
        total += Number(st.size);
      } catch {
        // Vanished while walking.
      }
    }
  }
  return total;
}

/** Cargo profile folders: those holding a `.cargo-lock` (target/<profile> or target/<triple>/<profile>). */
function profiles() {
  const found = [];
  const scan = (dir, depth) => {
    for (const entry of readdirSync(dir, { withFileTypes: true })) {
      if (!entry.isDirectory()) continue;
      const path = join(dir, entry.name);
      if (existsSync(join(path, ".cargo-lock"))) found.push(path);
      else if (depth > 0) scan(path, depth - 1);
    }
  };
  scan(target, 1);
  return found;
}

const show = (bytes) => `${(bytes / GB).toFixed(1)} GB`;
const remove = (path, reason) => {
  log(`${dryRun ? "would remove" : "removing"} ${path.slice(root.length + 1)} (${reason})`);
  if (!dryRun) rmSync(path, { recursive: true, force: true, maxRetries: 3 });
};

if (buildBusy()) {
  log("skipped: cargo, rustc or a RealmKeeper program is running");
  process.exit(0);
}

const limit = limitGb * GB;
let size = folderSize(target);
log(`target/ = ${show(size)} (limit ${show(limit)})`);

if (size > limit) {
  // Sizes measured before removal so a dry run predicts the same outcome.
  const incrementalBytes = new Map();
  for (const profile of profiles()) {
    const incremental = join(profile, "incremental");
    if (!existsSync(incremental)) continue;
    const bytes = folderSize(incremental);
    incrementalBytes.set(profile, bytes);
    remove(incremental, `incremental cache, ${show(bytes)}`);
    size -= bytes;
  }

  if (size > limit) {
    const bySize = profiles()
      .map((path) => ({ path, bytes: folderSize(path) - (incrementalBytes.get(path) ?? 0) }))
      .sort((a, b) => b.bytes - a.bytes);
    for (const { path, bytes } of bySize) {
      if (size <= limit) break;
      remove(path, `profile, ${show(bytes)}`);
      size -= bytes;
    }
  }
  log(`target/ now ${dryRun ? "would be" : "is"} about ${show(Math.max(size, 0))}`);
}

if (!dryRun) writeFileSync(stamp, String(Date.now()));
