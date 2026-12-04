//! Windows integration the player's data depends on (ADR 0020): the
//! computer stays awake during an install or an update, and Windows waits
//! for the servers to stop cleanly before it shuts down or logs off.
//! On Linux (ADR 0031) a logind inhibitor keeps it awake; at shutdown the
//! servers get SIGTERM from systemd and stop cleanly on their own. Before
//! the computer sleeps (a Steam Deck's power button), a logind delay lock
//! gives the launcher time to save the players (ADR 0035).
//!
//! The only module of the app allowed `unsafe` (Win32 FFI): every block has
//! a SAFETY comment.
#![allow(unsafe_code)]

/// Keeps the computer from sleeping while it lives (a power request:
/// tied to the handle, not to a thread).
pub struct KeepAwake {
    #[cfg(windows)]
    handle: windows_sys::Win32::Foundation::HANDLE,
    /// `systemd-inhibit ... cat`: holds the lock while `cat` waits on its
    /// stdin, which closes when we drop it, or when the launcher dies.
    #[cfg(target_os = "linux")]
    inhibitor: std::process::Child,
}

// The handle is a plain kernel handle, usable from any thread.
unsafe impl Send for KeepAwake {}
unsafe impl Sync for KeepAwake {}

impl KeepAwake {
    /// `None` when Windows refuses (the work then runs anyway).
    #[cfg(windows)]
    pub fn new(reason: &str) -> Option<Self> {
        use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::System::Power::{
            PowerCreateRequest, PowerRequestSystemRequired, PowerSetRequest,
        };
        use windows_sys::Win32::System::Threading::{
            POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT, REASON_CONTEXT_0,
        };
        let mut text = wide(reason);
        let context = REASON_CONTEXT {
            Version: 0, // POWER_REQUEST_CONTEXT_VERSION
            Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING,
            Reason: REASON_CONTEXT_0 {
                SimpleReasonString: text.as_mut_ptr(),
            },
        };
        // SAFETY: `context` and its string outlive the call (Windows copies
        // the reason); the handle is closed by `Drop`.
        unsafe {
            let handle = PowerCreateRequest(&context);
            if handle.is_null() || handle == INVALID_HANDLE_VALUE {
                return None;
            }
            if PowerSetRequest(handle, PowerRequestSystemRequired) == 0 {
                CloseHandle(handle);
                return None;
            }
            Some(Self { handle })
        }
    }

