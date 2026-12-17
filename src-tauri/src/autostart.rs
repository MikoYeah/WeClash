use anyhow::{anyhow, Result};

/// Zero-dependency cross-platform login auto-launch manager:
/// - macOS: ~/Library/LaunchAgents/com.mikoyeah.weclash.plist
/// - Windows: HKCU\Software\Microsoft\Windows\CurrentVersion\Run
/// - Linux: ~/.config/autostart/weclash.desktop
pub fn set_auto_launch(enable: bool) -> Result<()> {
    let exe = std::env::current_exe().map_err(|e| anyhow!("无法获取可执行文件路径: {}", e))?;

    #[cfg(target_os = "macos")]
    {
        let home = dirs::home_dir().ok_or_else(|| anyhow!("无法定位用户主目录"))?;
        let agents_dir = home.join("Library").join("LaunchAgents");
        let plist_path = agents_dir.join("com.mikoyeah.weclash.plist");
        if enable {
            std::fs::create_dir_all(&agents_dir)?;
            let exe_str = exe.to_string_lossy();
            let plist = format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>com.mikoyeah.weclash</string>
  <key>ProgramArguments</key>
  <array>
    <string>{}</string>
  </array>
  <key>RunAtLoad</key>
  <true/>
  <key>KeepAlive</key>
  <false/>
</dict>
</plist>
"#,
                exe_str
            );
            std::fs::write(&plist_path, plist)?;
        } else if plist_path.exists() {
            let _ = std::fs::remove_file(&plist_path);
        }
        Ok(())
    }

    #[cfg(target_os = "windows")]
    {
        use std::process::Command;
        let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
        if enable {
            let val = format!("\"{}\"", exe.to_string_lossy());
            Command::new("reg")
                .args(["add", key, "/v", "WeClash", "/t", "REG_SZ", "/d", &val, "/f"])
                .status()?;
        } else {
            let _ = Command::new("reg")
                .args(["delete", key, "/v", "WeClash", "/f"])
                .status();
        }
        Ok(())
    }

    #[cfg(target_os = "linux")]
    {
        let cfg_dir = dirs::config_dir()
            .ok_or_else(|| anyhow!("无法定位配置目录"))?
            .join("autostart");
        let desktop_path = cfg_dir.join("weclash.desktop");
        if enable {
            std::fs::create_dir_all(&cfg_dir)?;
            let content = format!(
                "[Desktop Entry]\nType=Application\nName=WeClash\nExec={}\nX-GNOME-Autostart-enabled=true\n",
                exe.to_string_lossy()
            );
            std::fs::write(&desktop_path, content)?;
        } else if desktop_path.exists() {
            let _ = std::fs::remove_file(&desktop_path);
        }
        Ok(())
    }
}
