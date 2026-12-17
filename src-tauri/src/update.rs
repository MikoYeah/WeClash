use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const REPO: &str = "MikoYeah/WeClash";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current: String,
    pub latest: String,
    pub has_update: bool,
    pub notes: String,
    pub asset_name: String,
    pub download_url: String,
    #[serde(default)]
    pub checksum_url: Option<String>,
}

fn version_tuple(v: &str) -> Vec<u64> {
    v.trim()
        .trim_start_matches('v')
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse().unwrap_or(0))
        .collect()
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    version_tuple(latest) > version_tuple(current)
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Parse standard `sha256sum` / `shasum -a 256` manifest lines (`<64-hex>  <filename>`).
pub fn parse_sha256_manifest(manifest: &str, asset_name: &str) -> Option<String> {
    let want = asset_name.trim();
    if want.is_empty() {
        return None;
    }
    for line in manifest.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.splitn(2, char::is_whitespace);
        let hash = parts.next()?.trim();
        let rest = parts.next()?.trim().trim_start_matches('*');
        if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        let fname = rest.rsplit(['/', '\\']).next().unwrap_or(rest);
        if fname.eq_ignore_ascii_case(want) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn find_checksum_asset(assets: &[serde_json::Value]) -> Option<String> {
    for asset in assets {
        let name = asset["name"].as_str().unwrap_or_default();
        let lower = name.to_ascii_lowercase();
        if lower == "sha256sums.txt" || lower == "sha256sums" || lower == "checksums.txt" {
            if let Some(url) = asset["browser_download_url"].as_str() {
                if !url.is_empty() {
                    return Some(url.to_string());
                }
            }
        }
    }
    None
}

fn pick_asset(assets: &[serde_json::Value]) -> Option<(String, String)> {
    let want: &[&str] = if cfg!(target_os = "macos") {
        if cfg!(target_arch = "aarch64") {
            &["aarch64", "arm64"]
        } else {
            &["x64", "x86_64"]
        }
    } else if cfg!(target_os = "windows") {
        &["x64", "x86_64"]
    } else {
        &["x86_64", "amd64", "x64"]
    };
    let exts: &[&str] = if cfg!(target_os = "macos") {
        &[".dmg", ".app.tar.gz", ".zip"]
    } else if cfg!(target_os = "windows") {
        &[".exe", ".msi"]
    } else {
        &[".appimage", ".deb"]
    };
    let mut fallback = None;
    for asset in assets {
        let name = asset["name"].as_str().unwrap_or_default();
        let url = asset["browser_download_url"].as_str().unwrap_or_default();
        let lower = name.to_ascii_lowercase();
        if !exts.iter().any(|e| lower.ends_with(e)) {
            continue;
        }
        if want.iter().any(|w| lower.contains(w)) {
            return Some((name.to_string(), url.to_string()));
        }
        if fallback.is_none() {
            fallback = Some((name.to_string(), url.to_string()));
        }
    }
    fallback
}

fn build_http_client(proxy_url: Option<&str>, timeout_secs: u64) -> Result<reqwest::Client> {
    let mut b = reqwest::Client::builder()
        .user_agent("WeClash")
        .timeout(std::time::Duration::from_secs(timeout_secs));
    if let Some(p) = proxy_url {
        if let Ok(proxy) = reqwest::Proxy::all(p) {
            b = b.proxy(proxy);
        }
    }
    Ok(b.build()?)
}

pub async fn check_update(proxy_url: Option<&str>) -> Result<UpdateInfo> {
    let client = build_http_client(proxy_url, 15)?;
    let resp = client
        .get(format!("https://api.github.com/repos/{REPO}/releases/latest"))
        .send()
        .await?;
    let release: serde_json::Value = if resp.status().as_u16() == 404 {
        let list_resp = client
            .get(format!("https://api.github.com/repos/{REPO}/releases?per_page=1"))
            .send()
            .await?;
        if !list_resp.status().is_success() {
            return Ok(UpdateInfo {
                current: CURRENT_VERSION.into(),
                latest: CURRENT_VERSION.into(),
                has_update: false,
                notes: "暂无已发布的 Release".into(),
                asset_name: String::new(),
                download_url: String::new(),
                checksum_url: None,
            });
        }
        let arr: Vec<serde_json::Value> = list_resp.json().await.unwrap_or_default();
        match arr.into_iter().next() {
            Some(r) => r,
            None => {
                return Ok(UpdateInfo {
                    current: CURRENT_VERSION.into(),
                    latest: CURRENT_VERSION.into(),
                    has_update: false,
                    notes: "暂无已发布的 Release".into(),
                    asset_name: String::new(),
                    download_url: String::new(),
                    checksum_url: None,
                });
            }
        }
    } else if !resp.status().is_success() {
        return Err(anyhow!("检查更新失败: HTTP {}", resp.status()));
    } else {
        resp.json().await?
    };
    let latest = release["tag_name"].as_str().unwrap_or_default().to_string();
    let assets = release["assets"].as_array().cloned().unwrap_or_default();
    let (asset_name, download_url) = pick_asset(&assets).unwrap_or_default();
    let checksum_url = find_checksum_asset(&assets);
    Ok(UpdateInfo {
        current: CURRENT_VERSION.into(),
        has_update: is_newer(&latest, CURRENT_VERSION) && !download_url.is_empty(),
        latest: latest.trim_start_matches('v').to_string(),
        notes: release["body"].as_str().unwrap_or_default().to_string(),
        asset_name,
        download_url,
        checksum_url,
    })
}

#[cfg(target_os = "macos")]
fn current_app_bundle_path() -> std::path::PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        for anc in exe.ancestors() {
            if anc.extension().is_some_and(|e| e == "app") {
                return anc.to_path_buf();
            }
        }
    }
    std::path::PathBuf::from("/Applications/WeClash.app")
}

