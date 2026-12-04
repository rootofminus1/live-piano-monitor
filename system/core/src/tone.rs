use crate::Note;
use std::fmt;


#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Tone {
    pub note: Note,
    pub octave: i32,
}

impl Tone {
    pub fn new(note: Note, octave: i32) -> Self {
        Self { note, octave }
    }

    /// MIDI note number using the convention where A4 = 69 and C5 = 72.
    pub fn midi(&self) -> i32 {
        let index = Note::all_notes()
            .iter()
            .position(|&note| note == self.note)
            .expect("every Note is in all_notes()") as i32;
        (self.octave + 1) * 12 + index
    }

    pub fn frequency(&self) -> f64 {
        440.0 * 2.0_f64.powf((self.midi() - 69) as f64 / 12.0)
    }

    pub fn from_midi(midi: i32) -> Self {
        let note_index = midi.rem_euclid(12) as usize;
        let octave = midi.div_euclid(12) - 1;
        Self::new(Note::all_notes()[note_index], octave)
    }

    pub fn from_freq(freq: f32) -> Option<Self> {
        if !freq.is_finite() || freq <= 0.0 {
            return None;
        }

        let midi = 69.0 + 12.0 * (freq / 440.0).log2();
        Some(Self::from_midi(midi.round() as i32))
    }
}

impl fmt::Display for Tone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.note, self.octave)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midi_matches_standard_numbers() {
        assert_eq!(Tone::new(Note::A, 4).midi(), 69);
        assert_eq!(Tone::new(Note::C, 5).midi(), 72);
        assert_eq!(Tone::new(Note::C, 0).midi(), 12);
    }

    #[test]
    fn frequency_matches_equal_temperament() {
        assert!((Tone::new(Note::A, 4).frequency() - 440.0).abs() < 1e-9);
        assert!((Tone::new(Note::C, 5).frequency() - 523.251_130_5).abs() < 1e-6);
    }

    #[test]
    fn midi_roundtrip() {
        for midi in 0..=127 {
            assert_eq!(Tone::from_midi(midi).midi(), midi);
        }
    }

    #[test]
    fn from_freq_handles_valid_and_invalid_values() {
        assert_eq!(Tone::from_freq(523.25), Some(Tone::new(Note::C, 5)));
        assert_eq!(Tone::from_freq(0.0), None);
        assert_eq!(Tone::from_freq(-1.0), None);
        assert_eq!(Tone::from_freq(f32::NAN), None);
    }
}
