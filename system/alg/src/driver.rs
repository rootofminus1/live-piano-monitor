use core::Tone;

use crate::PitchProcessor;


#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DetectionFrame {
    pub time_secs: f64,
    pub tones: Vec<Tone>,
}


/// feeds sample blocks through a processor to record every detection
/// 
/// production callers can pass an iterator from portaudio, tests can pass synthesized chunks or any other kinds of blocks
pub fn run_processor<P, I>(blocks: I, sample_rate: u32, processor: &mut P) -> Vec<DetectionFrame>
where
    P: PitchProcessor,
    I: IntoIterator,
    I::Item: AsRef<[f32]>,
{
    let mut frames = Vec::new();
    let mut samples_seen = 0usize;

    for block in blocks {
        let block = block.as_ref();
        samples_seen += block.len();

        if let Some(tones) = processor.process_block(block) {
            frames.push(DetectionFrame {
                time_secs: samples_seen as f64 / sample_rate as f64,
                tones,
            });
        }
    }

    frames
}
