pub mod data;
pub mod detector;
pub mod driver;
pub mod dsp;
pub mod eval;
pub mod lars_processor;
pub mod processor;
pub mod score;
pub mod synth;
pub mod yin_processor;

pub use detector::DetectorConfig;
pub use processor::{DetectionMode, DetectionProfile, PitchProcessor, PitchRange};

// TODO: collect the test stuff into its own mod