mod audit;
mod autostart;
mod backup;
mod core;
mod helper;
mod icons;
mod models;
mod profiles;
mod sysproxy;
mod tray;
mod tun;
mod update;

use core::CoreManager;
use models::{
    AppSettings, AppStateSnapshot, CoreStatus, DiagnosticItem, InstalledApp, IpHealthReport,
    NetworkGuardResult, NetworkLockEvent, OverrideItem, ProfileItem, ProfileNodeSummary,
    RepairNetworkResult, SavedNetworkProfile, SiteLatency,
};
use parking_lot::Mutex;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Instant;
use tauri::{Emitter, Manager, RunEvent, State};

pub struct SharedState {
    op: Mutex<()>,
    pub app_dir: PathBuf,
    pub settings: Mutex<AppSettings>,
    pub profiles: Mutex<Vec<ProfileItem>>,
    pub overrides: Mutex<Vec<OverrideItem>>,
    pub saved_networks: Mutex<Vec<SavedNetworkProfile>>,
    pub core: CoreManager,
    pub cached_binary: Mutex<Option<(Option<PathBuf>, String)>>,
    pub lock_heal_count: AtomicU32,
    pub shutting_down: AtomicBool,
}

impl SharedState {
    fn active_saved_network(&self) -> Option<SavedNetworkProfile> {
        let active_id = self.settings.lock().active_saved_network_id.clone();
        let list = self.saved_networks.lock();
        if let Some(ref id) = active_id {
            if let Some(hit) = list.iter().find(|p| &p.id == id) {
                return Some(hit.clone());
            }
        }
        list.first().cloned()
    }

    fn local_proxy_url(&self) -> Option<String> {
        let s = self.settings.lock();
        if !s.demo_mode && CoreManager::is_port_listening(s.mixed_port) {
            Some(format!("http://127.0.0.1:{}", s.mixed_port))
        } else {
            None
        }
    }
    fn binary_info(&self) -> (Option<PathBuf>, String) {
        let mut cache = self.cached_binary.lock();
        if let Some(ref hit) = *cache {
            return hit.clone();
        }
        let bin = CoreManager::find_binary(&self.app_dir);
        let version = bin
            .as_ref()
            .map(|p| CoreManager::detect_version(p))
            .unwrap_or_else(|| "未安装（演示模式）".into());
        let res = (bin, version);
        *cache = Some(res.clone());
        res
    }

    fn snapshot(&self) -> AppStateSnapshot {
        let mut settings = self.settings.lock().clone();
        let live_cfg = if !settings.demo_mode {
            CoreManager::probe_live_config(settings.controller_port, &settings.controller_secret)
        } else {
            None
        };
        let core_running = self.core.is_running()
            || (!settings.demo_mode
                && (live_cfg.is_some() || CoreManager::is_port_listening(settings.controller_port)));

        if !settings.demo_mode {
            let os_proxy = sysproxy::capture_current_os_proxy();
            let os_proxy_active =
                os_proxy.http_enabled || os_proxy.https_enabled || os_proxy.socks_enabled;
            if core_running {
                if let Some(ref lc) = live_cfg {
                    settings.mode = lc.mode.clone();
                    settings.allow_lan = lc.allow_lan;
                    settings.ipv6 = lc.ipv6;
                    settings.tun.enable = lc.tun_enable;
                }
                settings.sysproxy = os_proxy_active;
            } else {
                settings.tun.enable = false;
                settings.sysproxy = os_proxy_active;
            }
        }

        let profiles = self.profiles.lock().clone();
        let overrides = self.overrides.lock().clone();
        let (bin, version) = self.binary_info();
        let tun_helper_installed = tun::is_tun_helper_installed(&self.app_dir, bin.as_ref());
        let tun_helper_needs_update = helper::needs_update(bin.as_ref());

        let geo_path = self.app_dir.join("Country.mmdb");
        let geo_updated_at = std::fs::metadata(&geo_path)
            .and_then(|m| m.modified())
            .ok()
            .map(|t| {
                let dt: chrono::DateTime<chrono::Local> = t.into();
                dt.format("%Y-%m-%d %H:%M").to_string()
            })
            .unwrap_or_else(|| "未下载".into());

        let core = CoreStatus {
            running: core_running,
            adopted: self.core.is_adopted(),
            binary_found: bin.is_some(),
            binary_path: bin.map(|p| p.to_string_lossy().to_string()),
            version,
            controller_url: format!("http://127.0.0.1:{}", settings.controller_port),
            controller_secret: settings.controller_secret.clone(),
            tun_helper_installed,
            tun_helper_needs_update,
            geo_updated_at,
            platform: std::env::consts::OS.into(),
            arch: std::env::consts::ARCH.into(),
        };
        let (active_groups, active_nodes, active_rules) =
            profiles::parse_active_profile_preview(&self.app_dir, &profiles, &settings, &overrides);

        let saved_networks = self.saved_networks.lock().clone();
        let saved_network = settings
            .active_saved_network_id
            .as_ref()
            .and_then(|id| saved_networks.iter().find(|p| &p.id == id))
            .or_else(|| saved_networks.first())
            .cloned();

        AppStateSnapshot {
            settings,
            core,
            profiles,
            overrides,
            active_groups,
            active_nodes,
            active_rules,
            saved_network,
            saved_networks,
            lock_heal_count: self.lock_heal_count.load(Ordering::Relaxed),
        }
    }

    fn apply_proxy(&self, settings: &AppSettings) -> anyhow::Result<Vec<String>> {
        let core_alive = self.core.is_running()
            || CoreManager::is_port_listening(settings.controller_port);
        if !settings.sysproxy || settings.demo_mode || !core_alive {
            return sysproxy::restore_owned(&self.app_dir);
        }
        let result =
            sysproxy::set_system_proxy(true, "127.0.0.1", settings.mixed_port, &settings.bypass)?;
        if !result.verified || result.warning.is_some() {
            anyhow::bail!(
                "{}",
                result.warning.unwrap_or_else(|| "系统代理未生效".into())
            );
        }
        Ok(result.services)
    }

    fn shutdown(&self) -> anyhow::Result<Vec<String>> {
        self.shutting_down.store(true, Ordering::SeqCst);
        let s = {
            let mut lock = self.settings.lock();
            lock.network_lock_enabled = false;
            lock.clone()
        };
        let restored = sysproxy::restore_owned(&self.app_dir);
        self.core
            .stop_all(&self.app_dir, s.controller_port, &s.controller_secret)?;
        restored
    }

    // All mutations are serialized, including the rollback of disk and OS state.
    fn commit(&self, next:AppSettings, list:Vec<ProfileItem>, ovs:Vec<OverrideItem>, start:bool) -> Result<AppStateSnapshot,String>{
        let old=self.settings.lock().clone();
        let old_list=self.profiles.lock().clone();
        let old_ovs=self.overrides.lock().clone();
        let dir=&self.app_dir;
        let runtime=dir.join("runtime.yaml");
        let previous=std::fs::read_to_string(&runtime).ok();
        let was_running = self.core.is_running()
            || (!old.demo_mode && CoreManager::is_port_listening(old.controller_port));
        let run=!next.demo_mode && (start || was_running);
        let ports_changed = old.controller_port != next.controller_port || old.mixed_port != next.mixed_port;
        let tun_changed = old.tun.enable != next.tun.enable;
        // Turning TUN OFF (or re-enabling TUN on an already helper-managed root core) can be done
        // live via mihomo REST API without killing/respawning across UIDs (which triggers macOS
        // cross-UID TIME_WAIT EADDRINUSE on 127.0.0.1:9097).
        let can_hot_toggle_tun = was_running
            && !ports_changed
            && tun_changed
            && (!next.tun.enable || self.core.is_helper_managed());
        let restart = ports_changed || (tun_changed && !can_hot_toggle_tun);
        let mut touched=false;
        let mut proxy_changed=false;
        let mut saving=false;
        let result=(|| -> anyhow::Result<()> {
            if next.mixed_port==0 || next.mixed_port==next.controller_port {anyhow::bail!("代理端口无效或与控制端口冲突");}
            if run && next.tun.enable && !tun::is_tun_helper_installed(dir,self.binary_info().0.as_ref()) {
                anyhow::bail!("请先在设置中启用 TUN 授权");
            }
            if !next.demo_mode {
                profiles::build_runtime_config(dir,&next,&list,&ovs)?;
            }
            let changed=std::fs::read_to_string(&runtime).ok()!=previous;
            if run && (!was_running || restart) {
                touched=true;
                self.core.start(dir,&runtime,next.controller_port,next.mixed_port,&next.controller_secret)?;
            } else if run && (changed || start || can_hot_toggle_tun) {
                touched=true;
                CoreManager::reload_via_api(next.controller_port,&next.controller_secret,&runtime)?;
                if tun_changed {
                    CoreManager::patch_tun_via_api(next.controller_port, &next.controller_secret, next.tun.enable)?;
                    if next.tun.enable {
                        let live_tun = CoreManager::probe_live_config(next.controller_port, &next.controller_secret)
                            .map(|c| c.tun_enable)
                            .unwrap_or(false);
                        if !live_tun {
                            self.core.start(dir,&runtime,next.controller_port,next.mixed_port,&next.controller_secret)?;
                        }
                    }
                }
            } else if !run && was_running {
                touched=true;
                self.core.stop_all(dir,old.controller_port,&old.controller_secret)?;
            }
            if (run || was_running) && (start || old.sysproxy!=next.sysproxy || old.bypass!=next.bypass || restart || tun_changed || was_running!=run) {
                proxy_changed=true;
                self.apply_proxy(&next)?;
            }
            saving=true;
            profiles::save_settings(dir,&next)?;
            profiles::save_profiles(dir,&list)?;
            profiles::save_overrides(dir,&ovs)?;
            if old.auto_launch!=next.auto_launch {autostart::set_auto_launch(next.auto_launch)?;}
            Ok(())
        })();
        if let Err(err)=result {
            let mut failures=Vec::new();
            let mut check=|r:anyhow::Result<()>|if let Err(e)=r{failures.push(e.to_string())};
            if let Some(yaml)=previous {
                if std::fs::read_to_string(&runtime).ok().as_ref()!=Some(&yaml) {check(profiles::write_atomic(&runtime,&yaml));}
            } else if runtime.exists(){check(std::fs::remove_file(&runtime).map_err(Into::into));}
            if touched {
                if was_running {
                    if restart || !self.core.is_running() { check(self.core.start(dir,&runtime,old.controller_port,old.mixed_port,&old.controller_secret)); }
                    else { check(CoreManager::reload_via_api(old.controller_port,&old.controller_secret,&runtime)); }
                } else {self.core.stop();}
            }
            if proxy_changed || touched {check(self.apply_proxy(&old).map(|_|()));}
            if saving {
                check(profiles::save_settings(dir,&old));
                check(profiles::save_profiles(dir,&old_list));
                check(profiles::save_overrides(dir,&old_ovs));
            }
            return Err(if failures.is_empty(){err.to_string()} else {format!("{err}；恢复失败 {}",failures.join("，"))});
        }
        *self.settings.lock()=next;
        *self.profiles.lock()=list;
        *self.overrides.lock()=ovs;
        Ok(self.snapshot())
    }

    fn configure(&self, next:AppSettings,start:bool)->Result<AppStateSnapshot,String>{
        let list=self.profiles.lock().clone();
        let ovs=self.overrides.lock().clone();
        self.commit(next,list,ovs,start)
    }

    fn change_profiles(&self,list:Vec<ProfileItem>)->Result<AppStateSnapshot,String>{
        let settings=self.settings.lock().clone();
        let ovs=self.overrides.lock().clone();
        self.commit(settings,list,ovs,false)
    }
}

