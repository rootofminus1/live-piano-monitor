# Live Piano Monitor

Real-time polyphonic piano transcription from a single microphone. No MIDI cable or special sensors needed.

Play any piano (acoustic, digital or virtual) and the app detects multiple simultaneous notes within about 100 ms and shows them as highlighted keys and rising note blocks.

![Demo of Live Piano Monitor](images/demo.png)

Final year project. Built in Rust, Bevy, DSP and sparse coding (LARS).

## Why this is a thing

Existing tools satisfy at most two of the three requirements: polyphonic, live and cableless. MIDI visualizers are polyphonic and live but require a MIDI cable. Audio-to-MIDI converters are polyphonic and cableless but only work on recordings. Basic pitch detectors are cableless and work live, but can only handle one note at a time. This project addresses all three.

### Landscape of existing products

![Landscape of existing products](images/venn.png)

## Key points

- Polyphonic: detects up to 6 notes simultaneously
- Live: ~100 ms latency on a standard laptop
- No Cables: works with any audio input device
- Lightweight: classic DSP + sparse coding, not a heavy neural network, so it can run in real time on CPU
- Multithreaded audio pipeline and ECS-based UI (Bevy and egui) written in Rust

## How does it work

Audio is captured on its own thread with PortAudio, passed to a detection thread and the detected notes are passed to the Bevy main thread for rendering. The UI never blocks on signal processing.

1. Start and stop detection: RMS energy in dB determines when analysis starts and stops.
2. Spectrum: ring buffer, Hann window, FFT and normalization.
3. Sparse inference: the spectrum is modelled as a sparse combination of prerecorded per-key spectra, solved with Least Angle Regression limited to 6 notes.
4. Post-processing: weak coefficients are removed and notes within 2 semitones are deduplicated so that overtones are not read as additional notes.
5. Visualization: detected notes update a Bevy resource, and ECS systems highlight keys and spawn, move and despawn note blocks.

Detection is encapsulated by a single `PitchProcessor` trait, which allows algorithms to be swapped at runtime. There is currently a polyphonic LARS processor and a monophonic YIN processor.

![Stages of pipeline and LARS](images/lars-pipeline.png)

## Engineering Notes

- Cargo workspace with a one-way dependency graph (`core`, `alg`, `app`) so that algorithms and the data model can be tested without the UI.
- Crossbeam channels linking separate audio, detection and render threads.
- Fast iteration binaries: `collector` (records training data per key) and `tracker` (ASCII piano in the terminal).
- DSP pipeline Criterion benchmarks.
- Unit tests for edge cases in keyboard generation.
- Minimal UI with a hamburger menu for settings, options only visible when relevant to the current mode.

## Research and Iterations

Real-time polyphonic detection is still an open research problem, so I went through 3 prototypes:

1. CQT template matching: worked for single notes, but lower note harmonics occluded higher fundamentals, and templates for note combinations don't scale (3,828 pairs on an 88-key piano).
2. Iterative spectral subtraction from a published paper: did not reliably reproduce on actual pianos.
3. LARS sparse coding: inspired by a ten-year-old PureData and Python project that I resurrected and ported to Rust. This is the final system.

In the `playground/` folder you will find ~25 Python scripts (waveforms, FFT, mel, CQT, YIN, onsets and more) from learning DSP, which was new to me at first.

## Performance

Python prototype vs Rust average time per operation.

| Operation | Python | Rust | Speedup |
|---|---|---|---|
| FFT (4096) | 0.0215 ms | 0.0064 ms | ~3.4× |
| LARS fit | 0.5055 ms | 0.1100 ms | ~4.6× |

## Limitations

- Notes that are a semitone apart (e.g. C and C#) are suppressed by the deduplication step.
- Accumulation of blocks smears trills and very fast passages.
- 6 simultaneous notes max.
- Each piano needs its own recorded model, and virtual piano models don't translate perfectly to acoustic ones.

## First Steps

Needs Rust (edition 2024) and PortAudio.

```bash
git clone https://github.com/rootofminus1/live-piano-monitor
cd live-piano-monitor/system

just app      # run the visualizer
just collect  # record training data for a new model
just track    # terminal ASCII piano tracker
```

Models live in `.models/` (override with `PIANO_MODELS_DIR`) and are configured in `settings.json`.

## Technology stack

- Rust: Bevy, bevy_egui, PortAudio, rustfft, ndarray, sklears, crossbeam, serde, Criterion
- Python (prototyping): NumPy, SciPy, librosa, sounddevice, matplotlib

## More

The full thesis, including literature review, design and evaluation, is available on request.