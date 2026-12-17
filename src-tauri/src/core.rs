use anyhow::{anyhow, Result};
use parking_lot::Mutex;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

#[derive(Debug, Clone)]
pub struct LiveCoreConfig {
    pub mode: String,
    pub allow_lan: bool,
    pub ipv6: bool,
    pub tun_enable: bool,
}

pub struct CoreManager {
    child: Mutex<Option<Child>>,
    lease: Mutex<Option<PathBuf>>,
    /// Controller port of an already-running WeClash core adopted by this
    /// instance (e.g. an orphaned root TUN core from a previous session).
    /// We did not spawn it, so `stop()` must not kill it; `stop_all()` does.
    adopted: Mutex<Option<u16>>,
    /// Core was started by the resident privileged helper daemon.
    helper_managed: Mutex<bool>,
}

impl CoreManager {
    /// Query a live mihomo instance via `GET /configs` on localhost to get its true runtime state.
    /// Returns `Some(LiveCoreConfig)` if a mihomo process is currently running (even from a prior session).
    pub fn probe_live_config(
        controller_port: u16,
        controller_secret: &str,
    ) -> Option<LiveCoreConfig> {
        use std::io::{Read, Write};
        use std::net::{SocketAddr, TcpStream};

        let try_with_secret = |secret: &str| -> Option<LiveCoreConfig> {
            let addr: SocketAddr = ([127, 0, 0, 1], controller_port).into();
            let mut stream =
                TcpStream::connect_timeout(&addr, std::time::Duration::from_millis(250)).ok()?;
            let _ = stream.set_read_timeout(Some(std::time::Duration::from_millis(500)));
            let _ = stream.set_write_timeout(Some(std::time::Duration::from_millis(300)));

            let auth = if secret.is_empty() {
                String::new()
            } else {
                format!("Authorization: Bearer {}\r\n", secret)
            };
            let req = format!(
                "GET /configs HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n{}Connection: close\r\n\r\n",
                controller_port, auth
            );
            stream.write_all(req.as_bytes()).ok()?;

            let mut resp = String::new();
            let _ = stream.read_to_string(&mut resp);
            let status_line = resp.lines().next()?;
            if !status_line.contains(" 200 ") {
                return None;
            }
            let body = resp.split("\r\n\r\n").nth(1)?;
            let v: serde_json::Value = serde_json::from_str(body.trim()).ok()?;
            let mode = v
                .get("mode")
                .and_then(|x| x.as_str())
                .unwrap_or("rule")
                .to_lowercase();
            let allow_lan = v.get("allow-lan").and_then(|x| x.as_bool()).unwrap_or(false);
            let ipv6 = v.get("ipv6").and_then(|x| x.as_bool()).unwrap_or(false);
            let tun_enable = v
                .get("tun")
                .and_then(|t| t.get("enable"))
                .and_then(|x| x.as_bool())
                .unwrap_or(false);
            Some(LiveCoreConfig {
                mode,
                allow_lan,
                ipv6,
                tun_enable,
            })
        };

        try_with_secret(controller_secret).or_else(|| {
            if controller_secret != "weclash-local-secret" {
                try_with_secret("weclash-local-secret")
            } else {
                None
            }
        })
    }
    pub fn new() -> Self {
        Self {
            child: Mutex::new(None),
            lease: Mutex::new(None),
            adopted: Mutex::new(None),
            helper_managed: Mutex::new(false),
        }
    }

