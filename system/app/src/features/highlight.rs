use alg::DetectionProfile;
use bevy::prelude::*;
use core::Tone;

use crate::features::{
    keyboard::KeyTone,
    pipeline::{DetectedPitches, Pipeline},
};

const WHITE_KEY: Color = Color::srgb(0.95, 0.95, 0.95);
const BLACK_KEY: Color = Color::BLACK;

const UNSUPPORTED_WHITE_KEY: Color = Color::srgb(0.55, 0.55, 0.55);
const UNSUPPORTED_BLACK_KEY: Color = Color::srgb(0.12, 0.12, 0.12);

pub fn highlight_keys(
    detected: Res<DetectedPitches>,
    pipeline: Option<Res<Pipeline>>,
    mut keys: Query<(&KeyTone, &mut Sprite)>,
) {
    let profile = pipeline
        .as_ref()
        .and_then(|pipeline| pipeline.profile.as_ref());

    for (key, mut sprite) in &mut keys {
        let is_white = key.0.note.is_white();

        sprite.color = base_color(profile, key.0, is_white);

        for tone in &detected.notes {
            if key.0 == *tone {
                sprite.color = Color::srgb(1.0, 0.0, 0.0);
            }
        }
    }
}

fn base_color(profile: Option<&DetectionProfile>, tone: Tone, is_white: bool) -> Color {
    if is_supported(profile, tone) {
        if is_white { WHITE_KEY } else { BLACK_KEY }
    } else if is_white {
        UNSUPPORTED_WHITE_KEY
    } else {
        UNSUPPORTED_BLACK_KEY
    }
}

fn is_supported(profile: Option<&DetectionProfile>, tone: Tone) -> bool {
    profile
        .and_then(|profile| profile.pitch_range)
        .is_none_or(|range| range.contains(tone))
}
