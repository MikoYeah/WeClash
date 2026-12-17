use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TunSettings {
    pub enable: bool,
    pub stack: String, // "Mixed" | "gVisor" | "System"
    pub device: String,
    pub auto_route: bool,
    pub strict_route: bool,
    pub dns_hijack: bool,
    pub auto_detect_interface: bool,
    #[serde(default = "default_tun_mtu")]
    pub mtu: u32,
    #[serde(default)]
    pub endpoint_independent_nat: bool,
    /// Extra CIDRs (comma separated) excluded from TUN auto-route.
    #[serde(default)]
    pub route_exclude_address: String,
}

fn default_tun_mtu() -> u32 {
    1500
}

impl Default for TunSettings {
    fn default() -> Self {
        Self {
            enable: false,
            stack: "Mixed".into(),
            device: if cfg!(target_os = "macos") {
                "utun4".into()
            } else {
                "WeClash".into()
            },
            auto_route: true,
            strict_route: false,
            dns_hijack: true,
            auto_detect_interface: true,
            mtu: default_tun_mtu(),
            endpoint_independent_nat: false,
            route_exclude_address: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DnsSettings {
    pub enable: bool,
    pub enhanced_mode: String, // "fake-ip" | "redir-host"
    pub upstream: String,
}

impl Default for DnsSettings {
    fn default() -> Self {
        Self {
            enable: true,
            enhanced_mode: "fake-ip".into(),
            upstream: "https://dns.alidns.com/dns-query".into(),
        }
    }
}

fn default_app_icon() -> String {
    "auto".into()
}

fn default_accent_theme() -> String {
    "aurora".into()
}

fn default_bg_effect() -> String {
    "snow".into()
}

fn default_language() -> String {
    "en".into()
}

fn default_nav_layout() -> String {
    "dock".into()
}

fn default_true() -> bool {
    true
}

fn default_saved_id() -> String {
    "default-saved".into()
}

fn default_saved_name() -> String {
    "默认常用网络".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChainedProxyConfig {
    pub id: String,
    pub name: String,
    pub protocol: String, // "http" | "socks5"
    pub server: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub dialer_proxy: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserRoute {
    pub id: String,
    pub name: String,
    pub process_name: String,
    #[serde(default)]
    pub bundle_path: String,
    pub enabled: bool,
    pub target_proxy: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledApp {
    pub name: String,
    pub process_name: String,
    pub bundle_path: String,
}

pub fn default_browser_routes() -> Vec<BrowserRoute> {
    vec![
        BrowserRoute {
            id: "br-chrome".into(),
            name: "Google Chrome".into(),
            process_name: "Google Chrome".into(),
            bundle_path: String::new(),
            enabled: false,
            target_proxy: "🇯🇵 闪臣东京静态IP".into(),
        },
        BrowserRoute {
            id: "br-safari".into(),
            name: "Safari".into(),
            process_name: "Safari".into(),
            bundle_path: String::new(),
            enabled: false,
            target_proxy: "🚀 节点选择".into(),
        },
        BrowserRoute {
            id: "br-edge".into(),
            name: "Microsoft Edge".into(),
            process_name: "Microsoft Edge".into(),
            bundle_path: String::new(),
            enabled: false,
            target_proxy: "DIRECT".into(),
        },
        BrowserRoute {
            id: "br-arc".into(),
            name: "Arc".into(),
            process_name: "Arc".into(),
            bundle_path: String::new(),
            enabled: false,
            target_proxy: "🚀 节点选择".into(),
        },
        BrowserRoute {
            id: "br-firefox".into(),
            name: "Firefox".into(),
            process_name: "firefox".into(),
            bundle_path: String::new(),
            enabled: false,
            target_proxy: "🚀 节点选择".into(),
        },
        BrowserRoute {
            id: "br-antigravity".into(),
            name: "反重力".into(),
            process_name: "Antigravity".into(),
            bundle_path: String::new(),
            enabled: false,
            target_proxy: "🇯🇵 闪臣东京静态IP".into(),
        },
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub mode: String, // "rule" | "global" | "direct"
    pub mixed_port: u16,
    pub allow_lan: bool,
    pub ipv6: bool,
    pub sysproxy: bool,
    pub bypass: String,
    pub auto_launch: bool,
    pub silent_start: bool,
    pub show_speed_in_tray: bool,
    pub theme: String, // "dark" | "light" | "system"
    #[serde(default = "default_accent_theme")]
    pub accent_theme: String, // "aurora" | "midnight" | "emerald" | "sunset" | "rose"
    #[serde(default = "default_bg_effect")]
    pub bg_effect: String, // "none" | "snow" | "aurora" | "stars"
    #[serde(default = "default_language")]
    pub language: String, // "en" | "zh-CN" | "zh-TW" | "ja"
    #[serde(default = "default_nav_layout")]
    pub nav_layout: String, // "dock" | "top"
    #[serde(default)]
    pub auto_update_sub_hours: u32, // 0 = manual, 6, 12, 24
    #[serde(default = "default_app_icon")]
    pub app_icon: String, // "auto" | "paper" | "obsidian" | "aurora" | "cobalt"
    #[serde(default)]
    pub demo_mode: bool,
    pub controller_port: u16,
    pub controller_secret: String,
    pub tun: TunSettings,
    pub dns: DnsSettings,
    #[serde(default)]
    pub chained_proxies: Vec<ChainedProxyConfig>,
    #[serde(default = "default_browser_routes")]
    pub browser_routes: Vec<BrowserRoute>,
    #[serde(default)]
    pub selected_proxies: HashMap<String, String>,
    #[serde(default)]
    pub network_guard_enabled: bool,
    #[serde(default)]
    pub network_lock_enabled: bool,
    #[serde(default)]
    pub config_locked: bool,
    #[serde(default)]
    pub active_saved_network_id: Option<String>,
    #[serde(default = "default_true")]
    pub cn_direct_first: bool,
    #[serde(default)]
    pub disabled_proxies: Vec<String>,
    #[serde(default)]
    pub webdav_url: String,
    #[serde(default)]
    pub webdav_user: String,
    #[serde(default)]
    pub webdav_password: String,
    #[serde(default = "default_true")]
    pub auto_check_update: bool,
    #[serde(default = "default_true")]
    pub show_ip_check_tab: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            mode: "rule".into(),
            mixed_port: 7890,
            allow_lan: false,
            ipv6: false,
            sysproxy: false,
            bypass: "localhost, 127.0.0.1, 192.168.0.0/16, 10.0.0.0/8, *.local".into(),
            auto_launch: false,
            silent_start: false,
            show_speed_in_tray: true,
            theme: "dark".into(),
            accent_theme: "aurora".into(),
            bg_effect: "snow".into(),
            language: "en".into(),
            nav_layout: "dock".into(),
            auto_update_sub_hours: 12,
            app_icon: "auto".into(),
            demo_mode: false,
            controller_port: 9097,
            controller_secret: uuid::Uuid::new_v4().to_string(),
            tun: TunSettings::default(),
            dns: DnsSettings::default(),
            chained_proxies: Vec::new(),
            browser_routes: default_browser_routes(),
            selected_proxies: HashMap::new(),
            network_guard_enabled: false,
            network_lock_enabled: false,
            config_locked: false,
            active_saved_network_id: None,
            cn_direct_first: true,
            disabled_proxies: Vec::new(),
            webdav_url: String::new(),
            webdav_user: String::new(),
            webdav_password: String::new(),
            auto_check_update: true,
            show_ip_check_tab: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileItem {
    pub id: String,
    pub name: String,
    pub url: String,
    pub file_path: String,
    pub local: bool,
    pub used_gb: f64,
    pub total_gb: f64,
    pub expire: String,
    pub updated_at: String,
    pub nodes_count: usize,
    pub active: bool,
    #[serde(default)]
    pub update_interval_hours: u32, // 0 = follow global auto_update_sub_hours
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileNodeSummary {
    pub name: String,
    pub protocol: String,
    pub server: String,
    pub port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverrideItem {
    pub id: String,
    pub name: String,
    pub kind: String, // "yaml" | "script" | "preset"
    pub enabled: bool,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoreStatus {
    pub running: bool,
    /// True when the running core was adopted from a previous session
    /// instead of being spawned by this app instance.
    pub adopted: bool,
    pub binary_found: bool,
    pub binary_path: Option<String>,
    pub version: String,
    pub controller_url: String,
    pub controller_secret: String,
    pub tun_helper_installed: bool,
    #[serde(default)]
    pub tun_helper_needs_update: bool,
    pub geo_updated_at: String,
    pub platform: String,
    pub arch: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyNodePreview {
    pub name: String,
    pub r#type: String,
    pub delay: u64,
    pub udp: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyGroupPreview {
    pub name: String,
    pub r#type: String,
    pub now: String,
    pub all: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RulePreview {
    pub r#type: String,
    pub payload: String,
    pub proxy: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStateSnapshot {
    pub settings: AppSettings,
    pub core: CoreStatus,
    pub profiles: Vec<ProfileItem>,
    pub overrides: Vec<OverrideItem>,
    pub active_groups: Vec<ProxyGroupPreview>,
    pub active_nodes: Vec<ProxyNodePreview>,
    pub active_rules: Vec<RulePreview>,
    pub saved_network: Option<SavedNetworkProfile>,
    #[serde(default)]
    pub saved_networks: Vec<SavedNetworkProfile>,
    #[serde(default)]
    pub lock_heal_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteLatency {
    pub name: String,
    pub url: String,
    pub delay_ms: Option<u64>,
    #[serde(default)]
    pub status: String, // "unlocked" | "restricted" | "ok" | "timeout"
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticItem {
    pub level: String, // "ok" | "warn" | "error"
    pub title: String,
    pub detail: String,
    pub suggestion: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IpHealthReport {
    pub proxy_ip: String,
    pub country: String,
    pub country_code: String,
    pub city: String,
    pub isp: String,
    pub asn: String,
    pub is_hosting: bool,
    pub is_proxy: bool,
    pub ip_type_label: String, // "住宅 IP" | "机房 IP" | "代理风险 IP"
    pub claude_score: u8,      // 0..=100
    pub claude_verdict: String,
    pub direct_ip: String,
    pub direct_location: String,
    pub services: Vec<SiteLatency>,
    #[serde(default)]
    pub diagnostics: Vec<DiagnosticItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepairNetworkResult {
    pub snapshot: AppStateSnapshot,
    pub core_restarted: bool,
    pub proxy_port_listening: bool,
    pub sysproxy_verified: bool,
    pub configured_services: Vec<String>,
    pub dns_flushed: bool,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedOsProxy {
    pub http_enabled: bool,
    pub http_host: String,
    pub http_port: u16,
    pub https_enabled: bool,
    pub https_host: String,
    pub https_port: u16,
    pub socks_enabled: bool,
    pub socks_host: String,
    pub socks_port: u16,
}

impl SavedOsProxy {
    /// Semantic equality: only compare host & port for protocols that are actually enabled,
    /// because macOS `networksetup` retains stale Server/Port text when a proxy toggle is Off.
    pub fn matches(&self, other: &Self) -> bool {
        let eq = |e1: bool, h1: &str, p1: u16, e2: bool, h2: &str, p2: u16| {
            e1 == e2 && (!e1 || (h1 == h2 && p1 == p2))
        };
        eq(
            self.http_enabled,
            &self.http_host,
            self.http_port,
            other.http_enabled,
            &other.http_host,
            other.http_port,
        ) && eq(
            self.https_enabled,
            &self.https_host,
            self.https_port,
            other.https_enabled,
            &other.https_host,
            other.https_port,
        ) && eq(
            self.socks_enabled,
            &self.socks_host,
            self.socks_port,
            other.socks_enabled,
            &other.socks_host,
            other.socks_port,
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedNetworkProfile {
    #[serde(default = "default_saved_id")]
    pub id: String,
    #[serde(default = "default_saved_name")]
    pub name: String,
    pub saved_at: String,
    pub summary: String,
    pub mode: String,
    pub mixed_port: u16,
    pub sysproxy: bool,
    pub bypass: String,
    pub tun: TunSettings,
    pub dns: DnsSettings,
    pub chained_proxies: Vec<ChainedProxyConfig>,
    pub browser_routes: Vec<BrowserRoute>,
    pub selected_proxies: HashMap<String, String>,
    pub os_proxy: SavedOsProxy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkGuardResult {
    pub snapshot: AppStateSnapshot,
    pub network_was_healthy: bool,
    pub restored: bool,
    pub verified: bool,
    pub steps: Vec<String>,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkLockEvent {
    pub reason: String,
    pub healed_at: String,
    pub heal_count: u32,
}
