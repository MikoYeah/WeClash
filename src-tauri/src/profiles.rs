use crate::models::{
    AppSettings, OverrideItem, ProfileItem, ProfileNodeSummary, ProxyGroupPreview,
    ProxyNodePreview, RulePreview, SavedNetworkProfile,
};
use anyhow::{anyhow, Result};
use base64::Engine;
use chrono::Local;
use percent_encoding::percent_decode_str;
use serde_yaml::{Mapping, Value};
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub fn get_app_dir() -> PathBuf {
    let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("com.mikoyeah.weclash");
    let _ = fs::create_dir_all(dir.join("profiles"));
    let _ = fs::create_dir_all(dir.join("bin"));
    dir
}

pub fn load_settings(app_dir: &Path) -> AppSettings {
    let path = app_dir.join("settings.json");
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(mut cfg) = serde_json::from_str::<AppSettings>(&raw) {
            if cfg.controller_secret.is_empty() || cfg.controller_secret == "weclash-local-secret" {
                cfg.controller_secret = Uuid::new_v4().to_string();
                let _ = save_settings(app_dir, &cfg);
            }
            return cfg;
        }
    }
    let def = AppSettings::default();
    let _ = save_settings(app_dir, &def);
    def
}

/// Atomic file write (write temp file + rename) to prevent corrupted JSON/YAML on crash or sleep.
pub fn write_atomic(path: &Path, content: &str) -> Result<()> {
    let tmp = path.with_extension(format!("{}.tmp", Uuid::new_v4()));
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp)?;
    }
    fs::write(&tmp, content)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

pub fn save_settings(app_dir: &Path, settings: &AppSettings) -> Result<()> {
    let path = app_dir.join("settings.json");
    write_atomic(&path, &serde_json::to_string_pretty(settings)?)?;
    Ok(())
}

pub fn load_saved_networks(app_dir: &Path) -> Vec<SavedNetworkProfile> {
    let list_path = app_dir.join("saved_networks.json");
    if let Ok(raw) = fs::read_to_string(&list_path) {
        if let Ok(list) = serde_json::from_str::<Vec<SavedNetworkProfile>>(&raw) {
            return list;
        }
    }
    // Migrate legacy single saved_network.json seamlessly
    let legacy_path = app_dir.join("saved_network.json");
    if let Ok(raw) = fs::read_to_string(&legacy_path) {
        if let Ok(mut single) = serde_json::from_str::<SavedNetworkProfile>(&raw) {
            if single.id.trim().is_empty() {
                single.id = "default-saved".into();
            }
            if single.name.trim().is_empty() {
                single.name = "默认常用网络".into();
            }
            let list = vec![single];
            let _ = save_saved_networks(app_dir, &list);
            return list;
        }
    }
    Vec::new()
}

pub fn save_saved_networks(app_dir: &Path, profiles: &[SavedNetworkProfile]) -> Result<()> {
    let path = app_dir.join("saved_networks.json");
    write_atomic(&path, &serde_json::to_string_pretty(profiles)?)?;
    Ok(())
}

pub fn default_overrides() -> Vec<OverrideItem> {
    vec![
        OverrideItem {
            id: "ov-ai".into(),
            name: "AI 分流增强".into(),
            kind: "preset".into(),
            enabled: true,
            description: "为 OpenAI / Anthropic / Gemini 追加专用分流规则".into(),
        },
        OverrideItem {
            id: "ov-merge".into(),
            name: "自定义规则 merge.yaml".into(),
            kind: "yaml".into(),
            enabled: true,
            description: "在订阅之上叠加本地自定义规则，更新订阅时不丢失".into(),
        },
        OverrideItem {
            id: "ov-script".into(),
            name: "JS 脚本覆写 script.js".into(),
            kind: "script".into(),
            enabled: false,
            description: "function main(config) 修改配置后返回，兼容 Clash Verge 脚本格式".into(),
        },
        OverrideItem {
            id: "ov-no-ipv6".into(),
            name: "禁用 IPv6".into(),
            kind: "preset".into(),
            enabled: false,
            description: "强制关闭内核 IPv6 解析，减少部分网络超时".into(),
        },
    ]
}

pub fn load_overrides(app_dir: &Path) -> Vec<OverrideItem> {
    let path = app_dir.join("overrides.json");
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(mut items) = serde_json::from_str::<Vec<OverrideItem>>(&raw) {
            // Merge in defaults added by newer versions (e.g. ov-script).
            let mut changed = false;
            for def in default_overrides() {
                if !items.iter().any(|o| o.id == def.id) {
                    items.push(def);
                    changed = true;
                }
            }
            if changed {
                let _ = save_overrides(app_dir, &items);
            }
            return items;
        }
    }
    let def = default_overrides();
    let _ = save_overrides(app_dir, &def);
    def
}

pub fn save_overrides(app_dir: &Path, items: &[OverrideItem]) -> Result<()> {
    let path = app_dir.join("overrides.json");
    write_atomic(&path, &serde_json::to_string_pretty(items)?)?;
    Ok(())
}

pub fn load_profiles(app_dir: &Path) -> Vec<ProfileItem> {
    let path = app_dir.join("profiles.json");
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(items) = serde_json::from_str::<Vec<ProfileItem>>(&raw) {
            if !items.is_empty() {
                return items;
            }
        }
    }
    // Create a clean default local starter config so mihomo can boot immediately.
    let starter_path = app_dir.join("profiles").join("default.yaml");
    if !starter_path.exists() {
        let _ = write_atomic(&starter_path, STARTER_YAML);
    }
    let starter = vec![ProfileItem {
        id: "default".into(),
        name: "默认本地配置".into(),
        url: starter_path.to_string_lossy().to_string(),
        file_path: starter_path.to_string_lossy().to_string(),
        local: true,
        used_gb: 0.0,
        total_gb: 0.0,
        expire: "-".into(),
        updated_at: Local::now().format("%Y-%m-%d %H:%M").to_string(),
        nodes_count: 0,
        active: true,
        update_interval_hours: 0,
    }];
    let _ = save_profiles(app_dir, &starter);
    starter
}

pub fn save_profiles(app_dir: &Path, profiles: &[ProfileItem]) -> Result<()> {
    let path = app_dir.join("profiles.json");
    write_atomic(&path, &serde_json::to_string_pretty(profiles)?)?;
    Ok(())
}

fn count_proxies(yaml_text: &str) -> usize {
    let Ok(val) = serde_yaml::from_str::<Value>(yaml_text) else {
        return 0;
    };
    val.get("proxies")
        .and_then(|v| v.as_sequence())
        .map(|s| s.len())
        .unwrap_or(0)
}

fn parse_userinfo(header: &str) -> (f64, f64, String) {
    let mut upload: f64 = 0.0;
    let mut download: f64 = 0.0;
    let mut total: f64 = 0.0;
    let mut expire = "-".to_string();

    for part in header.split(';') {
        let mut kv = part.trim().splitn(2, '=');
        let Some(k) = kv.next() else { continue };
        let Some(v) = kv.next() else { continue };
        match k.trim().to_lowercase().as_str() {
            "upload" => upload = v.trim().parse().unwrap_or(0.0),
            "download" => download = v.trim().parse().unwrap_or(0.0),
            "total" => total = v.trim().parse().unwrap_or(0.0),
            "expire" => {
                if let Ok(ts) = v.trim().parse::<i64>() {
                    if let Some(dt) = chrono::DateTime::from_timestamp(ts, 0) {
                        expire = dt.format("%Y-%m-%d").to_string();
                    }
                }
            }
            _ => {}
        }
    }
    let gb = 1024.0 * 1024.0 * 1024.0;
    (((upload + download) / gb * 10.0).round() / 10.0, (total / gb * 10.0).round() / 10.0, expire)
}

fn decode_b64_flexible(input: &str) -> Option<String> {
    let cleaned: String = input.trim().chars().filter(|c| !c.is_whitespace()).collect();
    for engine in [
        base64::engine::general_purpose::STANDARD,
        base64::engine::general_purpose::STANDARD_NO_PAD,
        base64::engine::general_purpose::URL_SAFE,
        base64::engine::general_purpose::URL_SAFE_NO_PAD,
    ] {
        if let Ok(bytes) = engine.decode(&cleaned) {
            if let Ok(s) = String::from_utf8(bytes) {
                return Some(s);
            }
        }
    }
    None
}

fn parse_query_params(query: &str) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = match pair.split_once('=') {
            Some((k, v)) => (k, v),
            None => (pair, ""),
        };
        let key = percent_decode_str(k).decode_utf8_lossy().to_lowercase();
        let val = percent_decode_str(v).decode_utf8_lossy().to_string();
        map.insert(key, val);
    }
    map
}

fn split_host_port(hostport: &str) -> Option<(String, u16)> {
    let hp = hostport.trim().trim_end_matches('/');
    if let Some(rest) = hp.strip_prefix('[') {
        let (host, after) = rest.split_once(']')?;
        let port_str = after.strip_prefix(':')?;
        let port: u16 = port_str.trim().parse().ok()?;
        return Some((host.to_string(), port));
    }
    let (host, port_str) = hp.rsplit_once(':')?;
    let host = host.trim();
    if host.is_empty() {
        return None;
    }
    let port: u16 = port_str.trim().parse().ok()?;
    Some((host.to_string(), port))
}

/// Parse a single `ss://` URI (supports Outline `/?outline=1`, SIP002 `base64(method:pass)@host:port#name`,
/// plain `method:pass@host:port#name`, SIP002 `?plugin=obfs-local;...`, and legacy `ss://base64(method:pass@host:port)#name`).
fn parse_ss_uri(raw: &str, idx: usize) -> Option<Mapping> {
    let rest = raw.trim().strip_prefix("ss://")?;
    let (before_hash, fragment) = match rest.split_once('#') {
        Some((a, b)) => (a, Some(b)),
        None => (rest, None),
    };
    let (main_raw, query_opt) = match before_hash.split_once('?') {
        Some((a, q)) => (a, Some(q)),
        None => (before_hash, None),
    };
    let main_part = main_raw.trim_end_matches('/');

    let (userinfo, hostport) = if let Some((u, h)) = main_part.rsplit_once('@') {
        let u_dec = percent_decode_str(u).decode_utf8_lossy().to_string();
        let decoded_u = if u_dec.contains(':') {
            u_dec
        } else {
            decode_b64_flexible(&u_dec).unwrap_or(u_dec)
        };
        (decoded_u, h.to_string())
    } else {
        // Legacy full-base64 format: ss://base64(method:pass@host:port)
        let decoded = decode_b64_flexible(main_part)?;
        let (u, h) = decoded.rsplit_once('@')?;
        (u.to_string(), h.to_string())
    };

    let (cipher, password) = userinfo.split_once(':')?;
    let (server, port) = split_host_port(&hostport)?;

    let raw_name = fragment
        .map(|f| percent_decode_str(f).decode_utf8_lossy().trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("SS 节点 {}", idx + 1));

    let mut m = Mapping::new();
    m.insert("name".into(), Value::String(raw_name));
    m.insert("type".into(), Value::String("ss".into()));
    m.insert("server".into(), Value::String(server));
    m.insert("port".into(), Value::Number(port.into()));
    m.insert("cipher".into(), Value::String(cipher.trim().into()));
    m.insert("password".into(), Value::String(password.into()));
    m.insert("udp".into(), Value::Bool(true));

    // Optional SIP002 plugin query (e.g. plugin=obfs-local;obfs=http;obfs-host=bing.com)
    if let Some(q) = query_opt {
        let params = parse_query_params(q);
        if let Some(plugin_raw) = params.get("plugin") {
            let mut parts = plugin_raw.split(';');
            if let Some(pname) = parts.next() {
                let pname_l = pname.trim().to_lowercase();
                if pname_l.contains("obfs") {
                    m.insert("plugin".into(), Value::String("obfs".into()));
                    let mut opts = Mapping::new();
                    for kv in parts {
                        if let Some((k, v)) = kv.split_once('=') {
                            match k.trim() {
                                "obfs" => {
                                    opts.insert("mode".into(), Value::String(v.trim().into()));
                                }
                                "obfs-host" => {
                                    opts.insert("host".into(), Value::String(v.trim().into()));
                                }
                                _ => {}
                            }
                        }
                    }
                    if !opts.is_empty() {
                        m.insert("plugin-opts".into(), Value::Mapping(opts));
                    }
                }
            }
        }
    }
    Some(m)
}

