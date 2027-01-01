//! Kotlin bindings for `player-core`, used by the Android TV app.
//!
//! This crate only converts types. Application logic belongs in `player-core`.

use player_core::{ConferenceSummary, MediaClient};

uniffi::setup_scaffolding!();

/// A conference as shown in the archive list.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct ArchiveConference {
    pub acronym: String,
    pub label: String,
}

impl From<&ConferenceSummary> for ArchiveConference {
    fn from(conference: &ConferenceSummary) -> Self {
        Self {
            acronym: conference.acronym.clone(),
            label: conference.display_label(),
        }
    }
}

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum ArchiveError {
    #[error("{reason}")]
    Load { reason: String },
}

/// Loads the Congress archive in the same order as the desktop app.
///
/// This blocks on network access, so never call it on Android's main thread.
#[uniffi::export]
pub fn fetch_archive() -> Result<Vec<ArchiveConference>, ArchiveError> {
    let conferences =
        MediaClient::new()
            .fetch_conferences()
            .map_err(|error| ArchiveError::Load {
                reason: error.to_string(),
            })?;

    Ok(congress_archive(&conferences))
}

fn congress_archive(conferences: &[ConferenceSummary]) -> Vec<ArchiveConference> {
    conferences
        .iter()
        .filter(|conference| conference.is_congress())
        .map(ArchiveConference::from)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_only_congresses_with_their_display_label() {
        let conferences = [
            ConferenceSummary {
                acronym: "38c3".to_owned(),
                title: Some("38C3: Illegal Instructions".to_owned()),
                slug: Some("congress/2024".to_owned()),
                ..Default::default()
            },
            ConferenceSummary {
                acronym: "gpn22".to_owned(),
                slug: Some("conferences/gpn/gpn22".to_owned()),
                ..Default::default()
            },
        ];

        assert_eq!(
            congress_archive(&conferences),
            [ArchiveConference {
                acronym: "38c3".to_owned(),
                label: "2024 · 38C3: Illegal Instructions".to_owned(),
            }]
        );
    }
}
