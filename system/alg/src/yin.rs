use alg::{driver::{DetectionFrame, run_processor}, eval::assert_score_matches, score::Score, yin_processor::{YinConfig, YinProcessor}};
use core::{Note, Tone};


const SR: u32 = 44100;
const BLOCK_SIZE: usize = alg::dsp::DEFAULT_BLOCK_SIZE as usize;
const NOTE_SECONDS: f64 = 0.5;

// TODO: test mod

fn detections_for(score: &Score) -> Vec<DetectionFrame> {
    let samples = score.render();
    let mut processor = YinProcessor::new(YinConfig::new(SR));
    run_processor(samples.chunks(BLOCK_SIZE), SR, &mut processor)
}



#[test]
fn yin_detects_c5_score() {
    let score = Score::new(SR).note(0.0, NOTE_SECONDS, Tone::new(Note::C, 5));
    assert_score_matches(&score, &detections_for(&score));
}

#[test]
fn yin_detects_a4_score() {
    let score = Score::new(SR).note(0.0, NOTE_SECONDS, Tone::new(Note::A, 4));
    assert_score_matches(&score, &detections_for(&score));
}

#[test]
fn yin_detects_c6_score() {
    let score = Score::new(SR).note(0.0, NOTE_SECONDS, Tone::new(Note::C, 6));
    assert_score_matches(&score, &detections_for(&score));
}

#[test]
fn yin_detects_sequential_notes_score() {
    let score = Score::new(SR)
        .note(0.0, 0.4, Tone::new(Note::C, 5))
        .note(0.6, 0.2, Tone::new(Note::A, 4));
    assert_score_matches(&score, &detections_for(&score));
}

#[test]
fn yin_ignores_silence_score() {
    let score = Score::new(SR);
    assert_score_matches(&score, &detections_for(&score));
}