/// Parse a `vmess://` URI (standard V2RayN base64-encoded JSON).
fn parse_vmess_uri(raw: &str, idx: usize) -> Option<Mapping> {
    let rest = raw.trim().strip_prefix("vmess://")?;
    let decoded = decode_b64_flexible(rest)?;
    let v: serde_json::Value = serde_json::from_str(&decoded).ok()?;
    let str_field = |k: &str| -> String {
        v.get(k)
            .and_then(|x| {
                x.as_str()
                    .map(|s| s.to_string())
                    .or_else(|| x.as_i64().map(|n| n.to_string()))
            })
            .unwrap_or_default()
            .trim()
            .to_string()
    };
    let server = str_field("add");
    let port: u16 = str_field("port").parse().ok()?;
    let uuid = str_field("id");
    if server.is_empty() || uuid.is_empty() {
        return None;
    }
    let alter_id: u16 = str_field("aid").parse().unwrap_or(0);
    let cipher = {
        let s = str_field("scy");
        if s.is_empty() { "auto".to_string() } else { s }
    };
    let name = {
        let ps = str_field("ps");
        if ps.is_empty() { format!("VMess 节点 {}", idx + 1) } else { ps }
    };
    let tls = str_field("tls").eq_ignore_ascii_case("tls");
    let sni = str_field("sni");
    let host = str_field("host");
    let path = str_field("path");
    let net = str_field("net").to_lowercase();

    let mut m = Mapping::new();
    m.insert("name".into(), Value::String(name));
    m.insert("type".into(), Value::String("vmess".into()));
    m.insert("server".into(), Value::String(server));
    m.insert("port".into(), Value::Number(port.into()));
    m.insert("uuid".into(), Value::String(uuid));
    m.insert("alterId".into(), Value::Number(alter_id.into()));
    m.insert("cipher".into(), Value::String(cipher));
    m.insert("udp".into(), Value::Bool(true));
    if tls {
        m.insert("tls".into(), Value::Bool(true));
        let sn = if !sni.is_empty() { sni } else { host.clone() };
        if !sn.is_empty() {
            m.insert("servername".into(), Value::String(sn));
        }
    }
    if net == "ws" {
        m.insert("network".into(), Value::String("ws".into()));
        let mut ws = Mapping::new();
        ws.insert(
            "path".into(),
            Value::String(if path.is_empty() { "/".into() } else { path }),
        );
        if !host.is_empty() {
            let mut hdrs = Mapping::new();
            hdrs.insert("Host".into(), Value::String(host));
            ws.insert("headers".into(), Value::Mapping(hdrs));
        }
        m.insert("ws-opts".into(), Value::Mapping(ws));
    } else if net == "grpc" {
        m.insert("network".into(), Value::String("grpc".into()));
        if !path.is_empty() {
            let mut grpc = Mapping::new();
            grpc.insert("grpc-service-name".into(), Value::String(path));
            m.insert("grpc-opts".into(), Value::Mapping(grpc));
        }
    }
    Some(m)
}

/// Parse a `vless://` URI.
fn parse_vless_uri(raw: &str, idx: usize) -> Option<Mapping> {
    let rest = raw.trim().strip_prefix("vless://")?;
    let (before_hash, fragment) = match rest.split_once('#') {
        Some((a, b)) => (a, Some(b)),
        None => (rest, None),
    };
    let (main_part, query) = match before_hash.split_once('?') {
        Some((a, q)) => (a, q),
        None => (before_hash, ""),
    };
    let (uuid, hostport) = main_part.rsplit_once('@')?;
    let (server, port) = split_host_port(hostport)?;
    let params = parse_query_params(query);
    let name = fragment
        .map(|f| percent_decode_str(f).decode_utf8_lossy().trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("VLESS 节点 {}", idx + 1));

    let mut m = Mapping::new();
    m.insert("name".into(), Value::String(name));
    m.insert("type".into(), Value::String("vless".into()));
    m.insert("server".into(), Value::String(server));
    m.insert("port".into(), Value::Number(port.into()));
    m.insert("uuid".into(), Value::String(uuid.trim().into()));
    m.insert("udp".into(), Value::Bool(true));

    let security = params.get("security").map(|s| s.to_lowercase()).unwrap_or_default();
    if security == "tls" || security == "reality" {
        m.insert("tls".into(), Value::Bool(true));
    }
    if let Some(sni) = params.get("sni").filter(|s| !s.is_empty()) {
        m.insert("servername".into(), Value::String(sni.clone()));
    }
    if let Some(fp) = params.get("fp").filter(|s| !s.is_empty()) {
        m.insert("client-fingerprint".into(), Value::String(fp.clone()));
    }
    if let Some(flow) = params.get("flow").filter(|s| !s.is_empty()) {
        m.insert("flow".into(), Value::String(flow.clone()));
    }
    if security == "reality" {
        let mut r = Mapping::new();
        if let Some(pbk) = params.get("pbk").filter(|s| !s.is_empty()) {
            r.insert("public-key".into(), Value::String(pbk.clone()));
        }
        if let Some(sid) = params.get("sid").filter(|s| !s.is_empty()) {
            r.insert("short-id".into(), Value::String(sid.clone()));
        }
        if !r.is_empty() {
            m.insert("reality-opts".into(), Value::Mapping(r));
        }
    }
    if params
        .get("allowinsecure")
        .or_else(|| params.get("insecure"))
        .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"))
    {
        m.insert("skip-cert-verify".into(), Value::Bool(true));
    }
    let net = params.get("type").map(|s| s.to_lowercase()).unwrap_or_default();
    if net == "ws" {
        m.insert("network".into(), Value::String("ws".into()));
        let mut ws = Mapping::new();
        ws.insert(
            "path".into(),
            Value::String(
                params
                    .get("path")
                    .filter(|s| !s.is_empty())
                    .cloned()
                    .unwrap_or_else(|| "/".into()),
            ),
        );
        if let Some(host) = params.get("host").filter(|s| !s.is_empty()) {
            let mut hdrs = Mapping::new();
            hdrs.insert("Host".into(), Value::String(host.clone()));
            ws.insert("headers".into(), Value::Mapping(hdrs));
        }
        m.insert("ws-opts".into(), Value::Mapping(ws));
    } else if net == "grpc" {
        m.insert("network".into(), Value::String("grpc".into()));
        if let Some(svc) = params.get("servicename").filter(|s| !s.is_empty()) {
            let mut grpc = Mapping::new();
            grpc.insert("grpc-service-name".into(), Value::String(svc.clone()));
            m.insert("grpc-opts".into(), Value::Mapping(grpc));
        }
    }
    Some(m)
}

/// Parse a `trojan://` URI.
fn parse_trojan_uri(raw: &str, idx: usize) -> Option<Mapping> {
    let rest = raw.trim().strip_prefix("trojan://")?;
    let (before_hash, fragment) = match rest.split_once('#') {
        Some((a, b)) => (a, Some(b)),
        None => (rest, None),
    };
    let (main_part, query) = match before_hash.split_once('?') {
        Some((a, q)) => (a, q),
        None => (before_hash, ""),
    };
    let (password_raw, hostport) = main_part.rsplit_once('@')?;
    let password = percent_decode_str(password_raw).decode_utf8_lossy().to_string();
    let (server, port) = split_host_port(hostport)?;
    let params = parse_query_params(query);
    let name = fragment
        .map(|f| percent_decode_str(f).decode_utf8_lossy().trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("Trojan 节点 {}", idx + 1));

    let mut m = Mapping::new();
    m.insert("name".into(), Value::String(name));
    m.insert("type".into(), Value::String("trojan".into()));
    m.insert("server".into(), Value::String(server));
    m.insert("port".into(), Value::Number(port.into()));
    m.insert("password".into(), Value::String(password));
    m.insert("udp".into(), Value::Bool(true));

    if let Some(sni) = params.get("sni").or_else(|| params.get("peer")).filter(|s| !s.is_empty()) {
        m.insert("sni".into(), Value::String(sni.clone()));
    }
    if params
        .get("allowinsecure")
        .or_else(|| params.get("insecure"))
        .or_else(|| params.get("skip-cert-verify"))
        .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"))
    {
        m.insert("skip-cert-verify".into(), Value::Bool(true));
    }
    let net = params.get("type").map(|s| s.to_lowercase()).unwrap_or_default();
    if net == "ws" {
        m.insert("network".into(), Value::String("ws".into()));
        let mut ws = Mapping::new();
        ws.insert(
            "path".into(),
            Value::String(
                params
                    .get("path")
                    .filter(|s| !s.is_empty())
                    .cloned()
                    .unwrap_or_else(|| "/".into()),
            ),
        );
        if let Some(host) = params.get("host").filter(|s| !s.is_empty()) {
            let mut hdrs = Mapping::new();
            hdrs.insert("Host".into(), Value::String(host.clone()));
            ws.insert("headers".into(), Value::Mapping(hdrs));
        }
        m.insert("ws-opts".into(), Value::Mapping(ws));
    } else if net == "grpc" {
        m.insert("network".into(), Value::String("grpc".into()));
        if let Some(svc) = params.get("servicename").filter(|s| !s.is_empty()) {
            let mut grpc = Mapping::new();
            grpc.insert("grpc-service-name".into(), Value::String(svc.clone()));
            m.insert("grpc-opts".into(), Value::Mapping(grpc));
        }
    }
    Some(m)
}

/// Parse a `hysteria2://` or `hy2://` URI.
fn parse_hy2_uri(raw: &str, idx: usize) -> Option<Mapping> {
    let rest = raw
        .trim()
        .strip_prefix("hysteria2://")
        .or_else(|| raw.trim().strip_prefix("hy2://"))?;
    let (before_hash, fragment) = match rest.split_once('#') {
        Some((a, b)) => (a, Some(b)),
        None => (rest, None),
    };
    let (main_part, query) = match before_hash.split_once('?') {
        Some((a, q)) => (a, q),
        None => (before_hash, ""),
    };
    let (password_raw, hostport) = main_part.rsplit_once('@')?;
    let password = percent_decode_str(password_raw).decode_utf8_lossy().to_string();
    let (server, port) = split_host_port(hostport)?;
    let params = parse_query_params(query);
    let name = fragment
        .map(|f| percent_decode_str(f).decode_utf8_lossy().trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("Hysteria2 节点 {}", idx + 1));

    let mut m = Mapping::new();
    m.insert("name".into(), Value::String(name));
    m.insert("type".into(), Value::String("hysteria2".into()));
    m.insert("server".into(), Value::String(server));
    m.insert("port".into(), Value::Number(port.into()));
    m.insert("password".into(), Value::String(password));
    m.insert("udp".into(), Value::Bool(true));

    if let Some(sni) = params.get("sni").filter(|s| !s.is_empty()) {
        m.insert("sni".into(), Value::String(sni.clone()));
    }
    if let Some(obfs) = params.get("obfs").filter(|s| !s.is_empty() && *s != "none") {
        m.insert("obfs".into(), Value::String(obfs.clone()));
        if let Some(opw) = params.get("obfs-password").filter(|s| !s.is_empty()) {
            m.insert("obfs-password".into(), Value::String(opw.clone()));
        }
    }
    if params
        .get("insecure")
        .or_else(|| params.get("skip-cert-verify"))
        .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"))
    {
        m.insert("skip-cert-verify".into(), Value::Bool(true));
    }
    Some(m)
}

