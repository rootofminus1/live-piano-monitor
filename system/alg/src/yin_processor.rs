use core::Tone;

use yin::Yin;

use crate::{PitchProcessor, dsp::SR, processor::{DetectionMode, DetectionProfile, PitchRange}};


pub const DEFAULT_BUFFER_SIZE: usize = 2048;
pub const DEFAULT_THRESHOLD: f64 = 0.15;
/// The default 2048-sample window at 44.1 kHz is ~46 ms, which is less than two periods of A0 (27.5 Hz)
pub const DEFAULT_FREQ_MIN: f64 = 50.0;
pub const DEFAULT_FREQ_MAX: f64 = 5000.0;


#[derive(Debug, Clone, Copy, PartialEq)]
pub struct YinConfig {
    pub sample_rate: u32,
    pub buffer_size: usize,
    pub threshold: f64,
    pub freq_min: f64,
    pub freq_max: f64,
}

impl YinConfig {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            sample_rate,
            buffer_size: DEFAULT_BUFFER_SIZE,
            threshold: DEFAULT_THRESHOLD,
            freq_min: DEFAULT_FREQ_MIN,
            freq_max: DEFAULT_FREQ_MAX,
        }
    }

    fn validate(&self) {
        // TODO: replace with something better
        assert!(self.sample_rate > 0, "sample rate must be positive");
        assert!(self.buffer_size > 1, "buffer size must be at least 2 samples");
        assert!(
            0.0 < self.freq_min && self.freq_min < self.freq_max,
            "freq_min must be positive and less than freq_max"
        );
        assert!(
            (0.0..=1.0).contains(&self.threshold),
            "threshold must be in [0, 1]"
        );
    }
}

impl Default for YinConfig {
    fn default() -> Self {
        Self::new(SR)
    }
}

pub struct YinProcessor {
    yin: Yin,
    buffer: Vec<f64>,
    config: YinConfig,
}

impl YinProcessor {
    pub fn new(config: YinConfig) -> Self {
        config.validate();
        Self {
            yin: Yin::init(
                config.threshold,
                config.freq_min,
                config.freq_max,
                config.sample_rate as usize,
            ),
            buffer: Vec::with_capacity(config.buffer_size),
            config,
        }
    }

    pub fn profile_for(config: &YinConfig) -> DetectionProfile {
        let pitch_range = Tone::from_freq(config.freq_min as f32)
            .zip(Tone::from_freq(config.freq_max as f32))
            .map(|(low, high)| PitchRange::new(low, high));

        DetectionProfile {
            name: "YIN".to_string(),
            mode: DetectionMode::Monophonic,
            pitch_range,
            max_polyphony: Some(1),
            requires_model: false,
        }
    }
}

impl Default for YinProcessor {
    fn default() -> Self {
        Self::new(YinConfig::default())
    }
}

impl PitchProcessor for YinProcessor {
    fn process_block(&mut self, block: &[f32]) -> Option<Vec<Tone>> {
        // mono assumed
        self.buffer.extend(block.iter().map(|&s| s as f64));

        if self.buffer.len() < self.config.buffer_size {
            return None;
        }

        let window: Vec<f64> = self.buffer.drain(..self.config.buffer_size).collect();
        let freq = self.yin.estimate_freq(&window);

        if freq.is_finite() && freq >= self.config.freq_min && freq <= self.config.freq_max {
            Tone::from_freq(freq as f32).map(|p| vec![p])
        } else {
            Some(vec![])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::Note;

    #[test]
    fn config_defaults_are_consistent() {
        let config = YinConfig::default();
        assert_eq!(config.sample_rate, SR);
        assert_eq!(config.buffer_size, DEFAULT_BUFFER_SIZE);
        assert_eq!(config.threshold, DEFAULT_THRESHOLD);
        assert_eq!(config.freq_min, DEFAULT_FREQ_MIN);
        assert_eq!(config.freq_max, DEFAULT_FREQ_MAX);
    }

    #[test]
    fn profile_describes_monophonic_range() {
        let profile = YinProcessor::profile_for(&YinConfig::new(SR));

        assert_eq!(profile.mode, DetectionMode::Monophonic);
        assert_eq!(profile.max_polyphony, Some(1));
        assert!(!profile.requires_model);

        let range = profile.pitch_range.expect("valid frequency range");
        assert!(range.contains(Tone::new(Note::A, 1)));
        assert!(!range.contains(Tone::new(Note::A, 0)));
    }

    #[test]
    fn keeps_leftover_samples_when_blocks_do_not_divide_the_window() {
        let mut processor = YinProcessor::new(YinConfig::new(44_100));
        let block = [0.0f32; 700];

        assert!(processor.process_block(&block).is_none());
        assert!(processor.process_block(&block).is_none());
        let _ = processor.process_block(&block);

        // 3 * 700 = 2100; one 2048-sample window was consumed.
        assert_eq!(processor.buffer.len(), 52);
    }

    #[test]
    #[should_panic(expected = "freq_min must be positive and less than freq_max")]
    fn rejects_inverted_frequency_range() {
        let config = YinConfig {
            freq_min: 6000.0,
            freq_max: 5000.0,
            ..YinConfig::default()
        };
        YinProcessor::new(config);
    }
}
