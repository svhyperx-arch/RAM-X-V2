# RAM X V2

> **ULTIMATE MEMORY ENGINE • SVHYPER-X**

An ultra-lightweight, native Windows memory optimizer built from scratch in **100% Pure Rust** — **no Electron, no Tauri, no WebView2, no Node.js, no `tokio`, and no `sysinfo`**.

RAM X V2 compiles to a **~3.4 MB single portable `.exe`** and idles at **~8–9 MB RAM** while providing direct Windows NT kernel memory purging, real Standby List monitoring, and a zero-micro-stutter **Safe Auto-Clean Guard**.

---

## Highlights

- **100% Pure Rust + Native Win32/NT Syscalls** — Direct `kernel32.dll`, `advapi32.dll`, and `ntdll.dll` bindings via `windows-sys` (`GlobalMemoryStatusEx`, `NtQuerySystemInformation`, `NtSetSystemInformation`, `GetSystemTimes`, `SetSystemFileCacheSize`).
- **Tiny Footprint** — Single stripped LTO release binary (`~3.4 MB`), `#![windows_subsystem = "windows"]` (zero console flash), runtime-loaded Windows Segoe UI typography, and compile-time pre-rendered icons (`image` used strictly in `[build-dependencies]`).
- **True Standby List Readout** — Queries kernel `SystemMemoryListInformation` directly for accurate live **In Use**, **Standby**, and **Free** memory metrics.
- **5-Stage Kernel Purge Pipeline** — One-click full memory flush with real-time per-stage status (`READY` / `PURGING` / `DONE`):
  1. `Empty Working Sets`
  2. `Empty System Working Set`
  3. `Empty Modified Page List`
  4. `Empty Priority 0 Standby List`
  5. `Empty Standby List`
- **Safe Auto-Clean Guard (Zero Micro-Stutter)** — Runs **only** Steps 4 & 5 (Standby Lists) automatically so active games and apps never stutter:
  - Configurable RAM thresholds: `75%` | `80%` | `85%` | `90%`
  - Mandatory **180-second (3-minute) cooldown** with live `MM:SS` countdown
  - **CPU Load Guard** via Win32 `GetSystemTimes` — automatically pauses auto-clean whenever CPU load exceeds `85%`
- **Compact Native UI & System Tray** — Frameless transparent `325 × 545` rounded widget with **Matte Obsidian Dark Mode** (default) & **Light Mode**, macOS-style traffic-light controls, custom embedded `DarkestCurse` title font, lightweight INI config (`%APPDATA%\RAMX\ramx_config.ini`), single-instance guard, and native system tray (**Show/Hide**, **Quick Safe Clean**, **Ultimate 1-Click Purge**, **Toggle Auto-Clean**, **Exit**).

---

## Requirements

- **OS:** Windows 10 / Windows 11 (x64)
- **Privileges:** Administrator (embedded UAC `requireAdministrator` manifest enables `SeProfileSingleProcessPrivilege`, `SeIncreaseQuotaPrivilege`, and `SeDebugPrivilege`)
- **Build Toolchain:** Rust (`x86_64-pc-windows-msvc`) + Visual Studio Build Tools / Windows SDK (`rc.exe`)

---

## Build & Run

```powershell
# Run unit tests (kernel ABI, live memory query, CPU sampler, Auto-Clean guard, INI config)
cargo test

# Build optimized single-binary release executable
cargo build --release
```

Output binary: `target\release\ram-x-v2.exe`

---

## Project Layout

```text
├── assets/
│   ├── DarkestCurse.otf   # Embedded brand font for the "RAM X" header title
│   └── logo.jpeg          # Source icon pre-rendered at build time into .ico + RGBA
├── build.rs               # Embeds UAC admin manifest, PerMonitorV2 DPI, version info & icons
├── src/
│   ├── main.rs            # Windows subsystem entrypoint, single-instance mutex, viewport setup
│   ├── memory.rs          # Direct Win32/NT kernel memory query, CPU sampler & 5-stage purge engine
│   ├── autoclean.rs       # Zero-micro-stutter Safe Standby Auto-Clean guard & 180s cooldown
│   ├── config.rs          # Zero-dependency plain-text INI persistence (%APPDATA%\RAMX\ramx_config.ini)
│   ├── icon.rs            # Compile-time pre-rendered squircle RGBA assets (32/64/96px)
│   ├── tray.rs            # Native Windows system tray menu, live tooltip & zero-overhead hide
│   └── ui.rs              # Compact 325×545 frameless egui Glow UI with Dark & Light themes
└── Cargo.toml             # Minimal dependencies + size/LTO release profile
```
