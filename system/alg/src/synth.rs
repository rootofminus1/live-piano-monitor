use core::Tone;

use crate::score::{NoteEvent, Score};


const HARMONICS: usize = 4;
const ATTACK: f64 = 0.01;
const RELEASE: f64 = 0.02;
const TAIL_SECONDS: f64 = 0.5;

fn envelope(t: f64, start: f64, duration: f64) -> f64 {
    let since = t - start;
    if since < 0.0 || since > duration {
        return 0.0;
    }

    let attack = (since / ATTACK).min(1.0);
    let release = ((duration - since) / RELEASE).min(1.0);
    attack.min(release).max(0.0)
}


/// piano-ish source, pretty bad so far, but for the most barebones testing it's alright 
pub fn render_score(score: &Score) -> Vec<f32> {
    let notes: Vec<(Tone, f64, f64)> = score
        .notes
        .iter()
        .map(|note| (note.tone, note.start, note.duration))
        .collect();
    render(score.sample_rate, &notes)
}


/// re-synthesized events to compare against the original score
pub fn render_events(events: &[NoteEvent], sample_rate: u32) -> Vec<f32> {
    let notes: Vec<(Tone, f64, f64)> = events
        .iter()
        .map(|event| (event.tone, event.start, event.end - event.start))
        .collect();
    render(sample_rate, &notes)
}

fn render(sample_rate: u32, notes: &[(Tone, f64, f64)]) -> Vec<f32> {
    let note_end = notes
        .iter()
        .map(|(_, start, duration)| start + duration)
        .fold(0.0, f64::max);
    let total_seconds = note_end.max(0.5) + TAIL_SECONDS;
    let sample_count = (total_seconds * sample_rate as f64) as usize;

    let voices: Vec<(f64, f64, f64)> = notes
        .iter()
        .map(|&(tone, start, duration)| (tone.frequency(), start, duration))
        .collect();

    (0..sample_count)
        .map(|i| {
            let t = i as f64 / sample_rate as f64;
            let mut sample = 0.0;

            for &(freq, start, duration) in &voices {
                let env = envelope(t, start, duration);
                if env == 0.0 {
                    continue;
                }

                for harmonic in 1..=HARMONICS {
                    sample += env
                        * (1.0 / (harmonic as f64).powi(2))
                        * (std::f64::consts::TAU * freq * harmonic as f64 * (t - start)).sin();
                }
            }

            (0.4 * sample) as f32
        })
        .collect()
}
