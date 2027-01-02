# Publish a release

1. Set the new version in `Cargo.toml`. Both apps use it. Run `cargo update --workspace` to copy it to `Cargo.lock`.
2. Describe the changes in `CHANGELOG.md` under a heading with that version, and merge both to `main`.
3. On GitHub, open **Actions > Release** and select **Run workflow**. It tests and builds both apps, and prepares a draft release.
4. Check the draft on the releases page and publish it. This also creates the tag.

The first time, [add the key that signs the Android app](../android/README.md#release).
