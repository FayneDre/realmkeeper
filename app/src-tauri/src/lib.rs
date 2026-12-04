//! Tauri shell. Keep this crate thin: business logic belongs in `crates/*`
//! (`rk-launcher`), this layer only adapts it to commands and events.
//! Unsafe code is refused here, except in `os` (Win32 calls, audited).
#![deny(unsafe_code)]

mod commands;
mod os;
mod tray;

use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_window_state::StateFlags;

/// Smallest window the pages are laid out for (`tauri.conf.json`); the pages
/// and modals scroll inside the window, so the height only has to leave room
/// for the title bar and the hero (a 1280x800 Steam Deck under its panel).
const MIN_WIDTH: f64 = 1024.0;
const MIN_HEIGHT: f64 = 640.0;

pub fn run() {
    // Opt-in crash reports (ADR 0015): written locally, offered at next start.
    rk_launcher::crash::install_hook(&rk_launcher::app_dir(), env!("CARGO_PKG_VERSION"));
    tauri::Builder::default()
        // One launcher: a second start (a Steam shortcut, ADR 0032) hands
        // its arguments to this one and exits. Registered first.
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            commands::forwarded(app, argv);
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        // Size and place as the player left them (the first start is centred).
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(StateFlags::POSITION | StateFlags::SIZE | StateFlags::MAXIMIZED)
                .build(),
        )
        .setup(|app| {
            // The launcher update feed exists only in release builds made by
            // CI with the updater public key (ADR 0015).
            if commands::has_update_feed(app.handle()) {
                app.handle()
                    .plugin(tauri_plugin_updater::Builder::new().build())?;
            }
            let state = commands::AppState::open(app.handle());
            app.manage(state);
            app.manage(tray::create(app.handle())?);
            commands::send_unsent_realms(app.handle());
            #[cfg(unix)]
            stop_on_signals(app.handle().clone());
            // A Steam Deck sleeps on its power button: save the players of
            // the running realms first (ADR 0035).
            #[cfg(target_os = "linux")]
            {
                let handle = app.handle().clone();
                os::watch_sleep(move |budget| commands::save_before_sleep(&handle, budget));
            }
            if let Some(window) = app.get_webview_window("main") {
                let _ = fit_to_screen(&window);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the window with servers running (or a send or backup
            // going on after a stop): stop them cleanly
            // first (worldserver saves the world and logs the bots out).
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                if !app.state::<commands::AppState>().has_work() {
                    return;
                }
                api.prevent_close();
                request_exit(app);
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::catalog_overview,
            commands::launcher_overview,
            commands::register_client,
            commands::find_clients,
            commands::install_space,
            commands::install_instance,
            commands::update_instance,
            commands::server_update,
            commands::repair_instance,
            commands::resume_instance,
            commands::rebuilds_for,
            commands::set_modules,
            commands::instance_options,
            commands::set_options,
            commands::cancel_operation,
            commands::create_account,
            commands::list_accounts,
            commands::set_gm_level,
            commands::online_characters,
            commands::teleport_locations,
            commands::run_console_action,
            commands::party_offered,
            commands::party_add,
            commands::party_remove,
            commands::party_members,
            commands::start_instance,
            commands::stop_instance,
            commands::database_status,
            commands::start_database,
            commands::stop_database,
            commands::database_connection,
            commands::run_maintenance,
            commands::console_command,
            commands::launch_game,
            commands::realm_settings,
            commands::uninstall_instance,
            commands::data_location,
            commands::set_data_location,
            commands::crash_reports,
            commands::check_app_update,
            commands::install_app_update,
            commands::dismiss_crash_report,
            commands::list_backups,
            commands::backup_now,
            commands::delete_backup,
            commands::firewall_status,
            commands::allow_firewall,
            commands::remove_firewall,
            commands::restore_backup,
            commands::duplicate_instance,
            commands::export_instance,
            commands::read_export,
            commands::import_instance,
            commands::handoff_settings,
            commands::set_handoff_folder,
            commands::handoff_status,
            commands::handoff_share,
            commands::handoff_unshare,
            commands::handoff_send,
            commands::handoff_take,
            commands::handoff_shared,
            commands::handoff_join,
            commands::rename_instance,
            commands::open_backups_folder,
            commands::join_lan,
            commands::diagnostic_report,
            commands::preferences,
            commands::set_preferences,
            commands::protons,
            commands::controller_available,
            commands::set_controller,
            commands::set_tray_texts,
            commands::take_play_request,
            commands::steam_status,
            commands::add_to_steam,
            commands::remove_from_steam,
            commands::launcher_steam_status,
            commands::open_steam_keyboard,
            commands::add_launcher_to_steam,
            commands::remove_launcher_from_steam,
        ])
        .build(tauri::generate_context!())
        .expect("error while building RealmKeeper")
        .run(|app, event| {
            // The last moment before the process ends, including when
            // Windows shuts down or logs off (tao exits right after): the
            // servers still running stop cleanly first (ADR 0020).
            if let tauri::RunEvent::Exit = event {
                let state = app.state::<commands::AppState>();
                if state.has_work() {
                    tauri::async_runtime::block_on(state.shutdown());
                }
            }
        });
}

/// Quits the launcher; servers still running are stopped cleanly first
/// (the window shows why it waits).
pub fn request_exit(app: &AppHandle) {
    if !app.state::<commands::AppState>().has_work() {
        app.exit(0);
        return;
    }
    tray::show_main(app);
    let _ = app.emit("closing", ());
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        app.state::<commands::AppState>().shutdown().await;
        app.exit(0);
    });
}