    /// `None` without logind (`systemd-inhibit` missing or refused).
    #[cfg(target_os = "linux")]
    pub fn new(reason: &str) -> Option<Self> {
        use std::process::{Command, Stdio};
        let mut inhibitor = Command::new("systemd-inhibit")
            .args([
                "--what=sleep:idle",
                "--mode=block",
                "--who=RealmKeeper",
                &format!("--why={reason}"),
                "cat",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        // Refused at once (no logind, no session): the work runs anyway.
        std::thread::sleep(std::time::Duration::from_millis(100));
        match inhibitor.try_wait() {
            Ok(None) => Some(Self { inhibitor }),
            _ => None,
        }
    }

    #[cfg(not(any(windows, target_os = "linux")))]
    pub fn new(_reason: &str) -> Option<Self> {
        None
    }
}

#[cfg(target_os = "linux")]
impl Drop for KeepAwake {
    fn drop(&mut self) {
        drop(self.inhibitor.stdin.take()); // EOF: `cat` ends, the lock goes
        let _ = self.inhibitor.wait();
    }
}

#[cfg(windows)]
impl Drop for KeepAwake {
    fn drop(&mut self) {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Power::{PowerClearRequest, PowerRequestSystemRequired};
        // SAFETY: the handle came from `PowerCreateRequest` and is closed once.
        unsafe {
            PowerClearRequest(self.handle, PowerRequestSystemRequired);
            CloseHandle(self.handle);
        }
    }
}

/// While `reason` is set, Windows shows it and waits instead of closing the
/// launcher at shutdown or log-off (the player can still force it); the
/// launcher then stops the servers cleanly on its way out.
#[cfg(windows)]
/// Must run on the window's thread (Windows refuses the call elsewhere):
/// see `commands::update_shutdown_block`.
pub fn block_shutdown(window: &tauri::WebviewWindow, reason: Option<&str>) {
    use windows_sys::Win32::System::Shutdown::{
        ShutdownBlockReasonCreate, ShutdownBlockReasonDestroy,
    };
    let Ok(hwnd) = window.hwnd() else {
        return;
    };
    let hwnd = hwnd.0 as windows_sys::Win32::Foundation::HWND;
    // SAFETY: a live top-level window of this process; the string is
    // copied by Windows.
    unsafe {
        match reason {
            Some(reason) => {
                let text = wide(reason);
                ShutdownBlockReasonCreate(hwnd, text.as_ptr());
            }
            None => {
                ShutdownBlockReasonDestroy(hwnd);
            }
        }
    }
}

#[cfg(not(windows))]
pub fn block_shutdown(_window: &tauri::WebviewWindow, _reason: Option<&str>) {}

/// Opens Steam's on-screen keyboard when the launcher runs in Steam Game
/// Mode (gamescope), for a text field chosen with the controller (ADR 0033);
/// whether it was asked. Elsewhere the player has a keyboard (or Steam + X).
#[cfg(target_os = "linux")]
pub fn open_steam_keyboard() -> bool {
    let game_mode = std::env::var_os("GAMESCOPE_WAYLAND_DISPLAY").is_some()
        || std::env::var("XDG_CURRENT_DESKTOP")
            .is_ok_and(|d| d.to_ascii_lowercase().contains("gamescope"));
    if !game_mode {
        return false;
    }
    // Steam handles its own URL; `steam <url>` hands it to the running client.
    for program in ["steam", "xdg-open"] {
        let started = std::process::Command::new(program)
            .arg("steam://open/keyboard")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
        if let Ok(mut child) = started {
            // Reaped in the background: it hands the URL over and exits.
            std::thread::spawn(move || child.wait());
            return true;
        }
    }
    false
}

#[cfg(not(target_os = "linux"))]
pub fn open_steam_keyboard() -> bool {
    false
}

#[cfg(windows)]
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Calls `before_sleep(budget)` each time the computer is about to sleep,
/// holding a logind "delay" lock until it returns: `budget` is the time
/// logind grants (`InhibitDelayMaxUSec`, minus a margin). The lock is taken
/// again after waking. Runs on a thread of its own for the launcher's
/// lifetime; without logind (no system bus) it does nothing.
#[cfg(target_os = "linux")]
pub fn watch_sleep(before_sleep: impl Fn(std::time::Duration) + Send + 'static) {
    let spawned = std::thread::Builder::new()
        .name("sleep-watch".into())
        .spawn(move || {
            if let Err(e) = sleep_watch(&before_sleep) {
                eprintln!("sleep watch unavailable: {e}");
            }
        });
    if let Err(e) = spawned {
        eprintln!("sleep watch not started: {e}");
    }
}

#[cfg(target_os = "linux")]
fn sleep_watch(before_sleep: &dyn Fn(std::time::Duration)) -> zbus::Result<()> {
    use std::time::Duration;
    let bus = zbus::blocking::Connection::system()?;
    let manager = zbus::blocking::Proxy::new(
        &bus,
        "org.freedesktop.login1",
        "/org/freedesktop/login1",
        "org.freedesktop.login1.Manager",
    )?;
    // Subscribed before the lock is taken: no announcement is missed.
    let announcements = manager.receive_signal("PrepareForSleep")?;
    let granted = manager
        .get_property::<u64>("InhibitDelayMaxUSec")
        .map(Duration::from_micros)
        .unwrap_or(Duration::from_secs(5));
    // Half a second kept for releasing the lock; never more than 20 s.
    let budget = granted
        .saturating_sub(Duration::from_millis(500))
        .min(Duration::from_secs(20));
    // The lock is the descriptor itself: dropping it releases the lock.
    let take = || {
        manager
            .call::<_, _, zbus::zvariant::OwnedFd>(
                "Inhibit",
                &(
                    "sleep",
                    "RealmKeeper",
                    "Saving the players of the running realms",
                    "delay",
                ),
            )
            .ok()
    };
    let mut lock = take();
    for announcement in announcements {
        let Ok(going) = announcement.body().deserialize::<bool>() else {
            continue;
        };
        if going {
            if lock.is_some() {
                before_sleep(budget);
            }
            lock = None; // the computer may sleep now
        } else if lock.is_none() {
            lock = take(); // awake again
        }
    }
    Ok(())
}
