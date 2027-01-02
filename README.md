# RSS Feed Video Player

A video player for Linux desktops and Android TV. It plays videos from:

- **media.ccc.de**: the recordings of the Chaos Communication Congresses, listed in their Fahrplan.
- **Gronkh.tv**: all streams, which can be started at each chapter.
- **Feeds**: any number of RSS, Atom or JSON feeds with videos.

Both apps remember how far each video was watched and continue there. The feeds and the watch progress are stored on the device only.

This is an unofficial project. It is not affiliated with media.ccc.de or Gronkh.tv. The latter has no documented API, so its tab may stop working without notice.

## Download

Finished packages for Ubuntu, Pop!_OS and Android TV are on the [releases page](https://github.com/gpkvt/rss-feed-video-player/releases). What changed is in [CHANGELOG.md](CHANGELOG.md).

## Linux app

You need a current stable [Rust](https://rustup.rs) toolchain, GTK 4.12 or newer and GStreamer. On Ubuntu 24.04, Debian 13, Pop!_OS 24.04 and later:

```sh
sudo apt install libgtk-4-dev pkg-config libgtk-4-media-gstreamer \
  gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-libav
```

Start the app from the root of the repository:

```sh
cargo run --release --package player-gtk
```

### Install it

To add the app to the application menu, install it for your account from the root of the repository:

```sh
make install
```

Run it again to update. It clears the terminal, pulls, builds and installs to `~/.local`, and restarts the app if it is running. `make install UPDATE=0` skips the pull, and `make uninstall` removes the app but keeps its data.

To get a package instead, build one on Ubuntu 24.04, Pop!_OS 24.04 or newer and install it. `cargo install` is only needed once.

```sh
cargo install cargo-deb --locked
make deb
sudo apt install ./target/debian/rss-feed-video-player_*.deb
```

### Add a feed

Open **Feeds**, paste the address of a feed and select **Add feed**. To try it, use the podcast feed of media.ccc.de:

```text
https://api.media.ccc.de/podcast-hq.xml
```

The feed must link to video files or HLS streams. YouTube feeds do not work, because they only link to web pages.

### Saved data

Feeds and watch progress are in `~/.local/share/rss-feed-video-player`, or in the same folder below `$XDG_DATA_HOME` if that is set.

## Android TV app

See [android/README.md](android/README.md) for the remote control, building and installing.

## Development

| Path | Content |
| --- | --- |
| `crates/player-core` | Schedules, recordings, streams and feeds, without any UI |
| `crates/player-gtk` | Linux app |
| `crates/player-ffi` | Kotlin bindings of `player-core` |
| `android` | Android TV app |
| `packaging` | Files for the Debian package |

`make check` runs all Rust checks. `make` lists the other targets. Planned work is in [TODO.md](TODO.md).

### Publish a release

1. Set the new version in `Cargo.toml`. Both apps use it. Run `cargo update --workspace` to copy it to `Cargo.lock`.
2. Describe the changes in `CHANGELOG.md` under a heading with that version, and merge both to `main`.
3. On GitHub, open **Actions > Release** and select **Run workflow**. It tests and builds both apps, and prepares a draft release.
4. Check the draft on the releases page and publish it. This also creates the tag.

The first time, [add the key that signs the Android app](android/README.md#release).

## License

[MIT](LICENSE)
