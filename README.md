# Tabby Desktop Pet (`tabby-pet`)

A lightweight, context-aware Windows 10/11 desktop pet written in pure Rust using the Win32 `windows` crate directly—no Electron, no WebView, no GPU runtime, and no async runtime.

## Project Layout

- `src/main.rs` — Entry point, single-instance named mutex, Per-Monitor V2 DPI setup, global hotkey (`Ctrl+Alt+C`), and adaptive `MsgWaitForMultipleObjects` event loop.
- `src/window.rs` — Single `WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE` window, per-pixel `WM_NCHITTEST` alpha click-through, drag/click/double-click, multi-monitor & `SHAppBarMessage(ABM_GETTASKBARPOS)` taskbar detection, `SHQueryUserNotificationState` fullscreen/DND auto-hide, display/power/`TaskbarCreated` handling.
- `src/render.rs` — Single reusable 32-bit top-down DIB section (`CreateDIBSection`) + `UpdateLayeredWindow` (`AC_SRC_ALPHA`), horizontal flip at draw time, zero per-frame allocations, and dirty-state skip.
- `src/atlas.rs` — Loads the pre-baked `CAT1` RLE-compressed premultiplied-BGRA atlas (`assets/atlas.bin`).
- `src/animation.rs` — Data-driven animation player reading `assets/animations.toml`.
- `src/behavior.rs` — Finite state machine with weighted transitions, blended transition clips, cooldowns, needs (`hunger`, `thirst`, `energy`, `affection`), gravity/drag physics, time-of-day modulation, and optional soft procedural WAV purr/meow (`PlaySoundW`).
- `src/input.rs` — Context sensor (`GetForegroundWindow` + `Progman`/`WorkerW` desktop detection, `GetLastInputInfo` idle & privacy-safe fast-typing detection, `GetSystemPowerStatus` battery saver).
- `src/tray.rs` — Programmatically generated 16×16 orange tabby tray icon (`Shell_NotifyIconW`) and full context menu.
- `src/config.rs` — Persistent `config.toml` and `HKCU\...\Run` startup registry toggle.
- `src/bin/slice.rs` — Offline sprite sheet slicer & `CAT1` atlas packer.

## Build & Run

1. **Slice the sprite sheets and pack the atlas** (generates `assets/atlas.bin`, `assets/atlas.png`, and `assets/animations.toml`):
   ```powershell
   cargo run --bin slice
   ```

2. **Run in debug mode**:
   ```powershell
   cargo run
   ```

3. **Build the optimized release `.exe`** (under 5 MB):
   ```powershell
   cargo build --release
   ```
   To embed `assets/atlas.bin` and `assets/animations.toml` directly into the `.exe` (`include_bytes!` / `include_str!`), run after `slice`:
   ```powershell
   cargo build --release --features embed-atlas
   ```
   The binary is output to `target\release\tabby-pet.exe`.

## Extending Animations

Edit `assets/animations.toml` to add new animations or adjust `fps`, `loop_anim`, or frame index lists—no recompilation is required when `assets/animations.toml` sits beside the executable or in `assets/`.

## Memory & CPU Targets

- **Memory (<15 MB idle / <25 MB animating)**: The offline `slice` tool pre-bakes all frames into a single RLE-compressed premultiplied-BGRA `atlas.bin` (~16 KB per 128×128 frame decoded), so no PNG decoder or source sheets live in RAM. Rendering reuses one `CreateDIBSection` buffer with zero per-frame heap allocations.
- **CPU (<1% avg / ~0% sleeping)**: Uses `MsgWaitForMultipleObjects` with adaptive timeouts (~18 FPS while moving, ~6 FPS while idle, 1 Hz / `INFINITE` when asleep or paused) and skips `UpdateLayeredWindow` whenever frame, position, and overlay are unchanged.
- **Binary size (<5 MB)**: `Cargo.toml` sets `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, and `strip = true`, and `tabby-pet.exe` links only the required Win32 APIs.

### Measuring

- **Task Manager**: Open *Details* tab → check *Memory (active private working set)* and *CPU* for `tabby-pet.exe`.
- **Win32 API (`GetProcessMemoryInfo`)**: Query `PROCESS_MEMORY_COUNTERS::WorkingSetSize` and `PrivateUsage` against the running process handle.