/// Parse a `socks5://` or `socks://` URI.
fn parse_socks5_uri(raw: &str, idx: usize) -> Option<Mapping> {
    let rest = raw
        .trim()
        .strip_prefix("socks5://")
        .or_else(|| raw.trim().strip_prefix("socks://"))?;
    let (before_hash, fragment) = match rest.split_once('#') {
        Some((a, b)) => (a, Some(b)),
        None => (rest, None),
    };
    let main_part = before_hash.split('?').next().unwrap_or(before_hash).trim_end_matches('/');
    let (auth_opt, hostport) = match main_part.rsplit_once('@') {
        Some((a, h)) => (Some(a), h),
        None => (None, main_part),
    };
    let (server, port) = split_host_port(hostport)?;
    let name = fragment
        .map(|f| percent_decode_str(f).decode_utf8_lossy().trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("SOCKS5 节点 {}", idx + 1));

    let mut m = Mapping::new();
    m.insert("name".into(), Value::String(name));
    m.insert("type".into(), Value::String("socks5".into()));
    m.insert("server".into(), Value::String(server));
    m.insert("port".into(), Value::Number(port.into()));
    m.insert("udp".into(), Value::Bool(true));
    if let Some(auth) = auth_opt {
        let decoded = if auth.contains(':') {
            percent_decode_str(auth).decode_utf8_lossy().to_string()
        } else {
            decode_b64_flexible(auth).unwrap_or_else(|| auth.to_string())
        };
        if let Some((u, p)) = decoded.split_once(':') {
            if !u.is_empty() {
                m.insert("username".into(), Value::String(u.to_string()));
            }
            if !p.is_empty() {
                m.insert("password".into(), Value::String(p.to_string()));
            }
        }
    }
    Some(m)
}

/// Extract all supported proxy node URIs (`ss://`, `vmess://`, `vless://`, `trojan://`,
/// `hysteria2://`, `hy2://`, `socks5://`, `socks://`) from arbitrary multi-line / delimited text.
pub fn extract_node_uris(text: &str) -> Vec<Mapping> {
    let mut out = Vec::new();
    for token in text.split(|c: char| c.is_whitespace() || c == '、' || c == ',') {
        let t = token.trim();
        if t.is_empty() {
            continue;
        }
        let parsed = if t.starts_with("ss://") {
            parse_ss_uri(t, out.len())
        } else if t.starts_with("vmess://") {
            parse_vmess_uri(t, out.len())
        } else if t.starts_with("vless://") {
            parse_vless_uri(t, out.len())
        } else if t.starts_with("trojan://") {
            parse_trojan_uri(t, out.len())
        } else if t.starts_with("hysteria2://") || t.starts_with("hy2://") {
            parse_hy2_uri(t, out.len())
        } else if t.starts_with("socks5://") || t.starts_with("socks://") {
            parse_socks5_uri(t, out.len())
        } else {
            None
        };
        if let Some(m) = parsed {
            out.push(m);
        }
    }
    out
}

fn has_direct_node_uri(text: &str) -> bool {
    ["ss://", "vmess://", "vless://", "trojan://", "hysteria2://", "hy2://", "socks5://", "socks://"]
        .iter()
        .any(|p| text.contains(p))
}

/// Ensure a Clash YAML document with `proxies` also has valid `proxy-groups` and `rules`.
fn normalize_clash_yaml(yaml_text: &str) -> Result<String> {
    let mut doc: Value = serde_yaml::from_str(yaml_text)
        .map_err(|e| anyhow!("YAML 格式错误: {e}"))?;
    let map = doc
        .as_mapping_mut()
        .ok_or_else(|| anyhow!("配置根节点必须是映射"))?;

    let has_groups = map
        .get("proxy-groups")
        .and_then(Value::as_sequence)
        .is_some_and(|s| !s.is_empty());
    let has_rules = map
        .get("rules")
        .and_then(Value::as_sequence)
        .is_some_and(|s| !s.is_empty());
    let has_providers = map
        .get("proxy-providers")
        .and_then(Value::as_mapping)
        .is_some_and(|m| !m.is_empty());

    if !has_groups && !has_providers {
        let proxies: Vec<Mapping> = map
            .get("proxies")
            .and_then(Value::as_sequence)
            .map(|seq| seq.iter().filter_map(|v| v.as_mapping().cloned()).collect())
            .unwrap_or_default();
        if !proxies.is_empty() {
            return build_yaml_from_proxies(proxies);
        }
    }

    if !has_rules {
        let primary = map
            .get("proxy-groups")
            .and_then(Value::as_sequence)
            .and_then(|s| s.first())
            .and_then(|g| g.get("name"))
            .and_then(Value::as_str)
            .unwrap_or("DIRECT")
            .to_string();
        map.insert(
            "rules".into(),
            Value::Sequence(vec![
                Value::String("IP-CIDR,192.168.0.0/16,DIRECT,no-resolve".into()),
                Value::String("IP-CIDR,10.0.0.0/8,DIRECT,no-resolve".into()),
                Value::String("IP-CIDR,172.16.0.0/12,DIRECT,no-resolve".into()),
                Value::String(format!("MATCH,{primary}")),
            ]),
        );
        return Ok(serde_yaml::to_string(&doc)?);
    }

    Ok(yaml_text.to_string())
}

fn extract_content_disposition_name(header: &str) -> Option<String> {
    for part in header.split(';') {
        let p = part.trim();
        if let Some(rest) = p.strip_prefix("filename*=") {
            let cleaned = rest.trim().trim_matches('"');
            let encoded = cleaned.split("''").nth(1).unwrap_or(cleaned);
            let decoded = percent_decode_str(encoded).decode_utf8_lossy().trim().to_string();
            let stripped = decoded
                .trim_end_matches(".yaml")
                .trim_end_matches(".yml")
                .trim();
            if !stripped.is_empty() {
                return Some(stripped.to_string());
            }
        } else if let Some(rest) = p.strip_prefix("filename=") {
            let cleaned = rest.trim().trim_matches('"');
            let decoded = percent_decode_str(cleaned).decode_utf8_lossy().trim().to_string();
            let stripped = decoded
                .trim_end_matches(".yaml")
                .trim_end_matches(".yml")
                .trim();
            if !stripped.is_empty() {
                return Some(stripped.to_string());
            }
        }
    }
    None
}

async fn fetch_subscription_text(
    fetch_url: &str,
    proxy_port: Option<u16>,
) -> Result<(String, String, Option<String>)> {
    let try_fetch = |via_proxy: Option<u16>| async move {
        let mut builder = reqwest::Client::builder()
            .user_agent("clash-verge/v2.0.0 mihomo/1.19")
            .timeout(std::time::Duration::from_secs(if via_proxy.is_some() { 14 } else { 18 }));
        if let Some(p) = via_proxy {
            if let Ok(proxy) = reqwest::Proxy::all(format!("http://127.0.0.1:{p}")) {
                builder = builder.proxy(proxy);
            }
        } else {
            builder = builder.no_proxy();
        }
        let client = builder.build()?;
        let resp = client.get(fetch_url).send().await?;
        if !resp.status().is_success() {
            return Err(anyhow!("下载订阅失败: HTTP {}", resp.status()));
        }
        let userinfo = resp
            .headers()
            .get("subscription-userinfo")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        let cd_name = resp
            .headers()
            .get("content-disposition")
            .and_then(|v| v.to_str().ok())
            .and_then(extract_content_disposition_name);
        let body = resp.text().await?;
        Ok((body, userinfo, cd_name))
    };

    if let Some(p) = proxy_port {
        match try_fetch(Some(p)).await {
            Ok(ok) => return Ok(ok),
            Err(proxy_err) => match try_fetch(None).await {
                Ok(ok) => return Ok(ok),
                Err(_) => return Err(proxy_err),
            },
        }
    }
    try_fetch(None).await
}

/// Convert raw subscription body (Clash YAML, Outline JSON, Base64 URI list, or plaintext URI list) into Clash YAML.
pub fn parse_subscription_body(body: &str, fallback_name: Option<&str>) -> Result<String> {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return Err(anyhow!("订阅返回内容为空"));
    }

    // 1. Outline JSON (`{server, server_port, password, method}`)
    if let Ok(json_val) = serde_json::from_str::<serde_json::Value>(trimmed) {
        if let (Some(server), Some(port), Some(pass), Some(method)) = (
            json_val.get("server").and_then(|v| v.as_str()),
            json_val.get("server_port").and_then(|v| v.as_u64()),
            json_val.get("password").and_then(|v| v.as_str()),
            json_val.get("method").and_then(|v| v.as_str()),
        ) {
            let mut m = Mapping::new();
            m.insert(
                "name".into(),
                Value::String(fallback_name.unwrap_or("Outline 节点").into()),
            );
            m.insert("type".into(), Value::String("ss".into()));
            m.insert("server".into(), Value::String(server.into()));
            m.insert("port".into(), Value::Number((port as u16).into()));
            m.insert("cipher".into(), Value::String(method.into()));
            m.insert("password".into(), Value::String(pass.into()));
            m.insert("udp".into(), Value::Bool(true));
            return build_yaml_from_proxies(vec![m]);
        }
        return Err(anyhow!("无法识别的 JSON 订阅格式"));
    }

    // 2. Clash YAML (with `proxies`, `proxy-groups`, or `proxy-providers`)
    if let Ok(parsed) = serde_yaml::from_str::<Value>(trimmed) {
        if parsed.is_mapping()
            && (parsed.get("proxies").is_some()
                || parsed.get("proxy-groups").is_some()
                || parsed.get("proxy-providers").is_some())
        {
            return normalize_clash_yaml(trimmed);
        }
    }

    // 3. Plaintext node URI list
    let direct_proxies = extract_node_uris(trimmed);
    if !direct_proxies.is_empty() {
        return build_yaml_from_proxies(direct_proxies);
    }

    // 4. Base64-encoded node URI list (standard V2Ray / Clash / SS / Trojan / VLESS / Hy2 subscription)
    if let Some(decoded) = decode_b64_flexible(trimmed) {
        let proxies = extract_node_uris(&decoded);
        if !proxies.is_empty() {
            return build_yaml_from_proxies(proxies);
        }
        if let Ok(parsed) = serde_yaml::from_str::<Value>(&decoded) {
            if parsed.is_mapping()
                && (parsed.get("proxies").is_some()
                    || parsed.get("proxy-groups").is_some()
                    || parsed.get("proxy-providers").is_some())
            {
                return normalize_clash_yaml(&decoded);
            }
        }
    }

    Err(anyhow!(
        "订阅内容不是有效的 Clash YAML 或节点链接（支持 ss/vmess/vless/trojan/hy2/socks5 及 Base64 订阅）"
    ))
}

/// Build a full, ready-to-use mihomo YAML document from a list of parsed proxy mappings.
fn build_yaml_from_proxies(mut proxies: Vec<Mapping>) -> Result<String> {
    if proxies.is_empty() {
        return Err(anyhow!("未解析到有效节点"));
    }
    // Deduplicate proxy names cleanly
    let mut seen = std::collections::HashSet::new();
    let mut names: Vec<String> = Vec::with_capacity(proxies.len());
    for p in proxies.iter_mut() {
        let base_name = p
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("节点")
            .to_string();
        let mut final_name = base_name.clone();
        let mut n = 2;
        while !seen.insert(final_name.clone()) {
            final_name = format!("{} {}", base_name, n);
            n += 1;
        }
        p.insert("name".into(), Value::String(final_name.clone()));
        names.push(final_name);
    }

    let name_vals: Vec<Value> = names.iter().cloned().map(Value::String).collect();

    let mut root = Mapping::new();
    root.insert("mixed-port".into(), Value::Number(7890.into()));
    root.insert("allow-lan".into(), Value::Bool(false));
    root.insert("mode".into(), Value::String("rule".into()));
    root.insert("log-level".into(), Value::String("info".into()));
    root.insert(
        "proxies".into(),
        Value::Sequence(proxies.into_iter().map(Value::Mapping).collect()),
    );

    let mut g_select = Mapping::new();
    g_select.insert("name".into(), Value::String("🚀 节点选择".into()));
    g_select.insert("type".into(), Value::String("select".into()));
    let mut sel_list = vec![
        Value::String("♻️ 自动选择".into()),
        Value::String("🔯 故障转移".into()),
    ];
    sel_list.extend(name_vals.clone());
    g_select.insert("proxies".into(), Value::Sequence(sel_list));

    let mut g_auto = Mapping::new();
    g_auto.insert("name".into(), Value::String("♻️ 自动选择".into()));
    g_auto.insert("type".into(), Value::String("url-test".into()));
    g_auto.insert("url".into(), Value::String("https://www.gstatic.com/generate_204".into()));
    g_auto.insert("interval".into(), Value::Number(300.into()));
    g_auto.insert("proxies".into(), Value::Sequence(name_vals.clone()));

    let mut g_fallback = Mapping::new();
    g_fallback.insert("name".into(), Value::String("🔯 故障转移".into()));
    g_fallback.insert("type".into(), Value::String("fallback".into()));
    g_fallback.insert("url".into(), Value::String("https://www.gstatic.com/generate_204".into()));
    g_fallback.insert("interval".into(), Value::Number(300.into()));
    g_fallback.insert("proxies".into(), Value::Sequence(name_vals.clone()));

    let mut g_ai = Mapping::new();
    g_ai.insert("name".into(), Value::String("🤖 AI 服务".into()));
    g_ai.insert("type".into(), Value::String("select".into()));
    let mut ai_list = vec![Value::String("🚀 节点选择".into())];
    ai_list.extend(name_vals);
    g_ai.insert("proxies".into(), Value::Sequence(ai_list));

    root.insert(
        "proxy-groups".into(),
        Value::Sequence(vec![
            Value::Mapping(g_select),
            Value::Mapping(g_auto),
            Value::Mapping(g_fallback),
            Value::Mapping(g_ai),
        ]),
    );

    let rules = vec![
        "DOMAIN-SUFFIX,google.com,🚀 节点选择",
        "DOMAIN-SUFFIX,youtube.com,🚀 节点选择",
        "DOMAIN-SUFFIX,github.com,🚀 节点选择",
        "DOMAIN-SUFFIX,netflix.com,🚀 节点选择",
        "IP-CIDR,192.168.0.0/16,DIRECT,no-resolve",
        "IP-CIDR,10.0.0.0/8,DIRECT,no-resolve",
        "IP-CIDR,172.16.0.0/12,DIRECT,no-resolve",
        "MATCH,🚀 节点选择",
    ]
    .into_iter()
    .map(|r| Value::String(r.into()))
    .collect();
    root.insert("rules".into(), Value::Sequence(rules));

    Ok(serde_yaml::to_string(&Value::Mapping(root))?)
}

