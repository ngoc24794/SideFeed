mod navigation;
mod settings;
mod tray;

use std::time::Instant;
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

const MOBILE_USER_AGENT: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.5 Mobile/15E148 Safari/604.1";

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() != ShortcutState::Pressed {
                        return;
                    }
                    let is_active = app
                        .state::<settings::AppState>()
                        .0
                        .lock()
                        .map(|guard| &guard.active_shortcut == shortcut)
                        .unwrap_or(false);
                    if is_active {
                        tray::toggle_main_window(app);
                    }
                })
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            settings::get_settings,
            settings::set_toggle_shortcut,
            settings::set_hide_on_blur
        ])
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?.join("webview_profile");
            std::fs::create_dir_all(&data_dir)?;

            let mut loaded_settings = settings::load_settings(app.handle());
            let mut active_shortcut = settings::parse_shortcut(&loaded_settings.toggle_shortcut)
                .unwrap_or_else(|_| {
                    loaded_settings.toggle_shortcut = settings::DEFAULT_SHORTCUT.to_string();
                    settings::parse_shortcut(settings::DEFAULT_SHORTCUT)
                        .expect("default shortcut must be valid")
                });

            if app.global_shortcut().register(active_shortcut).is_err()
                && loaded_settings.toggle_shortcut != settings::DEFAULT_SHORTCUT
            {
                loaded_settings.toggle_shortcut = settings::DEFAULT_SHORTCUT.to_string();
                active_shortcut = settings::parse_shortcut(settings::DEFAULT_SHORTCUT)
                    .expect("default shortcut must be valid");
                app.global_shortcut().register(active_shortcut)?;
            }

            app.manage(settings::AppState::new(loaded_settings, active_shortcut));

            let start_url: url::Url = "https://m.facebook.com/".parse()?;
            let nav_handle = app.handle().clone();
            let win_handle = app.handle().clone();

            let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::External(start_url))
                .title("FB Mobile")
                .inner_size(375.0, 720.0)
                .min_inner_size(340.0, 520.0)
                .max_inner_size(440.0, 10000.0)
                .resizable(true)
                .maximizable(false)
                .decorations(false)
                .shadow(true)
                .background_color(tauri::window::Color(24, 25, 26, 255))
                .user_agent(MOBILE_USER_AGENT)
                .data_directory(data_dir)
                .initialization_script(include_str!("../scripts/enhance.js"))
                .on_navigation(move |url| navigation::handle_navigation(&nav_handle, url))
                .on_new_window(move |url, _features| {
                    navigation::handle_new_window(&win_handle, url)
                })
                .build()?;

            let close_window = window.clone();
            let event_app = app.handle().clone();
            window.on_window_event(move |event| match event {
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    let _ = close_window.hide();
                }
                WindowEvent::Focused(false) => {
                    let should_hide = if let Ok(mut guard) =
                        event_app.state::<settings::AppState>().0.lock()
                    {
                        if guard.settings.hide_on_blur && !guard.always_on_top {
                            guard.last_blur_hide = Some(Instant::now());
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    };
                    if should_hide {
                        let _ = close_window.hide();
                    }
                }
                _ => {}
            });

            tray::setup_tray(app.handle())?;

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
