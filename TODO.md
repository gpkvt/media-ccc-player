# TODO

This file is the implementation roadmap for the RSS Feed Video Player. Items are ordered by dependency and user impact. Done items are ticked and stay listed. The reason is recorded alongside each task so that future changes preserve the intended product behaviour rather than merely adding features.

## 1. Stabilise the Linux app

- [x] **Keep CI green.**
  - Formatting, Clippy with warnings denied, workspace tests, the release build, the Debian package, and the tests and lint of the Android app run for every pull request.
  - **Why:** CI is the project's regression gate. A red pipeline makes it unsafe to build more functionality on top of the current code.

- [x] **Protect archive selection from out-of-order async responses.**
  - Give each conference selection a monotonically increasing request generation/token.
  - Apply schedule and catalogue results only when their token still matches the latest selection.
  - Ensure an error from an older request cannot replace the status of the currently selected conference.
  - **Why:** when a user changes congress quickly, a slower earlier network request must not overwrite the newer selection or show the wrong schedule.

- [x] **Make recording selection internally consistent.**
  - Build the displayed recording labels and playable URLs from the same filtered collection.
  - Verify that every selectable recording has a usable URL and that changing the selection always starts the corresponding recording.
  - **Why:** separate filtering of labels and URLs can cause a dropdown index to refer to a different recording if an entry lacks a direct URL.

- [ ] **Harden playback behaviour and errors.**
  - Verify video and audio-only recordings, supported containers/codecs, playback startup, end-of-stream, switching formats, and recoverable network failures.
  - Show a useful error in the talk/player UI instead of silently failing.
  - Verify that the GTK playback window remains non-modal so the Fahrplan can still be browsed during playback.
  - Done: playback errors are shown, switching recordings keeps the position, and the playback window is not modal.
  - Open: check all containers and codecs, audio-only recordings, and recovery from network failures.
  - **Why:** a recording being listed is only useful if it can be played reliably, and media.ccc.de offers different recording formats including audio-only variants.

## 2. Make the conference archive dependable

- [ ] **Make the talks of 30C3 playable.**
  - Its schedule has no GUIDs, so none of its 215 sessions is linked to one of the 135 recordings. The apps list all sessions, but play none.
  - The event ID of the schedule is also in the `link` of each recording's event, such as `/events/5439.html`. Match by this ID where a schedule has no GUIDs, not by title.
  - **Why:** the recordings exist, and a congress without a schedule is even better off, because its recordings are listed on their own.

- [ ] **Load the schedule of 38C3.**
  - It is at `/congress/2024/fahrplan/schedule/export/schedule.json`, which is not among the addresses that are tried. Only the recordings are listed.
  - Check that it is parsed correctly and that its GUIDs match the recordings.
  - **Why:** sessions without a recording are missing, and so is the order of the Fahrplan.

- [ ] **Validate schedule loading against real congresses from multiple years.**
  - Test recent Schedule2 feeds and older archived schedules, including conferences with empty schedules and events without recordings.
  - Record which archive entries use JSON, legacy JSON, or another format; do not infer format support from a URL alone.
  - Checked on 2027-01-02: 30C3 to 37C3, 39C3 and 40C3 load, each with all GUIDs except 30C3. 30C3 to 36C3 do not identify their speakers, so these have no profile.
  - 22C3 to 29C3 have a schedule as XML only. None was found for 17C3 to 21C3 at the usual addresses. All of them list their recordings instead.
  - Open: conferences with empty schedules, and a repeatable check.
  - **Why:** archive support is a core feature, and a parser that works for one recent congress may still fail on historical data.

