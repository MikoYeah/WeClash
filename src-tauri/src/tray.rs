use serde::Deserialize;
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, Runtime,
};

pub const NODE_PREFIX: &str = "node\x1f";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayMenuState {
    pub mode: String,
    pub sysproxy: bool,
    pub tun: bool,
    pub group_name: Option<String>,
    pub current_node: Option<String>,
    pub nodes: Vec<String>,
}

fn build_tray_menu<R: Runtime>(
    app: &AppHandle<R>,
    state: Option<&TrayMenuState>,
) -> tauri::Result<Menu<R>> {
    let mode = state.map(|s| s.mode.as_str()).unwrap_or("rule");
    let sysproxy = state.map(|s| s.sysproxy).unwrap_or(false);
    let tun = state.map(|s| s.tun).unwrap_or(false);

    let menu = Menu::new(app)?;
    let open = MenuItem::with_id(app, "open", "打开 WeClash 主窗口", true, None::<&str>)?;
    menu.append(&open)?;

    // Direct proxy node switching submenu
    if let Some(st) = state {
        if let Some(ref grp) = st.group_name {
            if !st.nodes.is_empty() {
                menu.append(&PredefinedMenuItem::separator(app)?)?;
                let cur = st.current_node.as_deref().unwrap_or("");
                let sub_title = if cur.is_empty() {
                    format!("切换节点 · {grp}")
                } else {
                    format!("切换节点 ({cur})")
                };
                let sub = Submenu::new(app, sub_title, true)?;
                for node in st.nodes.iter().take(32) {
                    let is_cur = node == cur;
                    let label = if is_cur {
                        format!("✓ {node}")
                    } else {
                        format!("   {node}")
                    };
                    let id = format!("{NODE_PREFIX}{grp}\x1f{node}");
                    let item = MenuItem::with_id(app, id, label, true, None::<&str>)?;
                    sub.append(&item)?;
                }
                menu.append(&sub)?;
            }
        }
    }

    menu.append(&PredefinedMenuItem::separator(app)?)?;
    let mark = |active: bool, text: &str| {
        if active {
            format!("✓ {text}")
        } else {
            format!("   {text}")
        }
    };
    let mode_rule = MenuItem::with_id(
        app,
        "mode_rule",
        mark(mode == "rule", "规则模式 (Rule)"),
        true,
        None::<&str>,
    )?;
    let mode_global = MenuItem::with_id(
        app,
        "mode_global",
        mark(mode == "global", "全局模式 (Global)"),
        true,
        None::<&str>,
    )?;
    let mode_direct = MenuItem::with_id(
        app,
        "mode_direct",
        mark(mode == "direct", "直连模式 (Direct)"),
        true,
        None::<&str>,
    )?;
    menu.append(&mode_rule)?;
    menu.append(&mode_global)?;
    menu.append(&mode_direct)?;

    menu.append(&PredefinedMenuItem::separator(app)?)?;
    let toggle_sysproxy = MenuItem::with_id(
        app,
        "toggle_sysproxy",
        if sysproxy {
            "✓ 系统代理：已开启"
        } else {
            "   系统代理：未开启"
        },
        true,
        None::<&str>,
    )?;
    let toggle_tun = MenuItem::with_id(
        app,
        "toggle_tun",
        if tun {
            "✓ TUN 增强模式：已开启"
        } else {
            "   TUN 增强模式：未开启"
        },
        true,
        None::<&str>,
    )?;
    let repair_net = MenuItem::with_id(
        app,
        "repair_network",
        "强制修复网络与系统代理",
        true,
        None::<&str>,
    )?;
    let reset_net = MenuItem::with_id(
        app,
        "reset_network",
        "恢复 WeClash 接管的代理设置",
        true,
        None::<&str>,
    )?;
    let copy_env = MenuItem::with_id(app, "copy_env", "复制终端代理命令", true, None::<&str>)?;
    menu.append(&toggle_sysproxy)?;
    menu.append(&toggle_tun)?;
    menu.append(&repair_net)?;
    menu.append(&reset_net)?;
    menu.append(&copy_env)?;

    menu.append(&PredefinedMenuItem::separator(app)?)?;
    let quit = MenuItem::with_id(app, "quit", "退出 WeClash", true, None::<&str>)?;
    menu.append(&quit)?;

    Ok(menu)
}

pub fn update_tray_menu<R: Runtime>(
    app: &AppHandle<R>,
    state: &TrayMenuState,
) -> tauri::Result<()> {
    if let Some(tray) = app.tray_by_id("weclash-tray") {
        let menu = build_tray_menu(app, Some(state))?;
        tray.set_menu(Some(menu))?;
    }
    Ok(())
}

pub fn setup_tray<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let menu = build_tray_menu(app, None)?;

    let mut builder = TrayIconBuilder::with_id("weclash-tray")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("WeClash 代理客户端")
        .on_menu_event(|app, event| {
            let id = event.id.as_ref();
            if let Some(rest) = id.strip_prefix(NODE_PREFIX) {
                let _ = app.emit("tray-action", format!("select_proxy\x1f{rest}"));
                return;
            }
            match id {
                "open" => {
                    if let Some(win) = app.get_webview_window("main") {
                        let _ = win.show();
                        let _ = win.set_focus();
                    }
                }
                "mode_rule" => {
                    let _ = app.emit("tray-action", "mode:rule");
                }
                "mode_global" => {
                    let _ = app.emit("tray-action", "mode:global");
                }
                "mode_direct" => {
                    let _ = app.emit("tray-action", "mode:direct");
                }
                "toggle_sysproxy" => {
                    let _ = app.emit("tray-action", "toggle_sysproxy");
                }
                "toggle_tun" => {
                    let _ = app.emit("tray-action", "toggle_tun");
                }
                "repair_network" => {
                    let _ = app.emit("tray-action", "repair_network");
                }
                "reset_network" => {
                    let _ = app.emit("tray-action", "reset_network");
                }
                "copy_env" => {
                    let _ = app.emit("tray-action", "copy_env");
                }
                "quit" => {
                    app.exit(0);
                }
                _ => {}
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(win) = app.get_webview_window("main") {
                    if win.is_visible().unwrap_or(false) {
                        let _ = win.hide();
                    } else {
                        let _ = win.show();
                        let _ = win.set_focus();
                    }
                }
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}
