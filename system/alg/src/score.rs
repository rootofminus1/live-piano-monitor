use core::{Note, Tone};
use serde::{Deserialize, Serialize};

use crate::dsp::SR;


#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ScoreNote {
    pub tone: Tone,
    pub start: f64,
    pub duration: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NoteEvent {
    pub tone: Tone,
    pub start: f64,
    pub end: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Score {
    pub sample_rate: u32,
    pub notes: Vec<ScoreNote>,
}

impl Score {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            sample_rate,
            notes: Vec::new(),
        }
    }

    pub fn note(mut self, start: f64, duration: f64, tone: Tone) -> Self {
        self.notes.push(ScoreNote {
            tone,
            start,
            duration,
        });
        self
    }

    pub fn duration(&self) -> f64 {
        self.notes
            .iter()
            .map(|note| note.start + note.duration)
            .fold(0.0, f64::max)
    }

    pub fn expected_events(&self) -> Vec<NoteEvent> {
        self.notes
            .iter()
            .map(|note| NoteEvent {
                tone: note.tone,
                start: note.start,
                end: note.start + note.duration,
            })
            .collect()
    }

    pub fn render(&self) -> Vec<f32> {
        crate::synth::render_score(self)
    }

    /// parses a score such as `C5@0:0.5 A4@0.6:0.2 Cs4@1.0:0.25`.
    pub fn parse(input: &str) -> Result<Self, String> {
        let mut score = Self::new(SR);

        for token in input.split_whitespace() {
            let (tone, timing) = token
                .split_once('@')
                .ok_or_else(|| format!("missing '@' in score token '{token}'"))?;
            let (start, duration) = timing
                .split_once(':')
                .ok_or_else(|| format!("missing ':' in score token '{token}'"))?;

            let tone = parse_tone(tone)?;
            let start: f64 = start
                .parse()
                .map_err(|_| format!("bad start time in '{token}'"))?;
            let duration: f64 = duration
                .parse()
                .map_err(|_| format!("bad duration in '{token}'"))?;

            if duration <= 0.0 {
                return Err(format!("duration must be positive in '{token}'"));
            }

            score = score.note(start, duration, tone);
        }

        score.notes.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap());
        Ok(score)
    }

    pub fn to_dsl(&self) -> String {
        self.notes
            .iter()
            .map(|note| format!("{}@{}:{}", note.tone, note.start, note.duration))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

fn parse_tone(text: &str) -> Result<Tone, String> {
    let sharp = text.len() >= 2 && text.as_bytes()[1] == b's';
    let note_len = if sharp { 2 } else { 1 };
    let (note_text, octave_text) = text.split_at(note_len);

    let note = Note::all_notes()
        .into_iter()
        .find(|note| note.to_string() == note_text)
        .ok_or_else(|| format!("unknown note '{note_text}'"))?;
    let octave: i32 = octave_text
        .parse()
        .map_err(|_| format!("bad octave in '{text}'"))?;

    Ok(Tone::new(note, octave))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn score_dsl_roundtrip() {
        let score = Score::parse("C5@0:0.5 A4@0.6:0.2 Cs4@1:0.25").unwrap();
        assert_eq!(score.notes.len(), 3);
        assert_eq!(score.notes[0].tone, Tone::new(Note::C, 5));
        assert_eq!(score.notes[2].tone, Tone::new(Note::Cs, 4));
        assert_eq!(score.to_dsl(), "C5@0:0.5 A4@0.6:0.2 Cs4@1:0.25");
    }
}