    /// Search for mihomo binary in priority order:
    /// 1. Tauri bundled sidecar next to current executable (`WeClash.app/Contents/MacOS/mihomo` or `target/debug/mihomo`)
    /// 2. `<app_dir>/bin/mihomo` (user-updated / manually installed core)
    /// 3. `/opt/homebrew/bin/mihomo` or `/usr/local/bin/mihomo`
    /// 4. `PATH` (`mihomo`)
    pub fn find_binary(app_dir: &Path) -> Option<PathBuf> {
        let bin_name = if cfg!(target_os = "windows") {
            "mihomo.exe"
        } else {
            "mihomo"
        };

        let mut candidates: Vec<PathBuf> = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join(bin_name));
            }
        }
        #[cfg(test)]
        candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("binaries").join(format!("mihomo-{}-apple-darwin",std::env::consts::ARCH)));
        candidates.push(app_dir.join("bin").join(bin_name));
        candidates.push(PathBuf::from("/opt/homebrew/bin/mihomo"));
        candidates.push(PathBuf::from("/usr/local/bin/mihomo"));

        for c in candidates {
            if Self::safe_binary(&c) {
                return Some(c);
            }
        }
        // Fallback: check PATH via `which` / `where`
        let finder = if cfg!(target_os = "windows") {
            "where"
        } else {
            "which"
        };
        if let Ok(out) = Command::new(finder).arg("mihomo").output() {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout);
                if let Some(first) = s.lines().next() {
                    let p = PathBuf::from(first.trim());
                    if Self::safe_binary(&p) {
                        return Some(p);
                    }
                }
            }
        }
        None
    }

    fn safe_binary(path:&Path) -> bool {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            path.metadata().is_ok_and(|m|m.is_file() && m.mode() & 0o6000 == 0)
        }
        #[cfg(not(unix))]
        { path.is_file() }
    }

    pub fn validate(dir:&Path, path:&Path) -> Result<()> {
        let bin=Self::find_binary(dir).ok_or_else(|| anyhow!("未找到普通权限的 mihomo 内核，请重新构建或安装"))?;
        let mut child=Command::new(bin).arg("-t").arg("-d").arg(dir).arg("-f").arg(path)
            .stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
        for _ in 0..300 {
            if let Some(status)=child.try_wait()? {
                if status.success() {return Ok(())}
                let out=child.wait_with_output()?;
                let detail=format!("{}{}",String::from_utf8_lossy(&out.stdout),String::from_utf8_lossy(&out.stderr));
                let raw_line = detail
                    .lines()
                    .rev()
                    .find(|s| !s.is_empty() && !s.starts_with("configuration file"))
                    .unwrap_or("请检查规则、节点及 GeoIP 数据库");
                let clean = raw_line
                    .split_once("msg=\"")
                    .map(|(_, rest)| rest.trim_end_matches('"'))
                    .unwrap_or(raw_line);
                let brief: String = if clean.chars().count() > 220 {
                    format!("{}…", clean.chars().take(220).collect::<String>())
                } else {
                    clean.to_string()
                };
                return Err(anyhow!("mihomo 配置校验失败: {}", brief));
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let _=child.kill();
        let _=child.wait();
        Err(anyhow!("配置校验超时，请检查 GeoIP 和远程规则数据"))
    }

    pub fn owns_session(dir:&Path) -> bool {
        std::fs::read_to_string(dir.join(".active")).is_ok_and(|s|s==std::process::id().to_string())
    }
    pub fn owns_compat_port(dir:&Path) -> bool {
        Self::owns_session(dir) && std::fs::read_to_string(dir.join("runtime.yaml")).is_ok_and(|s|s.contains("name: clash-verge-compat"))
    }

    pub fn detect_version(bin: &Path) -> String {
        if let Ok(out) = Command::new(bin).arg("-v").output() {
            let s = String::from_utf8_lossy(&out.stdout);
            if let Some(line) = s.lines().next() {
                return line.trim().to_string();
            }
        }
        "mihomo (unknown)".into()
    }

    pub fn is_running(&self) -> bool {
        {
            let mut guard = self.child.lock();
            if let Some(child) = guard.as_mut() {
                match child.try_wait() {
                    Ok(None) => return true,
                    _ => {
                        *guard = None;
                    }
                }
            }
        }
        let mut adopted = self.adopted.lock();
        match *adopted {
            Some(port) if Self::is_port_listening(port) => true,
            Some(_) => {
                *adopted = None;
                false
            }
            None => false,
        }
    }

    pub fn is_adopted(&self) -> bool {
        let port = *self.adopted.lock();
        port.is_some_and(Self::is_port_listening)
    }

    pub fn is_helper_managed(&self) -> bool {
        if *self.helper_managed.lock() {
            return true;
        }
        crate::helper::is_installed() && crate::helper::request("status").unwrap_or(false)
    }

    fn parse_lsof_occupant(out: &str) -> Option<String> {
        let mut pid = None;
        let mut name = None;
        for line in out.lines() {
            if let Some(v) = line.strip_prefix('p') {
                pid = Some(v.trim().to_string());
            } else if let Some(v) = line.strip_prefix('c') {
                name = Some(v.trim().to_string());
            }
        }
        match (name, pid) {
            (Some(n), Some(p)) => Some(format!("{n} (PID {p})")),
            (None, Some(p)) => Some(format!("PID {p}")),
            _ => None,
        }
    }

    /// Name the process listening on `port`, for actionable conflict errors.
    pub fn port_occupant(port: u16) -> Option<String> {
        #[cfg(unix)]
        {
            let out = Command::new("lsof")
                .args(["-nP", &format!("-iTCP:{port}"), "-sTCP:LISTEN", "-Fpc"])
                .output()
                .ok()?;
            Self::parse_lsof_occupant(&String::from_utf8_lossy(&out.stdout))
        }
        #[cfg(windows)]
        {
            let out = Command::new("netstat").args(["-ano", "-p", "TCP"]).output().ok()?;
            let needle = format!(":{port}");
            for line in String::from_utf8_lossy(&out.stdout).lines() {
                if line.contains(&needle) && line.contains("LISTENING") {
                    if let Some(pid) = line.split_whitespace().last() {
                        return Some(format!("PID {pid}"));
                    }
                }
            }
            None
        }
        #[cfg(not(any(unix, windows)))]
        {
            let _ = port;
            None
        }
    }

    pub fn is_port_listening(port: u16) -> bool {
        use std::net::{SocketAddr, TcpStream};
        let addr: SocketAddr = ([127, 0, 0, 1], port).into();
        TcpStream::connect_timeout(&addr, std::time::Duration::from_millis(250)).is_ok()
    }

    /// Hot-reload an already-running mihomo instance via its REST API (`PUT /configs?force=true`).
    /// This works even when mihomo is running as `root` (TUN mode) where `kill()` fails with EPERM.
    /// Retries once on transient empty response (e.g. when mihomo momentarily resets listeners during TUN reload).
    pub fn reload_via_api(
        controller_port: u16,
        controller_secret: &str,
        runtime_config: &Path,
    ) -> Result<()> {
        use std::io::{Read, Write};
        use std::net::{SocketAddr, TcpStream};

        let body = serde_json::json!({
            "path": runtime_config.to_string_lossy()
        })
        .to_string();

        let auth_header = if controller_secret.is_empty() {
            String::new()
        } else {
            format!("Authorization: Bearer {}\r\n", controller_secret)
        };

        let req = format!(
            "PUT /configs?force=true HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n{}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            controller_port,
            auth_header,
            body.len(),
            body
        );

        let mut last_err = String::new();
        for attempt in 0..2 {
            let addr: SocketAddr = ([127, 0, 0, 1], controller_port).into();
            let mut stream = match TcpStream::connect_timeout(&addr, std::time::Duration::from_millis(1200)) {
                Ok(s) => s,
                Err(e) => {
                    last_err = format!("无法连接 mihomo 控制端口: {}", e);
                    if attempt == 0 {
                        std::thread::sleep(std::time::Duration::from_millis(250));
                        continue;
                    }
                    return Err(anyhow!("{}", last_err));
                }
            };
            let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(12)));
            let _ = stream.set_write_timeout(Some(std::time::Duration::from_secs(3)));

            if let Err(e) = stream.write_all(req.as_bytes()) {
                last_err = format!("发送热重载请求失败: {}", e);
                if attempt == 0 {
                    std::thread::sleep(std::time::Duration::from_millis(250));
                    continue;
                }
                return Err(anyhow!("{}", last_err));
            }

            let mut resp = String::new();
            let read_res = stream.read_to_string(&mut resp);
            let status_line = resp.lines().next().unwrap_or("").trim();
            if status_line.contains(" 204 ") || status_line.contains(" 200 ") {
                return Ok(());
            }

            // During TUN/listener reload, mihomo may close the HTTP connection right as reload succeeds.
            // If response is empty, wait briefly and verify the controller is still alive before retrying.
            if status_line.is_empty() {
                if attempt == 0 {
                    std::thread::sleep(std::time::Duration::from_millis(300));
                    continue;
                }
                if Self::is_port_listening(controller_port) && read_res.is_ok() {
                    return Ok(());
                }
                last_err = match read_res {
                    Err(e) => format!("mihomo 热重载响应超时或中断: {}", e),
                    Ok(_) => "mihomo 热重载返回空响应（内核可能正在重启）".into(),
                };
            } else {
                let detail = resp.split("\r\n\r\n").nth(1).unwrap_or("").trim();
                last_err = if detail.is_empty() {
                    format!("mihomo 热重载返回异常: {}", status_line)
                } else {
                    format!("mihomo 热重载返回异常 ({}): {}", status_line, detail)
                };
                return Err(anyhow!("{}", last_err));
            }
        }
        Err(anyhow!("{}", last_err))
    }

    pub fn start(
        &self,
        app_dir: &Path,
        runtime_config: &Path,
        controller_port: u16,
        mixed_port: u16,
        controller_secret: &str,
    ) -> Result<()> {
        // Gracefully tear down any active TUN interface before stopping/restarting
        // so utun routes are released cleanly even if the helper stops the process.
        if self.is_running() || Self::is_port_listening(controller_port) {
            Self::disable_tun_via_api(controller_port, controller_secret);
        }
        self.stop();
        let controller_listening = Self::is_port_listening(controller_port);
        let mixed_listening = Self::is_port_listening(mixed_port);
        if controller_listening || mixed_listening {
            // Adopt an already-running WeClash core instead of reporting a port
            // conflict: an orphaned root TUN core from a previous session still
            // answers on the controller with our secret, so hot-reload the new
            // runtime into it and sync the TUN state. A foreign occupant is
            // named in the error so the user knows what to quit.
            if controller_listening
                && mixed_listening
                && Self::probe_live_config(controller_port, controller_secret).is_some()
            {
                Self::reload_via_api(controller_port, controller_secret, runtime_config)?;
                let tun_enable = serde_yaml::from_str::<serde_yaml::Value>(
                    &std::fs::read_to_string(runtime_config)?,
                )?["tun"]["enable"]
                    .as_bool()
                    .unwrap_or(false);
                Self::patch_tun_via_api(controller_port, controller_secret, tun_enable)?;
                *self.adopted.lock() = Some(controller_port);
                if crate::helper::is_installed() && crate::helper::request("status").unwrap_or(false) {
                    *self.helper_managed.lock() = true;
                }
                std::fs::write(app_dir.join(".active"), std::process::id().to_string()).ok();
                return Ok(());
            }
            let mut who = Vec::new();
            if controller_listening {
                who.push(format!(
                    "控制端口 {controller_port} 被 {} 占用",
                    Self::port_occupant(controller_port).unwrap_or_else(|| "未知程序".into())
                ));
            }
            if mixed_listening {
                who.push(format!(
                    "代理端口 {mixed_port} 被 {} 占用",
                    Self::port_occupant(mixed_port).unwrap_or_else(|| "未知程序".into())
                ));
            }
            return Err(anyhow!("{}，请先退出冲突的程序或更换端口", who.join("；")));
        }
        // Clear stale TUN leases left by previous sessions; their wrappers are
        // gone, so the files no longer guard anything.
        if let Ok(entries) = std::fs::read_dir(app_dir) {
            for entry in entries.flatten() {
                if entry.file_name().to_string_lossy().starts_with("tun-") {
                    let _ = std::fs::remove_file(entry.path());
                }
            }
        }

        let Some(bin) = Self::find_binary(app_dir) else {
            return Err(anyhow!(
                "未找到 mihomo 内核。请运行 `pnpm fetch-core` 下载内核，或将 mihomo 放入 {}",
                app_dir.join("bin").display()
            ));
        };

        let log_path = app_dir.join("core.log");
        let log_file = std::fs::File::create(&log_path).ok();
        let stdout_cfg = log_file
            .as_ref()
            .and_then(|f| f.try_clone().ok())
            .map(Stdio::from)
            .unwrap_or_else(Stdio::null);
        let stderr_cfg = log_file
            .map(Stdio::from)
            .unwrap_or_else(Stdio::null);

        // Resident privileged helper (macOS LaunchDaemon / Linux systemd / Windows SYSTEM task):
        // starts TUN without a password/UAC prompt.
        if crate::helper::is_installed()
            && serde_yaml::from_str::<serde_yaml::Value>(&std::fs::read_to_string(runtime_config)?)?["tun"]["enable"].as_bool() == Some(true)
        {
            crate::helper::request("start")?;
            for _ in 0..100 {
                if Self::is_port_listening(controller_port) && Self::is_port_listening(mixed_port) {
                    std::fs::write(app_dir.join(".active"), std::process::id().to_string()).ok();
                    *self.adopted.lock() = Some(controller_port);
                    *self.helper_managed.lock() = true;
                    return Ok(());
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            let _ = crate::helper::request("stop");
            return Err(anyhow!("特权服务启动内核超时，端口未监听"));
        }

        // If a previous root TUN session left cache.db owned by root (0644),
        // unlink it before launching non-root mihomo so bbolt doesn't fail with permission denied.
        let cache_db = app_dir.join("cache.db");
        if cache_db.exists()
            && std::fs::OpenOptions::new().write(true).open(&cache_db).is_err()
        {
            let _ = std::fs::remove_file(&cache_db);
        }

        let mut command = Command::new(&bin);
        command.arg("-d").arg(app_dir).arg("-f").arg(runtime_config);
        let mut timeout_ticks = 50;
        let want_tun = serde_yaml::from_str::<serde_yaml::Value>(&std::fs::read_to_string(runtime_config)?)?["tun"]["enable"].as_bool() == Some(true);
        #[cfg(target_os="macos")]
        if want_tun {
            let lease=app_dir.join(format!("tun-{}",uuid::Uuid::new_v4()));
            command=crate::tun::session_command(&bin,app_dir,runtime_config,&lease)?;
            let started = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            std::fs::write(&lease, format!("{} {}", std::process::id(), started))?;
            *self.lease.lock()=Some(lease);
            timeout_ticks=900;
        }
        let mut child = command
            .stdout(stdout_cfg)
            .stderr(stderr_cfg)
            .spawn()
            .map_err(|e| anyhow!("启动 mihomo 失败: {}", e))?;

        // Verify mihomo actually comes up and binds BOTH controller_port and mixed_port
        let mut controller_ready = false;
        let mut proxy_ready = false;
        let mut bind_conflict = false;
        for tick in 0..timeout_ticks {
            if let Ok(Some(status)) = child.try_wait() {
                self.release_lease();
                let tail = std::fs::read_to_string(&log_path)
                    .unwrap_or_default()
                    .lines()
                    .rev()
                    .take(3)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<Vec<_>>()
                    .join(" | ");
                return Err(anyhow!(
                    "mihomo 启动后立即退出 ({}): {}",
                    status,
                    if tail.is_empty() { "请检查配置或权限" } else { &tail }
                ));
            }
            if !controller_ready && Self::is_port_listening(controller_port) {
                controller_ready = true;
            }
            if !proxy_ready && Self::is_port_listening(mixed_port) {
                proxy_ready = true;
            }
            if controller_ready && proxy_ready {
                break;
            }
            // Detect macOS cross-UID TIME_WAIT EADDRINUSE early (mihomo logs level=error but doesn't exit)
            if tick >= 5 && !controller_ready {
                if let Ok(log_txt) = std::fs::read_to_string(&log_path) {
                    if log_txt.contains("External controller listen error")
                        || log_txt.contains("address already in use")
                    {
                        bind_conflict = true;
                        break;
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }

        if !controller_ready || !proxy_ready {
            self.release_lease();
            let _ = child.kill();
            let _ = child.wait();

            // On macOS, stopping a root TUN core leaves root-owned TIME_WAIT sockets on 127.0.0.1:9097
            // for ~15s, which blocks non-root bind() with EADDRINUSE even with SO_REUSEADDR.
            // Fall back to starting via the installed privileged helper (with tun.enable: false in runtime.yaml)
            // so the same UID binds cleanly immediately while keeping TUN completely disabled.
            if bind_conflict && !want_tun && crate::helper::is_installed() {
                if crate::helper::request("start").is_ok() {
                    for _ in 0..60 {
                        if Self::is_port_listening(controller_port) && Self::is_port_listening(mixed_port) {
                            std::fs::write(app_dir.join(".active"), std::process::id().to_string()).ok();
                            *self.adopted.lock() = Some(controller_port);
                            *self.helper_managed.lock() = true;
                            return Ok(());
                        }
                        std::thread::sleep(std::time::Duration::from_millis(100));
                    }
                    let _ = crate::helper::request("stop");
                }
            }

            let log_text = std::fs::read_to_string(&log_path).unwrap_or_default();
            let tail = log_text
                .lines()
                .rev()
                .find(|l| l.contains("level=error") || l.contains("level=fatal"))
                .or_else(|| log_text.lines().last())
                .unwrap_or("端口未响应")
                .to_string();
            let missing = if !controller_ready {
                format!("控制端口 127.0.0.1:{}", controller_port)
            } else {
                format!("代理端口 127.0.0.1:{}", mixed_port)
            };
            return Err(anyhow!("mihomo 启动超时（{} 未监听，可能端口被占用）: {}", missing, tail));
        }

        std::fs::write(app_dir.join(".active"),std::process::id().to_string()).ok();
        *self.adopted.lock() = None;
        *self.child.lock() = Some(child);
        Ok(())
    }

    /// Quickly disable TUN on a running mihomo instance via REST API (`PATCH /configs`),
    /// releasing utun routes immediately even before process termination.
    pub fn disable_tun_via_api(controller_port: u16, controller_secret: &str) {
        let _ = Self::patch_tun_via_api(controller_port, controller_secret, false);
    }

    pub fn patch_tun_via_api(controller_port: u16, controller_secret: &str, enable: bool) -> Result<()> {
        use std::io::{Read, Write};
        use std::net::{SocketAddr, TcpStream};

        let addr: SocketAddr = ([127, 0, 0, 1], controller_port).into();
        let mut stream = TcpStream::connect_timeout(&addr, std::time::Duration::from_millis(500))
            .map_err(|e| anyhow!("无法连接 mihomo 控制端口: {}", e))?;
        let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
        let _ = stream.set_write_timeout(Some(std::time::Duration::from_secs(1)));

        let body = format!(r#"{{"tun":{{"enable":{enable}}}}}"#);
        let auth_header = if controller_secret.is_empty() {
            String::new()
        } else {
            format!("Authorization: Bearer {}\r\n", controller_secret)
        };
        let req = format!(
            "PATCH /configs HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n{}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            controller_port,
            auth_header,
            body.len(),
            body
        );
        stream
            .write_all(req.as_bytes())
            .map_err(|e| anyhow!("发送 TUN 状态请求失败: {}", e))?;
        let mut resp = String::new();
        let _ = stream.read_to_string(&mut resp);
        let status_line = resp.lines().next().unwrap_or("");
        if status_line.contains(" 204 ") || status_line.contains(" 200 ") {
            Ok(())
        } else {
            Err(anyhow!("mihomo TUN 状态切换返回异常: {}", status_line))
        }
    }

    pub fn stop_all(&self, dir:&Path, port:u16, secret:&str) -> Result<()> {
        if self.is_running() || Self::is_port_listening(port) {
            Self::disable_tun_via_api(port, secret);
        }
        self.stop();
        if crate::helper::is_installed() {
            let _ = crate::helper::request("stop");
        }
        if self.is_running() {
            return Err(anyhow!("内核未能退出"));
        }
        // Also clean up any orphaned mihomo still holding the controller port (e.g. from a prior session)
        let runtime = dir.join("runtime.yaml");
        if Self::is_port_listening(port) {
            #[cfg(unix)]
            {
                let target = runtime.to_string_lossy();
                let _ = Command::new("pkill")
                    .args(["-TERM", "-f", &format!("mihomo.*{}", target)])
                    .status();
                for _ in 0..12 {
                    if !Self::is_port_listening(port) {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(60));
                }
            }
            #[cfg(target_os = "macos")]
            if Self::is_port_listening(port) {
                let target = runtime.to_string_lossy().replace('\'', "'\\''");
                let script = format!(
                    "do shell script \"pkill -TERM -f 'mihomo.*{}' 2>/dev/null || pkill -KILL -f 'mihomo.*{}' 2>/dev/null || true\" with administrator privileges",
                    target, target
                );
                let _ = Command::new("osascript").args(["-e", &script]).status();
                for _ in 0..15 {
                    if !Self::is_port_listening(port) {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(60));
                }
            }
            #[cfg(target_os = "windows")]
            if Self::is_port_listening(port) {
                let target = runtime.to_string_lossy().replace('\'', "''");
                let script = format!(
                    "Get-CimInstance Win32_Process | Where-Object {{ $_.Name -like 'mihomo*' -and $_.CommandLine -like '*{}*' }} | ForEach-Object {{ Stop-Process -Id $_.ProcessId -Force }}",
                    target
                );
                let _ = Command::new("powershell")
                    .args(["-NoProfile", "-Command", &script])
                    .status();
                for _ in 0..15 {
                    if !Self::is_port_listening(port) {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(60));
                }
            }
        }
        *self.adopted.lock() = None;
        if Self::is_port_listening(port) {
            return Err(anyhow!(
                "内核未能退出，控制端口 {port} 仍被 {} 占用",
                Self::port_occupant(port).unwrap_or_else(|| "未知程序".into())
            ));
        }
        let _ = std::fs::remove_file(dir.join(".active"));
        Ok(())
    }

    fn release_lease(&self) -> bool {
        if let Some(lease)=self.lease.lock().take() {
            let _ = std::fs::remove_file(lease);
            return true;
        }
        false
    }
    pub fn stop(&self) {
        if std::mem::take(&mut *self.helper_managed.lock()) {
            let _ = crate::helper::request("stop");
        }
        // An adopted core was not spawned by us: release the adoption only.
        // Explicit termination goes through stop_all().
        *self.adopted.lock() = None;
        let mut guard=self.child.lock();
        let elevated=self.release_lease();
        if let Some(mut child)=guard.take() {
            if !elevated {let _=child.kill();}
            for _ in 0..80 {
                if let Ok(Some(_))=child.try_wait(){return}
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            *guard=Some(child);
        }
    }
}

impl Drop for CoreManager {
    fn drop(&mut self) {
        self.stop();
    }
}
