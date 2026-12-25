//! Neatfall: the window, the tray icon and the background thread.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod sorter;

use crate::sorter::{Choice, Core, View};
use neatfall_engine::{
    Config,
    notify::{FolderWatch, wait_for_change},
};
use std::{
    path::PathBuf,
    sync::{Mutex, MutexGuard},
    thread,
    time::{Duration, Instant},
};
use tauri::{
    AppHandle, Emitter, Manager, State, WindowEvent, Wry,
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent},
};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

const THEME_EVERY: Duration = Duration::from_secs(5);
const HIDDEN: &str = "--hidden";

/// Never lock this on the main thread: a long sort would freeze the window.
struct Shared(Mutex<Core>);

impl Shared {
    fn core(&self) -> MutexGuard<'_, Core> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

struct Tray {
    icon: TrayIcon,
    pause: MenuItem<Wry>,
}

// Commands the window can call. `async` keeps them off the main thread.

#[tauri::command(async)]
fn default_config() -> Config {
    Config::default()
}

#[tauri::command(async)]
fn view(shared: State<Shared>) -> View {
    shared.core().view()
}

#[tauri::command(async)]
fn preview(shared: State<Shared>) -> Result<Vec<Choice>, String> {
    shared.core().preview()
}

#[tauri::command(async)]
fn begin(
    app: AppHandle,
    shared: State<Shared>,
    sort: Vec<PathBuf>,
    keep: Vec<PathBuf>,
) -> Result<(), String> {
    let result = shared.core().begin(&sort, &keep);
    changed(&app);
    result
}

#[tauri::command(async)]
fn set_paused(app: AppHandle, shared: State<Shared>, paused: bool) -> Result<(), String> {
    let result = shared.core().set_paused(paused);
    changed(&app);
    result
}

#[tauri::command(async)]
fn undo(app: AppHandle, shared: State<Shared>, id: String) -> Result<(), String> {
    let result = shared.core().undo(&id);
    changed(&app);
    result
}

#[tauri::command(async)]
fn save_config(app: AppHandle, shared: State<Shared>, config: Config) -> Result<(), String> {
    let result = shared.core().save_config(config);
    changed(&app);
    result
}

/// Returns false if the user closed the picker without choosing.
#[tauri::command(async)]
fn choose_folder(app: AppHandle, shared: State<Shared>) -> Result<bool, String> {
    let Some(picked) = app.dialog().file().blocking_pick_folder() else {
        return Ok(false);
    };
    let folder = picked.into_path().map_err(|e| e.to_string())?;
    shared.core().change_folder(folder)?;
    changed(&app);
    Ok(true)
}

#[tauri::command(async)]
fn open_folder(app: AppHandle, shared: State<Shared>) -> Result<(), String> {
    let folder = shared.core().folder().ok_or("No folder is set.")?;
    let opened = app
        .opener()
        .open_path(folder.to_string_lossy(), None::<&str>);
    opened.map_err(|_| "Windows couldn’t open that folder.".into())
}

/// Opens one of the folders files are sorted into.
#[tauri::command(async)]
fn open_sorted(app: AppHandle, shared: State<Shared>, folder: String) -> Result<(), String> {
    let path =
        (shared.core().sorted_folder(&folder)).ok_or("That folder isn’t in the settings.")?;
    let opened = app.opener().open_path(path.to_string_lossy(), None::<&str>);
    opened.map_err(|_| "Windows couldn’t open that folder.".into())
}

#[tauri::command(async)]
fn show_file(app: AppHandle, shared: State<Shared>, id: String) -> Result<(), String> {
    let file = shared
        .core()
        .moved_file(&id)
        .ok_or("That file isn’t in the history.")?;
    let plain = neatfall_engine::engine::show(&file);
    let shown = app.opener().reveal_item_in_dir(plain);
    shown.map_err(|_| "That file is no longer there.".into())
}

#[tauri::command(async)]
fn autostart(app: AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(false)
}

#[tauri::command(async)]
fn set_autostart(app: AppHandle, on: bool) -> Result<(), String> {
    let auto = app.autolaunch();
    if auto.is_enabled().unwrap_or(false) == on {
        return Ok(());
    }
    let result = if on { auto.enable() } else { auto.disable() };
    result.map_err(|_| "Windows didn’t allow changing the startup setting.".into())
}

fn main() {
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            show_window(app)
        }))
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .args([HIDDEN])
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            view,
            default_config,
            preview,
            begin,
            set_paused,
            undo,
            save_config,
            choose_folder,
            open_folder,
            open_sorted,
            show_file,
            autostart,
            set_autostart
        ])
        .setup(|app| {
            // NEATFALL_DATA lets tests run without touching real settings.
            let data = match std::env::var_os("NEATFALL_DATA") {
                Some(path) => PathBuf::from(path),
                None => app.path().app_local_data_dir()?,
            };
            app.manage(Shared(Mutex::new(Core::open(data)?)));
            build_tray(app.handle())?;
            if !std::env::args().any(|a| a == HIDDEN) {
                show_window(app.handle());
            }
            let app = app.handle().clone();
            thread::spawn(move || work(&app));
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
                // Before the user has agreed to anything there is no reason to stay.
                let app = window.app_handle().clone();
                thread::spawn(move || {
                    if !app.state::<Shared>().core().started() {
                        app.exit(0);
                    }
                });
            }
        })
        .run(tauri::generate_context!());
    if let Err(e) = result {
        eprintln!("Neatfall could not start: {e}");
        std::process::exit(1);
    }
}