/// SIGTERM, SIGINT and SIGHUP (Steam's "Exit game" in Game Mode, a
/// terminal closed, Ctrl+C) are a request to quit like closing the window:
/// the servers still running stop cleanly first (ADR 0033). Later signals
/// while that stop runs change nothing.
#[cfg(unix)]
fn stop_on_signals(app: AppHandle) {
    use tokio::signal::unix::{signal, SignalKind};
    tauri::async_runtime::spawn(async move {
        let (Ok(mut term), Ok(mut int), Ok(mut hup)) = (
            signal(SignalKind::terminate()),
            signal(SignalKind::interrupt()),
            signal(SignalKind::hangup()),
        ) else {
            eprintln!("cannot watch the stop signals");
            return;
        };
        let mut asked = false;
        loop {
            tokio::select! {
                _ = term.recv() => {}
                _ = int.recv() => {}
                _ = hup.recv() => {}
            }
            if !asked {
                asked = true;
                request_exit(&app);
            }
        }
    });
}

/// Keeps the window on the screen it opens on: a laptop screen smaller than
/// the default (or the minimum) size gets a window that fits its work area.
///
/// On Linux the work area is not reliable (Wayland reports the whole
/// monitor, so the Steam Deck's desktop panel covered the bottom of the
/// window, and positions are ignored): a window that does not fit there is
/// maximized instead, the window manager then keeps it clear of the panels.
fn fit_to_screen(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    let monitor = match window.current_monitor()? {
        Some(monitor) => monitor,
        // Not mapped yet (Wayland): the primary monitor is the best guess.
        None => match window.primary_monitor()? {
            Some(monitor) => monitor,
            None => return Ok(()),
        },
    };
    let area = monitor.work_area();
    let (max_w, max_h) = (area.size.width, area.size.height);
    let min =
        tauri::LogicalSize::new(MIN_WIDTH, MIN_HEIGHT).to_physical::<u32>(monitor.scale_factor());
    if min.width > max_w || min.height > max_h {
        window.set_min_size(Some(tauri::PhysicalSize::new(
            min.width.min(max_w),
            min.height.min(max_h),
        )))?;
    }
    if window.is_maximized()? {
        return Ok(());
    }
    let size = window.outer_size()?;
    if cfg!(target_os = "linux") {
        let screen = monitor.size();
        // Less than 48 pixels left for a panel (860 high on the Deck's
        // 800-pixel screen): let the window manager fit it.
        if size.width > max_w
            || size.height > max_h
            || size.height + 48 > screen.height
            || size.width > screen.width
        {
            window.maximize()?;
        }
        return Ok(());
    }
    if size.width > max_w || size.height > max_h {
        window.set_size(tauri::PhysicalSize::new(
            size.width.min(max_w),
            size.height.min(max_h),
        ))?;
        window.set_position(area.position)?;
    }
    Ok(())
}
