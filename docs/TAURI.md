# Native Tauri application

The Tauri shell embeds the Rust engine directly in `src-tauri`. The UI calls
the native Axum router through a Tauri `invoke` command; desktop and Android
builds do not use the WebAssembly engine or a localhost HTTP server.

The browser build keeps its existing WASM fallback for GitHub Pages and
offline web use. Tauri shows a `NATIVE` badge at startup. Passing
`?engine=wasm` is available only for a deliberate diagnostic comparison.

## Local setup

Install the Tauri CLI once:

```sh
cargo install tauri-cli --locked
```

Linux also needs the WebKitGTK development packages:

```sh
sudo apt-get install libwebkit2gtk-4.1-dev build-essential curl wget file \
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev patchelf
```

Then install the frontend dependencies and build the native desktop bundle:

```sh
cd web && npm ci && cd ..
cargo tauri icon src-tauri/icons/app-icon.svg
cargo tauri dev
cargo tauri build
```

Platform-specific Make targets are available in the root Makefile:

```sh
make tauri-linux
make tauri-windows
make tauri-macos
make tauri-android-init
make tauri-android
make tauri-android-arm64
make tauri-android-armv7
```

Windows and macOS bundles should be built on their native runners. Android
requires Java 17, the Android SDK/NDK and an initialized Tauri Android
project. `tauri-android` generates separate APKs for `aarch64` (ARM64/64-bit)
and `armv7` (ARMv7/32-bit). The workflow
[`tauri.yml`](../.github/workflows/tauri.yml) builds Linux, Windows, macOS and
uploads both Android APKs on every manual run or version tag.

## Native command boundary

`src-tauri/src/lib.rs` owns one `AppState` and routes each frontend request
through the Rust server handlers in-process. This preserves the existing
API schemas while keeping search, NNUE and SIMD execution native. The
frontend adapter is [`web/src/api/tauri.ts`](../web/src/api/tauri.ts).