fn present_main_window(app: &tauri::AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = app.run_on_main_thread(|| {
            use objc2_app_kit::NSApplication;
            use objc2_foundation::MainThreadMarker;
            if let Some(mtm) = MainThreadMarker::new() {
                let ns_app = NSApplication::sharedApplication(mtm);
                #[allow(deprecated)]
                ns_app.activateIgnoringOtherApps(true);
            }
        });
    }
}

#[tauri::command]
fn show_main_window(app: tauri::AppHandle, state: State<'_, SharedState>) {
    let silent = state.settings.lock().silent_start;
    if !silent {
        present_main_window(&app);
    }
}

#[tauri::command]
async fn get_app_state(state: State<'_, SharedState>) -> Result<AppStateSnapshot,String> {
    let _guard=state.op.lock();
    if !state.core.is_running() && CoreManager::owns_session(&state.app_dir) {
        state.shutdown().map_err(|e|e.to_string())?;
    }
    Ok(state.snapshot())
}

#[tauri::command]
async fn start_core(state:State<'_,SharedState>)->Result<AppStateSnapshot,String>{
    let _guard=state.op.lock();
    let mut s=state.settings.lock().clone();
    if s.demo_mode{return Err("当前处于演示模式".into());}
    if !s.tun.enable {s.sysproxy=true;}
    state.configure(s,true)
}

#[tauri::command]
async fn force_repair_network(state:State<'_,SharedState>)->Result<RepairNetworkResult,String>{
    let _guard=state.op.lock();
    let mut s=state.settings.lock().clone();
    if s.demo_mode{return Err("当前处于演示模式".into());}
    let core_restarted=!state.core.is_running();
    if !s.tun.enable {s.sysproxy=true;}
    let snapshot=state.configure(s.clone(),true)?;
    let dns_flushed=sysproxy::flush_dns_cache();
    let proxy_port_listening=CoreManager::is_port_listening(s.mixed_port);
    let sysproxy_verified=!s.sysproxy || sysproxy::inspect_system_proxy("127.0.0.1",s.mixed_port).http_ok;
    let summary=format!("内核{}，代理端口{}，DNS 缓存{}",if core_restarted{"已启动"}else{"已重载"},if proxy_port_listening{"正常"}else{"未监听"},if dns_flushed{"已刷新"}else{"刷新失败"});
    Ok(RepairNetworkResult{snapshot,core_restarted,proxy_port_listening,sysproxy_verified,configured_services:vec![],dns_flushed,summary})
}

#[tauri::command]
async fn force_reset_network(state:State<'_,SharedState>)->Result<RepairNetworkResult,String>{
    let _guard=state.op.lock();
    let mut s = state.settings.lock().clone();
    if s.demo_mode {
        return Err("当前处于演示模式".into());
    }
    s.network_lock_enabled = false;
    *state.settings.lock() = s.clone();
    let configured_services = state.shutdown().map_err(|e| e.to_string())?;
    state.shutting_down.store(false, Ordering::SeqCst);
    s.sysproxy = false;
    s.tun.enable = false;
    s.network_lock_enabled = false;
    profiles::save_settings(&state.app_dir, &s).map_err(|e| e.to_string())?;
    *state.settings.lock() = s;
    let _ = sysproxy::reset_all_system_proxies();
    let dns_flushed = sysproxy::flush_dns_cache();
    let summary = format!(
        "已停止内核并清空系统代理（已自动解除网络锁定），DNS 缓存{}",
        if dns_flushed { "已刷新" } else { "刷新失败" }
    );
    Ok(RepairNetworkResult {
        snapshot: state.snapshot(),
        core_restarted: false,
        proxy_port_listening: false,
        sysproxy_verified: true,
        configured_services,
        dns_flushed,
        summary,
    })
}

#[tauri::command]
async fn stop_core(state: State<'_, SharedState>) -> Result<AppStateSnapshot, String> {
    let _guard = state.op.lock();
    {
        let mut s = state.settings.lock();
        s.network_lock_enabled = false;
        let _ = profiles::save_settings(&state.app_dir, &s);
    }
    state.shutdown().map_err(|e| e.to_string())?;
    state.shutting_down.store(false, Ordering::SeqCst);
    Ok(state.snapshot())
}

#[tauri::command]
async fn set_network_lock(
    state: State<'_, SharedState>,
    enabled: bool,
) -> Result<AppStateSnapshot, String> {
    let _guard = state.op.lock();
    if enabled {
        let saved = state
            .active_saved_network()
            .ok_or_else(|| "请先保存一份常用网络后再开启锁定".to_string())?;
        let _ = sysproxy::apply_saved_os_proxy(&saved.os_proxy, &saved.bypass);
    }
    {
        let mut s = state.settings.lock();
        s.network_lock_enabled = enabled;
        profiles::save_settings(&state.app_dir, &s).map_err(|e| e.to_string())?;
    }
    Ok(state.snapshot())
}

#[tauri::command]
fn set_config_locked(
    state: State<'_, SharedState>,
    locked: bool,
) -> Result<AppStateSnapshot, String> {
    let _guard = state.op.lock();
    {
        let mut s = state.settings.lock();
        s.config_locked = locked;
        profiles::save_settings(&state.app_dir, &s).map_err(|e| e.to_string())?;
    }
    Ok(state.snapshot())
}

async fn quick_connectivity_probe(mixed_port: u16, core_running: bool) -> (bool, bool) {
    let direct_client = reqwest::Client::builder()
        .no_proxy()
        .user_agent("WeClash/0.1")
        .timeout(std::time::Duration::from_secs(4))
        .build();
    let mut proxy_builder = reqwest::Client::builder()
        .user_agent("WeClash/0.1")
        .timeout(std::time::Duration::from_secs(4));
    if core_running {
        if let Ok(p) = reqwest::Proxy::all(format!("http://127.0.0.1:{}", mixed_port)) {
            proxy_builder = proxy_builder.proxy(p);
        }
    }
    let proxy_client = proxy_builder.build();

    let domestic_fut = async {
        let Ok(c) = direct_client else { return false };
        c.head("https://www.baidu.com")
            .send()
            .await
            .map(|r| r.status().as_u16() < 500)
            .unwrap_or(false)
    };
    let overseas_fut = async {
        let Ok(c) = proxy_client else { return false };
        c.get("https://www.gstatic.com/generate_204")
            .send()
            .await
            .map(|r| r.status().as_u16() < 500)
            .unwrap_or(false)
    };
    tokio::join!(domestic_fut, overseas_fut)
}

#[tauri::command]
fn save_current_network(
    state: State<'_, SharedState>,
    name: Option<String>,
    overwrite_id: Option<String>,
) -> Result<AppStateSnapshot, String> {
    let _guard = state.op.lock();
    let settings = state.settings.lock().clone();
    let os_proxy = sysproxy::capture_current_os_proxy();

    let mut tags: Vec<String> = Vec::new();
    if settings.tun.enable {
        tags.push(format!("TUN({})", settings.tun.stack));
    }
    if os_proxy.http_enabled && !os_proxy.http_host.is_empty() && os_proxy.http_port > 0 {
        tags.push(format!("系统代理 {}:{}", os_proxy.http_host, os_proxy.http_port));
    } else if settings.sysproxy {
        tags.push(format!("系统代理 :{}", settings.mixed_port));
    }
    if let Some((_, node)) = settings.selected_proxies.iter().next() {
        tags.push(node.clone());
    }
    if tags.is_empty() {
        tags.push(format!("端口 :{}", settings.mixed_port));
    }

    let mut list = state.saved_networks.lock();
    let chosen_id: String;
    if let Some(ref oid) = overwrite_id {
        if let Some(existing) = list.iter_mut().find(|p| &p.id == oid) {
            if let Some(ref n) = name {
                let trimmed = n.trim();
                if !trimmed.is_empty() {
                    existing.name = trimmed.to_string();
                }
            }
            existing.saved_at = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
            existing.summary = tags.join(" · ");
            existing.mode = settings.mode.clone();
            existing.mixed_port = settings.mixed_port;
            existing.sysproxy = settings.sysproxy;
            existing.bypass = settings.bypass.clone();
            existing.tun = settings.tun.clone();
            existing.dns = settings.dns.clone();
            existing.chained_proxies = settings.chained_proxies.clone();
            existing.browser_routes = settings.browser_routes.clone();
            existing.selected_proxies = settings.selected_proxies.clone();
            existing.os_proxy = os_proxy;
            chosen_id = existing.id.clone();
        } else {
            return Err("指定的常用网络不存在".into());
        }
    } else {
        let trimmed_name = name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("常用网络 {}", list.len() + 1));
        chosen_id = format!("net-{}", &uuid::Uuid::new_v4().to_string()[..8]);
        list.push(SavedNetworkProfile {
            id: chosen_id.clone(),
            name: trimmed_name,
            saved_at: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
            summary: tags.join(" · "),
            mode: settings.mode.clone(),
            mixed_port: settings.mixed_port,
            sysproxy: settings.sysproxy,
            bypass: settings.bypass.clone(),
            tun: settings.tun.clone(),
            dns: settings.dns.clone(),
            chained_proxies: settings.chained_proxies.clone(),
            browser_routes: settings.browser_routes.clone(),
            selected_proxies: settings.selected_proxies.clone(),
            os_proxy,
        });
    }

    profiles::save_saved_networks(&state.app_dir, &list).map_err(|e| e.to_string())?;
    drop(list);
    {
        let mut s = state.settings.lock();
        s.active_saved_network_id = Some(chosen_id);
        profiles::save_settings(&state.app_dir, &s).map_err(|e| e.to_string())?;
    }
    Ok(state.snapshot())
}

#[tauri::command]
fn select_saved_network(
    state: State<'_, SharedState>,
    id: String,
) -> Result<AppStateSnapshot, String> {
    let _guard = state.op.lock();
    let exists = state.saved_networks.lock().iter().any(|p| p.id == id);
    if !exists {
        return Err("常用网络不存在".into());
    }
    {
        let mut s = state.settings.lock();
        s.active_saved_network_id = Some(id);
        profiles::save_settings(&state.app_dir, &s).map_err(|e| e.to_string())?;
    }
    Ok(state.snapshot())
}

#[tauri::command]
fn rename_saved_network(
    state: State<'_, SharedState>,
    id: String,
    name: String,
) -> Result<AppStateSnapshot, String> {
    let _guard = state.op.lock();
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("名称不能为空".into());
    }
    let mut list = state.saved_networks.lock();
    let Some(slot) = list.iter_mut().find(|p| p.id == id) else {
        return Err("常用网络不存在".into());
    };
    slot.name = trimmed.to_string();
    profiles::save_saved_networks(&state.app_dir, &list).map_err(|e| e.to_string())?;
    drop(list);
    Ok(state.snapshot())
}

#[tauri::command]
fn delete_saved_network(
    state: State<'_, SharedState>,
    id: String,
) -> Result<AppStateSnapshot, String> {
    let _guard = state.op.lock();
    let mut list = state.saved_networks.lock();
    list.retain(|p| p.id != id);
    let next_active = list.first().map(|p| p.id.clone());
    profiles::save_saved_networks(&state.app_dir, &list).map_err(|e| e.to_string())?;
    drop(list);
    {
        let mut s = state.settings.lock();
        if s.active_saved_network_id.as_deref() == Some(id.as_str()) {
            s.active_saved_network_id = next_active;
        }
        if s.active_saved_network_id.is_none() {
            s.network_lock_enabled = false;
            s.network_guard_enabled = false;
        }
        profiles::save_settings(&state.app_dir, &s).map_err(|e| e.to_string())?;
    }
    Ok(state.snapshot())
}

