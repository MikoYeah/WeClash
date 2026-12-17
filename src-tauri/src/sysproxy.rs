use crate::models::SavedOsProxy;
use anyhow::{anyhow, Result};
use std::process::Command;

#[derive(Debug, Clone)]
pub struct SysProxyApplyResult {
    pub services: Vec<String>,
    pub verified: bool,
    pub warning: Option<String>,
}

/// Cross-platform system proxy toggle.
/// - macOS: configures HTTP, HTTPS, SOCKS proxies via `networksetup` for active physical services.
/// - Windows: updates WinINet registry keys.
/// - Linux: configures GNOME gsettings.
pub fn set_system_proxy(enable: bool, host: &str, port: u16, bypass: &str) -> Result<SysProxyApplyResult> {
    set_system_proxy_inner(enable, host, port, bypass, false)
}

fn set_system_proxy_inner(
    enable: bool,
    host: &str,
    port: u16,
    bypass: &str,
    force_refresh: bool,
) -> Result<SysProxyApplyResult> {
    let dir=crate::profiles::get_app_dir();
    if enable {
        #[cfg(target_os="macos")]
        {
            let path=dir.join("proxy-before.json");
            let mut saved=saved_services(&path)?;
            for svc in active_macos_services() {
                if !saved.iter().any(|old|old.service==svc){saved.push(capture(&svc)?);}
            }
            for old in &mut saved {if !old.ports.contains(&port){old.ports.push(port);}}
            crate::profiles::write_atomic(&path,&serde_json::to_string(&saved)?)?;
        }
        #[cfg(not(target_os="macos"))]
        std::fs::write(dir.join("proxy-owned"),"")?;
    }
    #[cfg(target_os = "macos")]
    {
        set_macos_proxy(enable, host, port, bypass, force_refresh)
    }
    #[cfg(target_os = "windows")]
    {
        let _ = force_refresh;
        set_windows_proxy(enable, host, port, bypass)?;
        Ok(SysProxyApplyResult {
            services: vec!["WinINet".into()],
            verified: true,
            warning: None,
        })
    }
    #[cfg(target_os = "linux")]
    {
        let _ = force_refresh;
        set_linux_proxy(enable, host, port)?;
        Ok(SysProxyApplyResult {
            services: vec!["GNOME".into()],
            verified: true,
            warning: None,
        })
    }
}