/// Parse user-pasted node link(s) (single/multi-line `ss://`, `vmess://`, `vless://`, `trojan://`,
/// `hy2://`, `hysteria2://`, `socks5://`, or `ssconf://` dynamic key) into Clash proxy mappings.
pub async fn parse_node_links_input(
    input: &str,
    proxy_port: Option<u16>,
) -> Result<Vec<Mapping>> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(anyhow!("请输入至少一条节点链接"));
    }

    if let Some(rest) = trimmed.strip_prefix("ssconf://") {
        let (url_part, frag) = match rest.split_once('#') {
            Some((u, f)) => (u, Some(percent_decode_str(f).decode_utf8_lossy().trim().to_string())),
            None => (rest, None),
        };
        let fetch_url = format!("https://{}", url_part);
        let (body, _, _) = fetch_subscription_text(&fetch_url, proxy_port).await?;
        let yaml = parse_subscription_body(&body, frag.as_deref())?;
        let doc: Value = serde_yaml::from_str(&yaml)?;
        let list: Vec<Mapping> = doc
            .get("proxies")
            .and_then(Value::as_sequence)
            .map(|s| s.iter().filter_map(|v| v.as_mapping().cloned()).collect())
            .unwrap_or_default();
        if list.is_empty() {
            return Err(anyhow!("ssconf:// 链接未返回有效节点"));
        }
        return Ok(list);
    }

    let mut proxies = extract_node_uris(trimmed);
    if proxies.is_empty() {
        if let Some(decoded) = decode_b64_flexible(trimmed) {
            proxies = extract_node_uris(&decoded);
        }
    }
    if proxies.is_empty() {
        return Err(anyhow!(
            "未能解析有效节点链接（支持 ss://、vmess://、vless://、trojan://、hy2://、socks5://、ssconf://）"
        ));
    }
    Ok(proxies)
}

/// List all proxy nodes inside a profile YAML file for visual management.
pub fn list_nodes_in_yaml(yaml_text: &str) -> Result<Vec<ProfileNodeSummary>> {
    let doc: Value = serde_yaml::from_str(yaml_text)
        .map_err(|e| anyhow!("解析配置 YAML 失败: {e}"))?;
    let mut out = Vec::new();
    if let Some(seq) = doc.get("proxies").and_then(Value::as_sequence) {
        for item in seq {
            let Some(name) = item.get("name").and_then(Value::as_str) else {
                continue;
            };
            let protocol = item
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_uppercase();
            let server = item
                .get("server")
                .and_then(Value::as_str)
                .unwrap_or("-")
                .to_string();
            let port = item
                .get("port")
                .and_then(Value::as_u64)
                .unwrap_or(0) as u16;
            out.push(ProfileNodeSummary {
                name: name.to_string(),
                protocol: if protocol == "SS" { "Shadowsocks".into() } else { protocol },
                server,
                port,
            });
        }
    }
    Ok(out)
}

/// Append one or more parsed proxy mappings into an existing profile YAML, deduplicating names
/// and adding them into existing proxy groups so they are immediately selectable.
pub fn append_nodes_to_yaml(
    yaml_text: &str,
    new_proxies: Vec<Mapping>,
) -> Result<(String, Vec<String>, usize)> {
    if new_proxies.is_empty() {
        return Err(anyhow!("未解析到可添加的节点"));
    }
    let mut doc: Value = serde_yaml::from_str(yaml_text)
        .map_err(|e| anyhow!("当前配置 YAML 解析失败: {e}"))?;
    let map = doc
        .as_mapping_mut()
        .ok_or_else(|| anyhow!("配置根节点必须是映射"))?;

    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    if let Some(seq) = map.get("proxies").and_then(Value::as_sequence) {
        for p in seq {
            if let Some(n) = p.get("name").and_then(Value::as_str) {
                seen.insert(n.to_string());
            }
        }
    }
    if let Some(seq) = map.get("proxy-groups").and_then(Value::as_sequence) {
        for g in seq {
            if let Some(n) = g.get("name").and_then(Value::as_str) {
                seen.insert(n.to_string());
            }
        }
    }

    let mut added_names: Vec<String> = Vec::with_capacity(new_proxies.len());
    let mut deduped: Vec<Value> = Vec::with_capacity(new_proxies.len());
    for mut p in new_proxies {
        let base_name = p
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("节点")
            .trim()
            .to_string();
        let base_name = if base_name.is_empty() {
            "节点".to_string()
        } else {
            base_name
        };
        let mut final_name = base_name.clone();
        let mut n = 2;
        while !seen.insert(final_name.clone()) {
            final_name = format!("{} {}", base_name, n);
            n += 1;
        }
        p.insert("name".into(), Value::String(final_name.clone()));
        added_names.push(final_name);
        deduped.push(Value::Mapping(p));
    }

    let proxies_seq = map
        .entry(Value::String("proxies".into()))
        .or_insert_with(|| Value::Sequence(Vec::new()))
        .as_sequence_mut()
        .ok_or_else(|| anyhow!("proxies 字段必须是列表"))?;
    proxies_seq.extend(deduped);
    let total_nodes = proxies_seq.len();

    // Ensure proxy-groups exist and include the newly added nodes
    let groups_empty = map
        .get("proxy-groups")
        .and_then(Value::as_sequence)
        .map(|s| s.is_empty())
        .unwrap_or(true);
    if groups_empty {
        let all_names: Vec<Value> = map
            .get("proxies")
            .and_then(Value::as_sequence)
            .into_iter()
            .flatten()
            .filter_map(|p| p.get("name").and_then(Value::as_str))
            .map(|n| Value::String(n.to_string()))
            .collect();
        let mut g_sel = Mapping::new();
        g_sel.insert("name".into(), Value::String("🚀 节点选择".into()));
        g_sel.insert("type".into(), Value::String("select".into()));
        g_sel.insert("proxies".into(), Value::Sequence(all_names));
        map.insert(
            "proxy-groups".into(),
            Value::Sequence(vec![Value::Mapping(g_sel)]),
        );
    } else if let Some(groups_seq) = map
        .get_mut(&Value::String("proxy-groups".into()))
        .and_then(Value::as_sequence_mut)
    {
        let group_count = groups_seq.len();
        for (gi, g) in groups_seq.iter_mut().enumerate() {
            let gname = g
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let Some(arr) = g
                .get_mut(&Value::String("proxies".into()))
                .and_then(Value::as_sequence_mut)
            else {
                continue;
            };
            // Skip pure REJECT / ad-block groups unless it's the only group
            let only_builtin = arr.iter().all(|v| {
                v.as_str()
                    .is_some_and(|s| matches!(s.to_ascii_uppercase().as_str(), "DIRECT" | "REJECT"))
            });
            if only_builtin && group_count > 1 && gi > 0 && !gname.contains("选择") {
                continue;
            }
            for name in &added_names {
                let v = Value::String(name.clone());
                if !arr.contains(&v) {
                    if only_builtin && gi == 0 {
                        // Put real node ahead of DIRECT in starter profile
                        arr.insert(0, v);
                    } else {
                        arr.push(v);
                    }
                }
            }
        }
    }

    Ok((serde_yaml::to_string(&doc)?, added_names, total_nodes))
}

/// Remove a single named proxy node from a profile YAML (both `proxies` and every `proxy-groups`).
pub fn remove_node_from_yaml(yaml_text: &str, node_name: &str) -> Result<(String, usize)> {
    let mut doc: Value = serde_yaml::from_str(yaml_text)
        .map_err(|e| anyhow!("当前配置 YAML 解析失败: {e}"))?;
    let map = doc
        .as_mapping_mut()
        .ok_or_else(|| anyhow!("配置根节点必须是映射"))?;

    let mut removed = false;
    let total_nodes = if let Some(seq) = map
        .get_mut(&Value::String("proxies".into()))
        .and_then(Value::as_sequence_mut)
    {
        let before = seq.len();
        seq.retain(|item| item.get("name").and_then(Value::as_str) != Some(node_name));
        removed = seq.len() < before;
        seq.len()
    } else {
        0
    };

    if !removed {
        return Err(anyhow!("未找到节点「{}」", node_name));
    }

    if let Some(groups_seq) = map
        .get_mut(&Value::String("proxy-groups".into()))
        .and_then(Value::as_sequence_mut)
    {
        for g in groups_seq.iter_mut() {
            if let Some(arr) = g
                .get_mut(&Value::String("proxies".into()))
                .and_then(Value::as_sequence_mut)
            {
                arr.retain(|v| v.as_str() != Some(node_name));
                if arr.is_empty() {
                    arr.push(Value::String("DIRECT".into()));
                }
            }
        }
    }

    Ok((serde_yaml::to_string(&doc)?, total_nodes))
}