#[tauri::command]
async fn check_and_restore_saved_network(
    app: tauri::AppHandle,
    state: State<'_, SharedState>,
    force: Option<bool>,
    target_id: Option<String>,
) -> Result<NetworkGuardResult, String> {
    let saved = if let Some(ref tid) = target_id {
        let hit = state
            .saved_networks
            .lock()
            .iter()
            .find(|p| &p.id == tid)
            .cloned()
            .ok_or_else(|| "指定的常用网络不存在".to_string())?;
        {
            let mut s = state.settings.lock();
            s.active_saved_network_id = Some(tid.clone());
            let _ = profiles::save_settings(&state.app_dir, &s);
        }
        hit
    } else {
        state
            .active_saved_network()
            .ok_or_else(|| "还没有保存常用网络，请先点击「保存当前网络」".to_string())?
    };

    let force_restore = force.unwrap_or(false);
    let mut steps: Vec<String> = Vec::new();

    // Stage 1: Check current connectivity (unless forced)
    let _ = app.emit("network-guard-stage", "checking");
    let (cur_mixed, cur_ctrl) = {
        let s = state.settings.lock();
        (s.mixed_port, s.controller_port)
    };
    let core_alive =
        CoreManager::is_port_listening(cur_ctrl) && CoreManager::is_port_listening(cur_mixed);

    if !force_restore && core_alive {
        let (dom_ok, over_ok) = quick_connectivity_probe(cur_mixed, true).await;
        if dom_ok && over_ok {
            steps.push("国内与海外连通性检测：均正常 ✓".into());
            let _ = app.emit("network-guard-stage", "done");
            return Ok(NetworkGuardResult {
                snapshot: state.snapshot(),
                network_was_healthy: true,
                restored: false,
                verified: true,
                steps,
                summary: "当前网络畅通（国内与海外均正常），常用网络守护已就绪".into(),
            });
        }
        steps.push(format!(
            "检测到网络异常（国内:{} / 海外:{}），准备清理并恢复",
            if dom_ok { "通" } else { "断" },
            if over_ok { "通" } else { "断" }
        ));
    } else if !force_restore {
        steps.push("检测到代理内核未运行，准备清理并恢复常用网络".into());
    } else {
        steps.push("开始手动清理网络并恢复为常用网络状态".into());
    }

    // Stage 2: Clean broken proxies, stale core, & DNS cache
    let _ = app.emit("network-guard-stage", "cleaning");
    let restored_settings = {
        let _guard = state.op.lock();
        let _ = sysproxy::reset_all_system_proxies();
        let _ = sysproxy::flush_dns_cache();
        let cur = state.settings.lock().clone();
        let _ = state
            .core
            .stop_all(&state.app_dir, cur.controller_port, &cur.controller_secret);
        steps.push("已清理异常代理、停止旧内核并刷新 DNS 缓存".into());

        // Stage 3: Restore SavedNetworkProfile 1:1
        let _ = app.emit("network-guard-stage", "restoring");
        let mut next = state.settings.lock().clone();
        next.demo_mode = false;
        next.mode = saved.mode.clone();
        next.mixed_port = saved.mixed_port;
        next.sysproxy = saved.sysproxy;
        next.bypass = saved.bypass.clone();
        next.tun = saved.tun.clone();
        next.dns = saved.dns.clone();
        next.chained_proxies = saved.chained_proxies.clone();
        next.browser_routes = saved.browser_routes.clone();
        next.selected_proxies = saved.selected_proxies.clone();
        let (bin, _) = state.binary_info();
        if next.tun.enable && !tun::is_tun_helper_installed(&state.app_dir, bin.as_ref()) {
            next.tun.enable = false;
        }

        let profiles_list = state.profiles.lock().clone();
        let overrides_list = state.overrides.lock().clone();
        let runtime = profiles::build_runtime_config(
            &state.app_dir,
            &next,
            &profiles_list,
            &overrides_list,
        )
        .map_err(|e| format!("重建运行配置失败: {}", e))?;

        state
            .core
            .start(&state.app_dir, &runtime, next.controller_port, next.mixed_port, &next.controller_secret)
            .map_err(|e| e.to_string())?;
        steps.push(format!("已按常用配置启动内核（:{} 监听正常）", next.mixed_port));

        let applied_svcs = sysproxy::apply_saved_os_proxy(&saved.os_proxy, &next.bypass)
            .map_err(|e| e.to_string())?;
        let _ = sysproxy::flush_dns_cache();
        steps.push(format!("已还原系统代理 [{}]", applied_svcs.join("、")));

        profiles::save_settings(&state.app_dir, &next).map_err(|e| e.to_string())?;
        *state.settings.lock() = next.clone();
        next
    };

    // Stage 4: Re-verify connectivity after brief settle
    let _ = app.emit("network-guard-stage", "verifying");
    tokio::time::sleep(std::time::Duration::from_millis(700)).await;
    let (dom_after, over_after) =
        quick_connectivity_probe(restored_settings.mixed_port, true).await;
    let verified = dom_after && over_after;
    steps.push(format!(
        "恢复校验：国内 {} · 海外 {}",
        if dom_after { "正常 ✓" } else { "超时" },
        if over_after { "正常 ✓" } else { "超时" }
    ));

    let _ = app.emit("network-guard-stage", "done");

    let summary = if verified {
        format!("已清理并恢复为常用网络（{}），验证双通 ✓", saved.summary)
    } else if dom_after {
        format!("已还原常用网络（{}），国内已通，海外节点正在建连", saved.summary)
    } else {
        format!("已还原常用网络（{}），请检查 Wi-Fi 或节点状态", saved.summary)
    };

    Ok(NetworkGuardResult {
        snapshot: state.snapshot(),
        network_was_healthy: false,
        restored: true,
        verified,
        steps,
        summary,
    })
}

