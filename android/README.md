# Android TV app

A frontend for Android TV and Google TV (Android 8 or newer) that is made for a
remote. Archive, Fahrplan and recording logic come from `player-core`, through
the UniFFI bindings in `crates/player-ffi`. Only UI, playback (Media3) and
storage of the watch progress are Kotlin.

## Remote control

| Where | Key | Action |
| --- | --- | --- |
| Lists | Arrows, OK | Move, open |
| Talk list | Back | Go up to the day selection; press again to leave |
| Search | Down | Go from the input to the results |
| Playback | OK, Play/Pause | Play or pause |
| Playback | Left, Right, Rewind, Fast forward | Seek 10 seconds; hold to go faster |
| Playback | Down, Menu | Choose audio language, speed and version |
| Playback | Up | Show the progress |
| Playback | Back | Hide the progress, then stop |

Playback starts only from a talk's Play button. Watch progress stays on the
device, belongs to the talk's GUID and is shared by all its versions.

## Build

You need JDK 21, Rust, and the Android SDK with `platforms;android-37.2` and
`ndk;29.0.14206865`. `ANDROID_HOME` must point to the SDK.

```sh
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
cd android
./gradlew :app:assembleDebug
```

Gradle builds the Rust library and its bindings. Add `-Pabis=arm64-v8a` to build
for one processor type only.

CI also attaches a debug APK to every run.

## Install on a TV

Enable developer options and network debugging on the TV, then:

```sh
adb connect <address of the TV>
adb install -r app/build/outputs/apk/debug/app-debug.apk
```

## Release

`./gradlew :app:assembleRelease` creates an unsigned APK. Sign it with
`apksigner` and a key that is kept outside the repository.

## Test

```sh
./gradlew :app:testDebugUnitTest :app:lintDebug
```

`RemoteNavigationTest` runs the whole UI on the JVM and uses key events only.
To check the Rust side against the live services, run this in the repository's
root:

```sh
cargo run -p player-ffi --example check_programme -- 39c3
```
