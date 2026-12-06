use core::Tone;
use std::fmt;

use serde::{Deserialize, Serialize};


pub trait PitchProcessor: Send {
    fn process_block(&mut self, block: &[f32]) -> Option<Vec<Tone>>;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum DetectionMode {
    /// LARS polyphonic
    #[default]
    Polyphonic,
    /// YIN monophonic
    Monophonic,
}


#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PitchRange {
    pub low: Tone,
    pub high: Tone,
}

impl PitchRange {
    pub fn new(low: Tone, high: Tone) -> Self {
        Self { low, high }
    }

    pub fn contains(&self, tone: Tone) -> bool {
        self.low.midi() <= tone.midi() && tone.midi() <= self.high.midi()
    }
}

impl fmt::Display for PitchRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}..{}", self.low, self.high)
    }
}


/// important struct defining what a detector can do - to be used by the gui
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectionProfile {
    pub name: String,
    pub mode: DetectionMode,
    pub pitch_range: Option<PitchRange>,
    pub max_polyphony: Option<usize>,
    pub requires_model: bool,
}

impl DetectionProfile {
    pub fn summary(&self) -> String {
        let polyphony = match self.max_polyphony {
            Some(1) => "monophonic".to_string(),
            Some(n) => format!("up to {n} notes"),
            None => "polyphonic".to_string(),
        };
        let range = self
            .pitch_range
            .map(|range| range.to_string())
            .unwrap_or_else(|| "unknown range".to_string());
        let model = if self.requires_model {
            "model required"
        } else {
            "no model"
        };

        format!("{}: {polyphony}, {range}, {model}", self.name)
    }
}