- [ ] **Complete legacy schedule compatibility.**
  - Accept legacy day boundary fields where the feed provides `day_start`/`day_end` or `start`/`end`.
  - Check older room representations (room maps versus room arrays), event date/time fields, duration formats, tracks, languages, and person records against actual archived examples.
  - Preserve event and speaker GUIDs, room/track metadata, recording restrictions, and all sessions when normalising.
  - Add fixture-based tests for every confirmed legacy shape.
  - Done: day boundaries as `day_start`/`day_end`, room maps, durations, tracks, languages, and persons with and without GUIDs, with tests.
  - Open: day boundaries as `start`/`end` and room arrays, if an archived schedule uses them, and XML for 22C3 to 29C3.
  - **Why:** normalisation must not silently discard talks or metadata. GUIDs are also needed to associate sessions and speakers correctly.

- [ ] **Group the archive visibly by year.**
  - Present congresses newest-first under year headings, while retaining a clear congress title/acronym for each entry.
  - Derive year labels from reliable archive metadata or schedule dates; handle unknown years without inventing one.
  - Done: congresses are sorted newest first and show their year.
  - Open: year headings.
  - **Why:** sorting alone does not provide the requested year-grouped archive, and a long flat selector becomes difficult to navigate.

- [x] **Keep archive loading lazy and responsive.**
  - Fetch the conference index first; fetch only the selected conference's schedule and media catalogue.
  - Add clear loading, empty, and error states, and avoid blocking the GTK main thread during network work.
  - **Why:** loading every conference's events and recordings up front wastes bandwidth and delays the first useful screen.

## 3. Complete Fahrplan and discovery workflows

- [x] **Keep the full Fahrplan independent of recording availability.**
  - Display every scheduled session, including sessions with no published recording.
  - Enable playback only when a released VOD is associated with that session by its event GUID.
  - Never match talks to recordings by title alone.
  - **Why:** the Fahrplan is the primary product experience; a recording catalogue must not determine which talks exist in the schedule.

- [x] **Finish talk details.**
  - Verify title/subtitle, abstract, full description, congress, date/time, track, room, languages, speakers, and available recording variants/formats.
  - Keep playback explicitly user-triggered with a Play action; opening a talk must not start playback automatically.
  - **Why:** users need enough context to choose a talk before deciding to play it, and automatic playback is disruptive.

- [ ] **Complete speaker profiles and cross-congress contributions.**
  - Make speaker links open a profile with biography and all known talks/contributions across the archive.
  - Resolve people by stable GUIDs; do not merge different people solely because their names match.
  - Fetch contribution data on demand and handle missing or conflicting GUIDs conservatively.
  - Done: profiles with biography and the talks of the loaded congress, identified by GUID.
  - Open: talks at other congresses.
  - **Why:** speaker discovery should work beyond the currently loaded congress, while avoiding incorrect identity merges.

- [ ] **Add and verify search.**
  - Search talks and speakers across the selected schedule first; define archive-wide search only when its data-loading cost and behaviour are clear.
  - Make results navigate to the correct talk or speaker detail.
  - Done: search in the loaded congress by title, text, speaker, track and room. Results open the talk.
  - Open: list matching speakers as results of their own.
  - **Why:** search is a key discovery workflow, but should not force eager loading of every congress.

## 4. Recording catalogue and playback roadmap

- [x] **Implement and test recording variant policy.**
  - Keep the intended priority explicit: Release > Prerelease > Relive > Livestream.
  - Initially expose released VODs only; add other categories only when their API semantics and user experience are implemented.
  - Prefer the original language where equivalent variants exist.
  - Preserve watch progress when switching between variants of the same event.
  - Done for released VODs. Other categories are not offered.
  - **Why:** recording state such as `new` or `auto` is processing metadata, not a release category. Treating it as a category would misrepresent availability.

- [x] **Expose available formats and languages clearly.**
  - Present only genuinely playable variants and identify their format/language.
  - Keep the selected variant stable when the catalogue is refreshed where possible.
  - **Why:** users need to choose the right stream without accidentally selecting an unavailable or mismatched URL.