#[tauri::command]
fn save_selected_proxy(
    state: State<'_, SharedState>,
    group: String,
    node: String,
) -> Result<(), String> {
    let _guard=state.op.lock();
    let mut s = state.settings.lock();
    s.selected_proxies.insert(group, node);
    profiles::save_settings(&state.app_dir, &s).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
async fn toggle_disabled_proxy(
    state: State<'_, SharedState>,
    name: String,
) -> Result<AppStateSnapshot, String> {
    let _guard = state.op.lock();
    let mut s = state.settings.lock().clone();
    if let Some(pos) = s.disabled_proxies.iter().position(|x| x == &name) {
        s.disabled_proxies.remove(pos);
    } else {
        s.disabled_proxies.push(name);
    }
    state.configure(s, false)
}

#[tauri::command]
async fn update_settings(
    app: tauri::AppHandle,
    state: State<'_, SharedState>,
    settings: AppSettings,
) -> Result<AppStateSnapshot, String> {
    let _guard=state.op.lock();
    let prev=state.settings.lock().clone();
    let mut settings=settings;
    settings.controller_secret=prev.controller_secret.clone();
    let start=(!state.core.is_running() && (settings.sysproxy || settings.tun.enable)) || (!prev.sysproxy && settings.sysproxy) || (!prev.tun.enable && settings.tun.enable);
    let result=state.configure(settings.clone(),start)?;
    if prev.app_icon!=settings.app_icon || prev.theme!=settings.theme {
        icons::apply_window_bg(&app,&settings.theme);
        icons::apply_app_icon(&app,&settings.app_icon,&settings.theme);
    }
    Ok(result)
}

#[tauri::command]
fn install_tun_helper(state: State<'_, SharedState>) -> Result<AppStateSnapshot, String> {
    let bin = CoreManager::find_binary(&state.app_dir);
    tun::install_tun_helper(&state.app_dir, bin.as_ref()).map_err(|e| e.to_string())?;
    Ok(state.snapshot())
}

#[tauri::command]
fn uninstall_tun_helper(state: State<'_, SharedState>) -> Result<AppStateSnapshot, String> {
    let bin = CoreManager::find_binary(&state.app_dir);
    let _guard=state.op.lock();
    let mut s=state.settings.lock().clone();
    s.tun.enable=false;
    state.configure(s,false)?;
    tun::uninstall_tun_helper(&state.app_dir, bin.as_ref()).map_err(|e| e.to_string())?;
    Ok(state.snapshot())
}

#[tauri::command]
async fn import_subscription(
    state: State<'_, SharedState>,
    url: String,
    name: Option<String>,
) -> Result<AppStateSnapshot, String> {
    let proxy_port = {
        let s = state.settings.lock();
        if !s.demo_mode && (state.core.is_running() || CoreManager::is_port_listening(s.mixed_port)) {
            Some(s.mixed_port)
        } else {
            None
        }
    };
    let mut item = profiles::import_remote_subscription(&state.app_dir, &url, name, proxy_port)
        .await
        .map_err(|e| e.to_string())?;
    let _guard=state.op.lock();
    let mut list=state.profiles.lock().clone();
    for p in &mut list {p.active=false;}
    item.active=true;
    let file=item.file_path.clone();
    list.push(item);
    let result=state.change_profiles(list);
    if result.is_err(){let _=std::fs::remove_file(file);}
    result
}

#[tauri::command]
fn list_profile_nodes(
    state: State<'_, SharedState>,
    id: String,
) -> Result<Vec<ProfileNodeSummary>, String> {
    let list = state.profiles.lock();
    let item = list
        .iter()
        .find(|p| p.id == id)
        .ok_or_else(|| "配置文件不存在".to_string())?;
    let content = std::fs::read_to_string(&item.file_path)
        .map_err(|e| format!("读取配置失败: {}", e))?;
    profiles::list_nodes_in_yaml(&content).map_err(|e| e.to_string())
}

#[tauri::command]
async fn append_nodes_to_profile(
    state: State<'_, SharedState>,
    id: String,
    links: String,
) -> Result<AppStateSnapshot, String> {
    let proxy_port = {
        let s = state.settings.lock();
        if !s.demo_mode && (state.core.is_running() || CoreManager::is_port_listening(s.mixed_port)) {
            Some(s.mixed_port)
        } else {
            None
        }
    };
    let parsed_nodes = profiles::parse_node_links_input(&links, proxy_port)
        .await
        .map_err(|e| e.to_string())?;

    let _guard = state.op.lock();
    let mut list = state.profiles.lock().clone();
    let (file_path, is_active) = {
        let item = list
            .iter()
            .find(|p| p.id == id)
            .ok_or_else(|| "目标配置不存在".to_string())?;
        (PathBuf::from(&item.file_path), item.active)
    };
    let old_yaml = std::fs::read_to_string(&file_path)
        .map_err(|e| format!("读取目标配置失败: {}", e))?;
    let (new_yaml, _added, total_nodes) = profiles::append_nodes_to_yaml(&old_yaml, parsed_nodes)
        .map_err(|e| e.to_string())?;

    profiles::write_atomic(&file_path, &new_yaml).map_err(|e| e.to_string())?;
    if let Some(item) = list.iter_mut().find(|p| p.id == id) {
        item.nodes_count = total_nodes;
        item.updated_at = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
        if item.local && (item.url.starts_with("ss://") || item.url.starts_with("节点链接")) {
            item.url = format!("节点链接 ({} 个节点)", total_nodes);
        }
    }

    let result = if !is_active {
        CoreManager::validate(&state.app_dir, &file_path)
            .map_err(|e| e.to_string())
            .and_then(|_| state.change_profiles(list))
    } else {
        state.change_profiles(list)
    };
    if result.is_err() {
        let _ = profiles::write_atomic(&file_path, &old_yaml);
    }
    result
}

#[tauri::command]
async fn remove_node_from_profile(
    state: State<'_, SharedState>,
    id: String,
    node_name: String,
) -> Result<AppStateSnapshot, String> {
    let _guard = state.op.lock();
    let mut list = state.profiles.lock().clone();
    let (file_path, is_active) = {
        let item = list
            .iter()
            .find(|p| p.id == id)
            .ok_or_else(|| "目标配置不存在".to_string())?;
        (PathBuf::from(&item.file_path), item.active)
    };
    let old_yaml = std::fs::read_to_string(&file_path)
        .map_err(|e| format!("读取目标配置失败: {}", e))?;
    let (new_yaml, total_nodes) = profiles::remove_node_from_yaml(&old_yaml, &node_name)
        .map_err(|e| e.to_string())?;

    profiles::write_atomic(&file_path, &new_yaml).map_err(|e| e.to_string())?;
    if let Some(item) = list.iter_mut().find(|p| p.id == id) {
        item.nodes_count = total_nodes;
        item.updated_at = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
        if item.local && (item.url.starts_with("ss://") || item.url.starts_with("节点链接")) {
            item.url = format!("节点链接 ({} 个节点)", total_nodes);
        }
    }

    let result = if !is_active {
        CoreManager::validate(&state.app_dir, &file_path)
            .map_err(|e| e.to_string())
            .and_then(|_| state.change_profiles(list))
    } else {
        state.change_profiles(list)
    };
    if result.is_err() {
        let _ = profiles::write_atomic(&file_path, &old_yaml);
    }
    result
}

#[tauri::command]
async fn refresh_subscription(
    state: State<'_, SharedState>,
    id: String,
) -> Result<AppStateSnapshot, String> {
    refresh_one(&state, &id).await
}

fn profile_due(updated_at: &str, hours: u32, now: chrono::NaiveDateTime) -> bool {
    if hours == 0 {
        return false;
    }
    match chrono::NaiveDateTime::parse_from_str(updated_at, "%Y-%m-%d %H:%M") {
        Ok(t) => now.signed_duration_since(t).num_hours() >= hours as i64,
        Err(_) => true,
    }
}

async fn refresh_one(state: &SharedState, id: &str) -> Result<AppStateSnapshot, String> {
    let id = id.to_string();
    let target = {
        let list = state.profiles.lock();
        list.iter().find(|p| p.id == id).cloned()
    };
    let Some(existing) = target else {
        return Err("订阅不存在".into());
    };
    if existing.local {
        return Ok(state.snapshot());
    }
    let proxy_port = {
        let s = state.settings.lock();
        if !s.demo_mode && (state.core.is_running() || CoreManager::is_port_listening(s.mixed_port)) {
            Some(s.mixed_port)
        } else {
            None
        }
    };
    let updated =
        profiles::import_remote_subscription(&state.app_dir, &existing.url, Some(existing.name), proxy_port)
            .await
            .map_err(|e| e.to_string())?;
    let _guard=state.op.lock();
    let mut list=state.profiles.lock().clone();
    let file=updated.file_path.clone();
    let Some(slot)=list.iter_mut().find(|p|p.id==id && p.file_path==existing.file_path) else {
        let _=std::fs::remove_file(file);
        return Err("订阅已变更，请重试".into());
    };
    if !slot.active {
        if let Err(e)=CoreManager::validate(&state.app_dir,std::path::Path::new(&file)){
            let _=std::fs::remove_file(file);
            return Err(e.to_string());
        }
    }
    *slot=ProfileItem{id,active:slot.active,..updated};
    let result=state.change_profiles(list);
    let _=std::fs::remove_file(if result.is_ok(){existing.file_path}else{file});
    result
}

#[tauri::command]
async fn activate_profile(state:State<'_,SharedState>,id:String)->Result<AppStateSnapshot,String>{
    let _guard=state.op.lock();
    let mut list=state.profiles.lock().clone();
    if !list.iter().any(|p|p.id==id){return Err("配置不存在".into());}
    for p in &mut list {p.active=p.id==id;}
    state.change_profiles(list)
}

#[tauri::command]
fn read_profile_yaml(state: State<'_, SharedState>, id: String) -> Result<String, String> {
    if id=="ov-merge" {
        let path=state.app_dir.join("merge.yaml");
        return if path.exists(){std::fs::read_to_string(path).map_err(|e|e.to_string())}else{Ok("# 本地规则优先于订阅规则\nrules: []\n".into())};
    }
    if id=="ov-script" {
        let path=state.app_dir.join("script.js");
        return if path.exists(){std::fs::read_to_string(path).map_err(|e|e.to_string())}else{Ok(profiles::SCRIPT_TEMPLATE.into())};
    }
    let list = state.profiles.lock();
    let item = list
        .iter()
        .find(|p| p.id == id)
        .ok_or_else(|| "配置文件不存在".to_string())?;
    std::fs::read_to_string(&item.file_path).map_err(|e| format!("读取配置失败: {}", e))
}

#[tauri::command]
async fn save_profile_yaml(
    state: State<'_, SharedState>,
    id: String,
    content: String,
) -> Result<AppStateSnapshot, String> {
    if id=="ov-script" {
        // Validate by running main() once against an empty config.
        profiles::run_script_override(&content, "{}", "").map_err(|e| e.to_string())?;
    }
    // Validate YAML syntax before saving
    let parsed: serde_yaml::Value = if id=="ov-script" {
        serde_yaml::Value::Mapping(Default::default())
    } else {
        serde_yaml::from_str(&content).map_err(|e| format!("YAML 语法错误: {}", e))?
    };
    if !parsed.is_mapping() {
        return Err("YAML 根节点必须为对象 (key: value)".into());
    }
    let nodes_count = parsed
        .get("proxies")
        .and_then(|v| v.as_sequence())
        .map(|s| s.len())
        .unwrap_or(0);

    let _guard=state.op.lock();
    let mut list=state.profiles.lock().clone();
    let path=if id=="ov-merge" {state.app_dir.join("merge.yaml")} else if id=="ov-script" {state.app_dir.join("script.js")} else {
        let item=list.iter_mut().find(|p|p.id==id).ok_or("配置不存在")?;
        item.nodes_count=nodes_count;
        item.updated_at=chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
        PathBuf::from(&item.file_path)
    };
    let old=if path.exists(){Some(std::fs::read_to_string(&path).map_err(|e|e.to_string())?)}else{None};
    profiles::write_atomic(&path,&content).map_err(|e|e.to_string())?;
    let result=if list.iter().any(|p|p.id==id && !p.active) {
        CoreManager::validate(&state.app_dir,&path).map_err(|e|e.to_string()).and_then(|_|state.change_profiles(list))
    }else{state.change_profiles(list)};
    if let Err(e)=&result {
        if let Some(old)=old {profiles::write_atomic(&path,&old).map_err(|r|format!("{e}；恢复失败 {r}"))?;}
        else {std::fs::remove_file(path).map_err(|r|format!("{e}；恢复失败 {r}"))?;}
    }
    result
}

#[tauri::command]
async fn delete_profile(state:State<'_,SharedState>,id:String)->Result<AppStateSnapshot,String>{
    let _guard=state.op.lock();
    let mut list=state.profiles.lock().clone();
    if list.len()<=1{return Err("至少保留一个配置文件".into());}
    list.retain(|p|p.id!=id);
    if !list.iter().any(|p|p.active){list[0].active=true;}
    state.change_profiles(list)
}

#[tauri::command]
async fn toggle_override(state:State<'_,SharedState>,id:String)->Result<AppStateSnapshot,String>{
    let _guard=state.op.lock();
    let mut ovs=state.overrides.lock().clone();
    let ov=ovs.iter_mut().find(|o|o.id==id).ok_or("覆写不存在")?;
    ov.enabled=!ov.enabled;
    let s=state.settings.lock().clone();
    let list=state.profiles.lock().clone();
    state.commit(s,list,ovs,false)
}

#[tauri::command]
async fn update_geo_databases(state: State<'_, SharedState>) -> Result<AppStateSnapshot, String> {
    let (mixed_port, core_running) = {
        let s = state.settings.lock();
        let running = state.core.is_running();
        (s.mixed_port, running)
    };
    let mut builder = reqwest::Client::builder()
        .user_agent("WeClash/0.1")
        .timeout(std::time::Duration::from_secs(45));
    if core_running {
        if let Ok(proxy) = reqwest::Proxy::all(format!("http://127.0.0.1:{}", mixed_port)) {
            builder = builder.proxy(proxy);
        }
    }
    let client = builder.build().map_err(|e| e.to_string())?;
    let url = "https://github.com/MetaCubeX/meta-rules-dat/releases/latest/download/country.mmdb";
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("下载 GeoIP 失败: {}", e))?;
    if !resp.status().is_success() {
        return Err(format!("下载 GeoIP 失败: HTTP {}", resp.status()));
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("读取 GeoIP 数据失败: {}", e))?;
    if bytes.len() < 100_000 {
        return Err("下载的 Country.mmdb 文件不完整".into());
    }
    let dest = state.app_dir.join("Country.mmdb");
    std::fs::write(&dest, &bytes).map_err(|e| format!("写入失败: {}", e))?;
    let _guard=state.op.lock();
    let settings=state.settings.lock().clone();
    state.configure(settings,core_running)
}

fn classify_probe(code:u16,trace:bool,body:&str)->(&'static str,String){
    if !(200..300).contains(&code) {return ("restricted",format!("HTTP {code}"));}
    if trace {
        let loc=body.lines().find_map(|l|l.strip_prefix("loc=")).map(str::trim)
            .filter(|v|v.len()==2 && v.bytes().all(|b|b.is_ascii_uppercase()));
        return match loc {
            Some(loc)=>("ok",format!("探测可达 ({loc})")),
            None=>("unknown","未返回有效探测信息".into()),
        };
    }
    ("ok",format!("HTTP {code}"))
}

