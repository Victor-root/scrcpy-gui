# ScrcpyGUI

Two crates live on this branch: the engine, which does the work, and the Windows
front end, which draws the window.

## Front end (`app/`)

A native Windows window drawn without any UI library: the Win32 functions it
needs are declared by hand, and a small software renderer paints everything
(rounded shapes, icons, text, shadows, the blurred backdrop of dialogs). Only
the parts that changed since the previous frame are repainted, so ordinary
interaction costs well under a millisecond.

```
app/
  src/win32.rs      the Win32 calls used, declared by hand
  src/platform.rs   window, pixel buffer, messages, clipboard, file dialogs
  src/gfx/          canvas, shapes, vector rasteriser, icons, text
  src/scene.rs      draw commands, frame comparison, repainting
  src/ui.rs         the controls (buttons, sliders, fields, menus)
  src/view.rs       the main window
  src/overlays.rs   console, accent picker, dialogs, menus, toasts
  src/app.rs        state and the bridge to the engine
```

```
cd app
cargo build --release --target x86_64-pc-windows-gnu
CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUNNER=wine64 cargo test --target x86_64-pc-windows-gnu
```

Two features exist for development only and are never part of a release build:
`demo` (fictional devices, `SCRCPYGUI_DEMO=normal|run|empty`, and
`SCRCPYGUI_SIZE=1600x1000`) and `perf` (frame-time scenarios, `SCRCPYGUI_BENCH=<file>`).

## Engine

The part of ScrcpyGUI that does the work, with no user interface in it. It drives
adb, scrcpy and Gnirehtet, and keeps what a front end would otherwise have to
keep itself: the saved settings, the device list, the sessions.

A front end creates an `Engine`, listens to the `Event`s it raises, and calls its
methods. Nothing in `engine/` knows what draws on screen.

```
engine/
  src/lib.rs        public surface
  src/engine/       the Engine handle: settings, devices, sessions
  src/adb/          device listing, wireless connect and pair, shell commands
  src/scrcpy/       session options, arguments, audio, cameras, running sessions
  src/window/       mirror window position, recentre, screenshot, drag (Windows)
  src/gnirehtet/    internet sharing through the Gnirehtet relay
  src/install/      downloading and updating scrcpy and Gnirehtet
  src/devices/      the live device list and friendly names
  src/settings/     the settings file
  tests/            the device workflow against a stand-in adb script
```

```
cd engine
cargo test
cargo clippy --all-targets
```

The previous webview front end, built on Tauri and React, lives on the `vroot`
branch.
