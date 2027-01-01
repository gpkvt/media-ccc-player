# TODO

This file is the implementation roadmap for the media.ccc.de player. Items are ordered by dependency and user impact. The reason is recorded alongside each task so that future changes preserve the intended product behaviour rather than merely adding features.

## 1. Stabilise the current Linux implementation

- [ ] **Restore a green CI run.**
  - Fix the current Clippy failures in `crates/player-gtk/src/main.rs`: factor the archive result's nested `Arc<Mutex<Option<Result<...>>>>` into a named type, and reduce the argument count of `load_archive_conference` by grouping related state into a context struct.
  - Run formatting, Clippy with warnings denied, workspace tests, and the release build in CI.
  - **Why:** CI is the project's regression gate. A red pipeline makes it unsafe to build more functionality on top of the current code. The latest run at the time this TODO was written passed formatting but failed Clippy; tests and release build were skipped.

- [ ] **Protect archive selection from out-of-order async responses.**
  - Give each conference selection a monotonically increasing request generation/token.
  - Apply schedule and catalogue results only when their token still matches the latest selection.
  - Ensure an error from an older request cannot replace the status of the currently selected conference.
  - **Why:** when a user changes congress quickly, a slower earlier network request must not overwrite the newer selection or show the wrong schedule.

- [ ] **Make recording selection internally consistent.**
  - Build the displayed recording labels and playable URLs from the same filtered collection.
  - Verify that every selectable recording has a usable URL and that changing the selection always starts the corresponding recording.
  - **Why:** separate filtering of labels and URLs can cause a dropdown index to refer to a different recording if an entry lacks a direct URL.

- [ ] **Harden playback behaviour and errors.**
  - Verify video and audio-only recordings, supported containers/codecs, playback startup, end-of-stream, switching formats, and recoverable network failures.
  - Show a useful error in the talk/player UI instead of silently failing.
  - Verify that the GTK playback window remains non-modal so the Fahrplan can still be browsed during playback.
  - **Why:** a recording being listed is only useful if it can be played reliably, and media.ccc.de offers different recording formats including audio-only variants.

## 2. Make the conference archive dependable

- [ ] **Validate schedule loading against real congresses from multiple years.**
  - Test recent Schedule2 feeds and older archived schedules, including conferences with empty schedules and events without recordings.
  - Record which archive entries use JSON, legacy JSON, or another format; do not infer format support from a URL alone.
  - **Why:** archive support is a core feature, and a parser that works for one recent congress may still fail on historical data.

- [ ] **Complete legacy schedule compatibility.**
  - Accept legacy day boundary fields where the feed provides `day_start`/`day_end` or `start`/`end`.
  - Check older room representations (room maps versus room arrays), event date/time fields, duration formats, tracks, languages, and person records against actual archived examples.
  - Preserve event and speaker GUIDs, room/track metadata, recording restrictions, and all sessions when normalising.
  - Add fixture-based tests for every confirmed legacy shape.
  - Investigate XML only if an actual archive entry requires it; do not add a speculative parser.
  - **Why:** normalisation must not silently discard talks or metadata. GUIDs are also needed to associate sessions and speakers correctly.

- [ ] **Group the archive visibly by year.**
  - Present congresses newest-first under year headings, while retaining a clear congress title/acronym for each entry.
  - Derive year labels from reliable archive metadata or schedule dates; handle unknown years without inventing one.
  - **Why:** sorting alone does not provide the requested year-grouped archive, and a long flat selector becomes difficult to navigate.

- [ ] **Keep archive loading lazy and responsive.**
  - Fetch the conference index first; fetch only the selected conference's schedule and media catalogue.
  - Add clear loading, empty, and error states, and avoid blocking the GTK main thread during network work.
  - **Why:** loading every conference's events and recordings up front wastes bandwidth and delays the first useful screen.

## 3. Complete Fahrplan and discovery workflows

- [ ] **Keep the full Fahrplan independent of recording availability.**
  - Display every scheduled session, including sessions with no published recording.
  - Enable playback only when a released VOD is associated with that session by its event GUID.
  - Never match talks to recordings by title alone.
  - **Why:** the Fahrplan is the primary product experience; a recording catalogue must not determine which talks exist in the schedule.

- [ ] **Finish talk details.**
  - Verify title/subtitle, abstract, full description, congress, date/time, track, room, languages, speakers, and available recording variants/formats.
  - Keep playback explicitly user-triggered with a Play action; opening a talk must not start playback automatically.
  - **Why:** users need enough context to choose a talk before deciding to play it, and automatic playback is disruptive.

