//! Rules for resuming a partly watched talk. Storage is up to the frontend.

/// Talks stopped earlier than this start from the beginning again.
const MIN_RESUME_MS: u64 = 30_000;

/// Returns where to resume a talk, or `None` to start from the beginning.
///
/// A talk counts as finished in its last 2 %, but at least its last 30 seconds.
/// A `duration_ms` of zero means that the duration is unknown.
pub fn resume_position(position_ms: u64, duration_ms: u64) -> Option<u64> {
    let tail = (duration_ms / 50).max(30_000);
    let finished = duration_ms > 0 && position_ms.saturating_add(tail) >= duration_ms;

    (position_ms >= MIN_RESUME_MS && !finished).then_some(position_ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: u64 = 3_600_000;

    #[test]
    fn resumes_only_in_the_middle_of_a_talk() {
        assert_eq!(resume_position(5_000, HOUR), None);
        assert_eq!(resume_position(HOUR / 2, HOUR), Some(HOUR / 2));
        assert_eq!(resume_position(HOUR - 60_000, HOUR), None);
        assert_eq!(resume_position(HOUR, HOUR), None);
    }

    #[test]
    fn handles_short_and_unknown_durations() {
        assert_eq!(resume_position(40_000, 60_000), None);
        assert_eq!(resume_position(HOUR, 0), Some(HOUR));
    }
}
