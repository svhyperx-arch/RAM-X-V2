<div align="center">

<img src="assets/logo.jpeg" alt="RAM X V2 Logo" width="115" />

# RAM X V2

**ULTIMATE MEMORY ENGINE • ENGINEERED BY SVHYPER-X**

An ultra-lightweight, native Windows memory utility built from scratch in **100% Pure Rust** — zero Electron, zero Tauri, zero WebView2, and zero heavy async runtimes.

<p>
  <a href="https://github.com/svhyperx-arch/RAM-X-V2/releases/latest">
    <img src="https://img.shields.io/github/v/release/svhyperx-arch/RAM-X-V2?style=flat-square&color=0F172A&label=Release" alt="Latest Release" />
  </a>
  <img src="https://img.shields.io/badge/Language-100%25%20Pure%20Rust-0F172A?style=flat-square&logo=rust&logoColor=white" alt="Pure Rust" />
  <img src="https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011%20(x64)-0F172A?style=flat-square&logo=windows11&logoColor=white" alt="Windows x64" />
  <img src="https://img.shields.io/badge/Binary-3.39%20MB-0F172A?style=flat-square" alt="Binary Size" />
  <img src="https://img.shields.io/badge/Idle%20Footprint-~8%20MB%20RAM-10B981?style=flat-square" alt="Idle RAM" />
</p>

<p>
  <a href="https://github.com/svhyperx-arch/RAM-X-V2/releases/latest"><strong>Download Latest (.exe)</strong></a>
  &nbsp;•&nbsp;
  <a href="#real-world-benchmark-before-vs-after"><strong>Benchmark</strong></a>
  &nbsp;•&nbsp;
  <a href="#architecture--engineering"><strong>Architecture</strong></a>
  &nbsp;•&nbsp;
  <a href="#safe-auto-clean-guard"><strong>Safe Auto-Clean</strong></a>
  &nbsp;•&nbsp;
  <a href="#building-from-source"><strong>Build from Source</strong></a>
</p>

</div>

---

## Interface Preview

<div align="center">
  <table>
    <tr>
      <td align="center">
        <strong>Dark Mode (Default)</strong><br /><br />
        <img src="assets/%7B9907DA3B-E0D2-4EA6-9412-DCE4F64FEF7F%7D.png" alt="RAM X V2 Dark Mode" width="310" />
      </td>
      <td align="center">
        <strong>Light Mode</strong><br /><br />
        <img src="assets/%7B187D832C-ABE9-448E-A87C-9688989A68E8%7D.png" alt="RAM X V2 Light Mode" width="310" />
      </td>
    </tr>
  </table>
</div>

---

## Real-World Benchmark (Before vs. After)

Tested via Windows Task Manager on **8.0 GB DDR4** (`5.9 GB` usable) using **Ultimate 1-Click Purge**:

<div align="center">
  <table>
    <tr>
      <td align="center">
        <strong>Before Purge</strong><br /><br />
        <img src="assets/%7B9755C42B-00EC-4107-9BF3-EA3EFAA50CA2%7D.png" alt="Task Manager Before Purge" width="420" />
      </td>
      <td align="center">
        <strong>After 1-Click Purge</strong><br /><br />
        <img src="assets/%7B8A2C093D-1B70-4BD6-9B8C-D737753653B3%7D.png" alt="Task Manager After Purge" width="420" />
      </td>
    </tr>
  </table>
</div>

| Memory Metric | Before | After | Impact |
| :--- | :---: | :---: | :---: |
| **In Use** | `3.7 GB` | `1.3 GB` | **`-2.4 GB` (`-65%`)** |
| **Available RAM** | `2.2 GB` | `4.6 GB` | **`+2.4 GB` reclaimed** |
| **Cached Memory** | `792 MB` | `218 MB` | **`-574 MB` flushed** |

---

## Overview

Most modern memory utilities suffer from an ironic flaw: relying on heavy browser runtimes (Electron / WebView) that consume hundreds of megabytes just to sit in the background.

**RAM X V2** eliminates that overhead completely. Compiled directly to native Windows x64 machine code with LTO and symbol stripping, it ships as a single **3.39 MB portable executable** with an **~8 MB idle working set**—delivering real Windows NT kernel memory purging, accurate Standby List telemetry, and zero-stutter automated background protection.

---

## Key Highlights

