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

### Android 4.4–6 Java interface

The Tauri Android shell targets Android 7/API 24 or newer. For Android 4.4–6,
the repository also has a separate native Java interface in
[`android-legacy/`](../android-legacy). It draws the 36×36 board with Android
Canvas and uses native widgets for the toolbar, status, engine panel and move
log, calling the same Rust engine through JNI (no WebView and no WASM). The
board palette, pentagon pieces, kanji, highlights and controls mirror the web
frontend while remaining a genuine Android UI:

```sh
make android-legacy-apk
```

The build produces five APKs with version-specific minimum SDK and a single
ABI each:

- Android 4.4/API 19: ARMv7 (32-bit)
- Android 5/API 21: ARMv7 (32-bit) and ARM64 (64-bit)
- Android 6/API 23: ARMv7 (32-bit) and ARM64 (64-bit)

There is no Android 4.4/ARM64 APK because Android supports 64-bit ARM apps
starting with Android 5.0/API 21. GitHub Releases publish all five variants
with version and ABI in each filename.
The legacy ARMv7 library targets API 19, so build it with Android NDK r25;
NDK r26 and newer no longer include KitKat API 19/20 support.

KitKat's bionic does not export `epoll_create1` or `dl_iterate_phdr` (both
arrived in API 21), while the Rust standard library references them. Android's
loader resolves every non-weak undefined symbol at `dlopen()` time, so without
a fallback the app closes immediately with
`cannot locate symbol "epoll_create1"`. `src/android_compat.rs` provides both
symbols for the legacy build, and `scripts/build-android-legacy.sh` fails the
build if either one becomes unresolved again.

Windows and macOS bundles should be built on their native runners. Android
requires Java 17, the Android SDK/NDK and an initialized Tauri Android
project. `tauri-android` generates separate APKs for `aarch64` (ARM64/64-bit)
and `armv7` (ARMv7/32-bit). The workflow
[`tauri.yml`](../.github/workflows/tauri.yml) builds Linux, Windows, macOS and
uploads both Android APKs on every manual run or version tag.

## Installing updates and keeping data

The browser and Tauri interfaces check GitHub Releases when they start; the
legacy Android interface does the same asynchronously. A newer stable release
adds a dismissible notice with a link to the download page. The notice does not
install an update in the background.

Android updates must keep the same application ID and release signing key.
Tauri keeps its configured identifier; the Java legacy app has its separate,
stable `com.elgabo45.taikyokushogi.legacy` ID, so both apps can coexist. Tauri
derives Android `versionCode` from SemVer, and the legacy Gradle build derives
its version name and code from the root `Cargo.toml`; CI checks both values in
the APKs. Use the signed release APK and the matching ABI/API variant when
updating. Debug APKs use a different signature and cannot replace release
installs.

Normal in-place Android updates retain app data, including saved themes and
preferences, provided the ID and signing key stay unchanged. Browser
`localStorage` is retained across deployments at the same origin; Tauri webview
data is retained across normal app upgrades. Uninstalling an app, clearing its
storage, or changing the browser origin can remove or separate that data.

### Android release signing

Release APKs must be signed before Android can install them. The Tauri
workflow signs both ABI-specific APKs with one persistent release keystore;
keep that keystore backed up and use the same one for every release so users
can install updates without uninstalling the app.

Generate the keystore outside the repository on a trusted machine:

```sh
keytool -genkeypair -v \
  -keystore "$HOME/taikyokushogi-release.jks" \
  -alias taikyokushogi \
  -keyalg RSA -keysize 2048 -validity 10000
```

Keep the keystore private and make a secure backup. In GitHub, open
**Settings → Secrets and variables → Actions** and create these repository
secrets:

| Secret | Value |
| --- | --- |
| `ANDROID_KEYSTORE_BASE64` | Output of `base64 -w 0 "$HOME/taikyokushogi-release.jks"` |
| `ANDROID_KEYSTORE_PASSWORD` | Keystore password |
| `ANDROID_KEY_ALIAS` | `taikyokushogi` |
| `ANDROID_KEY_PASSWORD` | Password for the alias (use the keystore password if the key uses it) |

Never commit the keystore or put its contents or passwords in chat. The
workflow verifies each signature and fails rather than publishing unsigned
APKs if a secret is missing or signing fails.

## Native command boundary

`src-tauri/src/lib.rs` owns one `AppState` and routes each frontend request
through the Rust server handlers in-process. This preserves the existing
API schemas while keeping search, NNUE and SIMD execution native. The
frontend adapter is [`web/src/api/tauri.ts`](../web/src/api/tauri.ts).