pub async fn import_remote_subscription(
    app_dir: &Path,
    input: &str,
    name: Option<String>,
    proxy_port: Option<u16>,
) -> Result<ProfileItem> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(anyhow!("请输入订阅链接、节点链接或配置文件路径"));
    }

    // 0. Local YAML file path (~/x.yaml, /abs/x.yaml, file:///abs/x.yaml)
    if (trimmed.starts_with('/') || trimmed.starts_with("~/") || trimmed.starts_with("file://"))
        && !trimmed.contains('\n')
    {
        let raw_path = trimmed.strip_prefix("file://").unwrap_or(trimmed);
        let path = if let Some(rest) = raw_path.strip_prefix("~/") {
            dirs::home_dir().ok_or_else(|| anyhow!("找不到用户目录"))?.join(rest)
        } else {
            PathBuf::from(raw_path)
        };
        let content = fs::read_to_string(&path)
            .map_err(|e| anyhow!("读取本地配置失败 {}: {e}", path.display()))?;
        let final_yaml = normalize_clash_yaml(&content)?;
        let nodes_count = count_proxies(&final_yaml);
        let id = Uuid::new_v4().to_string();
        let file_path = app_dir.join("profiles").join(format!("{}.yaml", id));
        write_atomic(&file_path, &final_yaml)?;
        return Ok(ProfileItem {
            id,
            name: name.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| {
                path.file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| "本地配置".into())
            }),
            url: path.to_string_lossy().to_string(),
            file_path: file_path.to_string_lossy().to_string(),
            local: true,
            used_gb: 0.0,
            total_gb: 0.0,
            expire: String::new(),
            updated_at: Local::now().format("%Y-%m-%d %H:%M").to_string(),
            nodes_count,
            active: false,
            update_interval_hours: 0,
        });
    }

    // 1. Direct node URI(s): `ss://`, `vmess://`, `vless://`, `trojan://`, `hysteria2://`, `hy2://`, `socks5://`
    if has_direct_node_uri(trimmed)
        && !trimmed.starts_with("http://")
        && !trimmed.starts_with("https://")
        && !trimmed.starts_with("ssconf://")
    {
        let proxies = extract_node_uris(trimmed);
        if proxies.is_empty() {
            return Err(anyhow!(
                "未能解析节点链接，请检查格式（支持 ss://、vmess://、vless://、trojan://、hy2://、socks5://）"
            ));
        }
        let nodes_count = proxies.len();
        let first_name = proxies
            .first()
            .and_then(|p| p.get("name"))
            .and_then(Value::as_str)
            .map(|s| s.to_string());
        let yaml = build_yaml_from_proxies(proxies)?;
        let id = Uuid::new_v4().to_string();
        let file_path = app_dir.join("profiles").join(format!("{}.yaml", id));
        write_atomic(&file_path, &yaml)?;

        return Ok(ProfileItem {
            id,
            name: name.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| {
                if nodes_count == 1 {
                    first_name.unwrap_or_else(|| "独立节点".into())
                } else {
                    format!("导入节点 ({})", nodes_count)
                }
            }),
            url: format!("节点链接 ({} 个节点)", nodes_count),
            file_path: file_path.to_string_lossy().to_string(),
            local: true,
            used_gb: 0.0,
            total_gb: 0.0,
            expire: "-".into(),
            updated_at: Local::now().format("%Y-%m-%d %H:%M").to_string(),
            nodes_count,
            active: false,
            update_interval_hours: 0,
        });
    }

    // 2. Pasted raw Clash YAML directly in input box
    if !trimmed.starts_with("http://")
        && !trimmed.starts_with("https://")
        && !trimmed.starts_with("ssconf://")
    {
        let final_yaml = parse_subscription_body(trimmed, name.as_deref())?;
        let nodes_count = count_proxies(&final_yaml);
        let id = Uuid::new_v4().to_string();
        let file_path = app_dir.join("profiles").join(format!("{}.yaml", id));
        write_atomic(&file_path, &final_yaml)?;
        return Ok(ProfileItem {
            id,
            name: name
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| format!("粘贴配置 ({})", nodes_count)),
            url: format!("本地导入 ({} 个节点)", nodes_count),
            file_path: file_path.to_string_lossy().to_string(),
            local: true,
            used_gb: 0.0,
            total_gb: 0.0,
            expire: "-".into(),
            updated_at: Local::now().format("%Y-%m-%d %H:%M").to_string(),
            nodes_count,
            active: false,
            update_interval_hours: 0,
        });
    }

    // 3. Remote subscription URL (`http://`, `https://`, or Outline dynamic `ssconf://`)
    let (fetch_url, frag_name) = if let Some(rest) = trimmed.strip_prefix("ssconf://") {
        let (u, f) = match rest.split_once('#') {
            Some((u, f)) => (
                u,
                Some(percent_decode_str(f).decode_utf8_lossy().trim().to_string()),
            ),
            None => (rest, None),
        };
        (format!("https://{}", u), f)
    } else {
        (trimmed.to_string(), None)
    };

    let (body, userinfo, cd_name) = fetch_subscription_text(&fetch_url, proxy_port).await?;
    let fallback_node_name = name
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .or(frag_name.as_deref())
        .or(cd_name.as_deref());
    let final_yaml = parse_subscription_body(&body, fallback_node_name)?;

    let id = Uuid::new_v4().to_string();
    let file_path = app_dir.join("profiles").join(format!("{}.yaml", id));
    write_atomic(&file_path, &final_yaml)?;

    let (used_gb, total_gb, expire) = parse_userinfo(&userinfo);
    let nodes_count = count_proxies(&final_yaml);
    let display_name = name
        .filter(|s| !s.trim().is_empty())
        .or(frag_name.filter(|s| !s.trim().is_empty()))
        .or(cd_name)
        .unwrap_or_else(|| {
            fetch_url.split('/').nth(2).unwrap_or("新订阅").to_string()
        });

    Ok(ProfileItem {
        id,
        name: display_name,
        url: trimmed.to_string(),
        file_path: file_path.to_string_lossy().to_string(),
        local: false,
        used_gb,
        total_gb,
        expire,
        updated_at: Local::now().format("%Y-%m-%d %H:%M").to_string(),
        nodes_count,
        active: false,
        update_interval_hours: 0,
    })
}


fn add_overrides(map: &mut Mapping, app_dir: &Path, overrides: &[OverrideItem]) -> Result<()> {
    let enabled = |id: &str| overrides.iter().any(|o| o.id == id && o.enabled);
    let mut front = Vec::new();
    if enabled("ov-merge") {
        let path = app_dir.join("merge.yaml");
        if path.try_exists()? {
            let patch: Mapping = serde_yaml::from_str(&fs::read_to_string(path)?)
                .map_err(|e| anyhow!("merge.yaml 格式错误: {e}"))?;
            for (key, value) in patch {
                match key.as_str() {
                    Some("rules" | "prepend-rules") => {
                        let rules = value.as_sequence().ok_or_else(|| anyhow!("merge.yaml 的 rules 应为列表"))?;
                        for rule in rules {
                            if rule.as_str().is_none() { return Err(anyhow!("覆写规则必须是字符串")); }
                            front.push(rule.clone());
                        }
                    }
                    Some("rule-providers" | "proxy-providers" | "hosts") => {
                        let dst = map.entry(key).or_insert_with(|| Value::Mapping(Mapping::new()));
                        let dst = dst.as_mapping_mut().ok_or_else(|| anyhow!("配置字段应为映射"))?;
                        for (k,v) in value.as_mapping().ok_or_else(|| anyhow!("覆写字段应为映射"))? {
                            dst.insert(k.clone(),v.clone());
                        }
                    }
                    _ => return Err(anyhow!("merge.yaml 不支持字段 {:?}", key)),
                }
            }
        }
    }
    if enabled("ov-ai") {
        let groups = map.get("proxy-groups").and_then(Value::as_sequence);
        let names: Vec<_> = groups.into_iter().flatten().filter_map(|g| g.get("name")?.as_str()).collect();
        let target = names.iter().copied().find(|n| *n == "🤖 AI 服务")
            .or_else(|| names.iter().copied().find(|n| matches!(n.to_ascii_lowercase().as_str(),"ai"|"openai"|"chatgpt"|"ai 服务")))
            .or_else(|| groups?.iter().find(|g|g.get("type").and_then(Value::as_str)==Some("select"))?.get("name")?.as_str());
        if let Some(target) = target {
            for domain in ["openai.com","chatgpt.com","oaistatic.com","oaiusercontent.com","anthropic.com","claude.ai","claude.com","gemini.google.com","generativelanguage.googleapis.com"] {
                let prefix = format!("DOMAIN-SUFFIX,{domain},");
                if !map.get("rules").and_then(Value::as_sequence).into_iter().flatten().any(|r| r.as_str().is_some_and(|r|r.starts_with(&prefix))) {
                    front.push(Value::String(format!("{prefix}{target}")));
                }
            }
        }
    }
    if !front.is_empty() {
        let rules = map.entry("rules".into()).or_insert_with(|| Value::Sequence(vec![]));
        let existing = rules.as_sequence_mut().ok_or_else(||anyhow!("rules 应为列表"))?;
        front.append(existing);
        *existing = front;
    }
    Ok(())
}

pub const SCRIPT_TEMPLATE: &str = "// WeClash JS 脚本覆写，兼容 Clash Verge 格式\n// 修改 config 后返回；不返回则使用修改后的 config\nfunction main(config, profileName) {\n  // 例：给所有策略组开启 url-test 自动测速\n  // for (const g of config['proxy-groups'] || []) {\n  //   if (g.type === 'select') { g.type = 'url-test'; g.url = 'http://www.gstatic.com/generate_204'; g.interval = 300; }\n  // }\n  return config;\n}\n";

/// Run a Verge-style `main(config, profileName)` script in the Boa JS engine.
/// No filesystem/network access is exposed to the script.
pub fn run_script_override(script: &str, config_json: &str, profile_name: &str) -> Result<String> {
    let wrapper = format!(
        "{script}\n;(() => {{ const __config = JSON.parse({}); const __result = main(__config, {}); return JSON.stringify(__result === undefined ? __config : __result); }})()",
        serde_json::to_string(config_json)?,
        serde_json::to_string(profile_name)?,
    );
    let mut context = boa_engine::Context::default();
    let value = context
        .eval(boa_engine::Source::from_bytes(&wrapper))
        .map_err(|e| anyhow!("script.js 执行错误: {e}"))?;
    let text = value
        .to_string(&mut context)
        .map_err(|e| anyhow!("script.js 返回值错误: {e}"))?;
    Ok(text.to_std_string_escaped())
}

fn apply_script_override(map: &mut Mapping, app_dir: &Path, overrides: &[OverrideItem], profile_name: &str) -> Result<()> {
    if !overrides.iter().any(|o| o.id == "ov-script" && o.enabled) {
        return Ok(());
    }
    let path = app_dir.join("script.js");
    if !path.try_exists()? {
        return Ok(());
    }
    let script = fs::read_to_string(&path)?;
    let config_json = serde_json::to_string(&Value::Mapping(map.clone()))?;
    let out = run_script_override(&script, &config_json, profile_name)?;
    let parsed: Value = serde_yaml::from_str(&out)
        .map_err(|e| anyhow!("script.js 返回的配置不是有效对象: {e}"))?;
    *map = parsed
        .as_mapping()
        .ok_or_else(|| anyhow!("script.js 必须返回配置对象"))?
        .clone();
    Ok(())
}

