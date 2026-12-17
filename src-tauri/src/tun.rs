use anyhow::{anyhow, Result};
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn is_tun_helper_installed(dir: &Path, bin: Option<&PathBuf>) -> bool {
    let Some(_bin) = bin else { return false };
    let _ = dir;
    if crate::helper::is_installed() {
        return true;
    }
    #[cfg(target_os = "linux")]
    {
        Command::new("getcap").arg(_bin).output().is_ok_and(|out| {
            let caps = String::from_utf8_lossy(&out.stdout);
            caps.contains("cap_net_admin")
                && caps.contains("cap_net_bind_service")
                && caps.contains("ep")
        })
    }
    #[cfg(target_os = "windows")]
    {
        Command::new("fltmc").output().is_ok_and(|o| o.status.success())
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        false
    }
}

pub fn install_tun_helper(dir: &Path, bin: Option<&PathBuf>) -> Result<()> {
    let bin_path = bin.ok_or_else(|| anyhow!("未找到内核"))?;
    #[cfg(target_os = "macos")]
    crate::helper::install(dir, bin_path)?;

    #[cfg(target_os = "linux")]
    {
        // Prefer systemd resident privileged helper; fall back to setcap on non-systemd systems.
        if crate::helper::install(dir, bin_path).is_err() {
            if !Command::new("pkexec")
                .args(["setcap", "cap_net_admin,cap_net_bind_service=+ep"])
                .arg(bin_path)
                .status()?
                .success()
            {
                return Err(anyhow!("无法授权 TUN（systemd 服务与 setcap 均失败）"));
            }
        }
    }

    #[cfg(target_os = "windows")]
    crate::helper::install(dir, bin_path)?;

    if !is_tun_helper_installed(dir, bin) {
        return Err(anyhow!("请以管理员权限运行后再开启 TUN"));
    }
    Ok(())
}

pub fn uninstall_tun_helper(dir: &Path, bin: Option<&PathBuf>) -> Result<()> {
    #[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
    if crate::helper::is_installed() {
        crate::helper::uninstall()?;
    }
    #[cfg(target_os = "linux")]
    if let Some(bin_path) = bin {
        if is_tun_helper_installed(dir, bin) {
            let _ = Command::new("pkexec")
                .args(["setcap", "-r"])
                .arg(bin_path)
                .status();
        }
    }
    let _ = bin;
    for name in [".tun_session_enabled", ".tun_helper_ready"] {
        let path = dir.join(name);
        if path.try_exists()? {
            std::fs::remove_file(path)?;
        }
    }
    Ok(())
}

// The privileged wrapper owns only its child. Stop on lease removal or app exit.
#[cfg(target_os = "macos")]
pub fn session_command(bin: &Path, dir: &Path, config: &Path, lease: &Path) -> Result<Command> {
    let script = r#"on run argv
set cmd to "/bin/sh -c " & quoted form of (item 1 of argv) & " weclash"
repeat with i from 2 to count argv
    set cmd to cmd & " " & quoted form of (item i of argv)
end repeat
with timeout of 31536000 seconds
    do shell script cmd with administrator privileges
end timeout
end run"#;
    let wrapper = r#"set -eu
umask 077
tmp=$(/usr/bin/mktemp -d /private/var/tmp/weclash.XXXXXXXX)
trap '/bin/rm -rf "$tmp"' EXIT
/bin/cp "$1" "$tmp/mihomo"
/bin/chmod 700 "$tmp/mihomo"
actual=$(/usr/bin/shasum -a 256 "$tmp/mihomo" | /usr/bin/cut -d ' ' -f1)
[ "$actual" = "$6" ] || exit 3
[ -f "$4" ] || exit 4
"$tmp/mihomo" -d "$2" -f "$3" >/dev/null 2>&1 &
core=$!
while kill -0 "$core" 2>/dev/null; do
    if [ ! -f "$4" ] || ! kill -0 "$5" 2>/dev/null; then
        kill -TERM "$core" 2>/dev/null || true
        break
    fi
    /bin/sleep 0.25
done
wait "$core""#;
    let mut cmd = Command::new("/usr/bin/osascript");
    cmd.args(["-e", script, wrapper])
        .arg(bin)
        .arg(dir)
        .arg(config)
        .arg(lease)
        .arg(std::process::id().to_string())
        .arg(env!("WECLASH_CORE_HASH"));
    Ok(cmd)
}
