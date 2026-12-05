use std::{collections::{HashMap, HashSet}, fmt};
use crate::{driver::DetectionFrame, score::{NoteEvent, Score}}; 


pub const MIN_CONFIRM_FRAMES: usize = 2;
pub const MAX_GAP_FRAMES: usize = 1;
pub const ONSET_TOLERANCE: f64 = 0.10;
pub const END_TOLERANCE: f64 = 0.15;
const DEFAULT_FRAME_DURATION: f64 = 0.05;



#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EvalConfig {
    pub min_confirm_frames: usize,
    pub max_gap_frames: usize,
    pub onset_tolerance: f64,
    pub end_tolerance: f64,
    pub default_frame_duration: f64,
}

impl Default for EvalConfig {
    fn default() -> Self {
        Self {
            min_confirm_frames: MIN_CONFIRM_FRAMES,
            max_gap_frames: MAX_GAP_FRAMES,
            onset_tolerance: ONSET_TOLERANCE,
            end_tolerance: END_TOLERANCE,
            default_frame_duration: DEFAULT_FRAME_DURATION,
        }
    }
}


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MismatchKind {
    Missing,
    Unexpected,
    EndTime,
}

impl fmt::Display for MismatchKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing => write!(f, "missing or badly timed note"),
            Self::Unexpected => write!(f, "unexpected note"),
            Self::EndTime => write!(f, "note length mismatch"),
        }
    }
}


#[derive(Debug, Clone, PartialEq)]
pub struct EventMismatch {
    pub kind: MismatchKind,
    pub expected: Option<NoteEvent>,
    pub actual: Option<NoteEvent>,
}

impl fmt::Display for EventMismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (&self.expected, &self.actual) {
            (Some(expected), Some(actual)) => {
                write!(f, "{}: expected {expected:?}, got {actual:?}", self.kind)
            }
            (Some(expected), None) => write!(f, "{}: missing {expected:?}", self.kind),
            (None, Some(actual)) => write!(f, "{}: unexpected {actual:?}", self.kind),
            (None, None) => write!(f, "{}", self.kind),
        }
    }
}


#[derive(Debug, Clone, PartialEq)]
pub struct ScoreComparison {
    pub expected: Vec<NoteEvent>,
    pub actual: Vec<NoteEvent>,
    pub mismatches: Vec<EventMismatch>,
    pub config: EvalConfig,
}

impl ScoreComparison {
    pub fn is_match(&self) -> bool {
        self.mismatches.is_empty()
    }

    pub fn matched(&self) -> Vec<(&NoteEvent, &NoteEvent)> {
        let (pairs, _, _) = match_events(&self.expected, &self.actual, &self.config);
        pairs
            .into_iter()
            .map(|(expected, actual)| (&self.expected[expected], &self.actual[actual]))
            .collect()
    }
}


/// greedy, matches by tone and onset tolerance one-to-one
/// retuyrns (pairs, unmatched_expected, unmatched_actual) as index lists
fn match_events(
    expected: &[NoteEvent],
    actual: &[NoteEvent],
    config: &EvalConfig,
) -> (Vec<(usize, usize)>, Vec<usize>, Vec<usize>) {
    let mut remaining: Vec<usize> = (0..actual.len()).collect();
    let mut pairs = Vec::new();
    let mut unmatched_expected = Vec::new();

    for (expected_index, want) in expected.iter().enumerate() {
        let found = remaining.iter().position(|&actual_index| {
            let got = &actual[actual_index];
            got.tone == want.tone && (got.start - want.start).abs() <= config.onset_tolerance
        });

        if let Some(position) = found {
            pairs.push((expected_index, remaining.remove(position)));
        } else {
            unmatched_expected.push(expected_index);
        }
    }

    (pairs, unmatched_expected, remaining)
}

#[derive(Debug, Clone)]
struct ActiveNote {
    first_seen: f64,
    last_seen: f64,
    seen_frames: usize,
    missing_frames: usize,
    confirmed: bool,
}


/// turns frame detection into not events with some debounce
pub fn events_from_frames(frames: &[DetectionFrame]) -> Vec<NoteEvent> {
    events_from_frames_with(frames, &EvalConfig::default())
}