pub fn render_runtime(app_dir: &Path, settings: &AppSettings, profiles: &[ProfileItem],
    overrides: &[OverrideItem]) -> Result<Value> {
    let active = profiles.iter().find(|p| p.active).ok_or_else(||anyhow!("没有选中的配置"))?;
    let active_yaml = fs::read_to_string(&active.file_path)?;
    let mut doc: Value = serde_yaml::from_str(&active_yaml)?;
    let map = doc.as_mapping_mut().ok_or_else(||anyhow!("配置根节点必须是映射"))?;
    add_overrides(map, app_dir, overrides)?;
    // Script override runs before forced fields below, so it cannot
    // override ports, controller secret, or TUN safety settings.
    apply_script_override(map, app_dir, overrides, &active.name)?;
    for key in ["external-controller-tls","external-controller-unix","external-controller-pipe","external-ui","external-ui-url"] {
        map.remove(key);
    }
    let put = |m: &mut Mapping, k: &str, v: Value| {
        m.insert(Value::String(k.into()), v);
    };

    put(map, "mixed-port", Value::Number(settings.mixed_port.into()));
    // Clash Verge compatibility: if port 7897 is free and different from mixed_port,
    // also bind a mixed listener on 7897 so apps/IDEs configured for Clash Verge work seamlessly.
    if settings.mixed_port != 7897
        && (std::net::TcpListener::bind("127.0.0.1:7897").is_ok() || crate::core::CoreManager::owns_compat_port(app_dir))
    {
        let mut l = Mapping::new();
        l.insert("name".into(), Value::String("clash-verge-compat".into()));
        l.insert("type".into(), Value::String("mixed".into()));
        l.insert("port".into(), Value::Number(7897u16.into()));
        l.insert("listen".into(), Value::String("127.0.0.1".into()));
        let listeners = map.entry("listeners".into()).or_insert_with(||Value::Sequence(vec![]));
        let listeners = listeners.as_sequence_mut().ok_or_else(|| anyhow!("listeners 应为列表"))?;
        if !listeners.iter().any(|x| x.get("port").and_then(Value::as_u64)==Some(7897) || x.get("name").and_then(Value::as_str)==Some("clash-verge-compat")) {
            listeners.push(Value::Mapping(l));
        }
    }
    put(map, "allow-lan", Value::Bool(settings.allow_lan));
    let no_ipv6 = overrides.iter().any(|o| o.id == "ov-no-ipv6" && o.enabled);
    put(map, "ipv6", Value::Bool(settings.ipv6 && !no_ipv6));
    put(map, "mode", Value::String(settings.mode.clone()));
    put(map, "log-level", Value::String("info".into()));
    put(map, "find-process-mode", Value::String("always".into()));
    put(map, "unified-delay", Value::Bool(true));
    put(map, "tcp-concurrent", Value::Bool(true));
    put(map, "keep-alive-interval", Value::Number(15.into()));

    // Persist mihomo selected proxies across restarts
    let mut profile_map = Mapping::new();
    profile_map.insert("store-selected".into(), Value::Bool(true));
    put(map, "profile", Value::Mapping(profile_map));

    put(
        map,
        "external-controller",
        Value::String(format!("127.0.0.1:{}", settings.controller_port)),
    );
    put(
        map,
        "secret",
        Value::String(settings.controller_secret.clone()),
    );
    let mut cors_map = Mapping::new();
    cors_map.insert("allow-private-network".into(), Value::Bool(false));
    cors_map.insert(
        "allow-origins".into(),
        Value::Sequence(["tauri://localhost","http://tauri.localhost","https://tauri.localhost","http://localhost:1420"].iter().filter(|s|cfg!(debug_assertions) || !s.ends_with(":1420")).map(|s|Value::String(s.to_string())).collect()),
    );
    put(map, "external-controller-cors", Value::Mapping(cors_map));

    // Collect valid proxy/group targets defined in the active profile so global settings
    // (chained proxies, per-browser routes) gracefully fall back when switching profiles
    // instead of failing `mihomo -t` with "proxy [...] not found".
    let primary_group: Option<String> = map
        .get(&Value::String("proxy-groups".into()))
        .and_then(|v| v.as_sequence())
        .and_then(|seq| {
            seq.iter()
                .find(|g| {
                    g.get("type")
                        .and_then(|t| t.as_str())
                        .is_some_and(|t| t.eq_ignore_ascii_case("select"))
                })
                .or_else(|| seq.first())
        })
        .and_then(|g| g.get("name").and_then(|n| n.as_str()))
        .map(|s| s.to_string());

    let preferred_dialer_group: Option<String> = map
        .get(&Value::String("proxy-groups".into()))
        .and_then(|v| v.as_sequence())
        .and_then(|seq| {
            seq.iter()
                .find(|g| {
                    g.get("type")
                        .and_then(|t| t.as_str())
                        .is_some_and(|t| {
                            t.eq_ignore_ascii_case("url-test") || t.eq_ignore_ascii_case("fallback")
                        })
                })
                .and_then(|g| g.get("name").and_then(|n| n.as_str()))
                .map(|s| s.to_string())
        })
        .or_else(|| primary_group.clone());

    let mut valid_targets: std::collections::HashSet<String> =
        ["DIRECT", "REJECT", "PASS"].into_iter().map(String::from).collect();
    let has_real_proxies = map
        .get(&Value::String("proxies".into()))
        .and_then(|v| v.as_sequence())
        .map(|seq| {
            for item in seq {
                if let Some(n) = item.get("name").and_then(|v| v.as_str()) {
                    valid_targets.insert(n.to_string());
                }
            }
            !seq.is_empty()
        })
        .unwrap_or(false);
    if let Some(seq) = map
        .get(&Value::String("proxy-groups".into()))
        .and_then(|v| v.as_sequence())
    {
        for g in seq {
            if let Some(n) = g.get("name").and_then(|v| v.as_str()) {
                valid_targets.insert(n.to_string());
            }
        }
    }

    // Inject enabled Chained Proxies (static IP / relay nodes using mihomo `dialer-proxy`)
    let enabled_chains: Vec<_> = settings
        .chained_proxies
        .iter()
        .filter(|c| c.enabled && !c.server.trim().is_empty())
        .collect();
    if !enabled_chains.is_empty() {
        let proxies_key = Value::String("proxies".into());
        let proxies_seq = map
            .entry(proxies_key)
            .or_insert_with(|| Value::Sequence(Vec::new()));
        if let Some(seq) = proxies_seq.as_sequence_mut() {
            for c in &enabled_chains {
                seq.retain(|item| item.get("name").and_then(|v| v.as_str()) != Some(c.name.as_str()));
                let mut pm = Mapping::new();
                pm.insert("name".into(), Value::String(c.name.clone()));
                pm.insert("type".into(), Value::String(c.protocol.to_lowercase()));
                pm.insert("server".into(), Value::String(c.server.clone()));
                pm.insert("port".into(), Value::Number(c.port.into()));
                if !c.username.is_empty() {
                    pm.insert("username".into(), Value::String(c.username.clone()));
                }
                if !c.password.is_empty() {
                    pm.insert("password".into(), Value::String(c.password.clone()));
                }
                let raw_dialer = c.dialer_proxy.trim();
                if !raw_dialer.is_empty() && !raw_dialer.eq_ignore_ascii_case("DIRECT") {
                    if valid_targets.contains(raw_dialer) && raw_dialer != c.name {
                        pm.insert("dialer-proxy".into(), Value::String(raw_dialer.to_string()));
                    } else if has_real_proxies {
                        if let Some(ref fb) = preferred_dialer_group {
                            if fb != &c.name && !fb.eq_ignore_ascii_case("DIRECT") {
                                pm.insert("dialer-proxy".into(), Value::String(fb.clone()));
                            }
                        }
                    }
                }
                seq.push(Value::Mapping(pm));
                valid_targets.insert(c.name.clone());
            }
        }
        // Also append chained proxy names to Select-type proxy groups so users can pick them directly
        if let Some(groups_seq) = map
            .get_mut(&Value::String("proxy-groups".into()))
            .and_then(|v| v.as_sequence_mut())
        {
            for g in groups_seq.iter_mut() {
                let is_select = g
                    .get("type")
                    .and_then(|v| v.as_str())
                    .map(|t| t.eq_ignore_ascii_case("select"))
                    .unwrap_or(false);
                if !is_select {
                    continue;
                }
                if let Some(arr) = g
                    .get_mut(&Value::String("proxies".into()))
                    .and_then(|v| v.as_sequence_mut())
                {
                    for c in &enabled_chains {
                        let v = Value::String(c.name.clone());
                        if !arr.contains(&v) {
                            arr.push(v);
                        }
                    }
                }
            }
        }
    }

    // Filter out user-disabled proxies from EVERY proxy group (including URLTest / Fallback / Select)
    // so auto-select can NEVER pick a disabled node even if it has the lowest latency.
    if !settings.disabled_proxies.is_empty() {
        if let Some(groups_seq) = map
            .get_mut(&Value::String("proxy-groups".into()))
            .and_then(|v| v.as_sequence_mut())
        {
            for g in groups_seq.iter_mut() {
                if let Some(arr) = g
                    .get_mut(&Value::String("proxies".into()))
                    .and_then(|v| v.as_sequence_mut())
                {
                    arr.retain(|v| {
                        v.as_str()
                            .map(|name| !settings.disabled_proxies.iter().any(|d| d == name))
                            .unwrap_or(true)
                    });
                    if arr.is_empty() {
                        arr.push(Value::String("DIRECT".into()));
                    }
                }
            }
        }
    }

    let resolve_target = |raw: &str| -> String {
        let t = raw.trim();
        if t.eq_ignore_ascii_case("DIRECT") {
            return "DIRECT".to_string();
        }
        if t.eq_ignore_ascii_case("REJECT") {
            return "REJECT".to_string();
        }
        if !t.is_empty() && valid_targets.contains(t) {
            return t.to_string();
        }
        primary_group
            .clone()
            .unwrap_or_else(|| "DIRECT".to_string())
    };

    let escape_regex = |input: &str| -> String {
        let mut out = String::with_capacity(input.len() + 8);
        for ch in input.chars() {
            if matches!(
                ch,
                '.' | '+' | '*' | '?' | '^' | '$' | '(' | ')' | '[' | ']' | '{' | '}' | '|' | '\\'
            ) {
                out.push('\\');
            }
            out.push(ch);
        }
        out
    };

    // Prepend enabled Per-App / Per-Browser Routing rules.
    // Supports full .app bundle path matching (covering all Electron/CEF/Helper child processes)
    // plus prefix PROCESS-NAME-REGEX matching.
    let mut browser_rule_values: Vec<Value> = Vec::new();
    for br in settings
        .browser_routes
        .iter()
        .filter(|b| b.enabled && (!b.process_name.trim().is_empty() || !b.bundle_path.trim().is_empty()))
    {
        let p = br.process_name.trim();
        let bp = br.bundle_path.trim().trim_end_matches(['/', '\\']);
        let target = resolve_target(&br.target_proxy);

        if !bp.is_empty() {
            browser_rule_values.push(Value::String(format!(
                "PROCESS-PATH-REGEX,(?i)^{}[/\\\\].*,{}",
                escape_regex(bp),
                target
            )));
        }

        let lower_all = format!("{} {} {}", br.name, p, bp).to_ascii_lowercase();
        if lower_all.contains("atrust") || lower_all.contains("sangfor") {
            browser_rule_values.push(Value::String(format!(
                "PROCESS-PATH-REGEX,(?i)^/Library/sangfor/.*,{}",
                target
            )));
            browser_rule_values.push(Value::String(format!(
                "PROCESS-NAME-REGEX,(?i)^(aTrust|eaio_|sangfor).*,{}",
                target
            )));
        } else if p.eq_ignore_ascii_case("Google Chrome") {
            browser_rule_values.push(Value::String(format!(
                "PROCESS-NAME-REGEX,(?i)^Google Chrome.*,{}",
                target
            )));
        } else if p.eq_ignore_ascii_case("Microsoft Edge") {
            browser_rule_values.push(Value::String(format!(
                "PROCESS-NAME-REGEX,(?i)^Microsoft Edge.*,{}",
                target
            )));
        } else if p.eq_ignore_ascii_case("Arc") {
            browser_rule_values.push(Value::String(format!(
                "PROCESS-NAME-REGEX,(?i)^Arc.*,{}",
                target
            )));
        } else if p.eq_ignore_ascii_case("Brave Browser") {
            browser_rule_values.push(Value::String(format!(
                "PROCESS-NAME-REGEX,(?i)^Brave Browser.*,{}",
                target
            )));
        } else if p.eq_ignore_ascii_case("Safari") {
            browser_rule_values.push(Value::String(format!(
                "PROCESS-NAME-REGEX,(?i)^(Safari|com\\.apple\\.WebKit\\.Networking).*,{}",
                target
            )));
        } else if p.eq_ignore_ascii_case("firefox") {
            browser_rule_values.push(Value::String(format!(
                "PROCESS-NAME-REGEX,(?i)^firefox.*,{}",
                target
            )));
        } else if p.eq_ignore_ascii_case("Antigravity") {
            browser_rule_values.push(Value::String(format!(
                "PROCESS-NAME-REGEX,(?i)^(Antigravity|language_server).*,{}",
                target
            )));
        } else if !p.is_empty() {
            browser_rule_values.push(Value::String(format!(
                "PROCESS-NAME-REGEX,(?i)^{}.*,{}",
                escape_regex(p),
                target
            )));
        }
    }
    if !browser_rule_values.is_empty() {
        let rules_key = Value::String("rules".into());
        let rules_val = map
            .entry(rules_key)
            .or_insert_with(|| Value::Sequence(Vec::new()));
        if let Some(seq) = rules_val.as_sequence_mut() {
            let mut merged = browser_rule_values;
            merged.extend(seq.drain(..));
            *seq = merged;
        }
    }

    // Domestic-services-first DIRECT rules (with IP-check websites explicitly excluded so they still go via proxy).
    // Placed ABOVE per-browser PROCESS-NAME rules so domestic sites (e.g. baidu.com) ALWAYS go DIRECT even in Chrome.
    if settings.cn_direct_first {
        let ip_check_domains = [
            "ip138.com",
            "ipip.net",
            "cip.cc",
            "ip.cn",
            "ipchaxun.com",
            "ipw.cn",
            "ip.skk.moe",
            "ip.gs",
            "ip.sb",
            "ipwho.is",
            "ipinfo.io",
            "ip-api.com",
            "ping0.cc",
            "whoer.net",
            "scamalytics.com",
            "ifconfig.me",
            "icanhazip.com",
            "browserleaks.com",
            "ipleak.net",
        ];

        let mut cn_section: Vec<Value> = Vec::new();

        // 1. IP-check exceptions FIRST: if a browser has a custom proxy route, match that browser's target;
        //    otherwise route IP-check domains through the primary proxy group so they never go DIRECT.
        let or_clause = ip_check_domains
            .iter()
            .map(|d| format!("(DOMAIN-SUFFIX,{})", d))
            .collect::<Vec<_>>()
            .join(",");
        for br in settings
            .browser_routes
            .iter()
            .filter(|b| b.enabled && !b.process_name.trim().is_empty())
        {
            let target = resolve_target(&br.target_proxy);
            if target.eq_ignore_ascii_case("DIRECT")
                || target.eq_ignore_ascii_case("REJECT")
                || target.is_empty()
            {
                continue;
            }
            let p = br.process_name.trim();
            let proc_matcher = if p.eq_ignore_ascii_case("Google Chrome") {
                "PROCESS-NAME-REGEX,(?i)^Google Chrome.*".to_string()
            } else if p.eq_ignore_ascii_case("Microsoft Edge") {
                "PROCESS-NAME-REGEX,(?i)^Microsoft Edge.*".to_string()
            } else if p.eq_ignore_ascii_case("Arc") {
                "PROCESS-NAME-REGEX,(?i)^Arc.*".to_string()
            } else if p.eq_ignore_ascii_case("Brave Browser") {
                "PROCESS-NAME-REGEX,(?i)^Brave Browser.*".to_string()
            } else if p.eq_ignore_ascii_case("Safari") {
                "PROCESS-NAME-REGEX,(?i)^(Safari|com\\.apple\\.WebKit\\.Networking).*".to_string()
            } else if p.eq_ignore_ascii_case("firefox") {
                "PROCESS-NAME-REGEX,(?i)^firefox.*".to_string()
            } else if p.eq_ignore_ascii_case("Antigravity") {
                "PROCESS-NAME-REGEX,(?i)^(Antigravity|language_server).*".to_string()
            } else {
                format!("PROCESS-NAME,{}", p)
            };
            cn_section.push(Value::String(format!(
                "AND,(({}),(OR,({}))),{}",
                proc_matcher, or_clause, target
            )));
        }
        if let Some(ref grp) = primary_group {
            for d in &ip_check_domains {
                cn_section.push(Value::String(format!("DOMAIN-SUFFIX,{},{}", d, grp)));
            }
        }

        // 2. All domestic CN services go DIRECT
        let cn_domains = [
            "cn",
            "baidu.com",
            "bdstatic.com",
            "bdimg.com",
            "qq.com",
            "weixin.qq.com",
            "wechat.com",
            "taobao.com",
            "tmall.com",
            "alicdn.com",
            "alipay.com",
            "aliyun.com",
            "aliyuncs.com",
            "jd.com",
            "360buyimg.com",
            "bilibili.com",
            "bilivideo.com",
            "hdslb.com",
            "zhihu.com",
            "zhimg.com",
            "weibo.com",
            "163.com",
            "126.com",
            "douyin.com",
            "bytedance.com",
            "dingtalk.com",
            "meituan.com",
            "dianping.com",
            "ctrip.com",
            "xiaomi.com",
            "huawei.com",
            "mihoyo.com",
            "csdn.net",
            "gitee.com",
            "douban.com",
            "xiaohongshu.com",
            "xhscdn.com",
            "pinduoduo.com",
            "amap.com",
            "autonavi.com",
        ];
        for d in &cn_domains {
            cn_section.push(Value::String(format!("DOMAIN-SUFFIX,{},DIRECT", d)));
        }
        let has_geoip = app_dir.join("Country.mmdb").exists() || app_dir.join("geoip.metadb").exists();
        if has_geoip {
            cn_section.push(Value::String("GEOIP,LAN,DIRECT".into()));
            cn_section.push(Value::String("GEOIP,CN,DIRECT".into()));
        }

        let rules_key = Value::String("rules".into());
        let rules_val = map
            .entry(rules_key)
            .or_insert_with(|| Value::Sequence(Vec::new()));
        if let Some(seq) = rules_val.as_sequence_mut() {
            cn_section.extend(seq.drain(..));
            *seq = cn_section;
        }
    }

    // Highest-priority DIRECT rules derived from `settings.bypass` so bypassed domains/CIDRs
    // ALWAYS go DIRECT even before per-browser PROCESS-NAME rules and under TUN mode.
    let (bypass_direct_rules, bypass_fake_ip_filters) = parse_bypass_direct_rules(&settings.bypass);
    if !bypass_direct_rules.is_empty() {
        let rules_key = Value::String("rules".into());
        let rules_val = map
            .entry(rules_key)
            .or_insert_with(|| Value::Sequence(Vec::new()));
        if let Some(seq) = rules_val.as_sequence_mut() {
            let mut merged = bypass_direct_rules;
            merged.extend(seq.drain(..));
            *seq = merged;
        }
    }

    // If neither Country.mmdb nor geoip.metadb exists locally, strip GEOIP rules from the
    // rendered runtime so `mihomo -t` never hangs trying to download GeoIP from GitHub offline.
    let has_local_geoip = app_dir.join("Country.mmdb").exists() || app_dir.join("geoip.metadb").exists();
    if !has_local_geoip {
        if let Some(seq) = map
            .get_mut(&Value::String("rules".into()))
            .and_then(|v| v.as_sequence_mut())
        {
            seq.retain(|r| {
                !r.as_str()
                    .map(|s| s.trim_start().to_ascii_uppercase().starts_with("GEOIP,"))
                    .unwrap_or(false)
            });
        }
    }

    // Performance: enable concurrent TCP dialing & unified handshake delay measurement
    put(map, "tcp-concurrent", Value::Bool(true));
    put(map, "unified-delay", Value::Bool(true));

    // TUN block
    let mut tun_map = Mapping::new();
    tun_map.insert("enable".into(), Value::Bool(settings.tun.enable));
    tun_map.insert(
        "stack".into(),
        Value::String(settings.tun.stack.to_lowercase()),
    );
    // On macOS, omitting hardcoded `utun4` lets the kernel auto-pick a free utun interface without collisions
    if !cfg!(target_os = "macos")
        || (!settings.tun.device.trim().is_empty() && settings.tun.device.trim() != "utun4")
    {
        tun_map.insert("device".into(), Value::String(settings.tun.device.clone()));
    }
    tun_map.insert("auto-route".into(), Value::Bool(settings.tun.auto_route));
    tun_map.insert(
        "strict-route".into(),
        Value::Bool(settings.tun.strict_route),
    );
    if settings.tun.mtu > 0 {
        tun_map.insert("mtu".into(), Value::Number(settings.tun.mtu.into()));
    }
    tun_map.insert(
        "endpoint-independent-nat".into(),
        Value::Bool(settings.tun.endpoint_independent_nat),
    );
    tun_map.insert(
        "auto-detect-interface".into(),
        Value::Bool(settings.tun.auto_detect_interface),
    );
    // Use 198.19.0.1/30 for the TUN interface itself so it never collides with
    // Sangfor aTrust's 198.18.0.0/16 SDP virtual interface range.
    tun_map.insert(
        "inet4-address".into(),
        Value::Sequence(vec![Value::String("198.19.0.1/30".into())]),
    );
    // Exclude private LAN / intranet / CGNAT (EasyTier, WireGuard, company 10.x) from TUN auto-route
    // so mihomo TUN never hijacks local VPNs or causes "network is unreachable" routing loops.
    let mut exclude_cidrs: Vec<String> = vec![
        "10.0.0.0/8".into(),
        "172.16.0.0/12".into(),
        "192.168.0.0/16".into(),
        "169.254.0.0/16".into(),
        "100.64.0.0/10".into(),
        // Avoid colliding with corporate SDP/VPN clients (e.g. Sangfor aTrust uses 198.18.0.0/16 + 2.0.0.1)
        "198.18.0.0/16".into(),
        "2.0.0.0/8".into(),
    ];
    for raw in settings
        .bypass
        .split(',')
        .chain(settings.tun.route_exclude_address.split(','))
    {
        let item = raw.trim();
        if item.contains('/') && !exclude_cidrs.iter().any(|x| x == item) {
            exclude_cidrs.push(item.to_string());
        }
    }
    tun_map.insert(
        "route-exclude-address".into(),
        Value::Sequence(exclude_cidrs.into_iter().map(Value::String).collect()),
    );
    if settings.tun.dns_hijack {
        tun_map.insert(
            "dns-hijack".into(),
            Value::Sequence(vec![
                Value::String("any:53".into()),
                Value::String("tcp://any:53".into()),
            ]),
        );
    }
    put(map, "tun", Value::Mapping(tun_map));

    // When a corporate VPN like Sangfor aTrust is active alongside WeClash TUN,
    // mihomo's `auto-detect-interface: true` binds default `DIRECT` to the physical NIC (en0),
    // which cannot reach corporate CIDRs routed via aTrust's utun. Detect the live aTrust
    // utun + its routed private CIDRs and bind a dedicated `aTrust-Direct` proxy to it so
    // even requests entering `:7890` reach corporate hosts seamlessly.
    #[cfg(target_os = "macos")]
    if settings.tun.enable {
        if let Some((vpn_iface, vpn_cidrs)) = detect_corporate_vpn_tun() {
            if !vpn_cidrs.is_empty() {
                let mut direct_proxy = Mapping::new();
                direct_proxy.insert("name".into(), Value::String("aTrust-Direct".into()));
                direct_proxy.insert("type".into(), Value::String("direct".into()));
                direct_proxy.insert("interface-name".into(), Value::String(vpn_iface));
                let proxies_val = map
                    .entry(Value::String("proxies".into()))
                    .or_insert_with(|| Value::Sequence(Vec::new()));
                if let Some(seq) = proxies_val.as_sequence_mut() {
                    seq.retain(|p| p.get("name").and_then(Value::as_str) != Some("aTrust-Direct"));
                    seq.push(Value::Mapping(direct_proxy));
                }
                let mut vpn_rules: Vec<Value> = vpn_cidrs
                    .into_iter()
                    .map(|c| Value::String(format!("IP-CIDR,{c},aTrust-Direct,no-resolve")))
                    .collect();
                let rules_val = map
                    .entry(Value::String("rules".into()))
                    .or_insert_with(|| Value::Sequence(Vec::new()));
                if let Some(seq) = rules_val.as_sequence_mut() {
                    vpn_rules.extend(seq.drain(..));
                    *seq = vpn_rules;
                }
            }
        }
    }

    // DNS block (with IP default-nameserver so DoH bootstrap never deadlocks!)
    if settings.dns.enable || settings.tun.enable {
        let mut dns_map = Mapping::new();
        dns_map.insert("enable".into(), Value::Bool(true));
        dns_map.insert("use-system-hosts".into(), Value::Bool(true));
        dns_map.insert("listen".into(), Value::String("127.0.0.1:1053".into()));
        dns_map.insert("ipv6".into(), Value::Bool(settings.ipv6 && !no_ipv6));
        dns_map.insert(
            "default-nameserver".into(),
            Value::Sequence(vec![
                Value::String("223.5.5.5".into()),
                Value::String("119.29.29.29".into()),
            ]),
        );
        dns_map.insert(
            "enhanced-mode".into(),
            Value::String(settings.dns.enhanced_mode.clone()),
        );
        // Use 198.19.0.1/16 (RFC 2544) instead of 198.18.0.1/16 to avoid colliding with
        // Sangfor aTrust and other enterprise SDP clients that claim 198.18.0.0/16.
        dns_map.insert(
            "fake-ip-range".into(),
            Value::String("198.19.0.1/16".into()),
        );
        let mut fake_ip_filters = vec![
            Value::String("*.lan".into()),
            Value::String("*.local".into()),
            Value::String("localhost.ptlogin2.qq.com".into()),
            Value::String("+.stun.*.*".into()),
            Value::String("+.msftconnecttest.com".into()),
        ];
        let mut ns_policy = Mapping::new();
        ns_policy.insert(Value::String("+.local".into()), Value::String("system".into()));
        ns_policy.insert(Value::String("+.lan".into()), Value::String("system".into()));
        for f in bypass_fake_ip_filters {
            if let Some(domain_pat) = f.as_str() {
                ns_policy.insert(
                    Value::String(domain_pat.to_string()),
                    Value::String("system".into()),
                );
            }
            if !fake_ip_filters.contains(&f) {
                fake_ip_filters.push(f);
            }
        }
        dns_map.insert("fake-ip-filter".into(), Value::Sequence(fake_ip_filters));
        dns_map.insert("nameserver-policy".into(), Value::Mapping(ns_policy));
        dns_map.insert(
            "proxy-server-nameserver".into(),
            Value::Sequence(vec![
                Value::String("223.5.5.5".into()),
                Value::String("119.29.29.29".into()),
            ]),
        );
        // Put fast domestic UDP resolvers first so CN sites resolve in ~15ms instead of DoH cold-start
        let mut ns_list = vec![
            Value::String("223.5.5.5".into()),
            Value::String("119.29.29.29".into()),
        ];
        let upstream = settings.dns.upstream.trim();
        if !upstream.is_empty() && upstream != "223.5.5.5" && upstream != "119.29.29.29" {
            ns_list.push(Value::String(upstream.to_string()));
        }
        dns_map.insert("nameserver".into(), Value::Sequence(ns_list));
        // Resolve the primary proxy group name so fallback DoH queries go THROUGH the proxy
        // instead of direct-connecting to 1.1.1.1 / 8.8.8.8 (which times out in mainland China!).
        let primary_group = map
            .get(&Value::String("proxy-groups".into()))
            .and_then(|v| v.as_sequence())
            .and_then(|seq| {
                seq.iter()
                    .find(|g| g.get("type").and_then(|t| t.as_str()) == Some("select"))
                    .or_else(|| seq.first())
            })
            .and_then(|g| g.get("name").and_then(|n| n.as_str()))
            .map(|s| s.to_string());

        let (fb1, fb2) = if let Some(ref grp) = primary_group {
            if !grp.contains('#') && !grp.contains('?') {
                (
                    format!("https://1.1.1.1/dns-query#{}", grp),
                    format!("https://8.8.8.8/dns-query#{}", grp),
                )
            } else {
                (
                    "https://dns.alidns.com/dns-query".into(),
                    "https://doh.pub/dns-query".into(),
                )
            }
        } else {
            (
                "https://dns.alidns.com/dns-query".into(),
                "https://doh.pub/dns-query".into(),
            )
        };
        dns_map.insert(
            "fallback".into(),
            Value::Sequence(vec![Value::String(fb1), Value::String(fb2)]),
        );
        let mut fb_filter = Mapping::new();
        fb_filter.insert("geoip".into(), Value::Bool(app_dir.join("Country.mmdb").exists() || app_dir.join("geoip.metadb").exists()));
        fb_filter.insert("geoip-code".into(), Value::String("CN".into()));
        fb_filter.insert(
            "ipcidr".into(),
            Value::Sequence(vec![
                Value::String("240.0.0.0/4".into()),
                Value::String("0.0.0.0/32".into()),
            ]),
        );
        dns_map.insert("fallback-filter".into(), Value::Mapping(fb_filter));
        put(map, "dns", Value::Mapping(dns_map));
    } else {
        map.remove("dns");
    }

    Ok(doc)
}

