//! Cross-platform resident privileged helper:
//! - macOS: LaunchDaemon (`com.weclash.helper`) over Unix domain socket `/var/run/weclash-helper.sock`
//! - Linux: systemd service (`weclash-helper.service`) over Unix domain socket `/run/weclash-helper.sock`
//! - Windows: SYSTEM Scheduled Task (`WeClashHelper`) over token-authenticated loopback TCP `127.0.0.1:19097`
//!
//! Security model: the daemon only ever runs the exact mihomo binary and
//! runtime config recorded in `helper.json` at install time (written with
//! administrator authorization), and verifies the core SHA-256 before spawning.
//! Clients can only ask for start/stop/status of that fixed core.
use anyhow::{anyhow, Result};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

#[cfg(target_os = "macos")]
pub const SOCKET_PATH: &str = "/var/run/weclash-helper.sock";
#[cfg(target_os = "macos")]
const PLIST_PATH: &str = "/Library/LaunchDaemons/com.weclash.helper.plist";
#[cfg(target_os = "macos")]
const HELPER_DIR: &str = "/Library/Application Support/WeClash";

#[cfg(target_os = "linux")]
pub const SOCKET_PATH: &str = "/run/weclash-helper.sock";
#[cfg(target_os = "linux")]
const SERVICE_PATH: &str = "/etc/systemd/system/weclash-helper.service";
#[cfg(target_os = "linux")]
const HELPER_DIR: &str = "/usr/local/lib/weclash";

#[cfg(target_os = "windows")]
const HELPER_DIR: &str = r"C:\ProgramData\WeClash";
#[cfg(target_os = "windows")]
const HELPER_EXE: &str = r"C:\ProgramData\WeClash\weclash-helper.exe";
#[cfg(target_os = "windows")]
const HELPER_PORT: u16 = 19097;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HelperConfig {
    pub core_path: String,
    pub app_dir: String,
    pub core_hash: String,
    #[serde(default)]
    #[allow(dead_code)]
    pub token: String,
}

fn helper_config_path() -> PathBuf {
    PathBuf::from(HELPER_DIR).join("helper.json")
}

pub fn read_installed_config() -> Option<HelperConfig> {
    let raw = std::fs::read_to_string(helper_config_path()).ok()?;
    serde_json::from_str(&raw).ok()
}

pub fn verify_core_hash(core_path: &str, expected_hash: &str) -> bool {
    if expected_hash.is_empty() {
        return true;
    }
    let Ok(bytes) = std::fs::read(core_path) else {
        return false;
    };
    let digest = Sha256::digest(&bytes);
    let actual: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    actual.eq_ignore_ascii_case(expected_hash)
}

/// Returns true when a privileged helper is already installed, but its recorded
/// `coreHash` or `corePath` no longer matches the currently bundled mihomo binary
/// (e.g. after upgrading WeClash). Re-running `install()` updates the helper cleanly.
pub fn needs_update(core_bin: Option<&PathBuf>) -> bool {
    if !is_installed() {
        return false;
    }
    let Some(cfg) = read_installed_config() else {
        return true;
    };
    let expected_hash = env!("WECLASH_CORE_HASH");
    if !expected_hash.is_empty() && !cfg.core_hash.eq_ignore_ascii_case(expected_hash) {
        return true;
    }
    if let Some(bin) = core_bin {
        if cfg.core_path != bin.to_string_lossy() {
            return true;
        }
    }
    false
}

#[cfg(target_os = "macos")]
pub fn is_installed() -> bool {
    Path::new(PLIST_PATH).exists() && Path::new(SOCKET_PATH).exists()
}

#[cfg(target_os = "linux")]
pub fn is_installed() -> bool {
    Path::new(SERVICE_PATH).exists() && Path::new(SOCKET_PATH).exists()
}

#[cfg(target_os = "windows")]
pub fn is_installed() -> bool {
    Path::new(HELPER_EXE).exists() && helper_config_path().exists() && request("status").is_ok()
}

