use std::time::Duration;
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, WebviewUrl, WebviewWindowBuilder,
};

use crate::settings::{self, AppState};

pub fn toggle_main_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };

    let visible = window.is_visible().unwrap_or(false);
    let minimized = window.is_minimized().unwrap_or(false);

    if visible && !minimized {
        let _ = window.hide();
    } else {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

pub fn open_settings_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("settings") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }

    let _ = WebviewWindowBuilder::new(app, "settings", WebviewUrl::App("settings.html".into()))
        .title("FB Mobile - Settings")
        .inner_size(340.0, 230.0)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .center()
        .background_color(tauri::window::Color(24, 25, 26, 255))
        .build();
}

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let initial_hide_on_blur = app
        .state::<AppState>()
        .0
        .lock()
        .map(|s| s.settings.hide_on_blur)
        .unwrap_or(true);

    let show_hide = MenuItem::with_id(app, "show_hide", "Show / Hide", true, None::<&str>)?;
    let hide_on_blur = CheckMenuItem::with_id(
        app,
        "hide_on_blur",
        "Hide on Click Outside",
        true,
        initial_hide_on_blur,
        None::<&str>,
    )?;
    let always_on_top =
        CheckMenuItem::with_id(app, "always_on_top", "Always on Top", true, false, None::<&str>)?;
    let shortcut_settings =
        MenuItem::with_id(app, "shortcut_settings", "Shortcut Settings...", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;

    if let Ok(mut guard) = app.state::<AppState>().0.lock() {
        guard.hide_on_blur_item = Some(hide_on_blur.clone());
    }

    let menu = Menu::with_items(
        app,
        &[
            &show_hide,
            &hide_on_blur,
            &always_on_top,
            &shortcut_settings,
            &quit,
        ],
    )?;

    let blur_item = hide_on_blur.clone();
    let aot_item = always_on_top.clone();

    let mut builder = TrayIconBuilder::new()
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "show_hide" => toggle_main_window(app),
            "hide_on_blur" => {
                let checked = blur_item.is_checked().unwrap_or(true);
                let updated = if let Ok(mut guard) = app.state::<AppState>().0.lock() {
                    guard.settings.hide_on_blur = checked;
                    Some(guard.settings.clone())
                } else {
                    None
                };
                if let Some(s) = updated {
                    let _ = settings::save_settings(app, &s);
                }
            }
            "always_on_top" => {
                let checked = aot_item.is_checked().unwrap_or(false);
                if let Ok(mut guard) = app.state::<AppState>().0.lock() {
                    guard.always_on_top = checked;
                }
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.set_always_on_top(checked);
                }
            }
            "shortcut_settings" => open_settings_window(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                let skip_toggle = if let Ok(mut guard) = app.state::<AppState>().0.lock() {
                    if let Some(ts) = guard.last_blur_hide {
                        if ts.elapsed() < Duration::from_millis(250) {
                            guard.last_blur_hide = None;
                            true
                        } else {
                            guard.last_blur_hide = None;
                            false
                        }
                    } else {
                        false
                    }
                } else {
                    false
                };

                if !skip_toggle {
                    toggle_main_window(app);
                }
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;
    Ok(())
}