pub fn events_from_frames_with(
    frames: &[DetectionFrame],
    config: &EvalConfig,
) -> Vec<NoteEvent> {
    let frame_duration = if frames.len() > 1 {
        let span = frames.last().unwrap().time_secs - frames[0].time_secs;
        if span > 0.0 {
            span / (frames.len() - 1) as f64
        } else {
            config.default_frame_duration
        }
    } else {
        config.default_frame_duration
    };
    let min_confirm_frames = config.min_confirm_frames.max(1);

    let mut active: HashMap<core::Tone, ActiveNote> = HashMap::new();
    let mut events = Vec::new();

    for frame in frames {
        let present: HashSet<core::Tone> = frame.tones.iter().copied().collect();
        let mut finished = Vec::new();

        for (tone, state) in active.iter_mut() {
            if present.contains(tone) {
                state.last_seen = frame.time_secs;
                state.seen_frames += 1;
                state.missing_frames = 0;

                if state.seen_frames >= min_confirm_frames {
                    state.confirmed = true;
                }
            } else {
                state.missing_frames += 1;

                if state.missing_frames > config.max_gap_frames {
                    if state.confirmed {
                        events.push(NoteEvent {
                            tone: *tone,
                            start: state.first_seen,
                            end: state.last_seen + frame_duration,
                        });
                    }
                    finished.push(*tone);
                }
            }
        }

        for tone in finished {
            active.remove(&tone);
        }

        for tone in present {
            active.entry(tone).or_insert_with(|| ActiveNote {
                first_seen: frame.time_secs,
                last_seen: frame.time_secs,
                seen_frames: 1,
                missing_frames: 0,
                confirmed: min_confirm_frames <= 1,
            });
        }
    }

    for (tone, state) in active {
        if state.confirmed {
            events.push(NoteEvent {
                tone,
                start: state.first_seen,
                end: state.last_seen + frame_duration,
            });
        }
    }

    events.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap());
    events
}

/// compares expected and detected events with timing tolerance with no assertions
pub fn compare_events(expected: &[NoteEvent], actual: &[NoteEvent]) -> ScoreComparison {
    compare_events_with(expected, actual, &EvalConfig::default())
}


pub fn compare_events_with(
    expected: &[NoteEvent],
    actual: &[NoteEvent],
    config: &EvalConfig,
) -> ScoreComparison {
    let (pairs, unmatched_expected, unmatched_actual) = match_events(expected, actual, config);
    let mut mismatches = Vec::new();

    for expected_index in unmatched_expected {
        mismatches.push(EventMismatch {
            kind: MismatchKind::Missing,
            expected: Some(expected[expected_index].clone()),
            actual: None,
        });
    }

    for (expected_index, actual_index) in pairs {
        let want = &expected[expected_index];
        let got = &actual[actual_index];
        if (got.end - want.end).abs() > config.end_tolerance {
            mismatches.push(EventMismatch {
                kind: MismatchKind::EndTime,
                expected: Some(want.clone()),
                actual: Some(got.clone()),
            });
        }
    }

    for actual_index in unmatched_actual {
        mismatches.push(EventMismatch {
            kind: MismatchKind::Unexpected,
            expected: None,
            actual: Some(actual[actual_index].clone()),
        });
    }

    ScoreComparison {
        expected: expected.to_vec(),
        actual: actual.to_vec(),
        mismatches,
        config: *config,
    }
}

pub fn compare_score(score: &Score, frames: &[DetectionFrame]) -> ScoreComparison {
    compare_score_with(score, frames, &EvalConfig::default())
}

pub fn compare_score_with(
    score: &Score,
    frames: &[DetectionFrame],
    config: &EvalConfig,
) -> ScoreComparison {
    compare_events_with(&score.expected_events(), &events_from_frames_with(frames, config), config)
}

/// mompares detections against the score that produced the audio
pub fn assert_score_matches(score: &Score, frames: &[DetectionFrame]) {
    assert_score_matches_with(score, frames, &EvalConfig::default())
}

