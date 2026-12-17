use tauri::{image::Image, window::Color, AppHandle, Manager};

const ICON_PAPER: &[u8] = include_bytes!("../icons/variants/paper.png");
const ICON_OBSIDIAN: &[u8] = include_bytes!("../icons/variants/obsidian.png");
const ICON_AURORA: &[u8] = include_bytes!("../icons/variants/aurora.png");
const ICON_COBALT: &[u8] = include_bytes!("../icons/variants/cobalt.png");

/// Detect whether the resolved UI theme is light ("light", or "system" when OS is not dark).
pub fn is_theme_light(theme: &str) -> bool {
    match theme {
        "light" => true,
        "dark" => false,
        _ => {
            #[cfg(target_os = "macos")]
            {
                // On macOS, `AppleInterfaceStyle` is "Dark" in dark mode and absent in light mode.
                let out = std::process::Command::new("defaults")
                    .args(["read", "-g", "AppleInterfaceStyle"])
                    .output();
                !matches!(out, Ok(o) if String::from_utf8_lossy(&o.stdout).trim().eq_ignore_ascii_case("Dark"))
            }
            #[cfg(not(target_os = "macos"))]
            {
                false
            }
        }
    }
}

pub fn resolve_icon_id<'a>(app_icon: &'a str, theme: &str) -> &'a str {
    if app_icon == "auto" {
        if is_theme_light(theme) {
            "paper"
        } else {
            "obsidian"
        }
    } else {
        app_icon
    }
}

fn bytes_for(id: &str) -> &'static [u8] {
    match id {
        "obsidian" => ICON_OBSIDIAN,
        "aurora" => ICON_AURORA,
        "cobalt" => ICON_COBALT,
        _ => ICON_PAPER,
    }
}

/// Apply native window background color matching the resolved theme (eliminates boot color mismatch).
pub fn apply_window_bg(app: &AppHandle, theme: &str) {
    let light = is_theme_light(theme);
    let color = if light {
        Color(0xf4, 0xf4, 0xf7, 0xff)
    } else {
        Color(0x17, 0x17, 0x1b, 0xff)
    };
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_background_color(Some(color));
    }
}

/// Live-switch the application icon (macOS Dock icon + tray icon + window icon).
pub fn apply_app_icon(app: &AppHandle, app_icon: &str, theme: &str) {
    let resolved = resolve_icon_id(app_icon, theme);
    let bytes = bytes_for(resolved);

    if let Ok(img) = Image::from_bytes(bytes) {
        if let Some(tray) = app.tray_by_id("weclash-tray") {
            let _ = tray.set_icon(Some(img.clone()));
        }
        if let Some(win) = app.get_webview_window("main") {
            let _ = win.set_icon(img);
        }
    }

    #[cfg(target_os = "macos")]
    {
        let _ = app.run_on_main_thread(move || {
            use objc2::AnyThread;
            use objc2_app_kit::{NSApplication, NSImage};
            use objc2_foundation::{MainThreadMarker, NSData};

            if let Some(mtm) = MainThreadMarker::new() {
                let data = NSData::with_bytes(bytes);
                if let Some(ns_img) = NSImage::initWithData(NSImage::alloc(), &data) {
                    let ns_app = NSApplication::sharedApplication(mtm);
                    unsafe {
                        ns_app.setApplicationIconImage(Some(&ns_img));
                    }
                }
            }
        });
    }
}