#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
pub fn is_installed() -> bool {
    false
}

fn handle_command(action: &str, config: &HelperConfig, guard: &mut Option<Child>) -> serde_json::Value {
    let running = guard
        .as_mut()
        .is_some_and(|c| c.try_wait().ok().flatten().is_none());
    match action {
        "status" => serde_json::json!({"running": running}),
        "stop" => {
            if let Some(mut c) = guard.take() {
                #[cfg(unix)]
                {
                    let pid = c.id().to_string();
                    let _ = Command::new("/bin/kill").args(["-TERM", &pid]).status();
                    for _ in 0..25 {
                        if c.try_wait().ok().flatten().is_some() {
                            return serde_json::json!({"running": false});
                        }
                        std::thread::sleep(std::time::Duration::from_millis(60));
                    }
                }
                let _ = c.kill();
                let _ = c.wait();
            }
            serde_json::json!({"running": false})
        }
        "start" => {
            if running {
                serde_json::json!({"running": true})
            } else {
                *guard = None;
                if !verify_core_hash(&config.core_path, &config.core_hash) {
                    serde_json::json!({"running": false, "error": "内核校验失败（请在设置中更新特权服务）"})
                } else {
                    let runtime = PathBuf::from(&config.app_dir).join("runtime.yaml");
                    let log_path = PathBuf::from(&config.app_dir).join("core.log");
                    let log_file = std::fs::File::create(&log_path).ok();
                    let stdout_cfg = log_file
                        .as_ref()
                        .and_then(|f| f.try_clone().ok())
                        .map(Stdio::from)
                        .unwrap_or_else(Stdio::null);
                    let stderr_cfg = log_file
                        .map(Stdio::from)
                        .unwrap_or_else(Stdio::null);
                    match Command::new(&config.core_path)
                        .arg("-d")
                        .arg(&config.app_dir)
                        .arg("-f")
                        .arg(&runtime)
                        .stdout(stdout_cfg)
                        .stderr(stderr_cfg)
                        .spawn()
                    {
                        Ok(c) => {
                            *guard = Some(c);
                            serde_json::json!({"running": true})
                        }
                        Err(e) => serde_json::json!({"running": false, "error": e.to_string()}),
                    }
                }
            }
        }
        _ => serde_json::json!({"running": running, "error": "未知操作"}),
    }
}

/* ==================== macOS LaunchDaemon ==================== */