- [ ] **Complete speaker profiles and cross-congress contributions.**
  - Make speaker links open a profile with biography and all known talks/contributions across the archive.
  - Resolve people by stable GUIDs; do not merge different people solely because their names match.
  - Fetch contribution data on demand and handle missing or conflicting GUIDs conservatively.
  - **Why:** speaker discovery should work beyond the currently loaded congress, while avoiding incorrect identity merges.

- [ ] **Add and verify search.**
  - Search talks and speakers across the selected schedule first; define archive-wide search only when its data-loading cost and behaviour are clear.
  - Make results navigate to the correct talk or speaker detail.
  - **Why:** search is a key discovery workflow, but should not force eager loading of every congress.

## 4. Recording catalogue and playback roadmap

- [ ] **Implement and test recording variant policy.**
  - Keep the intended priority explicit: Release > Prerelease > Relive > Livestream.
  - Initially expose released VODs only; add other categories only when their API semantics and user experience are implemented.
  - Prefer the original language where equivalent variants exist.
  - Preserve watch progress when switching between variants of the same event.
  - **Why:** recording state such as `new` or `auto` is processing metadata, not a release category. Treating it as a category would misrepresent availability.

- [ ] **Expose available formats and languages clearly.**
  - Present only genuinely playable variants and identify their format/language.
  - Keep the selected variant stable when the catalogue is refreshed where possible.
  - **Why:** users need to choose the right stream without accidentally selecting an unavailable or mismatched URL.

- [ ] **Add playback history and resume support.**
  - Persist progress per event, not merely per media URL, so equivalent variants share progress.
  - Define behaviour for completed talks, short recordings, and switching devices.
  - **Why:** users should be able to resume a talk even if they choose a different format or language later.

## 5. Cross-platform application

- [ ] **Keep shared application logic in `player-core`.**
  - Keep API access, archive parsing, Fahrplan models, recording association/ranking, and history rules out of frontend-specific code.
  - Add tests in the core crate for behaviour that both Linux and Android will use.
  - **Why:** Linux and Android must present the same data and make the same playback decisions without duplicating business logic.

- [ ] **Build the Android frontend on the shared core.**
  - Choose and document the Android UI/runtime integration after confirming it can consume the Rust core cleanly.
  - Implement archive selection, Fahrplan, talk details, speaker profiles, search, playback, and history using the same core models.
  - Verify Android lifecycle handling, network cancellation, media playback integration, and state restoration.
  - **Why:** Android is a project target, but duplicating API and parsing logic would cause the platforms to diverge.

- [ ] **Define platform packaging and release workflows.**
  - Document Linux dependencies and build/install steps; add reproducible Linux packaging.
  - Add Android build/signing/release instructions without committing signing secrets.
  - **Why:** a working development build is not yet a distributable application, and users need repeatable installation paths.

## 6. Quality, accessibility, and project documentation

- [ ] **Add representative fixtures and regression tests.**
  - Cover archive sorting/year extraction, empty conferences, malformed responses, Schedule2, confirmed legacy formats, GUID matching, missing recordings, and recording ranking.
  - **Why:** these are the areas most likely to regress as historical archive support grows.

- [ ] **Improve user-facing failure states.**
  - Distinguish network errors, invalid archive data, missing schedules, no released recording, and playback errors.
  - Provide retry actions where retrying is meaningful.
  - **Why:** a clear explanation is better than an empty view or a generic failure message.

- [ ] **Review accessibility and responsive layouts.**
  - Check keyboard navigation, focus order, readable metadata, long titles/descriptions, and narrow window sizes.
  - **Why:** archive and talk metadata can be lengthy, and the app should remain usable across different screen sizes and input methods.

- [ ] **Write user and developer documentation.**
  - Explain supported features and current limitations, build/test commands, architecture boundaries, and release process.
  - Keep documentation aligned with implemented behaviour; do not describe planned features as available.
  - **Why:** contributors and users need an accurate picture of what works and how to build the application.

## Product constraints to preserve

- Fahrplan is the primary view; all scheduled sessions remain visible regardless of recording availability.
- A talk opens in detail first. Playback starts only after an explicit user action.
- Event GUID is the primary schedule-to-recording association key. Never use title matching as a substitute.
- Speaker identity is based on stable GUIDs, not names alone.
- Archive index loading is lightweight; schedules and catalogues are loaded for the selected congress only.
- Initially support released VODs; livestream, Relive, and prerelease support are later work.
- Keep the player non-modal so schedule browsing can continue during playback.
- Keep shared API and domain logic in `player-core`; frontends should remain presentation/platform layers.