pub fn assert_score_matches_with(
    score: &Score,
    frames: &[DetectionFrame],
    config: &EvalConfig,
) {
    let comparison = compare_score_with(score, frames, config);
    assert!(
        comparison.is_match(),
        "score mismatch: {}",
        comparison
            .mismatches
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; ")
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::{Note, Tone};

    fn c5() -> Tone {
        Tone::new(Note::C, 5)
    }

    fn a4() -> Tone {
        Tone::new(Note::A, 4)
    }

    fn d5() -> Tone {
        Tone::new(Note::D, 5)
    }

    fn frame(time_secs: f64, tones: &[Tone]) -> DetectionFrame {
        DetectionFrame {
            time_secs,
            tones: tones.to_vec(),
        }
    }

    fn event(tone: Tone, start: f64, end: f64) -> NoteEvent {
        NoteEvent { tone, start, end }
    }

    #[test]
    fn single_frame_is_not_confirmed() {
        let events = events_from_frames(&[frame(0.0, &[c5()])]);
        assert!(events.is_empty());
    }

    #[test]
    fn two_frames_confirm_a_note() {
        let events = events_from_frames(&[frame(0.0, &[c5()]), frame(0.1, &[c5()])]);
        assert_eq!(events, vec![event(c5(), 0.0, 0.2)]);
    }

    #[test]
    fn one_missing_frame_is_bridged() {
        let frames = [
            frame(0.0, &[c5()]),
            frame(0.1, &[c5()]),
            frame(0.2, &[]),
            frame(0.3, &[c5()]),
            frame(0.4, &[]),
            frame(0.5, &[]),
        ];
        let events = events_from_frames(&frames);
        assert_eq!(events, vec![event(c5(), 0.0, 0.4)]);
    }

    #[test]
    fn config_can_confirm_on_first_frame() {
        let config = EvalConfig {
            min_confirm_frames: 1,
            ..Default::default()
        };
        let events = events_from_frames_with(&[frame(0.0, &[c5()])], &config);
        assert_eq!(events, vec![event(c5(), 0.0, 0.05)]);
    }

    #[test]
    fn config_can_close_a_note_without_a_gap() {
        let config = EvalConfig {
            max_gap_frames: 0,
            ..Default::default()
        };
        let frames = [frame(0.0, &[c5()]), frame(0.1, &[c5()]), frame(0.2, &[])];
        let events = events_from_frames_with(&frames, &config);
        assert_eq!(events, vec![event(c5(), 0.0, 0.2)]);
    }

    #[test]
    fn custom_onset_tolerance_is_applied() {
        let config = EvalConfig {
            onset_tolerance: 0.01,
            ..Default::default()
        };
        let comparison = compare_events_with(
            &[event(c5(), 0.0, 0.5)],
            &[event(c5(), 0.05, 0.5)],
            &config,
        );
        assert_eq!(comparison.mismatches.len(), 2);
    }

    #[test]
    fn comparison_flags_end_time_mismatch() {
        let comparison = compare_events(&[event(c5(), 0.0, 0.5)], &[event(c5(), 0.0, 0.8)]);
        assert_eq!(comparison.mismatches.len(), 1);
        assert_eq!(comparison.mismatches[0].kind, MismatchKind::EndTime);
    }

    #[test]
    fn comparison_flags_missing_and_unexpected_notes() {
        let comparison = compare_events(&[event(c5(), 0.0, 0.5)], &[event(d5(), 0.0, 0.5)]);
        let kinds: Vec<_> = comparison.mismatches.iter().map(|m| m.kind).collect();
        assert_eq!(kinds, vec![MismatchKind::Missing, MismatchKind::Unexpected]);
    }

    #[test]
    fn matched_pairs_are_consistent_with_comparison() {
        let expected = vec![event(c5(), 0.0, 0.5), event(a4(), 0.6, 0.8)];
        let actual = vec![event(a4(), 0.65, 0.88), event(c5(), 0.046, 0.557)];
        let comparison = compare_events(&expected, &actual);

        let pairs = comparison.matched();
        assert_eq!(pairs.len(), 2);
        assert_eq!(pairs[0].0, &expected[0]);
        assert_eq!(pairs[0].1, &actual[1]);
        assert_eq!(pairs[1].0, &expected[1]);
        assert_eq!(pairs[1].1, &actual[0]);
        assert!(comparison.is_match());
    }
}
