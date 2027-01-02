# RSS Feed Video Player

A video player for Linux desktops and Android TV. It plays videos from:

- **media.ccc.de**: the recordings of the Chaos Communication Congresses, listed in their Fahrplan.
- **Gronkh.tv**: all streams, which can be started at each chapter.
- **Feeds**: any number of RSS, Atom or JSON feeds with videos.

Both apps remember how far each video was watched and continue there. The feeds and the watch progress are stored on the device only.

This is an unofficial project. It is not affiliated with media.ccc.de or Gronkh.tv. The latter has no documented API, so its tab may stop working without notice.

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

To add the app to the application menu, build a package on Ubuntu 24.04, Pop!_OS 24.04 or newer and install it. `cargo install` is only needed once.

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

## License

[MIT](LICENSE)