#[tauri::command]
fn set_tray_speed(app:tauri::AppHandle,title:String)->Result<(),String>{
    if let Some(tray)=app.tray_by_id("weclash-tray"){
        tray.set_title(if title.is_empty(){None}else{Some(title)}).map_err(|e|e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn sync_tray_menu(app: tauri::AppHandle, state: tray::TrayMenuState) -> Result<(), String> {
    tray::update_tray_menu(&app, &state).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_installed_apps() -> Vec<InstalledApp> {
    let mut apps: Vec<InstalledApp> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();

    #[cfg(target_os = "macos")]
    {
        let mut dirs_to_scan = vec![PathBuf::from("/Applications")];
        if let Some(home) = dirs::home_dir() {
            dirs_to_scan.push(home.join("Applications"));
        }
        let read_plist_key = |plist: &std::path::Path, key: &str| -> Option<String> {
            let out = std::process::Command::new("/usr/libexec/PlistBuddy")
                .args(["-c", &format!("Print :{key}")])
                .arg(plist)
                .output()
                .ok()?;
            if !out.status.success() {
                return None;
            }
            let val = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if val.is_empty() { None } else { Some(val) }
        };
        for dir in dirs_to_scan {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("app") {
                    continue;
                }
                let bundle_path = path.to_string_lossy().to_string();
                if !seen.insert(bundle_path.clone()) {
                    continue;
                }
                let stem = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default()
                    .to_string();
                if stem.is_empty() || stem.eq_ignore_ascii_case("WeClash") {
                    continue;
                }
                let plist = path.join("Contents/Info.plist");
                let exec_name = read_plist_key(&plist, "CFBundleExecutable")
                    .unwrap_or_else(|| stem.clone());
                let display_name = read_plist_key(&plist, "CFBundleDisplayName")
                    .or_else(|| read_plist_key(&plist, "CFBundleName"))
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| stem.clone());
                // Prefer localized bundle filename when Info.plist name is generic English while app filename is Chinese (e.g. 企业微信.app)
                let final_name = if !stem.is_ascii() {
                    stem
                } else {
                    display_name
                };
                apps.push(InstalledApp {
                    name: final_name,
                    process_name: exec_name,
                    bundle_path,
                });
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        let mut dirs_to_scan = vec![
            PathBuf::from(r"C:\Program Files"),
            PathBuf::from(r"C:\Program Files (x86)"),
        ];
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            dirs_to_scan.push(PathBuf::from(local).join("Programs"));
        }
        for root in dirs_to_scan {
            let Ok(entries) = std::fs::read_dir(&root) else {
                continue;
            };
            for entry in entries.flatten() {
                let sub = entry.path();
                if !sub.is_dir() {
                    continue;
                }
                let Ok(files) = std::fs::read_dir(&sub) else {
                    continue;
                };
                for f in files.flatten() {
                    let p = f.path();
                    if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) {
                        let fname = p.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string();
                        let stem = p.file_stem().and_then(|n| n.to_str()).unwrap_or_default().to_string();
                        if fname.is_empty() || stem.to_ascii_lowercase().contains("unins") {
                            continue;
                        }
                        if seen.insert(fname.to_ascii_lowercase()) {
                            apps.push(InstalledApp {
                                name: stem,
                                process_name: fname,
                                bundle_path: sub.to_string_lossy().to_string(),
                            });
                            break;
                        }
                    }
                }
            }
        }
    }

    #[cfg(target_os = "linux")]
    {
        for dir in [PathBuf::from("/usr/share/applications")] {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension().and_then(|e| e.to_str()) != Some("desktop") {
                    continue;
                }
                let Ok(raw) = std::fs::read_to_string(&p) else {
                    continue;
                };
                let mut name = String::new();
                let mut exec = String::new();
                for line in raw.lines() {
                    if name.is_empty() && line.starts_with("Name=") {
                        name = line.trim_start_matches("Name=").trim().to_string();
                    } else if exec.is_empty() && line.starts_with("Exec=") {
                        let raw_exec = line.trim_start_matches("Exec=").trim();
                        if let Some(first) = raw_exec.split_whitespace().next() {
                            exec = PathBuf::from(first)
                                .file_name()
                                .and_then(|s| s.to_str())
                                .unwrap_or(first)
                                .to_string();
                        }
                    }
                }
                if !name.is_empty() && !exec.is_empty() && seen.insert(exec.clone()) {
                    apps.push(InstalledApp {
                        name,
                        process_name: exec,
                        bundle_path: String::new(),
                    });
                }
            }
        }
    }

    apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    apps
}

#[tauri::command]
async fn run_full_ip_audit(state: State<'_, SharedState>) -> Result<audit::FullIpAuditReport, String> {
    let proxy = state.local_proxy_url();
    Ok(audit::run_full_ip_audit(proxy.as_deref()).await)
}

#[tauri::command]
async fn inspect_ip_health(state: State<'_, SharedState>) -> Result<IpHealthReport, String> {
    let (mixed_port, controller_port, sysproxy_enabled, tun_enabled, core_running) = {
        let s = state.settings.lock();
        let running = state.core.is_running() || CoreManager::is_port_listening(s.controller_port);
        (s.mixed_port, s.controller_port, s.sysproxy, s.tun.enable, running)
    };

    let mut proxy_builder = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36")
        .timeout(std::time::Duration::from_secs(6));
    if core_running {
        if let Ok(p) = reqwest::Proxy::all(format!("http://127.0.0.1:{}", mixed_port)) {
            proxy_builder = proxy_builder.proxy(p);
        }
    }
    let proxy_client = proxy_builder.build().map_err(|e| e.to_string())?;
    let direct_client = reqwest::Client::builder()
        .no_proxy()
        .user_agent("WeClash/0.1")
        .timeout(std::time::Duration::from_secs(5))
        .build()
        .map_err(|e| e.to_string())?;

    // Report only observable network data.
    let exit_fut = async {
        if !core_running { return None; }
        let val=proxy_client.get("https://ipwho.is/").send().await.ok()?.error_for_status().ok()?.json::<serde_json::Value>().await.ok()?;
        if val["success"]!=true || val["ip"].as_str()?.parse::<std::net::IpAddr>().is_err() {return None}
        Some(serde_json::json!({"query":val["ip"],"country":val["country"],"countryCode":val["country_code"],"city":val["city"],"isp":val["connection"]["isp"],"as":val["connection"]["org"]}))
    };
    let direct_fut=async {
        if tun_enabled { return ("-".into(),"TUN 下无法确认直连出口".into()); }
        if let Ok(resp)=direct_client.get("https://ipwho.is/").send().await {
            if let Ok(v)=resp.json::<serde_json::Value>().await {
                if let Some(ip)=v["ip"].as_str().filter(|ip|ip.parse::<std::net::IpAddr>().is_ok()){
                    return (ip.to_string(),format!("{} {}",v["country"].as_str().unwrap_or(""),v["city"].as_str().unwrap_or("")));
                }
            }
        }
        ("-".into(),"未获取".into())
    };

    // 3. Probe AI & key services through proxy
    let probe_specs = [
        ("Claude", "https://claude.ai/cdn-cgi/trace", true),
        ("ChatGPT", "https://chatgpt.com/cdn-cgi/trace", true),
        ("Gemini", "https://gemini.google.com", false),
        ("GitHub", "https://github.com", false),
        ("Netflix", "https://www.netflix.com", false),
        ("百度", "https://www.baidu.com", false),
    ];

    let services_fut = async {
        let mut handles = Vec::new();
        for (name, url, is_cf_ai) in probe_specs {
            let c = if name == "百度" {
                direct_client.clone()
            } else {
                proxy_client.clone()
            };
            handles.push(tokio::spawn(async move {
                let start = Instant::now();
                let res = if is_cf_ai || name == "Netflix" {
                    c.get(url).send().await
                } else {
                    c.head(url).send().await
                };
                match res {
                    Ok(resp) => {
                        let ms = start.elapsed().as_millis() as u64;
                        let code = resp.status().as_u16();
                        let body=if is_cf_ai {resp.text().await.unwrap_or_default()}else{String::new()};
                        let (status,note)=classify_probe(code,is_cf_ai,&body);
                        SiteLatency{name:name.into(),url:url.into(),delay_ms:Some(ms),status:status.into(),note}
                    }
                    Err(_) => SiteLatency {
                        name: name.into(),
                        url: url.into(),
                        delay_ms: None,
                        status: "timeout".into(),
                        note: "连接超时".into(),
                    },
                }
            }));
        }
        let mut out = Vec::new();
        for h in handles {
            if let Ok(item) = h.await {
                out.push(item);
            }
        }
        out
    };

    let (exit_opt, (direct_ip, direct_location), services) =
        tokio::join!(exit_fut, direct_fut, services_fut);

    let (proxy_ip, country, country_code, city, isp, asn, is_hosting, is_proxy) =
        if let Some(v) = exit_opt {
            (
                v.get("query").and_then(|x| x.as_str()).unwrap_or("-").to_string(),
                v.get("country").and_then(|x| x.as_str()).unwrap_or("-").to_string(),
                v.get("countryCode").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                v.get("city").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                v.get("isp").and_then(|x| x.as_str()).unwrap_or("-").to_string(),
                v.get("as").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                v.get("hosting").and_then(|x| x.as_bool()).unwrap_or(false),
                v.get("proxy").and_then(|x| x.as_bool()).unwrap_or(false),
            )
        } else {
            ("-".into(), "查询失败".into(), "".into(), "".into(), "-".into(), "".into(), false, false)
        };

    let ip_type_label="出口信息".into();
    let claude_score=0;
    let claude_verdict="探测仅反映网络连通性，无法判断账号权限或 IP 风险".into();

    // 4. Build actionable local network diagnostics for troubleshooting disconnects
    let mut diagnostics = Vec::new();
    let ctrl_ok = CoreManager::is_port_listening(controller_port);
    let proxy_port_ok = CoreManager::is_port_listening(mixed_port);
    if ctrl_ok && proxy_port_ok {
        diagnostics.push(DiagnosticItem {
            level: "ok".into(),
            title: "内核与监听端口正常".into(),
            detail: format!("控制端口 :{} 与代理端口 :{} 均在正常监听", controller_port, mixed_port),
            suggestion: String::new(),
        });
    } else {
        diagnostics.push(DiagnosticItem {
            level: "error".into(),
            title: "内核或代理端口未监听".into(),
            detail: format!(
                "控制端口 :{} ({})，代理端口 :{} ({})",
                controller_port,
                if ctrl_ok { "正常" } else { "未监听" },
                mixed_port,
                if proxy_port_ok { "正常" } else { "未监听" }
            ),
            suggestion: "点击「强制修复网络」重启内核并验证端口监听".into(),
        });
    }

    let sp = sysproxy::inspect_system_proxy("127.0.0.1", mixed_port);
    let cur_os = sysproxy::capture_current_os_proxy();
    if sp.http_ok && sp.https_ok {
        diagnostics.push(DiagnosticItem {
            level: "ok".into(),
            title: "系统代理已生效（本地内核）".into(),
            detail: sp.summary,
            suggestion: String::new(),
        });
    } else if cur_os.http_enabled || cur_os.https_enabled {
        let active_addr = if cur_os.http_enabled && !cur_os.http_host.is_empty() {
            format!("{}:{}", cur_os.http_host, cur_os.http_port)
        } else {
            format!("{}:{}", cur_os.https_host, cur_os.https_port)
        };
        diagnostics.push(DiagnosticItem {
            level: "ok".into(),
            title: "系统代理已生效（自定义/常用代理）".into(),
            detail: format!("{} · HTTP/HTTPS → {}", sp.primary_service, active_addr),
            suggestion: String::new(),
        });
    } else if sysproxy_enabled && !tun_enabled {
        diagnostics.push(DiagnosticItem {
            level: "error".into(),
            title: "系统代理未写入成功（设置里为空）".into(),
            detail: format!("当前状态：{}", sp.summary),
            suggestion: "点击「强制修复网络」立即重写 HTTP/HTTPS/SOCKS 系统代理".into(),
        });
    } else if tun_enabled {
        diagnostics.push(DiagnosticItem {
            level: "ok".into(),
            title: "TUN 全机接管生效中".into(),
            detail: "当前流量由 TUN 虚拟网卡直接接管，无需强制填写系统代理".into(),
            suggestion: String::new(),
        });
    } else {
        diagnostics.push(DiagnosticItem {
            level: "ok".into(),
            title: "系统代理与 TUN 均已关闭".into(),
            detail: format!("当前为原生直连状态：{}", sp.summary),
            suggestion: String::new(),
        });
    }

    let other_vpns = sysproxy::detect_other_vpns();
    let baidu_item = services.iter().find(|s| s.name == "百度");
    let baidu_ok = baidu_item.and_then(|s| s.delay_ms).is_some();
    if tun_enabled && !other_vpns.is_empty() {
        let runtime_has_exclude = std::fs::read_to_string(state.app_dir.join("runtime.yaml"))
            .map(|c| c.contains("route-exclude-address"))
            .unwrap_or(false);
        if runtime_has_exclude && proxy_ip != "-" && baidu_ok {
            diagnostics.push(DiagnosticItem {
                level: "ok".into(),
                title: "TUN 与其他虚拟网卡已安全隔离".into(),
                detail: format!("共存设备：{}（已排除 10.0.0.0/8 等内网网段，无路由冲突）", other_vpns.join("、")),
                suggestion: String::new(),
            });
        } else {
            diagnostics.push(DiagnosticItem {
                level: "warn".into(),
                title: "检测到 TUN 与其他 VPN / 虚拟网卡共存".into(),
                detail: format!("检测到：{}", other_vpns.join("、")),
                suggestion: "多个虚拟网卡抢占路由可能导致断网，建议点击「强制修复网络」应用内网路由隔离，或改用系统代理".into(),
            });
        }
    }

    if tun_enabled && proxy_ip != "-" && baidu_ok {
        let bms = baidu_item.and_then(|s| s.delay_ms).unwrap_or(0);
        diagnostics.push(DiagnosticItem {
            level: "ok".into(),
            title: "代理出口与国内直连均畅通".into(),
            detail: format!("代理出口 {} ({}) · 国内百度 {}ms（TUN 模式下直连 IP 探测自动跳过）", proxy_ip, country, bms),
            suggestion: String::new(),
        });
    } else if proxy_ip != "-" && direct_ip != "-" {
        diagnostics.push(DiagnosticItem {
            level: "ok".into(),
            title: "代理出口与本地直连双通".into(),
            detail: format!("代理出口 {} ({}) · 本地直连 {}", proxy_ip, country, direct_ip),
            suggestion: String::new(),
        });
    } else if proxy_ip == "-" && (direct_ip != "-" || baidu_ok) {
        diagnostics.push(DiagnosticItem {
            level: "error".into(),
            title: "本地网络正常，但代理出口不通".into(),
            detail: format!("国内可通，但代理出口查询失败"),
            suggestion: "请前往「代理」页测速并切换延迟正常的节点，或点击「清理并恢复」".into(),
        });
    } else {
        diagnostics.push(DiagnosticItem {
            level: "warn".into(),
            title: "出口信息不完整".into(),
            detail: format!("代理请求 {proxy_ip} · 直连请求 {direct_ip}"),
            suggestion: "请结合站点响应和连接记录检查分流，或点击「强制修复网络」".into(),
        });
    }

    Ok(IpHealthReport {
        proxy_ip,
        country,
        country_code,
        city,
        isp,
        asn,
        is_hosting,
        is_proxy,
        ip_type_label,
        claude_score,
        claude_verdict,
        direct_ip,
        direct_location,
        services,
        diagnostics,
    })
}

#[tauri::command]
async fn probe_sites() -> Vec<SiteLatency> {
    let sites = [
        ("Google", "https://www.gstatic.com/generate_204"),
        ("YouTube", "https://www.youtube.com/generate_204"),
        ("GitHub", "https://github.com"),
        ("OpenAI", "https://api.openai.com"),
        ("Netflix", "https://www.netflix.com"),
        ("百度", "https://www.baidu.com"),
    ];
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(4))
        .build()
        .unwrap();

    let mut handles = Vec::new();
    for (name, url) in sites {
        let c = client.clone();
        handles.push(tokio::spawn(async move {
            let start = Instant::now();
            let res = c.head(url).send().await;
            let (delay_ms,status,note)=match res {
                Ok(resp)=>{let (status,note)=classify_probe(resp.status().as_u16(),false,"");(Some(start.elapsed().as_millis() as u64),status,note)}
                Err(_)=>(None,"timeout","连接失败".into())
            };
            SiteLatency{name:name.into(),url:url.into(),delay_ms,status:status.into(),note}
        }));
    }
    let mut out = Vec::new();
    for h in handles {
        if let Ok(item) = h.await {
            out.push(item);
        }
    }
    out
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]