- [x] **Add playback history and resume support.**
  - Persist progress per event, not merely per media URL, so equivalent variants share progress.
  - Define behaviour for completed talks, short recordings, and switching devices.
  - Finished and barely started talks are forgotten. Progress stays on the device, see synchronisation below.
  - **Why:** users should be able to resume a talk even if they choose a different format or language later.

- [x] **Play streams from Gronkh.tv and videos from feeds.**
  - List and search the streams of Gronkh.tv, and start them at each chapter.
  - Add, remove and reload any number of RSS, Atom and JSON feeds, and search their videos.
  - **Why:** the app is a player for videos from several sources, and all of them should share playback and history.

## 5. Cross-platform application

- [x] **Keep shared application logic in `player-core`.**
  - Keep API access, archive parsing, Fahrplan models, recording association/ranking, and history rules out of frontend-specific code.
  - Add tests in the core crate for behaviour that both Linux and Android will use.
  - **Why:** Linux and Android must present the same data and make the same playback decisions without duplicating business logic.

- [ ] **Build the Android frontend on the shared core.**
  - Done for Android TV in `android/`: Compose for TV and Media3 on `player-core`, through UniFFI bindings in `crates/player-ffi`, with all sources of the Linux app.
  - Open: a touch layout for phones and tablets, and state restoration after Android stopped the app in the background.
  - **Why:** Android is a project target, but duplicating API and parsing logic would cause the platforms to diverge.

- [x] **Define platform packaging.**
  - `make deb` builds a Debian package, and `make android-release` an APK that is signed with a key outside the repository. Both are documented.
  - **Why:** a working development build is not yet a distributable application, and users need repeatable installation paths.

- [ ] **Publish releases.**
  - Raise the versions of both apps together, including `versionCode` on Android, keep a changelog, and attach the packages to a GitHub release.
  - **Why:** users should not need to build the apps, and Android only installs an update if its version is not lower.

## 6. Quality, accessibility, and project documentation

- [ ] **Add representative fixtures and regression tests.**
  - Cover archive sorting/year extraction, empty conferences, malformed responses, Schedule2, confirmed legacy formats, GUID matching, missing recordings, and recording ranking.
  - Done: archive sorting and years, empty conferences, Schedule2, legacy schedules, GUID matching, missing recordings, ranking, feeds and Gronkh.tv.
  - Open: malformed responses of media.ccc.de.
  - **Why:** these are the areas most likely to regress as historical archive support grows.

- [ ] **Improve user-facing failure states.**
  - Distinguish network errors, invalid archive data, missing schedules, no released recording, and playback errors.
  - Provide retry actions where retrying is meaningful.
  - Done: errors name what failed, and both apps can retry or reload.
  - Open: explain the reason in plain words instead of passing on the technical message.
  - **Why:** a clear explanation is better than an empty view or a generic failure message.

- [ ] **Review accessibility and responsive layouts.**
  - Check keyboard navigation, focus order, readable metadata, long titles/descriptions, and narrow window sizes.
  - Done: the TV app is tested with key events only.
  - Open: the Linux app.
  - **Why:** archive and talk metadata can be lengthy, and the app should remain usable across different screen sizes and input methods.

- [x] **Write user and developer documentation.**
  - Explain supported features and current limitations, build/test commands, architecture boundaries, and release process.
  - Keep documentation aligned with implemented behaviour; do not describe planned features as available.
  - **Why:** contributors and users need an accurate picture of what works and how to build the application.

## 7. Future improvements (optional; not first-release blockers)

These items are deliberately separate from the core implementation roadmap. They should be considered after the archive, schedule, talk details, and basic playback experience are reliable. Each should remain optional unless real usage demonstrates that it is essential.

