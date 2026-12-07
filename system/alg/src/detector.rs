use std::path::PathBuf;

use core::ModelInfo;

use crate::{PitchProcessor, lars_processor::LarsProcessor, processor::DetectionProfile, yin_processor::{YinConfig, YinProcessor}};



#[derive(Debug, Clone)]
pub enum DetectorConfig {
    Yin(YinConfig),
    Lars {
        model: ModelInfo,
        models_dir: PathBuf,
    },
}

impl DetectorConfig {
    pub fn profile(&self) -> DetectionProfile {
        match self {
            Self::Yin(config) => YinProcessor::profile_for(config),
            Self::Lars { model, .. } => LarsProcessor::profile_for(model),
        }
    }

    pub fn build(&self) -> Box<dyn PitchProcessor> {
        match self {
            Self::Yin(config) => Box::new(YinProcessor::new(*config)),
            Self::Lars { model, models_dir } => Box::new(LarsProcessor::new(model, models_dir)),
        }
    }
}