#[tauri::command]
fn update_profile_meta(
    state: State<'_, SharedState>,
    id: String,
    name: String,
    url: String,
    update_interval_hours: u32,
) -> Result<AppStateSnapshot, String> {
    let _guard = state.op.lock();
    let trimmed_name = name.trim();
    if trimmed_name.is_empty() {
        return Err("订阅名称不能为空".into());
    }
    let mut list = state.profiles.lock();
    let Some(item) = list.iter_mut().find(|p| p.id == id) else {
        return Err("配置文件不存在".into());
    };
    item.name = trimmed_name.to_string();
    let trimmed_url = url.trim();
    if !item.local && !trimmed_url.is_empty() {
        item.url = trimmed_url.to_string();
    }
    item.update_interval_hours = update_interval_hours;
    profiles::save_profiles(&state.app_dir, &list).map_err(|e| e.to_string())?;
    drop(list);
    Ok(state.snapshot())
}

#[tauri::command]
fn export_backup(state: State<'_, SharedState>) -> Result<String, String> {
    let json = backup::build_bundle(
        &state.app_dir,
        &state.settings.lock(),
        &state.profiles.lock(),
        &state.overrides.lock(),
    )
    .map_err(|e| e.to_string())?;
    let path = backup::export_to_downloads(&json).map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().to_string())
}

fn restore_from_json(state: &SharedState, json: &str) -> Result<AppStateSnapshot, String> {
    let _guard = state.op.lock();
    let prev_webdav_pw = state.settings.lock().webdav_password.clone();
    let (mut settings, list, ovs) =
        backup::restore_bundle(&state.app_dir, json).map_err(|e| e.to_string())?;
    if settings.webdav_password.is_empty() && !prev_webdav_pw.is_empty() {
        settings.webdav_password = prev_webdav_pw;
    }
    *state.saved_networks.lock() = profiles::load_saved_networks(&state.app_dir);
    state.commit(settings, list, ovs, false)
}

#[tauri::command]
fn import_backup(state: State<'_, SharedState>, path: Option<String>) -> Result<AppStateSnapshot, String> {
    let file = match path.filter(|p| !p.trim().is_empty()) {
        Some(p) => PathBuf::from(p.trim()),
        None => backup::latest_download_backup().map_err(|e| e.to_string())?,
    };
    let json = std::fs::read_to_string(&file).map_err(|e| format!("读取备份失败: {e}"))?;
    restore_from_json(&state, &json)
}

#[tauri::command]
async fn webdav_backup_push(state: State<'_, SharedState>) -> Result<String, String> {
    let settings = state.settings.lock().clone();
    let proxy = state.local_proxy_url();
    let json = backup::build_bundle(
        &state.app_dir,
        &settings,
        &state.profiles.lock(),
        &state.overrides.lock(),
    )
    .map_err(|e| e.to_string())?;
    backup::webdav_push(&settings, json, proxy.as_deref())
        .await
        .map_err(|e| e.to_string())?;
    Ok("已同步到 WebDAV".into())
}

#[tauri::command]
async fn webdav_backup_pull(state: State<'_, SharedState>) -> Result<AppStateSnapshot, String> {
    let settings = state.settings.lock().clone();
    let proxy = state.local_proxy_url();
    let json = backup::webdav_pull(&settings, proxy.as_deref())
        .await
        .map_err(|e| e.to_string())?;
    restore_from_json(&state, &json)
}

#[tauri::command]
async fn check_app_update(state: State<'_, SharedState>) -> Result<update::UpdateInfo, String> {
    let proxy = state.local_proxy_url();
    update::check_update(proxy.as_deref())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn install_app_update(
    app: tauri::AppHandle,
    state: State<'_, SharedState>,
) -> Result<String, String> {
    let proxy = state.local_proxy_url();
    let info = update::check_update(proxy.as_deref())
        .await
        .map_err(|e| e.to_string())?;
    if !info.has_update {
        return Err("当前已是最新版本".into());
    }
    let msg = update::download_and_stage(&info, proxy.as_deref())
        .await
        .map_err(|e| e.to_string())?;
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(800));
        app.exit(0);
    });
    Ok(msg)
}