pub fn build_runtime_config(app_dir: &Path, settings: &AppSettings, profiles: &[ProfileItem], overrides: &[OverrideItem]) -> Result<PathBuf> {
    let doc = render_runtime(app_dir,settings,profiles,overrides)?;
    let path = app_dir.join("runtime.yaml");
    let yaml = serde_yaml::to_string(&doc)?;
    if fs::read_to_string(&path).ok().as_ref() != Some(&yaml) {
        let candidate = app_dir.join(format!("check-{}.yaml",Uuid::new_v4()));
        write_atomic(&candidate,&yaml)?;
        let checked = crate::core::CoreManager::validate(app_dir,&candidate);
        let _ = fs::remove_file(&candidate);
        checked?;
        write_atomic(&path,&yaml)?;
    }
    Ok(path)
}

/// Convert comma-separated `settings.bypass` entries into highest-priority mihomo DIRECT rules
/// and corresponding `fake-ip-filter` entries.
fn parse_bypass_direct_rules(bypass: &str) -> (Vec<Value>, Vec<Value>) {
    let mut rules = Vec::new();
    let mut fake_ip = Vec::new();

    for raw in bypass.split(',') {
        let item = raw.trim();
        if item.is_empty()
            || item.eq_ignore_ascii_case("localhost")
            || item == "127.0.0.1"
            || item == "::1"
        {
            continue;
        }
        if item.contains('/') {
            let rule_type = if item.contains(':') { "IP-CIDR6" } else { "IP-CIDR" };
            rules.push(Value::String(format!("{},{},DIRECT,no-resolve", rule_type, item)));
        } else if let Some(suffix) = item.strip_prefix("*.").or_else(|| item.strip_prefix('.')) {
            let suffix = suffix.trim();
            if !suffix.is_empty() {
                rules.push(Value::String(format!("DOMAIN-SUFFIX,{},DIRECT", suffix)));
                fake_ip.push(Value::String(format!("+.{}", suffix)));
            }
        } else if item.parse::<std::net::Ipv4Addr>().is_ok() {
            rules.push(Value::String(format!("IP-CIDR,{}/32,DIRECT,no-resolve", item)));
        } else if item.parse::<std::net::Ipv6Addr>().is_ok() {
            rules.push(Value::String(format!("IP-CIDR6,{}/128,DIRECT,no-resolve", item)));
        } else if !item.contains('*') {
            rules.push(Value::String(format!("DOMAIN,{},DIRECT", item)));
            fake_ip.push(Value::String(item.to_string()));
        }
    }

    (rules, fake_ip)
}