/// The background thread: sorts, then sleeps until the folder changes.
fn work(app: &AppHandle) {
    let shared = app.state::<Shared>();
    let mut eye = None;
    let mut watched = None;
    let mut tray_checked = Instant::now();
    loop {
        // Start listening before looking, so nothing slips in between.
        let folder = shared.core().folder();
        if eye.is_none() || folder != watched {
            eye = folder.as_deref().and_then(|f| FolderWatch::new(f).ok());
            watched = folder;
        }
        let (news, nap) = {
            let mut core = shared.core();
            (core.step(), core.next_check())
        };
        if news {
            changed(app);
        } else if tray_checked.elapsed() > THEME_EVERY {
            update_tray(app); // The Windows theme may have changed.
            tray_checked = Instant::now();
        }
        wait_for_change(&mut eye, nap);
    }
}

fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn changed(app: &AppHandle) {
    update_tray(app);
    let _ = app.emit("changed", ());
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let item = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    let pause = item("pause", "Pause")?;
    let menu = Menu::with_items(
        app,
        &[
            &item("open", "Open Neatfall")?,
            &item("folder", "Open Downloads")?,
            &PredefinedMenuItem::separator(app)?,
            &pause,
            &item("undo", "Undo last move")?,
            &PredefinedMenuItem::separator(app)?,
            &item("quit", "Quit Neatfall")?,
        ],
    )?;
    let icon = TrayIconBuilder::new()
        .icon(tray_image(false)?)
        .tooltip("Neatfall")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            let (app, id) = (app.clone(), event.id().0.clone());
            thread::spawn(move || on_menu(&app, &id));
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_window(tray.app_handle());
            }
        })
        .build(app)?;
    app.manage(Tray { icon, pause });
    Ok(())
}

fn on_menu(app: &AppHandle, id: &str) {
    let shared = app.state::<Shared>();
    let result = match id {
        "open" => {
            show_window(app);
            Ok(())
        }
        "folder" => open_folder(app.clone(), shared),
        "quit" => {
            app.exit(0);
            Ok(())
        }
        // Nothing can be paused before the user has started: show the preview.
        "pause" if !shared.core().started() => {
            show_window(app);
            Ok(())
        }
        "pause" => {
            let mut core = shared.core();
            let paused = core.paused();
            core.set_paused(!paused)
        }
        "undo" => shared.core().undo_last(),
        _ => Ok(()),
    };
    changed(app);
    if let Err(message) = result {
        show_window(app);
        let _ = app.emit("problem", message);
    }
}

fn update_tray(app: &AppHandle) {
    let (started, paused) = {
        let shared = app.state::<Shared>();
        let core = shared.core();
        (core.started(), core.paused())
    };
    let idle = !started || paused;
    let tray = app.state::<Tray>();
    let _ = tray
        .pause
        .set_text(if idle { "Start sorting" } else { "Pause" });
    let _ = tray.icon.set_tooltip(Some(match (started, paused) {
        (false, _) => "Neatfall: not started",
        (_, true) => "Neatfall: paused",
        _ => "Neatfall",
    }));
    if let Ok(image) = tray_image(idle) {
        let _ = tray.icon.set_icon(Some(image));
    }
}

/// White on a dark taskbar, ink on a light one, faded while paused.
fn tray_image(faded: bool) -> tauri::Result<Image<'static>> {
    let bytes: &[u8] = if light_taskbar() {
        include_bytes!("../../brand/icons/tray-ink-32.png")
    } else {
        include_bytes!("../../brand/icons/tray-white-32.png")
    };
    let image = Image::from_bytes(bytes)?;
    let mut rgba = image.rgba().to_vec();
    if faded {
        rgba.iter_mut()
            .skip(3)
            .step_by(4)
            .for_each(|alpha| *alpha /= 2);
    }
    Ok(Image::new_owned(rgba, image.width(), image.height()))
}

#[cfg(windows)]
fn light_taskbar() -> bool {
    use windows_sys::{
        Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
        w,
    };
    let (mut value, mut size) = (0u32, 4u32);
    // SAFETY: the buffer is a u32 and `size` says so; both outlive the call.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&raw mut value).cast(),
            &mut size,
        )
    };
    status == 0 && value == 1
}

#[cfg(not(windows))]
fn light_taskbar() -> bool {
    false
}