/// Flush local OS DNS cache (helps recover from stale Fake-IP / TUN entries).
pub fn flush_dns_cache() -> bool {
    #[cfg(target_os = "macos")]
    {
        Command::new("dscacheutil").arg("-flushcache").status().is_ok_and(|s|s.success())
    }
    #[cfg(target_os = "windows")]
    {
        Command::new("ipconfig").arg("/flushdns").status().is_ok_and(|s|s.success())
    }
    #[cfg(target_os = "linux")]
    {
        Command::new("resolvectl").arg("flush-caches").status().is_ok_and(|s|s.success())
    }
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct SysProxyInspection {
    pub primary_service: String,
    pub http_ok: bool,
    pub https_ok: bool,
    pub socks_ok: bool,
    pub summary: String,
}

/// Inspect actual OS system proxy settings on the primary active network service.
pub fn inspect_system_proxy(expected_host: &str, expected_port: u16) -> SysProxyInspection {
    #[cfg(target_os = "macos")]
    {
        let services = active_macos_services();
        let primary = services
            .first()
            .cloned()
            .unwrap_or_else(|| "Wi-Fi".into());
        let http_ok = check_single_macos_proxy(&primary, "-getwebproxy", expected_host, expected_port);
        let https_ok = check_single_macos_proxy(&primary, "-getsecurewebproxy", expected_host, expected_port);
        let socks_ok = check_single_macos_proxy(&primary, "-getsocksfirewallproxy", expected_host, expected_port);

        let mut parts = Vec::new();
        parts.push(format!("HTTP:{}", if http_ok { "✓" } else { "空/未开" }));
        parts.push(format!("HTTPS:{}", if https_ok { "✓" } else { "空/未开" }));
        parts.push(format!("SOCKS:{}", if socks_ok { "✓" } else { "空/未开" }));

        SysProxyInspection {
            primary_service: primary.clone(),
            http_ok,
            https_ok,
            socks_ok,
            summary: format!("{} ({})", primary, parts.join(" · ")),
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (expected_host, expected_port);
        SysProxyInspection {
            primary_service: "System".into(),
            http_ok: true,
            https_ok: true,
            socks_ok: true,
            summary: "System".into(),
        }
    }
}

/// Detect whether multiple active utun / VPN routes exist on macOS (e.g. EasyTier / WireGuard alongside mihomo TUN).
pub fn detect_other_vpns() -> Vec<String> {
    #[cfg(target_os = "macos")]
    {
        let mut found = Vec::new();
        if let Ok(out) = Command::new("networksetup")
            .arg("-listnetworkserviceorder")
            .output()
        {
            let text = String::from_utf8_lossy(&out.stdout);
            let mut current_svc: Option<String> = None;
            for raw in text.lines() {
                let line = raw.trim();
                if line.starts_with("(*)") {
                    current_svc = None;
                    continue;
                }
                if line.starts_with('(') {
                    if let Some(idx) = line.find(") ") {
                        if line[1..idx].chars().all(|c| c.is_ascii_digit()) {
                            current_svc = Some(line[idx + 2..].trim().to_string());
                            continue;
                        }
                    }
                    if let Some(svc) = current_svc.take() {
                        if line.contains("Device: )") || line.ends_with("Device:)") {
                            // App VPN service (e.g. EasyTier, WireGuard)
                            found.push(svc);
                        }
                    }
                }
            }
        }
        // Check if multiple utun interfaces have IPv4 routes in routing table
        if let Ok(out) = Command::new("netstat").args(["-rn", "-f", "inet"]).output() {
            let text = String::from_utf8_lossy(&out.stdout);
            let mut utuns = Vec::new();
            for line in text.lines() {
                for tok in line.split_whitespace() {
                    if tok.starts_with("utun") && !utuns.contains(&tok.to_string()) {
                        utuns.push(tok.to_string());
                    }
                }
            }
            if utuns.len() >= 2 {
                found.push(format!("多虚拟网卡共存 ({})", utuns.join(", ")));
            }
        }
        found
    }
    #[cfg(not(target_os = "macos"))]
    {
        Vec::new()
    }
}

// Store the original settings per service before taking ownership. Never reset
// an unrelated proxy or disable a company's PAC as a repair shortcut.
#[cfg(target_os="macos")]
#[derive(serde::Serialize,serde::Deserialize)]
struct SavedService {
    service:String,
    proxies:Vec<(String,String,bool)>,
    bypass:Vec<String>,
    ports:Vec<u16>,
}

#[cfg(target_os="macos")]
fn read_network(flag:&str,svc:&str)->Result<String>{
    let out=Command::new("/usr/sbin/networksetup").args([flag,svc]).output()?;
    if !out.status.success(){return Err(anyhow!("读取网络服务失败 {svc} {flag}"));}
    Ok(String::from_utf8(out.stdout)?)
}
#[cfg(target_os="macos")]
const TYPES:[&str;3]=["webproxy","securewebproxy","socksfirewallproxy"];

#[cfg(target_os="macos")]
fn capture(svc:&str)->Result<SavedService>{
    let mut proxies=Vec::new();
    for kind in TYPES {
        let out=read_network(&format!("-get{kind}"),svc)?;
        let field=|key:&str|out.lines().find_map(|l|l.trim().strip_prefix(key)).map(str::trim).ok_or_else(||anyhow!("无法解析代理设置 {svc}"));
        if out.contains("Authenticated Proxy Enabled: 1") {return Err(anyhow!("{svc} 已有认证代理，无法安全覆盖"));}
        proxies.push((field("Server:")?.to_string(),field("Port:")?.to_string(),field("Enabled:")?=="Yes"));
    }
    let raw=read_network("-getproxybypassdomains",svc)?;
    let bypass=raw.lines().filter(|l|!l.is_empty() && !l.starts_with("There aren't")).map(String::from).collect();
    Ok(SavedService{service:svc.into(),proxies,bypass,ports:vec![]})
}

#[cfg(target_os="macos")]
fn saved_services(path:&std::path::Path)->Result<Vec<SavedService>>{
    if !path.try_exists()? {return Ok(vec![])}
    Ok(serde_json::from_slice(&std::fs::read(path)?)?)
}

#[cfg(target_os="macos")]
pub fn restore_owned(dir:&std::path::Path)->Result<Vec<String>>{
    let path=dir.join("proxy-before.json");
    let saved=saved_services(&path)?;
    let mut restored=vec![];
    for old in saved {
        let svc=&old.service;
        let current=capture(svc)?;
        let mut owned=false;
        for ((kind,(host,port,on)),(now,num,_)) in TYPES.iter().zip(&old.proxies).zip(&current.proxies) {
            if now!="127.0.0.1" || !num.parse().is_ok_and(|n:u16|old.ports.contains(&n)){continue;}
            owned=true;
            if !host.is_empty() && port!="0" {
                run_networksetup(&[&format!("-set{kind}"),svc,host,port,"off"])?;
            }
            run_networksetup(&[&format!("-set{kind}state"),svc,if *on {"on"} else {"off"}])?;
        }
        if owned {
            let mut args=vec!["-setproxybypassdomains",svc.as_str()];
            if old.bypass.is_empty(){args.push("Empty")} else {args.extend(old.bypass.iter().map(String::as_str));}
            run_networksetup(&args)?;
            restored.push(svc.clone());
        }
    }
    if path.try_exists()? {std::fs::remove_file(path)?;}
    Ok(restored)
}

#[cfg(not(target_os="macos"))]
pub fn restore_owned(dir:&std::path::Path)->Result<Vec<String>>{
    let marker=dir.join("proxy-owned");
    if !marker.exists(){return Ok(vec![])}
    let result=set_system_proxy_inner(false,"127.0.0.1",7890,"",false)?;
    std::fs::remove_file(marker)?;
    Ok(result.services)
}

#[cfg(target_os = "macos")]
fn read_single_macos_proxy(svc: &str, flag: &str) -> (bool, String, u16) {
    let Ok(out) = Command::new("networksetup").args([flag, svc]).output() else {
        return (false, String::new(), 0);
    };
    if !out.status.success() {
        return (false, String::new(), 0);
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut enabled = false;
    let mut server = String::new();
    let mut port: u16 = 0;
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(v) = trimmed.strip_prefix("Enabled:") {
            enabled = v.trim().eq_ignore_ascii_case("yes");
        } else if let Some(v) = trimmed.strip_prefix("Server:") {
            server = v.trim().to_string();
        } else if let Some(v) = trimmed.strip_prefix("Port:") {
            port = v.trim().parse::<u16>().unwrap_or(0);
        }
    }
    (enabled, server, port)
}

/// Capture the exact current OS proxy settings on the primary active network interface.
pub fn capture_current_os_proxy() -> SavedOsProxy {
    #[cfg(target_os = "macos")]
    {
        let services = active_macos_services();
        let primary = services
            .first()
            .cloned()
            .unwrap_or_else(|| "Wi-Fi".into());
        let (http_enabled, http_host, http_port) = read_single_macos_proxy(&primary, "-getwebproxy");
        let (https_enabled, https_host, https_port) =
            read_single_macos_proxy(&primary, "-getsecurewebproxy");
        let (socks_enabled, socks_host, socks_port) =
            read_single_macos_proxy(&primary, "-getsocksfirewallproxy");
        SavedOsProxy {
            http_enabled,
            http_host,
            http_port,
            https_enabled,
            https_host,
            https_port,
            socks_enabled,
            socks_host,
            socks_port,
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        SavedOsProxy {
            http_enabled: false,
            http_host: String::new(),
            http_port: 0,
            https_enabled: false,
            https_host: String::new(),
            https_port: 0,
            socks_enabled: false,
            socks_host: String::new(),
            socks_port: 0,
        }
    }
}

/// Apply an exact saved OS proxy configuration (preserving custom hosts/ports like 43.251.184.7:1000 or 127.0.0.1:7890).
pub fn apply_saved_os_proxy(os_proxy: &SavedOsProxy, bypass: &str) -> Result<Vec<String>> {
    #[cfg(target_os = "macos")]
    {
        let services = active_macos_services();
        let bypass_items: Vec<&str> = bypass
            .split(',')
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect();
        let mut applied = Vec::new();
        for svc in &services {
            let _ = Command::new("networksetup")
                .args(["-setproxyautodiscovery", svc, "off"])
                .status();
            let _ = Command::new("networksetup")
                .args(["-setautoproxystate", svc, "off"])
                .status();

            if os_proxy.http_enabled && !os_proxy.http_host.is_empty() && os_proxy.http_port > 0 {
                let p = os_proxy.http_port.to_string();
                let _ = run_networksetup(&["-setwebproxy", svc, &os_proxy.http_host, &p, "off"]);
                let _ = run_networksetup(&["-setwebproxystate", svc, "on"]);
            } else {
                let _ = Command::new("networksetup")
                    .args(["-setwebproxystate", svc, "off"])
                    .status();
            }

            if os_proxy.https_enabled && !os_proxy.https_host.is_empty() && os_proxy.https_port > 0 {
                let p = os_proxy.https_port.to_string();
                let _ = run_networksetup(&["-setsecurewebproxy", svc, &os_proxy.https_host, &p, "off"]);
                let _ = run_networksetup(&["-setsecurewebproxystate", svc, "on"]);
            } else {
                let _ = Command::new("networksetup")
                    .args(["-setsecurewebproxystate", svc, "off"])
                    .status();
            }

            if os_proxy.socks_enabled && !os_proxy.socks_host.is_empty() && os_proxy.socks_port > 0 {
                let p = os_proxy.socks_port.to_string();
                let _ = run_networksetup(&["-setsocksfirewallproxy", svc, &os_proxy.socks_host, &p, "off"]);
                let _ = run_networksetup(&["-setsocksfirewallproxystate", svc, "on"]);
            } else {
                let _ = Command::new("networksetup")
                    .args(["-setsocksfirewallproxystate", svc, "off"])
                    .status();
            }

            if (os_proxy.http_enabled || os_proxy.https_enabled || os_proxy.socks_enabled)
                && !bypass_items.is_empty()
            {
                let expanded = expand_macos_bypass(bypass);
                let mut args: Vec<&str> = vec!["-setproxybypassdomains", svc];
                args.extend(expanded.iter().map(String::as_str));
                let _ = Command::new("networksetup").args(&args).status();
            }
            applied.push(svc.clone());
        }
        Ok(applied)
    }
    #[cfg(not(target_os = "macos"))]
    {
        if os_proxy.http_enabled && !os_proxy.http_host.is_empty() && os_proxy.http_port > 0 {
            let _ = set_system_proxy(true, &os_proxy.http_host, os_proxy.http_port, bypass);
        } else {
            let _ = reset_all_system_proxies();
        }
        Ok(vec!["System".into()])
    }
}

/// Detect whether conflicting Auto-Proxy Discovery (WPAD) or PAC URL is enabled on the primary interface.
pub fn has_conflicting_auto_proxy() -> bool {
    #[cfg(target_os = "macos")]
    {
        let services = active_macos_services();
        let primary = services
            .first()
            .cloned()
            .unwrap_or_else(|| "Wi-Fi".into());
        if let Ok(out) = Command::new("networksetup")
            .args(["-getproxyautodiscovery", &primary])
            .output()
        {
            if String::from_utf8_lossy(&out.stdout)
                .to_lowercase()
                .contains(": on")
            {
                return true;
            }
        }
        if let Ok(out) = Command::new("networksetup")
            .args(["-getautoproxyurl", &primary])
            .output()
        {
            for line in String::from_utf8_lossy(&out.stdout).lines() {
                if let Some(v) = line.trim().strip_prefix("Enabled:") {
                    if v.trim().eq_ignore_ascii_case("yes") {
                        return true;
                    }
                }
            }
        }
        false
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

/// Force-clear all OS proxy settings (HTTP, HTTPS, SOCKS, PAC, Auto-Discovery) on all active interfaces.
pub fn reset_all_system_proxies() -> Result<Vec<String>> {
    #[cfg(target_os = "macos")]
    {
        let services = active_macos_services();
        for svc in &services {
            let _ = Command::new("networksetup")
                .args(["-setproxyautodiscovery", svc, "off"])
                .status();
            let _ = Command::new("networksetup")
                .args(["-setautoproxystate", svc, "off"])
                .status();
            let _ = Command::new("networksetup")
                .args(["-setwebproxystate", svc, "off"])
                .status();
            let _ = Command::new("networksetup")
                .args(["-setsecurewebproxystate", svc, "off"])
                .status();
            let _ = Command::new("networksetup")
                .args(["-setsocksfirewallproxystate", svc, "off"])
                .status();
        }
        Ok(services)
    }
    #[cfg(target_os = "windows")]
    {
        set_windows_proxy(false, "127.0.0.1", 7890, "")?;
        Ok(vec!["WinINet".into()])
    }
    #[cfg(target_os = "linux")]
    {
        set_linux_proxy(false, "127.0.0.1", 7890)?;
        Ok(vec!["GNOME".into()])
    }
}

#[cfg(target_os = "macos")]
fn check_single_macos_proxy(svc: &str, flag: &str, host: &str, port: u16) -> bool {
    let port_str = port.to_string();
    let Ok(out) = Command::new("networksetup").args([flag, svc]).output() else {
        return false;
    };
    if !out.status.success() {
        return false;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut enabled = false;
    let mut server_ok = false;
    let mut port_ok = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(v) = trimmed.strip_prefix("Enabled:") {
            enabled = v.trim().eq_ignore_ascii_case("yes");
        } else if let Some(v) = trimmed.strip_prefix("Server:") {
            server_ok = v.trim() == host;
        } else if let Some(v) = trimmed.strip_prefix("Port:") {
            port_ok = v.trim() == port_str;
        }
    }
    enabled && server_ok && port_ok
}

#[cfg(target_os = "macos")]
fn default_route_interface() -> Option<String> {
    let out = Command::new("route").args(["-n", "get", "default"]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("interface:") {
            let iface = rest.trim();
            if !iface.is_empty() {
                return Some(iface.to_string());
            }
        }
    }
    None
}

#[cfg(target_os = "macos")]
fn parse_network_service_order() -> Vec<(String, String)> {
    let Ok(out) = Command::new("networksetup")
        .arg("-listnetworkserviceorder")
        .output()
    else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut entries = Vec::new();
    let mut current_service: Option<String> = None;

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with("An asterisk") {
            continue;
        }
        if line.starts_with("(*)") {
            // Disabled service
            current_service = None;
            continue;
        }
        if line.starts_with('(') {
            if let Some(idx) = line.find(") ") {
                let prefix = &line[1..idx];
                if prefix.chars().all(|c| c.is_ascii_digit()) {
                    let svc = line[idx + 2..].trim().to_string();
                    current_service = Some(svc);
                    continue;
                }
            }
            if let Some(svc) = current_service.take() {
                // Format: (Hardware Port: Wi-Fi, Device: en0)
                let device = line
                    .split("Device:")
                    .nth(1)
                    .map(|s| s.trim().trim_end_matches(')').trim().to_string())
                    .unwrap_or_default();
                entries.push((svc, device));
            }
        }
    }
    entries
}

/// Returns enabled macOS network services to configure, ordered with the
/// active default-route service first. Includes all physical/hardware-backed
/// services (Wi-Fi, USB/Thunderbolt Ethernet like AX88179A, iPhone USB, etc.)
/// while skipping disabled services, Bluetooth PAN, and app VPNs with no Device.
#[cfg(target_os = "macos")]
pub fn active_macos_services() -> Vec<String> {
    let default_iface = default_route_interface();
    let ordered = parse_network_service_order();

    let mut primary: Vec<String> = Vec::new();
    let mut others: Vec<String> = Vec::new();

    for (svc, dev) in ordered {
        let lower = svc.to_lowercase();
        if lower.contains("bluetooth") {
            continue;
        }
        let is_default = default_iface
            .as_deref()
            .map(|d| !d.is_empty() && d == dev)
            .unwrap_or(false);

        // Keep any service that matches the default route, OR has a real hardware device (en*, bridge*, etc.)
        if is_default {
            if !primary.contains(&svc) {
                primary.push(svc);
            }
        } else if !dev.is_empty() {
            if !others.contains(&svc) {
                others.push(svc);
            }
        }
    }

    primary.extend(others);

    if primary.is_empty() {
        // Fallback to -listallnetworkservices
        if let Ok(out) = Command::new("networksetup")
            .arg("-listallnetworkservices")
            .output()
        {
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines().skip(1) {
                let trimmed = line.trim();
                if trimmed.is_empty()
                    || trimmed.starts_with('*')
                    || trimmed.to_lowercase().contains("bluetooth")
                {
                    continue;
                }
                primary.push(trimmed.to_string());
            }
        }
    }

    if primary.is_empty() {
        primary.push("Wi-Fi".into());
    }
    primary
}

#[cfg(target_os = "macos")]
fn run_networksetup(args: &[&str]) -> Result<()> {
    let out = Command::new("networksetup").args(args).output()?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let msg = if !stderr.is_empty() { stderr } else { stdout };
        return Err(anyhow!("networksetup {:?} failed: {}", args, msg));
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn verify_service_proxy(svc: &str, host: &str, port: u16) -> bool {
    let port_str = port.to_string();
    for flag in ["-getwebproxy", "-getsecurewebproxy", "-getsocksfirewallproxy"] {
        let Ok(out) = Command::new("networksetup").args([flag, svc]).output() else {
            return false;
        };
        if !out.status.success() {
            return false;
        }
        let text = String::from_utf8_lossy(&out.stdout);
        let mut enabled = false;
        let mut server_ok = false;
        let mut port_ok = false;
        for line in text.lines() {
            let trimmed = line.trim();
            if let Some(v) = trimmed.strip_prefix("Enabled:") {
                enabled = v.trim().eq_ignore_ascii_case("yes");
            } else if let Some(v) = trimmed.strip_prefix("Server:") {
                server_ok = v.trim() == host;
            } else if let Some(v) = trimmed.strip_prefix("Port:") {
                port_ok = v.trim() == port_str;
            }
        }
        if !(enabled && server_ok && port_ok) {
            return false;
        }
    }
    true
}

#[cfg(target_os = "macos")]
fn expand_macos_bypass(bypass: &str) -> Vec<String> {
    let mut items: Vec<String> = bypass
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let push_unique = |list: &mut Vec<String>, val: &str| {
        if !list.iter().any(|x| x.eq_ignore_ascii_case(val)) {
            list.push(val.to_string());
        }
    };
    if items.iter().any(|x| x == "10.0.0.0/8") {
        push_unique(&mut items, "10.*");
    }
    if items.iter().any(|x| x == "192.168.0.0/16") {
        push_unique(&mut items, "192.168.*");
    }
    push_unique(&mut items, "198.18.*");
    items
}

#[cfg(target_os = "macos")]
fn set_macos_proxy(
    enable: bool,
    host: &str,
    port: u16,
    bypass: &str,
    force_refresh: bool,
) -> Result<SysProxyApplyResult> {
    let port_str = port.to_string();
    let services = active_macos_services();
    let mut configured = Vec::new();
    let mut errors = Vec::new();

    let bypass_items = expand_macos_bypass(bypass);

    for svc in &services {
        if enable {
            let _=force_refresh;
            let step_res = run_networksetup(&["-setwebproxy", svc, host, &port_str, "off"])
                .and_then(|_| run_networksetup(&["-setsecurewebproxy", svc, host, &port_str, "off"]))
                .and_then(|_| run_networksetup(&["-setsocksfirewallproxy", svc, host, &port_str, "off"]))
                .and_then(|_| run_networksetup(&["-setwebproxystate", svc, "on"]))
                .and_then(|_| run_networksetup(&["-setsecurewebproxystate", svc, "on"]))
                .and_then(|_| run_networksetup(&["-setsocksfirewallproxystate", svc, "on"]));

            if let Err(e) = step_res {
                errors.push(format!("{}: {}", svc, e));
                continue;
            }

            if !bypass_items.is_empty() {
                let mut args: Vec<&str> = vec!["-setproxybypassdomains", svc];
                args.extend(bypass_items.iter().map(String::as_str));
                run_networksetup(&args)?;
            } else {
                run_networksetup(&["-setproxybypassdomains",svc,"Empty"])?;
            }
            configured.push(svc.clone());
        } else {
            let _ = Command::new("networksetup")
                .args(["-setwebproxystate", svc, "off"])
                .status();
            let _ = Command::new("networksetup")
                .args(["-setsecurewebproxystate", svc, "off"])
                .status();
            let _ = Command::new("networksetup")
                .args(["-setsocksfirewallproxystate", svc, "off"])
                .status();
            configured.push(svc.clone());
        }
    }

    if enable && configured.is_empty() {
        return Err(anyhow!(
            "写入系统代理失败: {}",
            errors.join("; ")
        ));
    }

    let verified = if enable {
        configured
            .first()
            .map(|primary| verify_service_proxy(primary, host, port))
            .unwrap_or(false)
    } else {
        true
    };

    let warning = if !errors.is_empty() {
        Some(errors.join("; "))
    } else if enable && !verified {
        Some("系统代理已写入，但校验回读未完全匹配，请检查系统网络权限".into())
    } else {
        None
    };

    Ok(SysProxyApplyResult {
        services: configured,
        verified,
        warning,
    })
}

#[cfg(target_os = "windows")]
fn set_windows_proxy(enable: bool, host: &str, port: u16, bypass: &str) -> Result<()> {
    use anyhow::anyhow;
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings";
    let val = if enable { "1" } else { "0" };
    let status = Command::new("reg")
        .args(["add", key, "/v", "ProxyEnable", "/t", "REG_DWORD", "/d", val, "/f"])
        .status()?;
    if !status.success() {
        return Err(anyhow!("Failed to update Windows ProxyEnable"));
    }
    if enable {
        let server = format!("{}:{}", host, port);
        let _ = Command::new("reg")
            .args(["add", key, "/v", "ProxyServer", "/t", "REG_SZ", "/d", &server, "/f"])
            .status();
        let override_str = bypass.replace(',', ";");
        let _ = Command::new("reg")
            .args(["add", key, "/v", "ProxyOverride", "/t", "REG_SZ", "/d", &override_str, "/f"])
            .status();
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn set_linux_proxy(enable: bool, host: &str, port: u16) -> Result<()> {
    let mode = if enable { "manual" } else { "none" };
    let _ = Command::new("gsettings")
        .args(["set", "org.gnome.system.proxy", "mode", mode])
        .status();
    if enable {
        let p = port.to_string();
        for proto in ["http", "https", "socks"] {
            let schema = format!("org.gnome.system.proxy.{}", proto);
            let _ = Command::new("gsettings")
                .args(["set", &schema, "host", host])
                .status();
            let _ = Command::new("gsettings")
                .args(["set", &schema, "port", &p])
                .status();
        }
    }
    Ok(())
}
