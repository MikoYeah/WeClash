<div align="center">

<img src="./src-tauri/icons/128x128@2x.png" width="96" height="96" alt="WeClash Logo" />

# WeClash

**A sleek, self-healing cross-platform Clash / mihomo proxy client with built-in AI & IP Purity Audit**

[![Release](https://img.shields.io/github/v/release/MikoYeah/WeClash?style=flat-square&color=4a6cf7)](https://github.com/MikoYeah/WeClash/releases)
[![Build](https://img.shields.io/github/actions/workflow/status/MikoYeah/WeClash/release.yml?style=flat-square&label=build)](https://github.com/MikoYeah/WeClash/actions/workflows/release.yml)
[![Platform](https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-6366f1?style=flat-square)](#installation)
[![Core](https://img.shields.io/badge/core-mihomo%20v1.19.2-10b981?style=flat-square)](https://github.com/MetaCubeX/mihomo)
[![Stack](https://img.shields.io/badge/stack-Tauri%202%20%2B%20React%2019%20%2B%20Rust-f59e0b?style=flat-square)](https://tauri.app)

[简体中文](./README.md) · **English**

<br />

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="./docs/screenshots/dashboard-dark.png" />
  <source media="(prefers-color-scheme: light)" srcset="./docs/screenshots/dashboard-light.png" />
  <img src="./docs/screenshots/dashboard-light.png" alt="WeClash Overview" width="920" />
</picture>

</div>

---

## Highlights

### 1. Native-Grade UI & Fluid Micro-Interactions
- **Dual Navigation Layouts**: Switch freely between a VisionOS-inspired floating **Left Glass Dock** and a **Top Capsule Bar** with spring-sliding indicators and flicker-free first-frame startup.
- **Refined Motion & Themes**: 5 curated accent palettes, automatic Light/Dark theme, ambient effects, orbital start/stop Power button animations, loading toggle capsules, and a custom macOS-style auto-hiding floating overlay scrollbar.
- **Direct System Tray Control**: Live menu bar speed readout (macOS) plus a dynamic tray submenu to switch proxy nodes, routing mode, System Proxy, and TUN without opening the main window.

### 2. Built-In IP Purity & AI Audit (Optional Tab, Toggleable in Settings)
- **3-Channel Exit IP Comparison**: Inspect **Domestic Direct IPv4**, **Cloudflare Egress**, and **Claude / AI Egress** side by side with flags, geolocation, and 1-click copy.
- **AI Trust Score & Risk Signals**: 0–100 spectrum gauge with **Claude / ChatGPT / Gemini** regional availability, Residential/ISP vs. Datacenter classification, and 6 security signals (VPN, Proxy, Tor, IDC, Crawler, Abuse).
- **Live Availability & Leak Checks**: Real-time latency probes for AI/dev services, official **Claude & OpenAI** status indicators, real **EDNS DNS leak detection**, **WebRTC UDP leak detection**, and 100% local timezone & Canvas/WebGL fingerprint consistency checks.
- **Local Multi-Node History**: Compare exit purity scores across different proxy nodes locally with zero cloud upload.

### 3. Self-Healing Network Guard & Dual Locks
- **Multi-Preset Saved Networks**: Save multiple named working network snapshots (e.g., *Office*, *Home*, *Japan Static*) with 1-click apply, inline rename, and confirmation-guarded overwrite/delete.
- **Dual Lock Protection**:
  - **UI Edit Lock**: Prevents accidental clicks on power-off, mode, nodes, switches, profiles, and rules.
  - **Anti-Tamper Lock**: Background 4s watcher that automatically heals external modifications to OS proxy, PAC, or TUN.
- **One-Click Recovery**: Dedicated **Force Repair Network**, **Force Reset Network**, and actionable diagnostic reports.

### 4. Precision Routing, Subscriptions & Cross-Platform TUN
- **Visual App/Browser Split Routing & Chained Proxies**: Bind individual browsers or apps to specific nodes or chained static residential IPs visually—no manual YAML required.
- **Node Disabling**: Exclude unhealthy or flagged nodes completely from `URLTest` and `Fallback` groups into a collapsible compact tray.
- **User-Friendly Profiles & Overrides**: Visual editor for profile metadata and per-profile update intervals, live Proxy/Rule Providers panel, plus `merge.yaml` and a full embedded **Boa JS engine** (`function main(config)`).
- **Cross-Platform Privileged TUN Helpers**: Passwordless TUN via resident privileged helpers on **macOS (LaunchDaemon)**, **Linux (systemd)**, and **Windows (SYSTEM task)**, with automatic core-hash drift detection after app upgrades.
- **Verified Updates & WebDAV Sync**: Local & WebDAV backup (credentials automatically redacted on export) and proxy-aware GitHub auto-updates verified against `SHA256SUMS.txt`.

---

## Screenshots

<table>
  <tr>
    <td align="center" width="50%">
      <img src="./docs/screenshots/dashboard-light.png" alt="Dashboard Light" />
      <br /><sub>Overview · Light Mode</sub>
    </td>
    <td align="center" width="50%">
      <img src="./docs/screenshots/dashboard-dark.png" alt="Dashboard Dark" />
      <br /><sub>Overview · Dark Mode</sub>
    </td>
  </tr>
</table>

<div align="center">
  <img src="./docs/screenshots/ip-audit.png" alt="IP Purity and AI Audit" width="900" />
  <br /><sub>IP Purity & AI Audit · 3-Channel Egress, Trust Score, DNS & WebRTC Leak Tests</sub>
</div>

<br />

<table>
  <tr>
    <td align="center" width="50%">
      <img src="./docs/screenshots/proxies.png" alt="Proxies" />
      <br /><sub>3-Tier Proxies View · Shortcuts, Latency Bars & Disabled Tray</sub>
    </td>
    <td align="center" width="50%">
      <img src="./docs/screenshots/connections.png" alt="Connections" />
      <br /><sub>Connections · Process/Domain Grouping, History & Core Memory</sub>
    </td>
  </tr>
</table>

---

## Installation

Download the latest release for your platform from [**GitHub Releases**](https://github.com/MikoYeah/WeClash/releases) (every release bundles `mihomo v1.19.2` and publishes `SHA256SUMS.txt`):

| Platform | Package | Notes |
| :--- | :--- | :--- |
| **macOS (Apple Silicon)** | `WeClash_*_aarch64.dmg` | M1 / M2 / M3 / M4 Macs |
| **macOS (Intel)** | `WeClash_*_x64.dmg` | Intel-based Macs |
| **Windows (x64)** | `WeClash_*_x64-setup.exe` / `.msi` | Windows 10 / 11 (64-bit) |
| **Linux (x64)** | `WeClash_*_amd64.AppImage` / `.deb` | Ubuntu / Debian / Generic Linux |

> **macOS First Launch**: Because builds are not yet Apple-notarized, if macOS displays *"cannot be verified"* or *"damaged"*, drag `WeClash.app` to `/Applications` and run:
> ```bash
> xattr -cr /Applications/WeClash.app
> ```

---

## Build from Source

```bash
git clone https://github.com/MikoYeah/WeClash.git
cd weclash
pnpm install
pnpm fetch-core     # Downloads the mihomo core for your platform
pnpm tauri dev      # Run in development mode
pnpm tauri build    # Build production installers
```

Run Rust unit tests:

```bash
cd src-tauri && cargo test --lib
```

---

## Security & Privacy

- **Zero Telemetry**: All configs, profiles, audit history, and device fingerprints stay strictly on your machine.
- **Least-Privilege TUN Helper**: The resident daemon only spawns the exact `mihomo` binary pinned at install time after verifying its **SHA-256** hash.
- **Credential Redaction**: WebDAV passwords are stripped automatically before writing or uploading backup bundles.
- **SHA-256 Verified Updates**: Downloaded release packages are verified against `SHA256SUMS.txt` prior to staging.

---

## Acknowledgements

- Proxy core powered by [MetaCubeX/mihomo](https://github.com/MetaCubeX/mihomo)
- Built with [Tauri v2](https://tauri.app), [React 19](https://react.dev), [Boa JS Engine](https://github.com/boa-dev/boa), and [Lucide Icons](https://lucide.dev)

---

## License

WeClash is licensed under the [GNU General Public License v3.0](LICENSE) (GPL-3.0-only).

Versions released before 2026-12-18 were available under the MIT License; that grant remains valid for those versions. From this change onward, the project is distributed under the GPL-3.0-only.

Contributions are welcome and are accepted under our [Contributor License Agreement](CLA.md) — see [CONTRIBUTING.md](CONTRIBUTING.md).
