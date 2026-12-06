use core::{ModelInfo, Note, Tone, generate_keys};

use crate::{PitchProcessor, data::{TrainingData, data_to_dict_matrix}, dsp::{FFT_ACCUMULATE_BLOCKS, NONZERO_COEFS, OFFSET_THRESHOLD_DB, ONSET_THRESHOLD_DB, TOTAL_SIZE, compute_fft, rms_db}, processor::{DetectionMode, DetectionProfile, PitchRange}};

use ndarray::{Array1, Array2};
use sklears_linear::Lars;
use sklears_core::traits::Fit;


const COEFFICIENT_THRESHOLD: f64 = 0.10;
const MIN_SEMITONE_DISTANCE: i32 = 2;


pub struct LarsProcessor {
    // (CROP_SIZE, n_atoms)
    dict: Array2<f64>,
    note_map: Vec<Tone>,

    note_on: bool,
    ring: Vec<f32>,
    write_pos: usize,
    block_count: usize,
}

impl LarsProcessor {
    pub fn new(info: &ModelInfo, models_dir: &std::path::Path) -> Self {
        let model_path = models_dir.join(&info.filename);
        let td = TrainingData::load(&model_path)
            .expect("failed to load training data");

        let dict_f32 = data_to_dict_matrix(&td.notes); // (CROP_SIZE, n_atoms)
        let dict = dict_f32.mapv(|x| x as f64);

        // let n_atoms = dict.ncols();
        let keys = generate_keys(&info.to_keyboard_spec());
        // let note_map = keys.into_iter().map(|k| Tone::new(k.note, k.octave)).collect();

        println!("model info: {:?}", info);
        println!("td len: {}", td.notes.len());
        println!("keys: {:?}", keys);

        Self {
            dict,
            // note_map,
            note_map: keys,
            note_on: false,
            ring: vec![0.0f32; TOTAL_SIZE],
            write_pos: 0,
            block_count: 0,
        }
    }

    pub fn profile_for(info: &ModelInfo) -> DetectionProfile {
        let pitch_range = if info.key_count == 0 {
            None
        } else {
            let high = Tone::from_midi(info.start_tone.midi() + info.key_count as i32 - 1);
            Some(PitchRange::new(info.start_tone, high))
        };

        DetectionProfile {
            name: format!("LARS ({})", info.name),
            mode: DetectionMode::Polyphonic,
            pitch_range,
            max_polyphony: Some(NONZERO_COEFS),
            requires_model: true,
        }
    }

    fn detect(&self, fft: Vec<f32>) -> Vec<Tone> {
        let x: Array1<f64> = Array1::from_iter(fft.iter().map(|&v| v as f64));
 
        let model = Lars::new()
            .n_nonzero_coefs(NONZERO_COEFS)
            .fit(&self.dict, &x)
            .expect("LARS fit failed");
 
        let mut indexed: Vec<(usize, f64)> = model
            .coef()
            .iter()
            .cloned()
            .enumerate()
            .collect();
 
        indexed.sort_unstable_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        indexed.truncate(NONZERO_COEFS);
 
        let total: f64 = indexed.iter()
            .filter(|(_, c)| *c > 0.0)
            .map(|(_, c)| c)
            .sum();

        if total <= 0.0 {
            return vec![];
        }

        let mut result = Vec::new();
        let mut kept_midi: Vec<i32> = Vec::new();

        for (i, coef) in &indexed {
            let normalized = coef / total;
            if normalized < COEFFICIENT_THRESHOLD {
                break;
            }

            let Some(pitch) = self.note_map.get(*i) else { continue };

            let note_idx = Note::all_notes()
                .iter()
                .position(|&n| n == pitch.note)
                .unwrap_or(0) as i32;

            let midi = pitch.octave * 12 + note_idx;

            if kept_midi.iter().any(|&m| (midi - m).abs() < MIN_SEMITONE_DISTANCE) {
                continue;
            }

            result.push(*pitch);
            kept_midi.push(midi);
        }

        result
    }
}

impl PitchProcessor for LarsProcessor {
    fn process_block(&mut self, block: &[f32]) -> Option<Vec<Tone>> {
        let db = rms_db(block);

        if !self.note_on && db >= ONSET_THRESHOLD_DB {
            self.note_on = true;
            self.ring.iter_mut().for_each(|x| *x = 0.0);
            self.write_pos = 0;
            self.block_count = 0;
        } else if self.note_on && db < OFFSET_THRESHOLD_DB {
            self.note_on = false;
            return Some(vec![]);
        }

        if !self.note_on {
            return None;
        }

        for &s in block {
            self.ring[self.write_pos] = s;
            self.write_pos = (self.write_pos + 1) % TOTAL_SIZE;
        }

        self.block_count += 1;
        if self.block_count < FFT_ACCUMULATE_BLOCKS {
            return None;
        }
        self.block_count = 0;

        let mut buf = Vec::with_capacity(TOTAL_SIZE);
        buf.extend_from_slice(&self.ring[self.write_pos..]);
        buf.extend_from_slice(&self.ring[..self.write_pos]);

        compute_fft(&buf).map(|fft| self.detect(fft))
    }
}



#[cfg(test)]
mod tests {
    use super::*;

    fn piano_model() -> ModelInfo {
        ModelInfo {
            name: "test piano".to_string(),
            filename: "test.bin".to_string(),
            start_tone: Tone::new(Note::A, 0),
            key_count: 88,
        }
    }

    #[test]
    fn profile_uses_model_range_and_polyphony_limit() {
        let profile = LarsProcessor::profile_for(&piano_model());

        assert_eq!(profile.mode, DetectionMode::Polyphonic);
        assert_eq!(profile.max_polyphony, Some(NONZERO_COEFS));
        assert!(profile.requires_model);

        let range = profile.pitch_range.expect("non-empty model");
        assert_eq!(range.low, Tone::new(Note::A, 0));
        assert_eq!(range.high, Tone::new(Note::C, 8));
        assert!(range.contains(Tone::new(Note::C, 4)));
        assert!(!range.contains(Tone::new(Note::Cs, 8)));
    }

    #[test]
    fn profile_has_no_range_for_an_empty_model() {
        let info = ModelInfo {
            key_count: 0,
            ..piano_model()
        };

        assert_eq!(LarsProcessor::profile_for(&info).pitch_range, None);
    }
}