pub fn run() {
    if std::env::args().any(|a| a == "--weclash-helper") {
        helper::run_daemon();
        return;
    }
    let app_dir = profiles::get_app_dir();
    #[cfg(target_os="macos")]
    if !CoreManager::is_port_listening(profiles::load_settings(&app_dir).controller_port) {
        if let Err(e)=sysproxy::restore_owned(&app_dir){eprintln!("恢复上次代理设置失败 {e}");}
    }
    let settings = profiles::load_settings(&app_dir);
    let profiles_list = profiles::load_profiles(&app_dir);
    let overrides_list = profiles::load_overrides(&app_dir);
    let saved_networks = profiles::load_saved_networks(&app_dir);

    let shared = SharedState {
        op: Mutex::new(()),
        app_dir,
        settings: Mutex::new(settings),
        profiles: Mutex::new(profiles_list),
        overrides: Mutex::new(overrides_list),
        saved_networks: Mutex::new(saved_networks),
        core: CoreManager::new(),
        cached_binary: Mutex::new(None),
        lock_heal_count: AtomicU32::new(0),
        shutting_down: AtomicBool::new(false),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_opener::init())
        .manage(shared)
        .setup(|app| {
            tray::setup_tray(app.handle())?;
            let (icon_id, theme, silent_start) = {
                let state = app.state::<SharedState>();
                let s = state.settings.lock();
                (s.app_icon.clone(), s.theme.clone(), s.silent_start)
            };
            icons::apply_window_bg(app.handle(), &theme);
            icons::apply_app_icon(app.handle(), &icon_id, &theme);
            // Show & focus the main window directly in setup() instead of waiting for
            // WebView requestAnimationFrame (which WKWebView throttles while hidden on macOS).
            if !silent_start {
                present_main_window(app.handle());
            }

            // Background subscription auto-update: due-based (not interval-from-
            // launch), runs in the backend so it keeps working from the tray.
            let sub_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    tokio::time::sleep(std::time::Duration::from_secs(300)).await;
                    let Some(state) = sub_handle.try_state::<SharedState>() else {
                        break;
                    };
                    if state.shutting_down.load(Ordering::Relaxed) {
                        break;
                    }
                    let (hours, demo) = {
                        let s = state.settings.lock();
                        (s.auto_update_sub_hours, s.demo_mode)
                    };
                    if hours == 0 || demo {
                        continue;
                    }
                    let now = chrono::Local::now().naive_local();
                    let due: Vec<String> = state
                        .profiles
                        .lock()
                        .iter()
                        .filter(|p| {
                            let interval = if p.update_interval_hours > 0 {
                                p.update_interval_hours
                            } else {
                                hours
                            };
                            !p.local
                                && p.url.starts_with("http")
                                && profile_due(&p.updated_at, interval, now)
                        })
                        .map(|p| p.id.clone())
                        .collect();
                    let mut refreshed = 0;
                    for id in due {
                        if refresh_one(&state, &id).await.is_ok() {
                            refreshed += 1;
                        }
                    }
                    if refreshed > 0 {
                        let _ = sub_handle.emit("profiles-auto-updated", refreshed);
                    }
                }
            });

            // Background Network Lock Watcher: when `network_lock_enabled` is ON,
            // polls every 4s and immediately heals external tampering to OS proxy or core/TUN.
            let watcher_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    tokio::time::sleep(std::time::Duration::from_secs(4)).await;
                    let Some(state) = watcher_handle.try_state::<SharedState>() else {
                        break;
                    };
                    if state.shutting_down.load(Ordering::Relaxed) {
                        break;
                    }
                    let (locked, demo, ctrl_port, ctrl_secret) = {
                        let s = state.settings.lock();
                        (
                            s.network_lock_enabled,
                            s.demo_mode,
                            s.controller_port,
                            s.controller_secret.clone(),
                        )
                    };
                    if !locked || demo {
                        continue;
                    }
                    let Some(saved) = state.active_saved_network() else {
                        continue;
                    };

                    let Some(_guard) = state.op.try_lock() else {
                        continue;
                    };

                    let mut reasons: Vec<String> = Vec::new();

                    // 1. Check OS System Proxy & Auto-Proxy/PAC drift
                    let cur_os = sysproxy::capture_current_os_proxy();
                    let auto_conflict = sysproxy::has_conflicting_auto_proxy();
                    if !cur_os.matches(&saved.os_proxy) || auto_conflict {
                        if sysproxy::apply_saved_os_proxy(&saved.os_proxy, &saved.bypass).is_ok() {
                            let _ = sysproxy::flush_dns_cache();
                            reasons.push(if auto_conflict {
                                "拦截外部自动代理/PAC变更并已还原".into()
                            } else {
                                "拦截系统代理被外部修改并已锁定还原".into()
                            });
                        }
                    }

                    // 2. Check Core / TUN drift
                    let live = CoreManager::probe_live_config(ctrl_port, &ctrl_secret);
                    let core_drifted = match live {
                        None => !CoreManager::is_port_listening(ctrl_port),
                        Some(ref lc) => lc.tun_enable != saved.tun.enable,
                    };
                    if core_drifted {
                        let profiles_list = state.profiles.lock().clone();
                        let overrides_list = state.overrides.lock().clone();
                        let mut next = state.settings.lock().clone();
                        next.mode = saved.mode.clone();
                        next.mixed_port = saved.mixed_port;
                        next.sysproxy = saved.sysproxy;
                        next.bypass = saved.bypass.clone();
                        next.tun = saved.tun.clone();
                        next.dns = saved.dns.clone();
                        if let Ok(runtime) = profiles::build_runtime_config(
                            &state.app_dir,
                            &next,
                            &profiles_list,
                            &overrides_list,
                        ) {
                            let healed = if CoreManager::is_port_listening(next.controller_port) {
                                CoreManager::reload_via_api(
                                    next.controller_port,
                                    &next.controller_secret,
                                    &runtime,
                                )
                                .is_ok()
                            } else {
                                state
                                    .core
                                    .start(
                                        &state.app_dir,
                                        &runtime,
                                        next.controller_port,
                                        next.mixed_port,
                                        &next.controller_secret,
                                    )
                                    .is_ok()
                            };
                            if healed {
                                reasons.push("检测到内核/TUN状态偏离，已自动锁定恢复".into());
                            }
                        }
                    }

                    if !reasons.is_empty() {
                        let count = state.lock_heal_count.fetch_add(1, Ordering::Relaxed) + 1;
                        let ev = NetworkLockEvent {
                            reason: reasons.join("；"),
                            healed_at: chrono::Local::now().format("%H:%M:%S").to_string(),
                            heal_count: count,
                        };
                        let _ = watcher_handle.emit("network-lock-healed", ev);
                    }
                }
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            // On macOS, clicking the close button hides the window into the menu bar tray
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let _ = window.hide();
                api.prevent_close();
            }
        })
        .invoke_handler(tauri::generate_handler![
            set_tray_speed,
            sync_tray_menu,
            show_main_window,
            get_app_state,
            start_core,
            stop_core,
            force_repair_network,
            force_reset_network,
            save_current_network,
            select_saved_network,
            rename_saved_network,
            delete_saved_network,
            check_and_restore_saved_network,
            set_network_lock,
            set_config_locked,
            save_selected_proxy,
            toggle_disabled_proxy,
            update_settings,
            install_tun_helper,
            uninstall_tun_helper,
            import_subscription,
            list_profile_nodes,
            append_nodes_to_profile,
            remove_node_from_profile,
            refresh_subscription,
            activate_profile,
            update_profile_meta,
            read_profile_yaml,
            save_profile_yaml,
            delete_profile,
            toggle_override,
            update_geo_databases,
            inspect_ip_health,
            run_full_ip_audit,
            list_installed_apps,
            probe_sites,
            export_backup,
            import_backup,
            webdav_backup_push,
            webdav_backup_pull,
            check_app_update,
            install_app_update,
        ])
        .build(tauri::generate_context!())
        .expect("error while building WeClash")
        .run(|app_handle, event| {
            match event {
                RunEvent::Exit => {
                    // Guarantee clean core shutdown & system proxy reset on Cmd+Q, Dock Quit, or Tray Quit
                    if let Some(state) = app_handle.try_state::<SharedState>() {
                        let _=state.shutdown();
                    }
                }
                #[cfg(target_os = "macos")]
                RunEvent::Reopen {
                    has_visible_windows,
                    ..
                } => {
                    if !has_visible_windows {
                        present_main_window(app_handle);
                    }
                }
                _ => {}
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::net::TcpListener;

    struct Sandbox(PathBuf);
    impl Sandbox {
        fn new()->Self {
            let dir=std::env::temp_dir().join(format!("weclash-test-{}",uuid::Uuid::new_v4()));
            fs::create_dir_all(dir.join("profiles")).unwrap();
            Self(dir)
        }
    }
    impl Drop for Sandbox { fn drop(&mut self){let _=fs::remove_dir_all(&self.0);} }

    #[test]
    fn trace_does_not_claim_access(){
        for c in [301,401,403,429,500] {
            assert_eq!(classify_probe(c,true,"loc=JP").0,"restricted");
        }
        assert_eq!(classify_probe(200,true,"<html>challenge</html>").0,"unknown");
        assert_eq!(classify_probe(200,true,"ip=example\nloc=JP\n").0,"ok");
    }

    #[test]
    fn rules_follow_priority_and_switches(){
        let tmp=Sandbox::new();
        let list=profiles::load_profiles(&tmp.0);
        let mut settings=AppSettings::default();
        settings.cn_direct_first=false;
        settings.bypass="*.corp.test".into();
        settings.browser_routes[0].enabled=true;
        settings.browser_routes[0].target_proxy="DIRECT".into();
        let mut ovs=profiles::default_overrides();
        fs::write(tmp.0.join("merge.yaml"),"rules: ['DOMAIN,private.test,DIRECT']").unwrap();
        let original=fs::read_to_string(&list[0].file_path).unwrap();
        let doc=profiles::render_runtime(&tmp.0,&settings,&list,&ovs).unwrap();
        let rules=doc["rules"].as_sequence().unwrap();
        assert_eq!(rules[0],"DOMAIN-SUFFIX,corp.test,DIRECT");
        assert!(rules[1].as_str().unwrap().contains("Chrome"));
        assert_eq!(rules[2],"DOMAIN,private.test,DIRECT");
        assert!(rules[3].as_str().unwrap().contains("openai.com"));
        assert!(rules.last().unwrap().as_str().unwrap().starts_with("MATCH,"));
        for o in &mut ovs {o.enabled=false;}
        let after=profiles::render_runtime(&tmp.0,&settings,&list,&ovs).unwrap();
        assert_eq!(after["rules"].as_sequence().unwrap().len(),3);
        assert_eq!(original,fs::read_to_string(&list[0].file_path).unwrap());
        assert_ne!(settings.controller_secret,AppSettings::default().controller_secret);
    }

    #[test]
    #[cfg(target_os="macos")]
    fn bundled_core_rejects_unknown_target_without_overwriting_runtime(){
        let tmp=Sandbox::new();
        let list=profiles::load_profiles(&tmp.0);
        let settings=AppSettings::default();
        let ovs=profiles::default_overrides();
        let file=profiles::build_runtime_config(&tmp.0,&settings,&list,&ovs).unwrap();
        let good=fs::read(&file).unwrap();
        fs::write(tmp.0.join("merge.yaml"),"rules: ['DOMAIN,broken.test,NoSuchTarget']").unwrap();
        assert!(profiles::build_runtime_config(&tmp.0,&settings,&list,&ovs).is_err());
        assert_eq!(fs::read(file).unwrap(),good);
    }

    #[test]
    #[cfg(target_os="macos")]
    fn isolated_global_selection_and_reload(){
        use std::io::{Read,Write};
        let tmp=Sandbox::new();
        let core=CoreManager::new();
        let port=||TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let ctrl=port();
        let mixed=port();
        let path=tmp.0.join("runtime.yaml");
        let yaml=format!("mode: global\nmixed-port: {mixed}\nexternal-controller: 127.0.0.1:{ctrl}\nsecret: test-only\nallow-lan: false\ndns: {{enable: false}}\ntun: {{enable: false}}\nproxy-groups: [{{name: TestGroup, type: select, proxies: [DIRECT]}}]\nrules: ['MATCH,DIRECT']\n");
        fs::write(&path,&yaml).unwrap();
        core.start(&tmp.0,&path,ctrl,mixed,"test-only").unwrap();
        let call=|method:&str,body:&str|{
            let mut sock=std::net::TcpStream::connect(("127.0.0.1",ctrl)).unwrap();
            sock.set_read_timeout(Some(std::time::Duration::from_secs(3))).unwrap();
            write!(sock,"{method} /proxies/GLOBAL HTTP/1.1\r\nHost: 127.0.0.1:{ctrl}\r\nAuthorization: Bearer test-only\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap();
            let mut resp=String::new();sock.read_to_string(&mut resp).unwrap();resp
        };
        assert!(call("PUT",r#"{"name":"TestGroup"}"#).starts_with("HTTP/1.1 204"));
        assert!(call("GET","").contains(r#""now":"TestGroup""#));
        CoreManager::reload_via_api(ctrl,"test-only",&path).unwrap();
        core.stop_all(&tmp.0,ctrl,"test-only").unwrap();
        assert!(!CoreManager::is_port_listening(mixed));
    }

    #[test]
    #[cfg(target_os="macos")]
    fn second_instance_adopts_running_core(){
        let tmp=Sandbox::new();
        let first=CoreManager::new();
        let port=||TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let ctrl=port();
        let mixed=port();
        let path=tmp.0.join("runtime.yaml");
        let yaml=format!("mode: rule\nmixed-port: {mixed}\nexternal-controller: 127.0.0.1:{ctrl}\nsecret: test-only\nallow-lan: false\ndns: {{enable: false}}\ntun: {{enable: false}}\nproxy-groups: [{{name: TestGroup, type: select, proxies: [DIRECT]}}]\nrules: ['MATCH,DIRECT']\n");
        fs::write(&path,&yaml).unwrap();
        first.start(&tmp.0,&path,ctrl,mixed,"test-only").unwrap();
        // A fresh instance (e.g. after an app restart) adopts the live core
        // instead of failing with a port conflict.
        let second=CoreManager::new();
        second.start(&tmp.0,&path,ctrl,mixed,"test-only").unwrap();
        assert!(second.is_adopted());
        assert!(second.is_running());
        // Releasing the adoption must not kill a core we did not spawn.
        second.stop();
        assert!(CoreManager::is_port_listening(ctrl));
        // Explicit stop_all terminates it and frees the ports.
        second.stop_all(&tmp.0,ctrl,"test-only").unwrap();
        assert!(!CoreManager::is_port_listening(ctrl));
        first.stop();
    }

    #[test]
    fn script_override_runs_main(){
        let out=profiles::run_script_override(
            "function main(config, name){ config.rules=['MATCH,'+name]; config['proxy-groups']=[{name:'G',type:'url-test'}]; return config; }",
            "{\"rules\":[]}", "DIRECT").unwrap();
        assert!(out.contains("MATCH,DIRECT"));
        assert!(out.contains("url-test"));
        // No return value: mutated config is used.
        let out=profiles::run_script_override(
            "function main(config){ config.mode='global'; }", "{}", "").unwrap();
        assert!(out.contains("global"));
        assert!(profiles::run_script_override("function main(){ throw new Error('boom'); }","{}","").is_err());
    }

    #[test]
    fn backup_roundtrip_and_version_compare(){
        assert!(update::is_newer("v0.3.0", "0.2.0"));
        assert!(!update::is_newer("0.2.0", "0.2.0"));
        assert!(!update::is_newer("v0.1.9", "0.2.0"));
        let tmp=Sandbox::new();
        let profiles_dir=tmp.0.join("profiles");
        fs::create_dir_all(&profiles_dir).unwrap();
        let file=profiles_dir.join("p1.yaml");
        fs::write(&file,"proxies: []\nrules: ['MATCH,DIRECT']\n").unwrap();
        let item=ProfileItem{id:"p1".into(),name:"t".into(),url:"https://x".into(),
            file_path:file.to_string_lossy().into(),local:false,used_gb:0.0,total_gb:0.0,
            expire:String::new(),updated_at:String::new(),nodes_count:0,active:true,
            update_interval_hours:0};
        let json=backup::build_bundle(&tmp.0,&AppSettings::default(),&[item],&profiles::default_overrides()).unwrap();
        let (settings,list,ovs)=backup::restore_bundle(&tmp.0,&json).unwrap();
        assert_eq!(settings.mixed_port,7890);
        assert_eq!(list.len(),1);
        assert!(list[0].active);
        assert!(ovs.iter().any(|o|o.id=="ov-script"));
        assert!(fs::read_to_string(&list[0].file_path).unwrap().contains("MATCH,DIRECT"));
    }

    #[test]
    fn profile_due_respects_interval(){
        let now=chrono::NaiveDateTime::parse_from_str("2026-12-09 18:00","%Y-%m-%d %H:%M").unwrap();
        assert!(!profile_due("2026-12-09 12:00",12,now));
        assert!(profile_due("2026-12-09 05:00",12,now));
        assert!(!profile_due("2026-12-01 05:00",0,now));
        assert!(profile_due("-",12,now));
    }

    #[test]
    fn cn_direct_and_disabled_proxy_filtering(){
        let tmp=Sandbox::new();
        let yaml = r#"
proxies:
  - { name: NodeFast, type: ss, server: 1.1.1.1, port: 443, cipher: aes-256-gcm, password: a }
  - { name: NodeBackup, type: ss, server: 2.2.2.2, port: 443, cipher: aes-256-gcm, password: b }
proxy-groups:
  - { name: Main, type: select, proxies: [Auto, NodeFast, NodeBackup] }
  - { name: Auto, type: url-test, url: https://www.gstatic.com/generate_204, interval: 300, proxies: [NodeFast, NodeBackup] }
rules:
  - MATCH,Main
"#;
        let p_path = tmp.0.join("profiles").join("test.yaml");
        fs::write(&p_path, yaml).unwrap();
        let list = vec![ProfileItem {
            id: "t1".into(),
            name: "test".into(),
            url: String::new(),
            file_path: p_path.to_string_lossy().to_string(),
            local: true,
            used_gb: 0.0,
            total_gb: 0.0,
            expire: "-".into(),
            updated_at: "-".into(),
            nodes_count: 2,
            active: true,
            update_interval_hours: 0,
        }];
        let mut settings = AppSettings::default();
        settings.cn_direct_first = true;
        settings.disabled_proxies = vec!["NodeFast".into()];
        settings.browser_routes[0].enabled = true;
        settings.browser_routes[0].target_proxy = "Main".into();
        let ovs = profiles::default_overrides();

        let doc = profiles::render_runtime(&tmp.0, &settings, &list, &ovs).unwrap();

        // 1. Disabled node must be excluded from Auto (url-test) and Main (select)
        let groups = doc["proxy-groups"].as_sequence().unwrap();
        let auto_grp = groups.iter().find(|g| g["name"] == "Auto").unwrap();
        let auto_proxies: Vec<&str> = auto_grp["proxies"].as_sequence().unwrap().iter().filter_map(|v| v.as_str()).collect();
        assert!(!auto_proxies.contains(&"NodeFast"));
        assert!(auto_proxies.contains(&"NodeBackup"));

        // 2. IP-check rule comes BEFORE baidu.com DIRECT, and baidu.com DIRECT comes BEFORE Chrome process rule
        let rules: Vec<&str> = doc["rules"].as_sequence().unwrap().iter().filter_map(|v| v.as_str()).collect();
        let idx_ip = rules.iter().position(|r| r.contains("ip138.com") && r.ends_with(",Main")).unwrap();
        let idx_baidu = rules.iter().position(|r| *r == "DOMAIN-SUFFIX,baidu.com,DIRECT").unwrap();
        let idx_chrome = rules.iter().position(|r| r.starts_with("PROCESS-NAME-REGEX,(?i)^Google Chrome")).unwrap();
        assert!(idx_ip < idx_baidu);
        assert!(idx_baidu < idx_chrome);

        // 3. Validate generated YAML with real mihomo binary on macOS
        #[cfg(target_os = "macos")]
        {
            profiles::build_runtime_config(&tmp.0, &settings, &list, &ovs).unwrap();
        }
    }

    #[test]
    fn updater_sha256_manifest_and_helper_hash_verify() {
        let data = b"weclash-release-binary-payload";
        let digest = update::sha256_hex(data);
        assert_eq!(digest.len(), 64);
        let manifest = format!(
            "# WeClash checksums\n{digest}  WeClash_0.2.2_aarch64.dmg\n0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef *win/WeClash_0.2.2_x64-setup.exe\n"
        );
        assert_eq!(
            update::parse_sha256_manifest(&manifest, "WeClash_0.2.2_aarch64.dmg"),
            Some(digest.clone())
        );
        assert_eq!(
            update::parse_sha256_manifest(&manifest, "WeClash_0.2.2_x64-setup.exe"),
            Some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".into())
        );
        assert_eq!(update::parse_sha256_manifest(&manifest, "missing.dmg"), None);

        let tmp = Sandbox::new();
        let fake_core = tmp.0.join("mihomo");
        fs::write(&fake_core, data).unwrap();
        assert!(helper::verify_core_hash(&fake_core.to_string_lossy(), &digest));
        assert!(!helper::verify_core_hash(
            &fake_core.to_string_lossy(),
            "0000000000000000000000000000000000000000000000000000000000000000"
        ));
    }

    #[test]
    fn app_bundle_path_generates_direct_path_and_process_rules() {
        let tmp = Sandbox::new();
        let list = profiles::load_profiles(&tmp.0);
        let mut settings = AppSettings::default();
        settings.browser_routes.push(models::BrowserRoute {
            id: "app-wecom".into(),
            name: "企业微信".into(),
            process_name: "企业微信".into(),
            bundle_path: "/Applications/企业微信.app".into(),
            enabled: true,
            target_proxy: "DIRECT".into(),
        });
        settings.browser_routes.push(models::BrowserRoute {
            id: "app-atrust".into(),
            name: "aTrust".into(),
            process_name: "aTrust".into(),
            bundle_path: "/Applications/aTrust.app".into(),
            enabled: true,
            target_proxy: "DIRECT".into(),
        });
        let ovs = profiles::default_overrides();
        let doc = profiles::render_runtime(&tmp.0, &settings, &list, &ovs).unwrap();
        let rules: Vec<&str> = doc["rules"]
            .as_sequence()
            .unwrap()
            .iter()
            .filter_map(|v| v.as_str())
            .collect();
        assert!(rules
            .iter()
            .any(|r| r.contains("PROCESS-PATH-REGEX") && r.contains("企业微信\\.app") && r.ends_with(",DIRECT")));
        assert!(rules
            .iter()
            .any(|r| r.contains("PROCESS-PATH-REGEX") && r.contains("/Library/sangfor/") && r.ends_with(",DIRECT")));
        #[cfg(target_os = "macos")]
        {
            profiles::build_runtime_config(&tmp.0, &settings, &list, &ovs).unwrap();
        }
    }

    #[test]
    fn cross_profile_routes_and_chained_dialer_fallback_safely() {
        let tmp = Sandbox::new();
        let starter_list = profiles::load_profiles(&tmp.0);

        // Simulate user having global settings pointing to nodes from ANOTHER profile
        let mut settings = AppSettings::default();
        settings.cn_direct_first = true;
        settings.chained_proxies.push(models::ChainedProxyConfig {
            id: "relay-1".into(),
            name: "RelayStatic".into(),
            protocol: "http".into(),
            server: "198.51.100.10".into(),
            port: 1000,
            username: "u".into(),
            password: "p".into(),
            dialer_proxy: "NonExistentDialerFromOtherSub".into(),
            enabled: true,
        });
        settings.browser_routes.push(models::BrowserRoute {
            id: "br-custom".into(),
            name: "反重力".into(),
            process_name: "Antigravity".into(),
            bundle_path: String::new(),
            enabled: true,
            target_proxy: "NonExistentNodeFromOtherSub".into(),
        });
        let ovs = profiles::default_overrides();

        // 1. Starter empty profile must pass render + real mihomo validation
        let doc_empty = profiles::render_runtime(&tmp.0, &settings, &starter_list, &ovs).unwrap();
        let rules_empty: Vec<&str> = doc_empty["rules"]
            .as_sequence()
            .unwrap()
            .iter()
            .filter_map(|v| v.as_str())
            .collect();
        assert!(!rules_empty.iter().any(|r| r.contains("NonExistentNodeFromOtherSub")));
        #[cfg(target_os = "macos")]
        {
            profiles::build_runtime_config(&tmp.0, &settings, &starter_list, &ovs).unwrap();
        }

        // 2. Single SS profile must also pass render + real mihomo validation with dialer fallback
        let ss_yaml = profiles::parse_subscription_body(
            "ss://cmM0LW1kNTpwYXNzMTIz@203.0.113.5:8080#SingleSS",
            None,
        )
        .unwrap();
        let p_path = tmp.0.join("profiles").join("single.yaml");
        fs::write(&p_path, &ss_yaml).unwrap();
        let single_list = vec![ProfileItem {
            id: "s1".into(),
            name: "SingleSS".into(),
            url: "ss://".into(),
            file_path: p_path.to_string_lossy().to_string(),
            local: true,
            used_gb: 0.0,
            total_gb: 0.0,
            expire: "-".into(),
            updated_at: "-".into(),
            nodes_count: 1,
            active: true,
            update_interval_hours: 0,
        }];
        let doc_ss = profiles::render_runtime(&tmp.0, &settings, &single_list, &ovs).unwrap();
        let rules_ss: Vec<&str> = doc_ss["rules"]
            .as_sequence()
            .unwrap()
            .iter()
            .filter_map(|v| v.as_str())
            .collect();
        assert!(!rules_ss.iter().any(|r| r.contains("NonExistentNodeFromOtherSub")));
        assert!(rules_ss.iter().any(|r| r.contains("Antigravity") && r.ends_with(",🚀 节点选择")));
        #[cfg(target_os = "macos")]
        {
            profiles::build_runtime_config(&tmp.0, &settings, &single_list, &ovs).unwrap();
        }
    }

    #[test]
    fn multi_protocol_uris_and_append_remove_nodes_work() {
        use base64::Engine;
        let vmess_json = r#"{"v":"2","ps":"VMessTest","add":"203.0.113.20","port":"443","id":"11111111-1111-1111-1111-111111111111","aid":"0","net":"ws","type":"none","host":"cdn.example.com","path":"/ws","tls":"tls"}"#;
        let vmess_uri = format!(
            "vmess://{}",
            base64::engine::general_purpose::STANDARD.encode(vmess_json)
        );
        let raw_list = format!(
            "ss://cmM0LW1kNTpzZWNyZXQ=@203.0.113.10:8080#TestSS\n{vmess_uri}\ntrojan://secretpass@203.0.113.30:443?sni=example.com#TestTrojan\nvless://22222222-2222-2222-2222-222222222222@203.0.113.40:443?security=tls&sni=example.com#TestVLESS\nhy2://hy2pass@203.0.113.50:443?sni=example.com#TestHy2"
        );
        // Base64-encoded multi-protocol subscription body
        let b64_sub = base64::engine::general_purpose::STANDARD.encode(&raw_list);
        let yaml = profiles::parse_subscription_body(&b64_sub, None).unwrap();
        let nodes = profiles::list_nodes_in_yaml(&yaml).unwrap();
        assert_eq!(nodes.len(), 5);
        assert_eq!(nodes[0].name, "TestSS");
        assert_eq!(nodes[1].name, "VMessTest");
        assert_eq!(nodes[2].name, "TestTrojan");
        assert_eq!(nodes[3].name, "TestVLESS");
        assert_eq!(nodes[4].name, "TestHy2");

        // Append a duplicate-named single ss:// link into existing YAML
        let extra = profiles::extract_node_uris("ss://YWVzLTI1Ni1nY206cGFzcw==@203.0.113.99:8388#TestSS");
        let (updated_yaml, added, total) = profiles::append_nodes_to_yaml(&yaml, extra).unwrap();
        assert_eq!(added, vec!["TestSS 2".to_string()]);
        assert_eq!(total, 6);

        // Remove node cleanly
        let (after_rm, rem_total) = profiles::remove_node_from_yaml(&updated_yaml, "TestSS 2").unwrap();
        assert_eq!(rem_total, 5);

        // Validate final YAML with real mihomo binary on macOS
        #[cfg(target_os = "macos")]
        {
            let tmp = Sandbox::new();
            let p_path = tmp.0.join("profiles").join("multi.yaml");
            fs::write(&p_path, &after_rm).unwrap();
            let list = vec![ProfileItem {
                id: "m1".into(),
                name: "Multi".into(),
                url: String::new(),
                file_path: p_path.to_string_lossy().to_string(),
                local: true,
                used_gb: 0.0,
                total_gb: 0.0,
                expire: "-".into(),
                updated_at: "-".into(),
                nodes_count: 5,
                active: true,
                update_interval_hours: 0,
            }];
            profiles::build_runtime_config(&tmp.0, &AppSettings::default(), &list, &profiles::default_overrides())
                .unwrap();
        }
    }
}
