use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExitIpCard {
    pub ip: String,
    pub country: String,
    pub country_code: String,
    pub region: String,
    pub city: String,
    pub isp: String,
    pub ok: bool,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IpSecuritySignals {
    pub vpn: bool,
    pub proxy: bool,
    pub tor: bool,
    pub crawler: bool,
    pub abuser: bool,
    pub datacenter: bool,
    pub risk_score: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceProbe {
    pub name: String,
    pub host: String,
    pub delay_ms: Option<u64>,
    pub status: String, // "fast" | "good" | "slow" | "restricted" | "timeout"
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DnsLeakResult {
    pub status: String, // "safe" | "warn" | "unknown"
    pub label: String,
    pub dns_ip: String,
    pub dns_geo: String,
    pub dns_country_code: String,
    pub dns_isp: String,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OfficialServiceStatus {
    pub name: String,
    pub ok: bool,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FullIpAuditReport {
    pub checked_at: String,
    pub domestic: ExitIpCard,
    pub cloudflare: ExitIpCard,
    pub claude: ExitIpCard,
    pub trust_score: u8,
    pub trust_label: String,
    pub trust_desc: String,
    pub claude_supported: bool,
    pub openai_supported: bool,
    pub gemini_supported: bool,
    pub ip_type_label: String,
    pub ip_type_tag: String, // "residential" | "mobile" | "business" | "datacenter" | "proxy"
    pub asn: String,
    pub isp: String,
    pub org: String,
    pub timezone: String,
    pub security: IpSecuritySignals,
    pub services: Vec<ServiceProbe>,
    pub official_statuses: Vec<OfficialServiceStatus>,
    pub dns_leak: DnsLeakResult,
}

fn empty_exit(note: &str) -> ExitIpCard {
    ExitIpCard {
        ip: String::new(),
        country: String::new(),
        country_code: String::new(),
        region: String::new(),
        city: String::new(),
        isp: String::new(),
        ok: false,
        note: note.into(),
    }
}

fn build_client(proxy_url: Option<&str>, timeout_secs: u64) -> Option<reqwest::Client> {
    let mut b = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36")
        .timeout(Duration::from_secs(timeout_secs));
    if let Some(p) = proxy_url {
        if let Ok(proxy) = reqwest::Proxy::all(p) {
            b = b.proxy(proxy);
        }
    } else {
        b = b.no_proxy();
    }
    b.build().ok()
}

fn parse_trace(body: &str) -> (String, String) {
    let mut ip = String::new();
    let mut loc = String::new();
    for line in body.lines() {
        if let Some(v) = line.strip_prefix("ip=") {
            ip = v.trim().to_string();
        } else if let Some(v) = line.strip_prefix("loc=") {
            loc = v.trim().to_string();
        }
    }
    (ip, loc)
}

#[derive(Default)]
struct IpApiData {
    ip: String,
    country: String,
    country_code: String,
    region: String,
    city: String,
    isp: String,
    org: String,
    asn: String,
    timezone: String,
    mobile: bool,
    proxy: bool,
    hosting: bool,
    ok: bool,
}

async fn query_ip_api(client: &reqwest::Client, target_ip: Option<&str>) -> IpApiData {
    let url = match target_ip {
        Some(ip) if !ip.is_empty() => format!(
            "http://ip-api.com/json/{ip}?fields=status,country,countryCode,regionName,city,isp,org,as,timezone,mobile,proxy,hosting,query"
        ),
        _ => "http://ip-api.com/json/?fields=status,country,countryCode,regionName,city,isp,org,as,timezone,mobile,proxy,hosting,query".to_string(),
    };
    let Ok(resp) = client.get(&url).send().await else {
        return IpApiData::default();
    };
    let Ok(v) = resp.json::<serde_json::Value>().await else {
        return IpApiData::default();
    };
    if v["status"].as_str() != Some("success") {
        return IpApiData::default();
    }
    let as_raw = v["as"].as_str().unwrap_or_default();
    let asn = as_raw.split_whitespace().next().unwrap_or_default().to_string();
    IpApiData {
        ip: v["query"].as_str().unwrap_or_default().to_string(),
        country: v["country"].as_str().unwrap_or_default().to_string(),
        country_code: v["countryCode"].as_str().unwrap_or_default().to_string(),
        region: v["regionName"].as_str().unwrap_or_default().to_string(),
        city: v["city"].as_str().unwrap_or_default().to_string(),
        isp: v["isp"].as_str().unwrap_or_default().to_string(),
        org: v["org"].as_str().unwrap_or_default().to_string(),
        asn,
        timezone: v["timezone"].as_str().unwrap_or_default().to_string(),
        mobile: v["mobile"].as_bool().unwrap_or(false),
        proxy: v["proxy"].as_bool().unwrap_or(false),
        hosting: v["hosting"].as_bool().unwrap_or(false),
        ok: true,
    }
}

#[derive(Default)]
struct ProxyCheckData {
    proxy: bool,
    vpn: bool,
    tor: bool,
    crawler: bool,
    abuser: bool,
    hosting: bool,
    business: bool,
    risk: Option<u8>,
    asn: String,
    provider: String,
    org: String,
    country: String,
    country_code: String,
    city: String,
    timezone: String,
}

async fn query_proxycheck(client: &reqwest::Client, ip: &str) -> ProxyCheckData {
    if ip.is_empty() {
        return ProxyCheckData::default();
    }
    let url = format!("https://proxycheck.io/v2/{ip}?vpn=1&asn=1&risk=1");
    let Ok(resp) = client.get(&url).send().await else {
        return ProxyCheckData::default();
    };
    let Ok(v) = resp.json::<serde_json::Value>().await else {
        return ProxyCheckData::default();
    };
    if v["status"].as_str() != Some("ok") {
        return ProxyCheckData::default();
    }
    let Some(entry) = v.get(ip) else {
        return ProxyCheckData::default();
    };
    let p_str = entry["proxy"].as_str().unwrap_or("no");
    let typ = entry["type"].as_str().unwrap_or_default().to_ascii_lowercase();
    let is_proxy = p_str.eq_ignore_ascii_case("yes");
    let is_vpn = typ.contains("vpn");
    let is_tor = typ.contains("tor");
    let is_crawler = typ.contains("crawler") || typ.contains("bot") || typ.contains("search");
    let is_abuser = typ.contains("compromised") || typ.contains("spam") || typ.contains("abuse");
    let is_hosting = typ.contains("hosting") || typ.contains("datacenter") || typ.contains("server");
    let is_business = typ.contains("business");
    let risk = entry["risk"].as_u64().map(|r| r.min(100) as u8);

    ProxyCheckData {
        proxy: is_proxy && !is_vpn,
        vpn: is_vpn,
        tor: is_tor,
        crawler: is_crawler,
        abuser: is_abuser,
        hosting: is_hosting,
        business: is_business,
        risk,
        asn: entry["asn"].as_str().unwrap_or_default().to_string(),
        provider: entry["provider"].as_str().unwrap_or_default().to_string(),
        org: entry["organisation"].as_str().unwrap_or_default().to_string(),
        country: entry["country"].as_str().unwrap_or_default().to_string(),
        country_code: entry["isocode"].as_str().unwrap_or_default().to_string(),
        city: entry["city"].as_str().unwrap_or_default().to_string(),
        timezone: entry["timezone"].as_str().unwrap_or_default().to_string(),
    }
}

async fn query_domestic_ip(direct_client: &reqwest::Client) -> ExitIpCard {
    // Primary: ipip.net (fast & accurate for China direct egress)
    if let Ok(resp) = direct_client.get("https://myip.ipip.net/json").send().await {
        if let Ok(v) = resp.json::<serde_json::Value>().await {
            if v["ret"].as_str() == Some("ok") {
                let ip = v["data"]["ip"].as_str().unwrap_or_default().to_string();
                let loc = v["data"]["location"].as_array();
                let country = loc
                    .and_then(|a| a.first())
                    .and_then(|x| x.as_str())
                    .unwrap_or_default()
                    .to_string();
                let region = loc
                    .and_then(|a| a.get(1))
                    .and_then(|x| x.as_str())
                    .unwrap_or_default()
                    .to_string();
                let city = loc
                    .and_then(|a| a.get(2))
                    .and_then(|x| x.as_str())
                    .unwrap_or_default()
                    .to_string();
                let isp = loc
                    .and_then(|a| a.get(4))
                    .and_then(|x| x.as_str())
                    .unwrap_or_default()
                    .to_string();
                if !ip.is_empty() {
                    let cc = if country.contains("中国") || country.eq_ignore_ascii_case("China") {
                        "CN".to_string()
                    } else if country.contains("台湾") || country.contains("台灣") {
                        "TW".to_string()
                    } else if country.contains("日本") {
                        "JP".to_string()
                    } else if country.contains("香港") {
                        "HK".to_string()
                    } else {
                        String::new()
                    };
                    return ExitIpCard {
                        ip,
                        country,
                        country_code: cc,
                        region,
                        city,
                        isp,
                        ok: true,
                        note: "直连检测".into(),
                    };
                }
            }
        }
    }

    // Fallback: ip-api direct
    let data = query_ip_api(direct_client, None).await;
    if data.ok && !data.ip.is_empty() {
        return ExitIpCard {
            ip: data.ip,
            country: data.country,
            country_code: data.country_code,
            region: data.region,
            city: data.city,
            isp: data.isp,
            ok: true,
            note: "直连检测".into(),
        };
    }

    empty_exit("未能获取直连出口")
}

async fn probe_service(
    client: &reqwest::Client,
    name: &str,
    host: &str,
    url: &str,
    is_trace: bool,
) -> ServiceProbe {
    let start = Instant::now();
    match client.get(url).send().await {
        Ok(resp) => {
            let code = resp.status().as_u16();
            let ms = start.elapsed().as_millis() as u64;
            let body = if is_trace {
                resp.text().await.unwrap_or_default()
            } else {
                String::new()
            };
            if is_trace {
                let (ip, loc) = parse_trace(&body);
                if code == 200 && !ip.is_empty() {
                    let st = if ms <= 180 {
                        "fast"
                    } else if ms <= 450 {
                        "good"
                    } else {
                        "slow"
                    };
                    return ServiceProbe {
                        name: name.into(),
                        host: host.into(),
                        delay_ms: Some(ms),
                        status: st.into(),
                        note: if loc.is_empty() {
                            "可达".into()
                        } else {
                            format!("可达 ({loc})")
                        },
                    };
                }
                return ServiceProbe {
                    name: name.into(),
                    host: host.into(),
                    delay_ms: Some(ms),
                    status: "restricted".into(),
                    note: format!("HTTP {code}"),
                };
            }
            if code < 400 || code == 405 {
                let st = if ms <= 180 {
                    "fast"
                } else if ms <= 450 {
                    "good"
                } else {
                    "slow"
                };
                ServiceProbe {
                    name: name.into(),
                    host: host.into(),
                    delay_ms: Some(ms),
                    status: st.into(),
                    note: format!("HTTP {code}"),
                }
            } else if code == 403 || code == 451 {
                ServiceProbe {
                    name: name.into(),
                    host: host.into(),
                    delay_ms: Some(ms),
                    status: "restricted".into(),
                    note: format!("受限 HTTP {code}"),
                }
            } else {
                ServiceProbe {
                    name: name.into(),
                    host: host.into(),
                    delay_ms: Some(ms),
                    status: "good".into(),
                    note: format!("HTTP {code}"),
                }
            }
        }
        Err(_) => ServiceProbe {
            name: name.into(),
            host: host.into(),
            delay_ms: None,
            status: "timeout".into(),
            note: "连接超时".into(),
        },
    }
}

async fn probe_statuspage(client: &reqwest::Client, name: &str, url: &str) -> OfficialServiceStatus {
    let Ok(resp) = client.get(url).send().await else {
        return OfficialServiceStatus {
            name: name.into(),
            ok: false,
            label: "查询超时".into(),
        };
    };
    let Ok(v) = resp.json::<serde_json::Value>().await else {
        return OfficialServiceStatus {
            name: name.into(),
            ok: false,
            label: "解析失败".into(),
        };
    };
    let indicator = v["status"]["indicator"].as_str().unwrap_or("unknown");
    let desc = v["status"]["description"].as_str().unwrap_or("");
    let ok = indicator == "none";
    let label = if ok {
        "全部服务正常".into()
    } else if !desc.is_empty() {
        desc.to_string()
    } else {
        "存在波动".into()
    };
    OfficialServiceStatus {
        name: name.into(),
        ok,
        label,
    }
}

async fn probe_dns_leak(client: &reqwest::Client, proxy_cc: &str) -> DnsLeakResult {
    let token = uuid::Uuid::new_v4().simple().to_string();
    let url = format!("http://{token}.edns.ip-api.com/json");
    let Ok(resp) = client.get(&url).send().await else {
        return DnsLeakResult {
            status: "unknown".into(),
            label: "检测失败".into(),
            dns_ip: String::new(),
            dns_geo: String::new(),
            dns_country_code: String::new(),
            dns_isp: String::new(),
            note: "未能连接 DNS 检测服务".into(),
        };
    };
    let Ok(v) = resp.json::<serde_json::Value>().await else {
        return DnsLeakResult {
            status: "unknown".into(),
            label: "解析异常".into(),
            dns_ip: String::new(),
            dns_geo: String::new(),
            dns_country_code: String::new(),
            dns_isp: String::new(),
            note: "DNS 接口返回格式异常".into(),
        };
    };
    let dns_ip = v["dns"]["ip"].as_str().unwrap_or_default().to_string();
    let dns_geo = v["dns"]["geo"].as_str().unwrap_or_default().to_string();
    if dns_ip.is_empty() {
        return DnsLeakResult {
            status: "unknown".into(),
            label: "未获取".into(),
            dns_ip,
            dns_geo,
            dns_country_code: String::new(),
            dns_isp: String::new(),
            note: "未能识别出口 DNS".into(),
        };
    }

    let mut parts = dns_geo.splitn(2, " - ");
    let country_part = parts.next().unwrap_or_default().trim();
    let isp_part = parts.next().unwrap_or_default().trim().to_string();
    let lower_geo = dns_geo.to_ascii_lowercase();
    let is_cn_dns = country_part.eq_ignore_ascii_case("china")
        || lower_geo.contains("china telecom")
        || lower_geo.contains("china unicom")
        || lower_geo.contains("china mobile")
        || lower_geo.contains("alidns")
        || lower_geo.contains("dnspod");

    let dns_cc = if is_cn_dns {
        "CN".to_string()
    } else if country_part.eq_ignore_ascii_case("taiwan") {
        "TW".to_string()
    } else if country_part.eq_ignore_ascii_case("japan") {
        "JP".to_string()
    } else if country_part.eq_ignore_ascii_case("united states") {
        "US".to_string()
    } else if country_part.eq_ignore_ascii_case("singapore") {
        "SG".to_string()
    } else if country_part.eq_ignore_ascii_case("hong kong") {
        "HK".to_string()
    } else if country_part.eq_ignore_ascii_case("south korea") || country_part.eq_ignore_ascii_case("korea") {
        "KR".to_string()
    } else if country_part.eq_ignore_ascii_case("united kingdom") {
        "GB".to_string()
    } else if country_part.eq_ignore_ascii_case("germany") {
        "DE".to_string()
    } else {
        String::new()
    };

    let proxy_overseas = !proxy_cc.is_empty() && !proxy_cc.eq_ignore_ascii_case("CN");
    if is_cn_dns && proxy_overseas {
        DnsLeakResult {
            status: "warn".into(),
            label: "可能泄露".into(),
            dns_ip,
            dns_geo,
            dns_country_code: dns_cc,
            dns_isp: isp_part,
            note: "海外代理下检测到中国大陆 DNS 出口，建议开启 TUN + DNS 劫持或 fake-ip".into(),
        }
    } else {
        DnsLeakResult {
            status: "safe".into(),
            label: "无国内泄露".into(),
            dns_ip,
            dns_geo,
            dns_country_code: dns_cc,
            dns_isp: isp_part,
            note: "DNS 解析经由安全海外出口，未回落国内运营商 DNS".into(),
        }
    }
}

fn region_blocked_ai(cc: &str) -> bool {
    let c = cc.trim().to_ascii_uppercase();
    matches!(c.as_str(), "CN" | "HK" | "MO" | "RU" | "BY" | "KP" | "IR" | "SY" | "CU" | "")
}

pub async fn run_full_ip_audit(proxy_url: Option<&str>) -> FullIpAuditReport {
    let direct_client = build_client(None, 7).unwrap_or_else(reqwest::Client::new);
    let proxy_client = build_client(proxy_url, 8).unwrap_or_else(reqwest::Client::new);

    // Stage 1: concurrent egress traces + domestic IP + service probes + official status
    let domestic_fut = query_domestic_ip(&direct_client);
    let cf_trace_fut = async {
        match proxy_client
            .get("https://www.cloudflare.com/cdn-cgi/trace")
            .send()
            .await
        {
            Ok(r) => parse_trace(&r.text().await.unwrap_or_default()),
            Err(_) => (String::new(), String::new()),
        }
    };
    let claude_trace_fut = async {
        match proxy_client
            .get("https://claude.ai/cdn-cgi/trace")
            .send()
            .await
        {
            Ok(r) => parse_trace(&r.text().await.unwrap_or_default()),
            Err(_) => (String::new(), String::new()),
        }
    };

    let s_claude_fut = probe_service(
        &proxy_client,
        "claude.ai",
        "claude.ai",
        "https://claude.ai/cdn-cgi/trace",
        true,
    );
    let s_anthropic_fut = probe_service(
        &proxy_client,
        "anthropic.com",
        "api.anthropic.com",
        "https://www.anthropic.com",
        false,
    );
    let s_chatgpt_fut = probe_service(
        &proxy_client,
        "chatgpt.com",
        "chatgpt.com",
        "https://chatgpt.com/cdn-cgi/trace",
        true,
    );
    let s_gemini_fut = probe_service(
        &proxy_client,
        "gemini.google.com",
        "gemini.google.com",
        "https://gemini.google.com",
        false,
    );
    let s_github_fut = probe_service(
        &proxy_client,
        "github.com",
        "github.com",
        "https://github.com",
        false,
    );
    let s_netflix_fut = probe_service(
        &proxy_client,
        "netflix.com",
        "netflix.com",
        "https://www.netflix.com",
        false,
    );

    let st_claude_fut = probe_statuspage(
        &proxy_client,
        "Claude 官方服务",
        "https://status.claude.com/api/v2/status.json",
    );
    let st_openai_fut = probe_statuspage(
        &proxy_client,
        "OpenAI 官方服务",
        "https://status.openai.com/api/v2/status.json",
    );

    let (
        domestic,
        (cf_ip, cf_loc),
        (claude_ip_raw, claude_loc),
        s_claude,
        s_anthropic,
        s_chatgpt,
        s_gemini,
        s_github,
        s_netflix,
        st_claude,
        st_openai,
    ) = tokio::join!(
        domestic_fut,
        cf_trace_fut,
        claude_trace_fut,
        s_claude_fut,
        s_anthropic_fut,
        s_chatgpt_fut,
        s_gemini_fut,
        s_github_fut,
        s_netflix_fut,
        st_claude_fut,
        st_openai_fut,
    );

    let primary_ip = if !claude_ip_raw.is_empty() {
        claude_ip_raw.clone()
    } else {
        cf_ip.clone()
    };

    // Stage 2: enrich primary IP + Cloudflare IP (if different) + DNS leak
    let ip_api_primary_fut = query_ip_api(&proxy_client, Some(&primary_ip));
    let proxycheck_fut = query_proxycheck(&proxy_client, &primary_ip);
    let cf_geo_fut = async {
        if !cf_ip.is_empty() && cf_ip != primary_ip {
            Some(query_ip_api(&proxy_client, Some(&cf_ip)).await)
        } else {
            None
        }
    };
    let dns_fut = probe_dns_leak(&proxy_client, &claude_loc);

    let (ip_api, pc, cf_geo_opt, dns_leak) =
        tokio::join!(ip_api_primary_fut, proxycheck_fut, cf_geo_fut, dns_fut);

    let cc = if !ip_api.country_code.is_empty() {
        ip_api.country_code.clone()
    } else if !pc.country_code.is_empty() {
        pc.country_code.clone()
    } else if !claude_loc.is_empty() {
        claude_loc.clone()
    } else {
        cf_loc.clone()
    };
    let country = if !ip_api.country.is_empty() {
        ip_api.country.clone()
    } else {
        pc.country.clone()
    };
    let city = if !ip_api.city.is_empty() {
        ip_api.city.clone()
    } else {
        pc.city.clone()
    };
    let region = ip_api.region.clone();
    let isp = if !ip_api.isp.is_empty() {
        ip_api.isp.clone()
    } else {
        pc.provider.clone()
    };
    let org = if !ip_api.org.is_empty() {
        ip_api.org.clone()
    } else {
        pc.org.clone()
    };
    let asn = if !ip_api.asn.is_empty() {
        ip_api.asn.clone()
    } else {
        pc.asn.clone()
    };
    let timezone = if !ip_api.timezone.is_empty() {
        ip_api.timezone.clone()
    } else {
        pc.timezone.clone()
    };

    let claude_card = if !primary_ip.is_empty() {
        ExitIpCard {
            ip: primary_ip.clone(),
            country: country.clone(),
            country_code: cc.clone(),
            region: region.clone(),
            city: city.clone(),
            isp: isp.clone(),
            ok: true,
            note: if claude_ip_raw.is_empty() {
                "由代理出口回退".into()
            } else {
                "Claude Trace 实测".into()
            },
        }
    } else {
        empty_exit("无法连接 Claude 出口")
    };

    let cf_card = if !cf_ip.is_empty() {
        if let Some(g) = cf_geo_opt {
            ExitIpCard {
                ip: cf_ip,
                country: g.country,
                country_code: if g.country_code.is_empty() {
                    cf_loc
                } else {
                    g.country_code
                },
                region: g.region,
                city: g.city,
                isp: g.isp,
                ok: true,
                note: "Cloudflare Trace".into(),
            }
        } else {
            ExitIpCard {
                ip: cf_ip,
                country: country.clone(),
                country_code: cc.clone(),
                region: region.clone(),
                city: city.clone(),
                isp: isp.clone(),
                ok: true,
                note: "Cloudflare Trace".into(),
            }
        }
    } else {
        empty_exit("无法连接 Cloudflare")
    };

    let datacenter = ip_api.hosting || pc.hosting;
    let is_vpn = pc.vpn;
    let is_proxy = ip_api.proxy || pc.proxy;
    let is_tor = pc.tor;
    let is_crawler = pc.crawler;
    let is_abuser = pc.abuser;

    let (ip_type_label, ip_type_tag) = if is_tor || is_vpn || is_proxy {
        ("代理 / VPN 风险 IP".to_string(), "proxy".to_string())
    } else if datacenter {
        ("机房托管 IP (Hosting)".to_string(), "datacenter".to_string())
    } else if ip_api.mobile {
        ("移动蜂窝 IP (Mobile)".to_string(), "mobile".to_string())
    } else if pc.business {
        ("商业宽带 IP (Business)".to_string(), "business".to_string())
    } else if !primary_ip.is_empty() {
        ("家庭住宅 IP (ISP)".to_string(), "residential".to_string())
    } else {
        ("未知".to_string(), "unknown".to_string())
    };

    let claude_supported = !region_blocked_ai(&cc);
    let openai_supported = !region_blocked_ai(&cc);
    let gemini_supported = !region_blocked_ai(&cc);

    // Trust score 0..=100
    let trust_score: u8 = if primary_ip.is_empty() {
        0
    } else {
        let mut score: i32 = 100;
        if let Some(r) = pc.risk {
            // Blend proxycheck risk directly
            score -= (r as i32 * 55) / 100;
        }
        if is_tor {
            score -= 55;
        }
        if is_abuser {
            score -= 35;
        }
        if is_vpn {
            score -= 28;
        }
        if is_proxy {
            score -= 22;
        }
        if is_crawler {
            score -= 15;
        }
        if datacenter {
            score -= 20;
        }
        if !claude_supported {
            score -= 35;
        }
        if dns_leak.status == "warn" {
            score -= 6;
        }
        score.clamp(0, 100) as u8
    };

    let (trust_label, trust_desc) = if primary_ip.is_empty() {
        ("未连通".to_string(), "代理出口未连通，请先启动内核并检查当前节点".to_string())
    } else if trust_score >= 90 {
        (
            "极度纯净".to_string(),
            "该 IP 信誉极好，住宅/原生属性优异，高度适配 Claude / ChatGPT / Gemini".to_string(),
        )
    } else if trust_score >= 75 {
        (
            "较为纯净".to_string(),
            "该 IP 整体信誉良好，日常访问 AI 与流媒体稳定可用".to_string(),
        )
    } else if trust_score >= 55 {
        (
            "一般 (机房/商用)".to_string(),
            "检测到机房或商用段特征，高峰期可能触发 Cloudflare 验证或风控".to_string(),
        )
    } else {
        (
            "风险偏高".to_string(),
            "存在高风控地区、代理标记或滥用风险，建议切换住宅/静态 IP 节点".to_string(),
        )
    };

    let risk_score = pc.risk.unwrap_or_else(|| 100u8.saturating_sub(trust_score));

    FullIpAuditReport {
        checked_at: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        domestic: domestic,
        cloudflare: cf_card,
        claude: claude_card,
        trust_score,
        trust_label,
        trust_desc,
        claude_supported,
        openai_supported,
        gemini_supported,
        ip_type_label,
        ip_type_tag,
        asn,
        isp,
        org,
        timezone,
        security: IpSecuritySignals {
            vpn: is_vpn,
            proxy: is_proxy,
            tor: is_tor,
            crawler: is_crawler,
            abuser: is_abuser,
            datacenter,
            risk_score,
        },
        services: vec![s_claude, s_anthropic, s_chatgpt, s_gemini, s_github, s_netflix],
        official_statuses: vec![st_claude, st_openai],
        dns_leak,
    }
}
