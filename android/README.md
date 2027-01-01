# Android TV app

A minimal Android TV frontend. It lists the Congress archive, loaded through
`player-core`. Opening a conference and playback are not implemented yet.

- **UI:** Kotlin with Compose for TV.
- **Shared core:** `crates/player-android` exposes `player-core` to Kotlin
  through [UniFFI](https://mozilla.github.io/uniffi-rs). The Gradle task
  `buildRust` builds it for every ABI and generates the Kotlin bindings. Keep
  application logic in `player-core`.

## Requirements

- JDK 17 or newer
- Android SDK, with `ANDROID_HOME` set, platform 37.1 and NDK 28.2.13676358
- The Rust targets and `cargo-ndk`:

```sh
rustup target add armv7-linux-androideabi aarch64-linux-android i686-linux-android x86_64-linux-android
cargo install cargo-ndk --locked
```

## Build and run

Run these in this directory, with a TV or TV emulator connected:

```sh
./gradlew installDebug
adb shell am start -n de.gpkvt.mediacccplayer/.MainActivity
```

To save time, build only the ABI your device needs. `x86` suits most TV
emulator images:

```sh
./gradlew installDebug -PrustAbis=x86
```

Check changes with `./gradlew lintDebug`.