#[cfg(target_os = "macos")]
fn admin_shell(wrapper: &str, args: &[&Path]) -> Result<()> {
    let script = r#"on run argv
set cmd to "/bin/sh -c " & quoted form of (item 1 of argv) & " weclash"
repeat with i from 2 to count argv
    set cmd to cmd & " " & quoted form of (item i of argv)
end repeat
with timeout of 120 seconds
    do shell script cmd with administrator privileges
end timeout
end run"#;
    let mut cmd = Command::new("/usr/bin/osascript");
    cmd.args(["-e", script, wrapper]);
    for a in args {
        cmd.arg(a);
    }
    let out = cmd.output()?;
    if !out.status.success() {
        return Err(anyhow!(
            "特权服务操作失败: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(())
}

#[cfg(target_os = "macos")]
pub fn install(app_dir: &Path, core_bin: &Path) -> Result<()> {
    let exe = std::env::current_exe()?;
    // $1=app exe $2=core bin $3=app dir $4=core sha256
    let wrapper = r#"set -eu
dir="/Library/Application Support/WeClash"
mkdir -p "$dir"
/bin/cp "$1" "$dir/weclash-helper"
/bin/chmod 755 "$dir/weclash-helper"
printf '{"corePath":"%s","appDir":"%s","coreHash":"%s"}' "$2" "$3" "$4" > "$dir/helper.json"
/bin/chmod 644 "$dir/helper.json"
cat > /Library/LaunchDaemons/com.weclash.helper.plist <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>Label</key><string>com.weclash.helper</string>
<key>ProgramArguments</key><array><string>$dir/weclash-helper</string><string>--weclash-helper</string></array>
<key>RunAtLoad</key><true/>
<key>KeepAlive</key><true/>
</dict></plist>
PLIST
/bin/launchctl bootout system/com.weclash.helper 2>/dev/null || true
/bin/launchctl bootstrap system /Library/LaunchDaemons/com.weclash.helper.plist
/bin/launchctl kickstart -k system/com.weclash.helper
"#;
    admin_shell(
        wrapper,
        &[&exe, core_bin, app_dir, Path::new(env!("WECLASH_CORE_HASH"))],
    )?;
    for _ in 0..50 {
        if is_installed() && request("status").is_ok() {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    Err(anyhow!("特权服务已安装但未响应，请重试"))
}

#[cfg(target_os = "macos")]
pub fn uninstall() -> Result<()> {
    let _ = request("stop");
    let wrapper = r#"set -eu
/bin/launchctl bootout system/com.weclash.helper 2>/dev/null || true
/bin/rm -f /Library/LaunchDaemons/com.weclash.helper.plist /var/run/weclash-helper.sock
/bin/rm -rf "/Library/Application Support/WeClash"
"#;
    admin_shell(wrapper, &[])
}

/* ==================== Linux systemd Service ==================== */

#[cfg(target_os = "linux")]
pub fn install(app_dir: &Path, core_bin: &Path) -> Result<()> {
    let exe = std::env::current_exe()?;
    let wrapper = r#"set -eu
dir="/usr/local/lib/weclash"
mkdir -p "$dir"
cp "$1" "$dir/weclash-helper"
chmod 755 "$dir/weclash-helper"
printf '{"corePath":"%s","appDir":"%s","coreHash":"%s"}' "$2" "$3" "$4" > "$dir/helper.json"
chmod 644 "$dir/helper.json"
cat > /etc/systemd/system/weclash-helper.service <<'UNIT'
[Unit]
Description=WeClash Privileged TUN Helper
After=network.target

[Service]
Type=simple
ExecStart=/usr/local/lib/weclash/weclash-helper --weclash-helper
Restart=always
RestartSec=2

[Install]
WantedBy=multi-user.target
UNIT
systemctl daemon-reload
systemctl enable --now weclash-helper.service
systemctl restart weclash-helper.service
"#;
    let out = Command::new("pkexec")
        .args(["/bin/sh", "-c", wrapper, "weclash"])
        .arg(&exe)
        .arg(core_bin)
        .arg(app_dir)
        .arg(env!("WECLASH_CORE_HASH"))
        .output()?;
    if !out.status.success() {
        return Err(anyhow!(
            "Linux 特权服务安装失败: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    for _ in 0..50 {
        if is_installed() && request("status").is_ok() {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    Err(anyhow!("Linux 特权服务已安装但未响应，请检查 systemd 状态"))
}

#[cfg(target_os = "linux")]
pub fn uninstall() -> Result<()> {
    let _ = request("stop");
    let wrapper = r#"set -eu
systemctl disable --now weclash-helper.service 2>/dev/null || true
rm -f /etc/systemd/system/weclash-helper.service /run/weclash-helper.sock
rm -rf /usr/local/lib/weclash
systemctl daemon-reload || true
"#;
    let out = Command::new("pkexec")
        .args(["/bin/sh", "-c", wrapper])
        .output()?;
    if !out.status.success() {
        return Err(anyhow!(
            "Linux 特权服务卸载失败: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(())
}

/* ==================== Shared Unix Socket IPC (macOS & Linux) ==================== */

/// Send start/stop/status to the daemon; returns whether the core is running.
#[cfg(unix)]
pub fn request(action: &str) -> Result<bool> {
    use std::io::{Read, Write};
    use std::os::unix::net::UnixStream;
    let mut stream = UnixStream::connect(SOCKET_PATH)
        .map_err(|e| anyhow!("无法连接特权服务: {e}"))?;
    stream.set_read_timeout(Some(std::time::Duration::from_secs(5)))?;
    writeln!(stream, "{{\"action\":\"{action}\"}}")?;
    let mut resp = String::new();
    stream.read_to_string(&mut resp)?;
    let v: serde_json::Value =
        serde_json::from_str(resp.trim()).map_err(|_| anyhow!("特权服务响应异常: {resp}"))?;
    if let Some(err) = v["error"].as_str() {
        return Err(anyhow!("特权服务: {err}"));
    }
    Ok(v["running"].as_bool().unwrap_or(false))
}

/// Daemon entry point (`weclash --weclash-helper`), run as root by launchd / systemd.
#[cfg(unix)]
pub fn run_daemon() {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::UnixListener;
    use std::sync::{Arc, Mutex};

    let Some(config) = read_installed_config() else {
        return;
    };
    let _ = std::fs::remove_file(SOCKET_PATH);
    let listener = match UnixListener::bind(SOCKET_PATH) {
        Ok(l) => l,
        Err(_) => return,
    };
    let _ = std::fs::set_permissions(SOCKET_PATH, std::fs::Permissions::from_mode(0o666));
    let child: Arc<Mutex<Option<Child>>> = Arc::new(Mutex::new(None));

    for stream in listener.incoming() {
        let Ok(mut stream) = stream else { continue };
        let mut line = String::new();
        if let Ok(cloned) = stream.try_clone() {
            if BufReader::new(cloned).read_line(&mut line).is_err() {
                continue;
            }
        } else {
            continue;
        }
        let action = serde_json::from_str::<serde_json::Value>(&line)
            .ok()
            .and_then(|v| v["action"].as_str().map(String::from))
            .unwrap_or_default();
        let mut guard = child.lock().unwrap();
        let reply = handle_command(&action, &config, &mut guard);
        let _ = writeln!(stream, "{reply}");
    }
}

/* ==================== Windows SYSTEM Helper ==================== */

#[cfg(target_os = "windows")]
fn run_elevated_powershell(script: &str) -> Result<()> {
    let ps_path = std::env::temp_dir().join(format!("weclash-helper-{}.ps1", uuid::Uuid::new_v4()));
    std::fs::write(&ps_path, script)?;
    let ps_str = ps_path.to_string_lossy().replace('\'', "''");
    let launch = format!(
        "$p = Start-Process -FilePath powershell.exe -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass','-File','{ps_str}' -Verb RunAs -PassThru -Wait; exit $p.ExitCode"
    );
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", &launch])
        .output();
    let _ = std::fs::remove_file(&ps_path);
    let out = out?;
    if !out.status.success() {
        return Err(anyhow!(
            "Windows 特权服务操作失败: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn install(app_dir: &Path, core_bin: &Path) -> Result<()> {
    let exe = std::env::current_exe()?;
    let token = uuid::Uuid::new_v4().to_string();
    let cfg_json = serde_json::json!({
        "corePath": core_bin.to_string_lossy(),
        "appDir": app_dir.to_string_lossy(),
        "coreHash": env!("WECLASH_CORE_HASH"),
        "token": token,
    })
    .to_string();
    let exe_esc = exe.to_string_lossy().replace('\'', "''");
    let cfg_esc = cfg_json.replace('\'', "''");
    let script = format!(
        r#"$ErrorActionPreference = 'Stop'
$dir = 'C:\ProgramData\WeClash'
New-Item -ItemType Directory -Force -Path $dir | Out-Null
schtasks /End /TN WeClashHelper 2>$null | Out-Null
Get-Process -Name 'weclash-helper' -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Copy-Item -Path '{exe_esc}' -Destination "$dir\weclash-helper.exe" -Force
Set-Content -Path "$dir\helper.json" -Value '{cfg_esc}' -Encoding UTF8
schtasks /Create /TN WeClashHelper /TR "`"$dir\weclash-helper.exe`" --weclash-helper" /SC ONSTART /RU SYSTEM /RL HIGHEST /F | Out-Null
schtasks /Run /TN WeClashHelper | Out-Null
"#
    );
    run_elevated_powershell(&script)?;
    for _ in 0..50 {
        if is_installed() {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(120));
    }
    Err(anyhow!("Windows 特权服务已安装但未响应，请重试"))
}

#[cfg(target_os = "windows")]
pub fn uninstall() -> Result<()> {
    let _ = request("stop");
    let script = r#"$ErrorActionPreference = 'SilentlyContinue'
schtasks /End /TN WeClashHelper | Out-Null
schtasks /Delete /TN WeClashHelper /F | Out-Null
Get-Process -Name 'weclash-helper' | Stop-Process -Force
Remove-Item -Path 'C:\ProgramData\WeClash' -Recurse -Force
"#;
    run_elevated_powershell(script)
}

#[cfg(target_os = "windows")]
pub fn request(action: &str) -> Result<bool> {
    use std::io::{Read, Write};
    use std::net::{SocketAddr, TcpStream};
    let cfg = read_installed_config().ok_or_else(|| anyhow!("未找到特权服务配置"))?;
    let addr: SocketAddr = ([127, 0, 0, 1], HELPER_PORT).into();
    let mut stream = TcpStream::connect_timeout(&addr, std::time::Duration::from_secs(2))
        .map_err(|e| anyhow!("无法连接特权服务: {e}"))?;
    stream.set_read_timeout(Some(std::time::Duration::from_secs(5)))?;
    let payload = serde_json::json!({ "action": action, "token": cfg.token }).to_string();
    writeln!(stream, "{payload}")?;
    let mut resp = String::new();
    stream.read_to_string(&mut resp)?;
    let v: serde_json::Value =
        serde_json::from_str(resp.trim()).map_err(|_| anyhow!("特权服务响应异常: {resp}"))?;
    if let Some(err) = v["error"].as_str() {
        return Err(anyhow!("特权服务: {err}"));
    }
    Ok(v["running"].as_bool().unwrap_or(false))
}

#[cfg(target_os = "windows")]
pub fn run_daemon() {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    let Some(config) = read_installed_config() else {
        return;
    };
    let listener = match TcpListener::bind(("127.0.0.1", HELPER_PORT)) {
        Ok(l) => l,
        Err(_) => return,
    };
    let child: Arc<Mutex<Option<Child>>> = Arc::new(Mutex::new(None));

    for stream in listener.incoming() {
        let Ok(mut stream) = stream else { continue };
        let mut line = String::new();
        if let Ok(cloned) = stream.try_clone() {
            if BufReader::new(cloned).read_line(&mut line).is_err() {
                continue;
            }
        } else {
            continue;
        }
        let parsed = serde_json::from_str::<serde_json::Value>(&line).ok();
        let token = parsed
            .as_ref()
            .and_then(|v| v["token"].as_str())
            .unwrap_or_default();
        if !config.token.is_empty() && token != config.token {
            let _ = writeln!(stream, "{{\"running\":false,\"error\":\"未授权的请求\"}}");
            continue;
        }
        let action = parsed
            .as_ref()
            .and_then(|v| v["action"].as_str())
            .unwrap_or_default();
        let mut guard = child.lock().unwrap();
        let reply = handle_command(action, &config, &mut guard);
        let _ = writeln!(stream, "{reply}");
    }
}

#[cfg(not(any(unix, target_os = "windows")))]
pub fn request(_action: &str) -> Result<bool> {
    Err(anyhow!("当前平台不支持常驻特权服务"))
}

#[cfg(not(any(unix, target_os = "windows")))]
pub fn run_daemon() {}
