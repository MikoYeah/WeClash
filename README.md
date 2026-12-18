<div align="center">

<img src="./src-tauri/icons/128x128@2x.png" width="96" height="96" alt="WeClash Logo" />

# WeClash

**极简高颜值、防断网自愈、内置 AI / IP 纯净度体检的跨平台 Clash / mihomo 代理客户端**

[![Release](https://img.shields.io/github/v/release/MikoYeah/WeClash?style=flat-square&color=4a6cf7)](https://github.com/MikoYeah/WeClash/releases)
[![Build](https://img.shields.io/github/actions/workflow/status/MikoYeah/WeClash/release.yml?style=flat-square&label=build)](https://github.com/MikoYeah/WeClash/actions/workflows/release.yml)
[![Platform](https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-6366f1?style=flat-square)](#安装与下载)
[![Core](https://img.shields.io/badge/core-mihomo%20v1.19.2-10b981?style=flat-square)](https://github.com/MetaCubeX/mihomo)
[![Stack](https://img.shields.io/badge/stack-Tauri%202%20%2B%20React%2019%20%2B%20Rust-f59e0b?style=flat-square)](https://tauri.app)

**简体中文** · [English](./README_EN.md)

<br />

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="./docs/screenshots/dashboard-dark.png" />
  <source media="(prefers-color-scheme: light)" srcset="./docs/screenshots/dashboard-light.png" />
  <img src="./docs/screenshots/dashboard-light.png" alt="WeClash Overview" width="920" />
</picture>

</div>

---

## 核心特性

### 1. 原生级界面与丝滑微交互
- **双导航布局**：支持 VisionOS 风格 **左侧玻璃 Dock** 与 **顶部悬浮胶囊导航**，弹簧滑块切换，首帧零闪烁启动。
- **精细动效与主题**：内置 5 套精选主题色、深浅色自适应、环境氛围背景、电源启停旋转光轨、开关加载过渡动画，以及自研闲时自动隐藏的 macOS 风格悬浮滚动条。
- **高效托盘控制**：状态栏实时网速展示（macOS），支持在托盘子菜单直接切换主策略组节点、运行模式、系统代理与 TUN。

### 2. 内置 IP 纯净度与 AI 体检（独立标签页，设置可开关）
- **三路出口 IP 对照**：同屏实测 **国内直连 IPv4**、**Cloudflare 出口**、**Claude / AI 出口**，带国旗、归属地与一键复制。
- **AI 信任评分与风控检测**：0–100 渐变评分标尺，实时检测 **Claude / ChatGPT / Gemini** 地区支持、住宅/机房 IP 属性，以及 VPN / Proxy / Tor / IDC / Crawler / 滥用黑名单 6 项风控信号。
- **服务状态与泄露排查**：并发探测主流 AI 与开发服务延迟，拉取 **Claude & OpenAI 官方服务状态**；内置真实 **EDNS DNS 泄露检测**、**WebRTC UDP 泄露检测** 与本地设备指纹（时区一致性、Canvas/WebGL 指纹）。
- **多节点历史对比**：检测历史 100% 仅存本地，切换不同节点体检即可横向对比纯净度得分。

### 3. 防断网自愈、多场景快照与双锁防护
- **多套「常用网络守护」快照**：保存多套命名网络方案（如「公司内网」「家里直连」「日本静态」），支持一键应用、行内重命名、覆写/删除二次防误触确认。
- **双锁安全机制**：
  - **防误触锁**：一键锁定界面内的电源关闭、模式、节点、开关、订阅与规则操作，防止手滑破坏正常网络。
  - **防篡改锁**：后台每 4 秒巡检，自动拦截并还原其他软件对系统代理 / PAC / TUN 的外部修改。
- **一键强力排障**：提供「强制修复网络」「强制还原网络」与完整体检诊断建议报告。

### 4. 精细分流、订阅与跨平台 TUN
- **可视化应用分流与链式代理**：无需手写 YAML，直接为 Chrome / Safari / Edge / Arc / Firefox / 自定义应用绑定独立出口或静态住宅 IP 链式代理；支持「国内直连优先」开关。
- **节点彻底禁用**：一键将异常或高风控节点移出 `URLTest`（自动选择）与 `Fallback`（故障转移），收纳至可折叠紧凑区随时恢复。
- **用户友好的订阅与覆写**：可视化编辑名称、链接与独立更新周期，内置 Proxy / Rule Providers 实时刷新，同时保留 `merge.yaml` 与内置 Boa JS 引擎 (`function main(config)`) 高级覆写。
- **全平台常驻特权服务**：支持 **macOS (LaunchDaemon)**、**Linux (systemd)**、**Windows (SYSTEM Helper)** 三端免密 TUN，内核升级后自动提醒刷新服务。
- **安全更新与云同步**：支持本地导入/导出与 WebDAV 备份同步（导出自动脱敏密码）；内置 GitHub 自动更新并默认执行 **SHA-256 完整性校验**。

---

## 界面预览

### 概览控制台（深色 / 浅色双主题）

<table>
  <tr>
    <td align="center" width="50%">
      <img src="./docs/screenshots/dashboard-light.png" alt="Dashboard Light" />
      <br /><sub>浅色模式 · 概览控制台</sub>
    </td>
    <td align="center" width="50%">
      <img src="./docs/screenshots/dashboard-dark.png" alt="Dashboard Dark" />
      <br /><sub>深色模式 · 极光玻璃态</sub>
    </td>
  </tr>
</table>

### IP 纯净度与 AI 体检

<div align="center">
  <img src="./docs/screenshots/ip-audit.png" alt="IP Purity and AI Audit" width="900" />
</div>

### 代理节点管理 & 实时连接分析

<table>
  <tr>
    <td align="center" width="50%">
      <img src="./docs/screenshots/proxies.png" alt="Proxies Management" />
      <br /><sub>三层分区代理页 · 策略入口 / 可用节点 / 折叠禁用区</sub>
    </td>
    <td align="center" width="50%">
      <img src="./docs/screenshots/connections.png" alt="Connections Analytics" />
      <br /><sub>实时连接 · 按进程/域名聚合 · 历史记录 · 内核内存</sub>
    </td>
  </tr>
</table>

---

## 安装与下载

前往 [**GitHub Releases**](https://github.com/MikoYeah/WeClash/releases) 下载对应平台的最新安装包（所有发布包均内置 `mihomo v1.19.2` 并附带 `SHA256SUMS.txt` 校验清单）：

| 平台 | 安装包 | 说明 |
| :--- | :--- | :--- |
| **macOS (Apple Silicon)** | `WeClash_*_aarch64.dmg` | M1 / M2 / M3 / M4 芯片 Mac（推荐） |
| **macOS (Intel)** | `WeClash_*_x64.dmg` | Intel 芯片 Mac |
| **Windows (x64)** | `WeClash_*_x64-setup.exe` / `.msi` | Windows 10 / 11 (64-bit) |
| **Linux (x64)** | `WeClash_*_amd64.AppImage` / `.deb` | Ubuntu / Debian / 通用发行版 |

> **macOS 首次打开提示**：由于目前尚未购买 Apple 开发者公证证书，首次打开如提示「已损坏」或「无法验证开发者」，请将应用拖入 `/Applications` 后在终端执行一次：
> ```bash
> xattr -cr /Applications/WeClash.app
> ```

---

## 从源码构建

### 环境要求
- **Node.js** `22+` 与 **pnpm** `10+`
- **Rust** `stable` 工具链（含 `cargo`）
- Linux 构建需额外安装 WebKitGTK / AppIndicator 系统依赖（详见 [release.yml](./.github/workflows/release.yml)）

### 构建步骤

```bash
# 1. 克隆仓库并安装前端依赖
git clone https://github.com/MikoYeah/WeClash.git
cd weclash
pnpm install

# 2. 下载当前平台对应的 mihomo 内核（放入 src-tauri/binaries/）
pnpm fetch-core

# 3. 启动桌面端开发模式
pnpm tauri dev

# 4. 构建生产安装包（.dmg / .exe / .msi / .AppImage / .deb）
pnpm tauri build
```

### 运行后端测试

```bash
cd src-tauri
cargo test --lib
```

---

## 项目架构

```text
weclash/
├── src/                        # React 19 + TypeScript + Tailwind CSS v4 前端
│   ├── pages/
│   │   ├── Dashboard.tsx       # 概览、电源动效、常用网络守护、应用分流
│   │   ├── Proxies.tsx         # 策略组、三层节点网格、延迟条、禁用收纳区
│   │   ├── Profiles.tsx        # 可视化订阅管理、Providers、覆写开关
│   │   ├── Connections.tsx     # 实时/历史连接、进程与域名聚合、内核内存
│   │   ├── Rules.tsx           # 浏览器绑定、链式静态 IP、规则查看
│   │   ├── IpCheck.tsx         # IP 纯净度与 AI 体检、WebRTC/指纹、本地历史
│   │   ├── Logs.tsx            # mihomo 实时日志流
│   │   └── Settings.tsx        # 外观、TUN、特权服务、WebDAV、自动更新
│   └── components/             # SideDock、TopCapsuleBar、OverlayScrollbar、Modals
├── src-tauri/src/              # Tauri 2 + Rust 后端
│   ├── core.rs                 # mihomo 托管、旧内核接管、热重载重试与配置校验
│   ├── helper.rs               # 跨平台常驻特权服务（LaunchDaemon / systemd / SYSTEM）
│   ├── sysproxy.rs             # macOS / Windows / Linux 系统代理读写与防篡改
│   ├── profiles.rs             # 订阅解析、merge.yaml、Boa JS 脚本覆写、runtime 渲染
│   ├── audit.rs                # 三路出口 IP、风控评分、EDNS 泄露与官方服务探测
│   ├── backup.rs               # 本地 & WebDAV 脱敏备份同步
│   ├── update.rs               # GitHub Releases 代理感知更新与 SHA-256 校验
│   └── tray.rs                 # 菜单栏托盘与动态节点切换子菜单
└── .github/workflows/          # 三端自动编译打包与 SHA256SUMS 发布流水线
```

---

## 安全与隐私

- **零遥测、零云端收集**：所有配置、订阅、体检历史与指纹计算均在本地完成，不向任何第三方统计服务上报数据。
- **最小权限特权服务**：常驻特权守护进程仅执行安装时写入的固定 `mihomo` 路径，并在每次启动前强制校验内核 **SHA-256** 哈希。
- **凭据脱敏保护**：导出本地备份或同步至 WebDAV 时自动剔除 WebDAV 密码，避免敏感凭据明文泄露。
- **安装包完整性校验**：内置自动更新在安装前核验官方发布的 `SHA256SUMS.txt`，校验失败直接中止。

---

## 致谢与声明

- 代理核心基于 [MetaCubeX/mihomo](https://github.com/MetaCubeX/mihomo)
- 桌面框架基于 [Tauri v2](https://tauri.app)，JS 覆写引擎基于 [Boa](https://github.com/boa-dev/boa)，图标来自 [Lucide](https://lucide.dev)
- 本项目仅用于合法网络调试、科研与跨区域开发测试，请严格遵守当地法律法规。

---

## 许可证

WeClash 采用 [GNU General Public License v3.0](LICENSE)（GPL-3.0-only）许可证。

2026-12-18 之前发布的版本曾以 MIT 许可证提供，该授权对那些版本继续有效；自本次变更起，项目以 GPL-3.0-only 分发。

欢迎贡献代码，贡献将按我们的[贡献者许可协议（CLA）](CLA.md)接受，详见 [CONTRIBUTING.md](CONTRIBUTING.md)。
