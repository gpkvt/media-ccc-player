# Contributing

Start with the [README](README.md) and search the [issue tracker](https://github.com/gpkvt/rss-feed-video-player/issues) before you open a report. Report security issues as described in [SECURITY.md](SECURITY.md). Planned work is in [TODO.md](TODO.md).

For a bug, name the app (Linux or Android TV), its version, the system or TV model, the source of the video and the steps to reproduce it. Remove private feed addresses from logs and screenshots.

## Changes

1. Create a branch and open a pull request against `main`. Keep it to one topic.
2. Put logic that both apps need into `crates/player-core`, without any UI.
3. Add tests for changed behavior. Tests must not depend on the live services.
4. Run `make check`. For changes to `android/` or `crates/player-ffi`, also run `make android-check`, which needs the [Android tools](android/README.md#build).
5. Describe the change and the checks that you ran.
6. Update the documentation and the [changelog](CHANGELOG.md) for changes that users notice, and disclose [AI assistance](AI_USAGE.md).

Contributions are licensed under the [MIT License](LICENSE).