/// Download the release asset, verify SHA-256 when `SHA256SUMS.txt` is published,
/// and stage installation. On macOS the app bundle is swapped by a detached script
/// after this process exits; the caller should exit the app right after this returns Ok.
pub async fn download_and_stage(info: &UpdateInfo, proxy_url: Option<&str>) -> Result<String> {
    if info.download_url.is_empty() {
        return Err(anyhow!("没有可下载的更新包"));
    }
    let client = build_http_client(proxy_url, 120)?;
    let bytes = client
        .get(&info.download_url)
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;

    let mut verified_tag = "";
    if let Some(ref c_url) = info.checksum_url {
        let manifest = client
            .get(c_url)
            .send()
            .await
            .map_err(|e| anyhow!("下载 SHA256SUMS.txt 校验清单失败: {e}"))?
            .error_for_status()
            .map_err(|e| anyhow!("获取校验清单失败: {e}"))?
            .text()
            .await?;
        let expected = parse_sha256_manifest(&manifest, &info.asset_name)
            .ok_or_else(|| anyhow!("校验清单中未找到 {} 的 SHA-256 记录，已中止安装", info.asset_name))?;
        let actual = sha256_hex(&bytes);
        if actual != expected {
            return Err(anyhow!(
                "安装包 SHA-256 校验失败，已拒绝安装（期望 {}…，实际 {}…）",
                &expected[..12],
                &actual[..12]
            ));
        }
        verified_tag = "（SHA-256 校验通过）";
    }

    let dir = std::env::temp_dir().join("weclash-update");
    std::fs::create_dir_all(&dir)?;
    let file = dir.join(&info.asset_name);
    std::fs::write(&file, &bytes)?;

    #[cfg(target_os = "macos")]
    {
        use std::process::Command;
        let mount = dir.join("mnt");
        std::fs::create_dir_all(&mount)?;
        let status = Command::new("hdiutil")
            .args(["attach", "-nobrowse", "-mountpoint"])
            .arg(&mount)
            .arg(&file)
            .status()?;
        if !status.success() {
            return Err(anyhow!("挂载更新镜像失败"));
        }
        let app = std::fs::read_dir(&mount)?
            .flatten()
            .map(|e| e.path())
            .find(|p| p.extension().is_some_and(|e| e == "app"))
            .ok_or_else(|| anyhow!("更新包中没有 .app"))?;
        let staging = dir.join("WeClash.app");
        let _ = std::fs::remove_dir_all(&staging);
        let ok = Command::new("ditto").arg(&app).arg(&staging).status()?.success();
        let _ = Command::new("hdiutil").args(["detach"]).arg(&mount).status();
        if !ok {
            return Err(anyhow!("解压更新包失败"));
        }
        // Detached swap script: waits for this process to exit, replaces current .app bundle, relaunches.
        let target_app = current_app_bundle_path();
        let src_escaped = staging.to_string_lossy().replace('\'', "'\\''");
        let dst_escaped = target_app.to_string_lossy().replace('\'', "'\\''");
        let script = format!(
            "sleep 1; rm -rf '{dst}'; ditto '{src}' '{dst}'; open '{dst}'",
            src = src_escaped,
            dst = dst_escaped
        );
        Command::new("sh").args(["-c", &script]).spawn()?;
        Ok(format!("更新已下载{verified_tag}，应用将重启完成安装"))
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new(&file).args(["/S"]).spawn()?;
        Ok(format!("安装程序已启动{verified_tag}"))
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(appimage) = std::env::var("APPIMAGE") {
            std::fs::copy(&file, &appimage)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&appimage, std::fs::Permissions::from_mode(0o755));
            }
            std::process::Command::new(&appimage).spawn()?;
            Ok(format!("更新已安装{verified_tag}，应用将重启"))
        } else {
            Ok(format!("更新包已下载到 {}{verified_tag}", file.display()))
        }
    }
}