/// Parse the active profile YAML on disk so the UI immediately displays real nodes/groups/rules
/// even before `mihomo` is started.
pub fn parse_active_profile_preview(
    app_dir: &Path, profiles: &[ProfileItem], settings: &AppSettings, overrides: &[OverrideItem],
) -> (Vec<ProxyGroupPreview>, Vec<ProxyNodePreview>, Vec<RulePreview>) {
    let Ok(doc) = render_runtime(app_dir, settings, profiles, overrides) else {
        return (vec![], vec![], vec![]);
    };

    let mut nodes = Vec::new();
    if let Some(seq) = doc.get("proxies").and_then(|v| v.as_sequence()) {
        for item in seq {
            let Some(name) = item.get("name").and_then(|v| v.as_str()) else {
                continue;
            };
            if name == "aTrust-Direct" {
                continue;
            }
            let kind = item
                .get("type")
                .and_then(|v| v.as_str())
                .unwrap_or("ss")
                .to_uppercase();
            let udp = item.get("udp").and_then(|v| v.as_bool()).unwrap_or(true);
            nodes.push(ProxyNodePreview {
                name: name.to_string(),
                r#type: if kind == "SS" { "Shadowsocks".into() } else { kind },
                delay: 0,
                udp,
            });
        }
    }

    let mut groups = Vec::new();
    if let Some(seq) = doc.get("proxy-groups").and_then(|v| v.as_sequence()) {
        for item in seq {
            let Some(name) = item.get("name").and_then(|v| v.as_str()) else {
                continue;
            };
            if name == "aTrust-Direct" {
                continue;
            }
            let raw_type = item.get("type").and_then(|v| v.as_str()).unwrap_or("select");
            let gtype = match raw_type.to_lowercase().as_str() {
                "select" | "selector" => "Selector",
                "url-test" | "urltest" => "URLTest",
                "fallback" => "Fallback",
                "load-balance" | "loadbalance" => "LoadBalance",
                _ => raw_type,
            };
            let all: Vec<String> = item
                .get("proxies")
                .and_then(|v| v.as_sequence())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            let saved = settings
                .selected_proxies
                .get(name)
                .filter(|picked| all.iter().any(|x| x == *picked))
                .cloned();
            let now = saved
                .or_else(|| all.first().cloned())
                .unwrap_or_else(|| "DIRECT".into());
            groups.push(ProxyGroupPreview {
                name: name.to_string(),
                r#type: gtype.to_string(),
                now,
                all,
            });
        }
    }

    let mut rules = Vec::new();
    if let Some(seq) = doc.get("rules").and_then(|v| v.as_sequence()) {
        for item in seq {
            let Some(line) = item.as_str() else { continue };
            let parts: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
            if parts.len() >= 3 {
                rules.push(RulePreview {
                    r#type: parts[0].to_string(),
                    payload: parts[1].to_string(),
                    proxy: parts[2].to_string(),
                });
            } else if parts.len() == 2 {
                rules.push(RulePreview {
                    r#type: parts[0].to_string(),
                    payload: String::new(),
                    proxy: parts[1].to_string(),
                });
            }
        }
    }

    (groups, nodes, rules)
}

/// Detect an active enterprise SDP/VPN virtual interface on macOS (e.g. Sangfor aTrust,
/// identifiable by `fd53:414e:4746:4f52` ("SANGFOR") or `inet 2.0.0.1`) and return its
/// interface name plus valid IPv4 CIDRs routed through it (e.g. `10.216.0.0/16`, `10.158.0.0/16`).
#[cfg(target_os = "macos")]
fn detect_corporate_vpn_tun() -> Option<(String, Vec<String>)> {
    let if_out = std::process::Command::new("/sbin/ifconfig").output().ok()?;
    let if_text = String::from_utf8_lossy(&if_out.stdout);
    let mut cur_iface: Option<String> = None;
    let mut vpn_iface: Option<String> = None;
    for line in if_text.lines() {
        if !line.starts_with('\t') && !line.starts_with(' ') {
            cur_iface = line.split(':').next().map(|s| s.trim().to_string());
        } else if let Some(ref iface) = cur_iface {
            if iface.starts_with("utun")
                && (line.contains("fd53:414e:4746:4f52") || line.contains("inet 2.0.0.1 "))
            {
                vpn_iface = Some(iface.clone());
                break;
            }
        }
    }
    let iface = vpn_iface?;

    let rt_out = std::process::Command::new("/usr/sbin/netstat")
        .args(["-rn", "-f", "inet"])
        .output()
        .ok()?;
    let rt_text = String::from_utf8_lossy(&rt_out.stdout);
    let mut cidrs: Vec<String> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();

    for line in rt_text.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 4 || cols[3] != iface {
            continue;
        }
        let dest = cols[0];
        if dest == "default" || dest.starts_with("2.") {
            continue;
        }
        let (addr_part, mask_opt) = match dest.split_once('/') {
            Some((a, m)) => (a, Some(m)),
            None => (dest, None),
        };
        let octets: Vec<u8> = addr_part
            .split('.')
            .filter_map(|s| s.parse::<u8>().ok())
            .collect();
        if octets.is_empty() || octets.len() > 4 {
            continue;
        }
        let a = octets[0];
        let b = *octets.get(1).unwrap_or(&0);
        let c = *octets.get(2).unwrap_or(&0);
        let d = *octets.get(3).unwrap_or(&0);
        // Aggregate 10.x.*.* corporate ranges to /16 so all hosts in that corporate segment (e.g. 10.216.0.0/16)
        // are covered cleanly; preserve exact CIDR for 192.168/172/198.18.
        let normalized = if a == 10 && octets.len() >= 2 {
            format!("10.{b}.0.0/16")
        } else if a == 198 && b == 18 {
            "198.18.0.0/16".to_string()
        } else if a == 192 && b == 168 {
            let mask = mask_opt.unwrap_or(if octets.len() == 4 { "32" } else { "24" });
            format!("{a}.{b}.{c}.{d}/{mask}")
        } else if a == 172 && (16..=31).contains(&b) {
            let mask = mask_opt.unwrap_or(if octets.len() == 4 { "32" } else { "16" });
            format!("{a}.{b}.{c}.{d}/{mask}")
        } else {
            continue;
        };
        if seen.insert(normalized.clone()) {
            cidrs.push(normalized);
        }
    }
    Some((iface, cidrs))
}

const STARTER_YAML: &str = r#"mixed-port: 7890
allow-lan: false
mode: rule
log-level: info
proxies: []
proxy-groups:
  - name: "🚀 节点选择"
    type: select
    proxies:
      - DIRECT
rules:
  - MATCH,🚀 节点选择
"#;
