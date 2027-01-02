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
`ndk;29.0.14206865`. The tools take about 4 GB.

### Set up the tools

These steps are for Ubuntu, Debian and Pop!_OS. Install the JDK, as the runtime
alone (`openjdk-21-jre`) has no compiler:

```sh
sudo apt install openjdk-21-jdk-headless curl unzip
```

Install the Android SDK and accept its licences:

```sh
mkdir -p ~/Android/Sdk/cmdline-tools
curl -fL -o /tmp/cmdline-tools.zip \
  https://dl.google.com/android/repository/commandlinetools-linux-17093898_latest.zip
unzip -q /tmp/cmdline-tools.zip -d ~/Android/Sdk/cmdline-tools
mv ~/Android/Sdk/cmdline-tools/cmdline-tools ~/Android/Sdk/cmdline-tools/latest
~/Android/Sdk/cmdline-tools/latest/bin/sdkmanager --licenses
~/Android/Sdk/cmdline-tools/latest/bin/sdkmanager \
  "platforms;android-37.2" "ndk;29.0.14206865" "platform-tools"
```

The Rust packages of the distribution cannot build for Android. Install
[rustup](https://rustup.rs) and add the targets:

```sh
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
```

The `rustup` package of Ubuntu replaces `cargo` and `rustc`. To keep them, use
the installer of rustup instead, which puts its own version into `~/.cargo/bin`:

```sh
curl --proto '=https' -sSf https://static.rust-lang.org/rustup/rustup-init.sh |
  RUSTUP_INIT_SKIP_PATH_CHECK=yes sh -s -- -y --no-modify-path --profile minimal \
  -t aarch64-linux-android -t armv7-linux-androideabi -t x86_64-linux-android
```

Then start every build below with `PATH="$HOME/.cargo/bin:$PATH"`, so that it
does not use the Rust of the distribution.

### Build the app

Set `ANDROID_HOME` to the path of the SDK, or write it to `local.properties`,
which Git ignores. From the root of the repository:

```sh
echo "sdk.dir=$HOME/Android/Sdk" > android/local.properties
make android-build
```

The APK is in `android/app/build/outputs/apk/debug`. If Gradle still misses the
JDK after you installed it, run `./gradlew --stop` in `android` and try again.

Gradle builds the Rust library and its bindings. Add `ABIS=arm64-v8a` to
build for one processor type only.

CI also attaches a debug APK to every run.

## Install on a TV

Enable developer options and network debugging on the TV, then:

```sh
adb connect <address of the TV>
make android-install
```

Each computer signs its debug builds with its own key, and so does CI. If the
TV has a build from elsewhere, uninstall that first. This deletes its feeds and
watch progress.

In an emulator, use a 64-bit TV image, such as
`system-images;android-36;android-tv;x86_64`. Most older TV images are 32-bit
x86, for which the app has no library.

## Release

The [README](../README.md#publish-a-release) describes how to publish a release.
It needs a key that signs the app.

Create the key once. Keep the file and its password safe and outside the
repository: without them, a new version cannot replace an installed one.

```sh
keytool -genkeypair -keystore ~/rss-feed-video-player.jks -alias player \
  -keyalg RSA -keysize 4096 -validity 10000
```

Save both as secrets of the repository, so that GitHub can sign the app. The
second command asks for the password:

```sh
base64 -w0 ~/rss-feed-video-player.jks | gh secret set ANDROID_KEYSTORE_BASE64
gh secret set ANDROID_KEYSTORE_PASSWORD
```

To build a signed APK yourself, run this from the root of the repository. `read`
waits for the password and does not show it.

```sh
export ANDROID_KEYSTORE=~/rss-feed-video-player.jks ANDROID_KEY_ALIAS=player
read -rs ANDROID_KEYSTORE_PASSWORD
export ANDROID_KEYSTORE_PASSWORD
make android-release
```

The APK is in `android/app/build/outputs/apk/release`. Without
`ANDROID_KEYSTORE`, it is not signed and cannot be installed.

A debug APK has another signature. Uninstall it first, which also deletes its
feeds and watch progress.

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