- [ ] **Background audio playback and operating-system media controls.**
  - Allow audio recordings to continue when the app is backgrounded or its window is closed, with a clear distinction between closing the detail window and stopping playback.
  - Integrate desktop media keys and Android notification/lock-screen controls where the platform supports them.
  - Handle interruptions, audio focus changes, headphone disconnects, and output-device changes; define whether playback pauses or resumes.
  - Done: the TV app supports the media keys of the remote while it is open.
  - **Why:** talks are often listened to while doing something else. Expected media controls and interruption handling make audio playback practical without requiring the app to stay in the foreground.

- [ ] **Offline access to archive and schedule data.**
  - Cache the conference index and previously loaded schedules, with an explicit refresh/invalidation policy.
  - Make cached talk metadata available without a network connection and show when data may be stale.
  - Consider recording downloads only as a separate opt-in feature, with storage location, available-space checks, cancellation, and deletion controls.
  - **Why:** conference Wi-Fi and mobile connectivity can be unreliable. A small metadata cache provides useful offline access without immediately introducing the complexity and storage cost of downloading media.

- [ ] **Bookmarks and a personal watch list.**
  - Let users bookmark talks and maintain a watch-later list.
  - Add simple filters for bookmarked, watched, and unwatched sessions without hiding the complete Fahrplan by default.
  - Keep this data local-first and make its persistence independent of a particular congress selection.
  - **Why:** the archive contains more talks than most users can watch at once. Bookmarks provide a lightweight way to plan and return to interesting sessions.

- [ ] **Richer schedule navigation.**
  - Add day and track filters while preserving access to all sessions.
  - Display event times in the user's local timezone and make the timezone explicit when it differs from the congress location.
  - For current or upcoming schedules, optionally distinguish ongoing and upcoming sessions using the correct local time.
  - Done: the TV app shows one day at a time and can hide sessions without a recording.
  - **Why:** large multi-day schedules are easier to scan when users can narrow the view, and clear timezone handling prevents missed sessions when browsing from elsewhere.

- [ ] **Harden API resilience and request lifecycle management.**
  - Set sensible connection/read timeouts and make in-flight requests cancellable when their result is no longer needed.
  - Avoid duplicate concurrent fetches for the same archive, schedule, or catalogue; define when cached data is reused and refreshed.
  - Test partial, malformed, missing-field, empty, and temporarily unavailable API responses.
  - Done: results of an outdated selection are ignored.
  - **Why:** the application depends on a public service whose network and data can be imperfect. Predictable failure handling prevents hangs, wasted requests, and inconsistent UI state.

- [ ] **Keep personal data portable and private.**
  - Store history and bookmarks locally by default; do not require an account for core functionality.
  - Define a documented export/import format for personal data and test round-tripping it.
  - Avoid collecting analytics or transmitting personal activity unless a clearly explained feature explicitly requires it.
  - **Why:** watch history and bookmarks describe personal interests. Local-first storage keeps the app useful without an account and gives users control over their data.

- [ ] **Consider optional cross-device synchronisation.**
  - Only after local history/bookmarks and their export format are stable, evaluate a sync mechanism and document its security, conflict resolution, and server requirements.
  - Keep sync opt-in and ensure the app remains fully usable when sync is disabled or unavailable.
  - **Why:** synchronisation can be convenient across Linux and Android, but it adds infrastructure, privacy, authentication, and conflict-handling costs. It should not become a dependency for basic playback.

## Product constraints to preserve

- Fahrplan is the primary view; all scheduled sessions remain visible regardless of recording availability.
- A talk opens in detail first. Playback starts only after an explicit user action.
- Event GUID is the primary schedule-to-recording association key. Never use title matching as a substitute.
- Speaker identity is based on stable GUIDs, not names alone.
- Archive index loading is lightweight; schedules and catalogues are loaded for the selected congress only.
- Initially support released VODs; livestream, Relive, and prerelease support are later work.
- Keep the player non-modal so schedule browsing can continue during playback.
- Keep shared API and domain logic in `player-core`; frontends should remain presentation/platform layers.
- Optional future features must not compromise the core experience, add unnecessary views, or make accounts/network services mandatory.
