use serde::{Deserialize, Serialize};
use std::{path::PathBuf, sync::Mutex, time::Instant};
use tauri::{menu::CheckMenuItem, AppHandle, Manager, State, WebviewWindow};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

pub const DEFAULT_SHORTCUT: &str = "Alt+Shift+F";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct AppSettings {
    pub toggle_shortcut: String,
    pub hide_on_blur: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            toggle_shortcut: DEFAULT_SHORTCUT.to_string(),
            hide_on_blur: true,
        }
    }
}

pub struct RuntimeState {
    pub settings: AppSettings,
    pub active_shortcut: Shortcut,
    pub always_on_top: bool,
    pub last_blur_hide: Option<Instant>,
    pub hide_on_blur_item: Option<CheckMenuItem<tauri::Wry>>,
}

pub struct AppState(pub Mutex<RuntimeState>);

impl AppState {
    pub fn new(settings: AppSettings, active_shortcut: Shortcut) -> Self {
        Self(Mutex::new(RuntimeState {
            settings,
            active_shortcut,
            always_on_top: false,
            last_blur_hide: None,
            hide_on_blur_item: None,
        }))
    }
}

fn settings_path(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|dir| dir.join("settings.json"))
        .map_err(|e| format!("Failed to resolve app data directory: {e}"))
}

pub fn load_settings(app: &AppHandle) -> AppSettings {
    let Ok(path) = settings_path(app) else {
        return AppSettings::default();
    };
    let Ok(raw) = std::fs::read_to_string(path) else {
        return AppSettings::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_settings(app: &AppHandle, settings: &AppSettings) -> Result<(), String> {
    let path = settings_path(app)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create settings directory: {e}"))?;
    }
    let json = serde_json::to_string_pretty(settings)
        .map_err(|e| format!("Failed to serialize settings: {e}"))?;
    std::fs::write(path, json).map_err(|e| format!("Failed to write settings.json: {e}"))
}

pub fn parse_shortcut(input: &str) -> Result<Shortcut, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Shortcut cannot be empty.".to_string());
    }
    let shortcut: Shortcut = trimmed
        .parse()
        .map_err(|_| format!("Invalid shortcut format: {trimmed}"))?;
    if shortcut.mods.is_empty() {
        return Err("Shortcut must include at least one modifier (e.g. Alt, Ctrl, Shift).".to_string());
    }
    Ok(shortcut)
}

pub fn apply_new_shortcut(app: &AppHandle, new_shortcut_str: &str) -> Result<AppSettings, String> {
    let trimmed = new_shortcut_str.trim().to_string();
    let new_shortcut = parse_shortcut(&trimmed)?;

    let (old_shortcut, previous_settings) = {
        let state = app.state::<AppState>();
        let guard = state.0.lock().map_err(|_| "State lock poisoned".to_string())?;
        (guard.active_shortcut, guard.settings.clone())
    };

    if new_shortcut != old_shortcut {
        let _ = app.global_shortcut().unregister(old_shortcut);
        if let Err(err) = app.global_shortcut().register(new_shortcut) {
            let _ = app.global_shortcut().register(old_shortcut);
            return Err(format!("Could not register shortcut '{trimmed}': {err}"));
        }
    }

    let mut updated = previous_settings;
    updated.toggle_shortcut = trimmed;
    save_settings(app, &updated)?;

    let state = app.state::<AppState>();
    let mut guard = state.0.lock().map_err(|_| "State lock poisoned".to_string())?;
    guard.active_shortcut = new_shortcut;
    guard.settings = updated.clone();
    Ok(updated)
}

fn ensure_settings_window(window: &WebviewWindow) -> Result<(), String> {
    if window.label() == "settings" {
        Ok(())
    } else {
        Err("Unauthorized window".to_string())
    }
}

#[tauri::command]
pub fn get_settings(window: WebviewWindow, state: State<'_, AppState>) -> Result<AppSettings, String> {
    ensure_settings_window(&window)?;
    let guard = state.0.lock().map_err(|_| "State lock poisoned".to_string())?;
    Ok(guard.settings.clone())
}

#[tauri::command]
pub fn set_toggle_shortcut(
    window: WebviewWindow,
    app: AppHandle,
    shortcut: String,
) -> Result<AppSettings, String> {
    ensure_settings_window(&window)?;
    apply_new_shortcut(&app, &shortcut)
}

#[tauri::command]
pub fn set_hide_on_blur(
    window: WebviewWindow,
    app: AppHandle,
    enabled: bool,
) -> Result<AppSettings, String> {
    ensure_settings_window(&window)?;
    let (updated, menu_item) = {
        let state = app.state::<AppState>();
        let mut guard = state.0.lock().map_err(|_| "State lock poisoned".to_string())?;
        guard.settings.hide_on_blur = enabled;
        (guard.settings.clone(), guard.hide_on_blur_item.clone())
    };
    if let Some(item) = menu_item {
        let _ = item.set_checked(enabled);
    }
    save_settings(&app, &updated)?;
    Ok(updated)
}

#[cfg(test)]
mod tests {
    use super::{parse_shortcut, AppSettings, DEFAULT_SHORTCUT};

    #[test]
    fn default_settings_values() {
        let defaults = AppSettings::default();
        assert_eq!(defaults.toggle_shortcut, DEFAULT_SHORTCUT);
        assert!(defaults.hide_on_blur);
    }

    #[test]
    fn settings_json_round_trip() {
        let original = AppSettings {
            toggle_shortcut: "Ctrl+Shift+M".to_string(),
            hide_on_blur: false,
        };
        let json = serde_json::to_string(&original).expect("serialize");
        let decoded: AppSettings = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(decoded, original);
    }

    #[test]
    fn parses_valid_shortcuts() {
        assert!(parse_shortcut("Alt+Shift+F").is_ok());
        assert!(parse_shortcut("  Ctrl+Alt+Space  ").is_ok());
        assert!(parse_shortcut("Ctrl+Shift+M").is_ok());
    }

    #[test]
    fn rejects_invalid_or_modifierless_shortcuts() {
        assert!(parse_shortcut("").is_err());
        assert!(parse_shortcut("   ").is_err());
        assert!(parse_shortcut("F").is_err());
        assert!(parse_shortcut("Invalid+Key").is_err());
    }
}
