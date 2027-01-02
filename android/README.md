# Android TV app

A frontend for Android TV and Google TV (Android 8 or newer) that is made for a
remote. Archive, Fahrplan and recording logic come from `player-core`, through
the UniFFI bindings in `crates/player-ffi`. Only UI, playback (Media3) and
storage of the watch progress are Kotlin.

The sidebar lists the sources:

- **media.ccc.de**: one entry per congress, with its Fahrplan.
- **Gronkh.tv**: all streams, newest first, with their chapters. The site has no
  documented API, so the app uses the one of its web player. It may change
  without notice.
- **Feeds**: the videos of any number of RSS, Atom or JSON feeds.

To add a feed without typing on the TV, open **Feeds > Add feed** and send the
address from a computer:

```sh
adb shell input text api.media.ccc.de/podcast-hq.xml
```

## Remote control

| Where | Key | Action |
| --- | --- | --- |
| Lists | Arrows, OK | Move, open |
| Talk list, streams, feeds | Back | Go back up; press again to leave |
| Search | Down | Go from the input to the results |
| Playback | OK, Play/Pause | Play or pause |
| Playback | Left, Right, Rewind, Fast forward | Seek 10 seconds; hold to go faster |
| Playback | Next, Previous, Channel up, Channel down | Change the chapter of a stream |
| Playback | Down, Menu | Choose chapter, audio language, speed and version |
| Playback | Up | Show the progress |
| Playback | Back | Hide the progress, then stop |

Playback starts only from a Play button or a chapter. Watch progress stays on
the device. That of a talk belongs to its GUID and is shared by all its versions.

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

In an emulator, use a 64-bit TV image, such as
`system-images;android-36;android-tv;x86_64`. Most older TV images are 32-bit
x86, for which the app has no library.

## Release

Create a key once. Keep the file and its password safe and outside the
repository: without them, a new version cannot replace an installed one.

```sh
keytool -genkeypair -keystore ~/rss-feed-video-player.jks -alias player \
  -keyalg RSA -keysize 4096 -validity 10000
```

Then build from the root of the repository. `read` waits for the password and
does not show it.

```sh
export ANDROID_KEYSTORE=~/rss-feed-video-player.jks ANDROID_KEY_ALIAS=player
read -rs ANDROID_KEYSTORE_PASSWORD
export ANDROID_KEYSTORE_PASSWORD
make android-release
```

The APK is in `android/app/build/outputs/apk/release`. Without
`ANDROID_KEYSTORE`, it is not signed and cannot be installed.

A debug APK has another signature. Uninstall it first, which also deletes its
watch progress.

## Test

```sh
./gradlew :app:testDebugUnitTest :app:lintDebug
```

`RemoteNavigationTest` runs the whole UI on the JVM and uses key events only.
To check the Rust side against the live services, run this in the repository's
root:

```sh
cargo run -p player-ffi --example check_programme -- 39c3
cargo run -p player-ffi --example check_streams
```
