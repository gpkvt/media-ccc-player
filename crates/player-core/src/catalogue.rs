//! Combines the canonical Fahrplan schedule with optional released VOD data.
//!
//! Schedule events are never removed because a recording is missing or fails
//! to load. Media events are associated exclusively by GUID.

use crate::fahrplan::{Fahrplan, FahrplanEvent};
use crate::media::{MediaCatalogue, MediaEvent};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VodStatus {
    /// A playable released VOD is available.
    Available,
    /// The media API has no matching event summary.
    NotInCatalogue,
    /// The matching event exists, but its detail request failed.
    LoadFailed,
    /// Details loaded, but no playable audio/video recording was found.
    NoPlayableRecording,
    /// A matching summary exists, but its details have not been loaded.
    NotLoaded,
}

/// One Fahrplan event and its optional VOD information.
#[derive(Clone, Copy, Debug)]
pub struct ScheduleMediaEvent<'schedule, 'media> {
    pub schedule_event: &'schedule FahrplanEvent,
    pub media_event: Option<&'media MediaEvent>,
    pub vod_status: VodStatus,
}

/// A read-only view combining a Fahrplan and a loaded media catalogue.
pub struct ScheduleMediaCatalogue<'schedule, 'media> {
    schedule: &'schedule Fahrplan,
    media: &'media MediaCatalogue,
}

impl<'schedule, 'media> ScheduleMediaCatalogue<'schedule, 'media> {
    pub fn new(schedule: &'schedule Fahrplan, media: &'media MediaCatalogue) -> Self {
        Self { schedule, media }
    }

    /// Returns every Fahrplan event, including sessions without released VODs.
    pub fn events(&self) -> impl Iterator<Item = ScheduleMediaEvent<'schedule, 'media>> + '_ {
        self.schedule
            .schedule
            .events
            .iter()
            .map(move |event| self.event_for(event))
    }

    /// Combines an individual schedule event with its optional VOD.
    ///
    /// The schedule event is always retained. Matching is strictly by GUID.
    pub fn event_for(
        &self,
        schedule_event: &'schedule FahrplanEvent,
    ) -> ScheduleMediaEvent<'schedule, 'media> {
        let guid = schedule_event.guid.as_deref();

        let detail = guid.and_then(|guid| self.media.event_by_guid(guid));

        let vod_status = match (guid, detail) {
            (None, _) => VodStatus::NotInCatalogue,
            (Some(_), Some(event)) if event.has_playable_recordings() => VodStatus::Available,
            (Some(_), Some(_)) => VodStatus::NoPlayableRecording,
            (Some(guid), None)
                if self
                    .media
                    .failures
                    .iter()
                    .any(|failure| failure.guid.as_deref() == Some(guid)) =>
            {
                VodStatus::LoadFailed
            }
            (Some(guid), None)
                if self
                    .media
                    .conference
                    .events
                    .iter()
                    .any(|event| event.guid.as_deref() == Some(guid)) =>
            {
                VodStatus::NotLoaded
            }
            (Some(_), None) => VodStatus::NotInCatalogue,
        };

        ScheduleMediaEvent {
            schedule_event,
            media_event: detail.filter(|event| event.has_playable_recordings()),
            vod_status,
        }
    }

    pub fn schedule(&self) -> &'schedule Fahrplan {
        self.schedule
    }

    pub fn media(&self) -> &'media MediaCatalogue {
        self.media
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::{MediaConference, MediaLoadFailure, MediaRecording};
    use std::collections::HashMap;

    fn schedule() -> Fahrplan {
        Fahrplan::from_json(
            r#"{
                "schedule": {
                    "conference": {
                        "acronym": "test",
                        "title": "Test Conference"
                    },
                    "events": [
                        {"title": "Recorded", "guid": "a"},
                        {"title": "No playable files", "guid": "b"},
                        {"title": "Failed detail", "guid": "c"},
                        {"title": "No media entry", "guid": "d"}
                    ]
                }
            }"#,
        )
        .unwrap()
    }

    #[test]
    fn keeps_all_schedule_events_and_reports_vod_availability() {
        let schedule = schedule();

        let mut playable = MediaEvent {
            guid: Some("a".into()),
            ..Default::default()
        };
        playable.recordings.push(MediaRecording {
            mime_type: Some("video/mp4".into()),
            recording_url: Some("https://example.com/recording.mp4".into()),
            ..Default::default()
        });

        let non_playable = MediaEvent {
            guid: Some("b".into()),
            ..Default::default()
        };

        let mut events = HashMap::new();
        events.insert("a".into(), playable);
        events.insert("b".into(), non_playable);

        let media = MediaCatalogue {
            conference: MediaConference {
                events: vec![
                    MediaEvent {
                        guid: Some("a".into()),
                        ..Default::default()
                    },
                    MediaEvent {
                        guid: Some("b".into()),
                        ..Default::default()
                    },
                    MediaEvent {
                        guid: Some("c".into()),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            },
            events,
            failures: vec![MediaLoadFailure {
                guid: Some("c".into()),
                message: "test request failure".into(),
            }],
        };

        let combined = ScheduleMediaCatalogue::new(&schedule, &media);
        let results: Vec<_> = combined.events().collect();

        assert_eq!(results.len(), 4);
        assert_eq!(results[0].schedule_event.title, "Recorded");
        assert_eq!(results[0].vod_status, VodStatus::Available);
        assert!(results[0].media_event.is_some());

        assert_eq!(results[1].vod_status, VodStatus::NoPlayableRecording);
        assert!(results[1].media_event.is_none());

        assert_eq!(results[2].vod_status, VodStatus::LoadFailed);
        assert!(results[2].media_event.is_none());

        assert_eq!(results[3].vod_status, VodStatus::NotInCatalogue);
        assert!(results[3].media_event.is_none());
    }

    #[test]
    fn does_not_match_events_by_title() {
        let schedule = Fahrplan::from_json(
            r#"{
                "schedule": {
                    "conference": {
                        "acronym": "test",
                        "title": "Test Conference"
                    },
                    "events": [
                        {"title": "Same title", "guid": "schedule-guid"}
                    ]
                }
            }"#,
        )
        .unwrap();

        let mut events = HashMap::new();
        let mut media_event = MediaEvent {
            guid: Some("different-guid".into()),
            title: Some("Same title".into()),
            ..Default::default()
        };
        media_event.recordings.push(MediaRecording {
            mime_type: Some("video/mp4".into()),
            recording_url: Some("https://example.com/recording.mp4".into()),
            ..Default::default()
        });
        events.insert("different-guid".into(), media_event);

        let media = MediaCatalogue {
            events,
            ..Default::default()
        };

        let combined = ScheduleMediaCatalogue::new(&schedule, &media);
        let result = combined.events().next().unwrap();

        assert_eq!(result.vod_status, VodStatus::NotInCatalogue);
        assert!(result.media_event.is_none());
    }
}
