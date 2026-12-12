# ScrcpyGUI engine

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
