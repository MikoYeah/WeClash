use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::models::{AppSettings, OverrideItem, ProfileItem, SavedNetworkProfile};
use crate::profiles;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupProfile {
    pub item: ProfileItem,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupBundle {
    pub version: u32,
    pub exported_at: String,
    pub settings: AppSettings,
    pub profiles: Vec<BackupProfile>,
    pub overrides: Vec<OverrideItem>,
    pub merge_yaml: Option<String>,
    pub script_js: Option<String>,
    #[serde(default)]
    pub saved_networks: Vec<SavedNetworkProfile>,
}

pub fn build_bundle(
    app_dir: &Path,
    settings: &AppSettings,
    profile_list: &[ProfileItem],
    overrides: &[OverrideItem],
) -> Result<String> {
    let mut bundle_profiles = Vec::new();
    for item in profile_list {
        let content = std::fs::read_to_string(&item.file_path).unwrap_or_default();
        bundle_profiles.push(BackupProfile { item: item.clone(), content });
    }
    let read_opt = |name: &str| std::fs::read_to_string(app_dir.join(name)).ok();
    // Redact WebDAV password from exported backup bundle
    let mut safe_settings = settings.clone();
    safe_settings.webdav_password.clear();
    let saved_networks = profiles::load_saved_networks(app_dir);
    let bundle = BackupBundle {
        version: 1,
        exported_at: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        settings: safe_settings,
        profiles: bundle_profiles,
        overrides: overrides.to_vec(),
        merge_yaml: read_opt("merge.yaml"),
        script_js: read_opt("script.js"),
        saved_networks,
    };
    Ok(serde_json::to_string_pretty(&bundle)?)
}

/// Write bundle contents into app_dir; returns (settings, profiles, overrides)
/// for the caller to commit through the normal path.
pub fn restore_bundle(
    app_dir: &Path,
    json: &str,
) -> Result<(AppSettings, Vec<ProfileItem>, Vec<OverrideItem>)> {
    let bundle: BackupBundle =
        serde_json::from_str(json).map_err(|e| anyhow!("备份文件格式错误: {e}"))?;
    if bundle.version != 1 {
        return Err(anyhow!("不支持的备份版本 {}", bundle.version));
    }
    if bundle.profiles.is_empty() {
        return Err(anyhow!("备份中没有配置"));
    }
    let profiles_dir = app_dir.join("profiles");
    std::fs::create_dir_all(&profiles_dir)?;
    let mut restored = Vec::new();
    for bp in &bundle.profiles {
        let safe_id: String = bp
            .item
            .id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        if safe_id.is_empty() {
            return Err(anyhow!("备份中存在无效的配置 id"));
        }
        let path = profiles_dir.join(format!("{safe_id}.yaml"));
        profiles::write_atomic(&path, &bp.content)?;
        let mut item = bp.item.clone();
        item.file_path = path.to_string_lossy().to_string();
        restored.push(item);
    }
    if !restored.iter().any(|p| p.active) {
        restored[0].active = true;
    }
    if let Some(merge) = &bundle.merge_yaml {
        profiles::write_atomic(&app_dir.join("merge.yaml"), merge)?;
    }
    if let Some(script) = &bundle.script_js {
        profiles::write_atomic(&app_dir.join("script.js"), script)?;
    }
    if !bundle.saved_networks.is_empty() {
        profiles::save_saved_networks(app_dir, &bundle.saved_networks)?;
    }
    profiles::save_overrides(app_dir, &bundle.overrides)?;
    Ok((bundle.settings, restored, bundle.overrides))
}

pub fn export_to_downloads(json: &str) -> Result<PathBuf> {
    let dir = dirs::download_dir().ok_or_else(|| anyhow!("找不到下载目录"))?;
    let name = format!(
        "weclash-backup-{}.json",
        chrono::Local::now().format("%Y%m%d-%H%M%S")
    );
    let path = dir.join(name);
    std::fs::write(&path, json)?;
    Ok(path)
}

pub fn latest_download_backup() -> Result<PathBuf> {
    let dir = dirs::download_dir().ok_or_else(|| anyhow!("找不到下载目录"))?;
    let mut candidates: Vec<PathBuf> = std::fs::read_dir(&dir)?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("weclash-backup") && n.to_string_lossy().ends_with(".json"))
        })
        .collect();
    candidates.sort();
    candidates
        .pop()
        .ok_or_else(|| anyhow!("下载目录中没有 weclash-backup*.json"))
}

fn webdav_file_url(base: &str) -> String {
    let base = base.trim().trim_end_matches('/');
    if base.ends_with(".json") {
        base.to_string()
    } else {
        format!("{base}/weclash-backup.json")
    }
}

fn webdav_client(proxy_url: Option<&str>) -> Result<reqwest::Client> {
    let mut b = reqwest::Client::builder()
        .user_agent("WeClash")
        .timeout(std::time::Duration::from_secs(20));
    if let Some(p) = proxy_url {
        if let Ok(proxy) = reqwest::Proxy::all(p) {
            b = b.proxy(proxy);
        }
    }
    Ok(b.build()?)
}

pub async fn webdav_push(settings: &AppSettings, json: String, proxy_url: Option<&str>) -> Result<()> {
    if settings.webdav_url.trim().is_empty() {
        return Err(anyhow!("请先填写 WebDAV 地址"));
    }
    let client = webdav_client(proxy_url)?;
    let resp = client
        .put(webdav_file_url(&settings.webdav_url))
        .basic_auth(&settings.webdav_user, Some(&settings.webdav_password))
        .header("content-type", "application/json")
        .body(json)
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(anyhow!("WebDAV 上传失败: HTTP {}", resp.status()));
    }
    Ok(())
}

pub async fn webdav_pull(settings: &AppSettings, proxy_url: Option<&str>) -> Result<String> {
    if settings.webdav_url.trim().is_empty() {
        return Err(anyhow!("请先填写 WebDAV 地址"));
    }
    let client = webdav_client(proxy_url)?;
    let resp = client
        .get(webdav_file_url(&settings.webdav_url))
        .basic_auth(&settings.webdav_user, Some(&settings.webdav_password))
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(anyhow!("WebDAV 下载失败: HTTP {}", resp.status()));
    }
    Ok(resp.text().await?)
}