* **100% Pure Rust & Direct Win32/NT Syscalls** — Interfaces directly with `kernel32.dll`, `advapi32.dll`, and `ntdll.dll` (`GlobalMemoryStatusEx`, `NtQuerySystemInformation`, `NtSetSystemInformation`, `GetSystemTimes`, `SetSystemFileCacheSize`) without external runtime bloat.
* **True Standby List Telemetry** — Queries kernel `SystemMemoryListInformation` every second for accurate real-time **In Use**, **Standby**, and **Free** physical memory readouts.
* **5-Stage Kernel Purge Pipeline** — One-click full memory flush running asynchronously on a dedicated worker thread with live step feedback (`READY` → `PURGING` → `DONE`) and exact memory reclaimed telemetry.
* **Safe Auto-Clean (Zero-Stutter Guard)** — Intelligent background Standby reclamation engineered specifically to avoid frame drops, hitching, or SSD thrashing during gaming and heavy workloads.
* **Refined Native Widget UI** — Compact frameless macOS-inspired rounded window (`eframe`/`egui` Glow renderer), Dark Mode default with Light Mode toggle, native System Tray minimization (zero repaint load when hidden), and single-instance mutex focus handling.

---

## Architecture & Engineering

### 5-Stage Kernel Purge Pipeline
Triggered manually via **ULTIMATE 1-CLICK PURGE**, the engine executes five native Windows kernel memory operations in sequence:

1. **Empty Working Sets** — Trims resident memory pages from active user-mode processes (`MemoryEmptyWorkingSets`).
2. **Empty System Working Set** — Flushes the Windows system file cache (`SetSystemFileCacheSize`).
3. **Empty Modified Page List** — Flushes dirty modified pages to storage and transitions them to standby (`MemoryFlushModifiedList`).
4. **Empty Priority 0 Standby List** — Reclaims lowest-priority cached standby pages first (`MemoryPurgeLowPriorityStandbyList`).
5. **Empty Standby List** — Releases remaining standby cache pages back into free physical memory (`MemoryPurgeStandbyList`).

---

## Safe Auto-Clean Guard

Unlike aggressive background cleaners that cause micro-stutter by repeatedly flushing active working sets, **Safe Auto-Clean** operates under strict performance safeguards:

| Safeguard | Mechanism |
| :--- | :--- |
| **Safe-Mode Pipeline Only** | Automatically flushes **Priority 0 Standby List** and **Standby List** only. Active working sets and modified lists are never flushed automatically. |
| **Configurable Threshold** | Triggers only when physical RAM usage crosses your selected target (`75%`, `80%`, `85%`, or `90%`). |
| **Cooldown Protection** | Enforces a mandatory **180-second** cooldown between automatic cleanings to prevent CPU and disk thrashing. |
| **CPU Load Guard** | Computes live CPU utilization via Win32 `GetSystemTimes` and defers cleaning whenever CPU load exceeds **85%**. |

---

## Technical Specifications

| Metric | Specification |
| :--- | :--- |
| **Core Language** | 100% Pure Rust (`#![windows_subsystem = "windows"]`) |
| **Rendering Engine** | `eframe` / `egui` (Hardware-accelerated Glow renderer) |
| **Executable Size** | `3.39 MB` (LTO, stripped, single portable `.exe`) |
| **Idle Working Set** | `~8–9 MB` (zero repaint overhead while in System Tray) |
| **Supported OS** | Windows 10 / Windows 11 (64-bit) |
| **Required Privileges** | Administrator (embedded UAC manifest for NT memory privileges) |
| **Config Persistence** | `%APPDATA%\RAMX\ramx_config.ini` |

---

## Installation & Usage

### Portable Release (Recommended)
1. Download **`ram-x-v2.exe`** from the [**Latest Release**](https://github.com/svhyperx-arch/RAM-X-V2/releases/latest).
2. Run the executable — Windows UAC will automatically prompt for Administrator elevation to enable `SeProfileSingleProcessPrivilege` and `SeIncreaseQuotaPrivilege`.
3. Click the **yellow minimize dot** to send RAM X V2 cleanly to the Windows System Tray (right-click the tray icon for quick actions).

### Building from Source
Requires the Rust toolchain (`x86_64-pc-windows-msvc`) and Visual Studio C++ Build Tools.

```bash
git clone [https://github.com/svhyperx-arch/RAM-X-V2.git](https://github.com/svhyperx-arch/RAM-X-V2.git)
cd RAM-X-V2
cargo build --release
```

The standalone release binary will be output to:
```text
target/release/ram-x-v2.exe
```

---

<div align="center">
  <sub>Engineered and maintained by <strong>SVHYPER-X</strong> • Built with precision in Pure Rust.</sub>
</div>
