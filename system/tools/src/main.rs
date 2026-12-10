use std::{error::Error, fs, io::BufReader, path::{Path, PathBuf}};

use alg::{driver::run_processor, eval::{EvalConfig, ScoreComparison, compare_events, compare_score, events_from_frames}, score::{NoteEvent, Score}, synth::render_events, yin_processor::{YinConfig, YinProcessor}};
use clap::{Parser, Subcommand};
use plotters::prelude::*;

type AnyResult<T> = Result<T, Box<dyn Error>>;


const BLOCK_SIZE: usize = alg::dsp::DEFAULT_BLOCK_SIZE as usize;
const DEFAULT_SCORE: &str = "C5@0:0.5 A4@0.6:0.2";



struct TimingInfo {
    sample_rate: u32,
    block_size: usize,
    window_size: usize,
}

impl TimingInfo {
    fn new(sample_rate: u32) -> Self {
        Self {
            sample_rate,
            block_size: BLOCK_SIZE,
            window_size: YinConfig::new(sample_rate).buffer_size,
        }
    }

    fn block_secs(&self) -> f64 {
        self.block_size as f64 / self.sample_rate as f64
    }

    fn window_secs(&self) -> f64 {
        self.window_size as f64 / self.sample_rate as f64
    }
}


fn block_ticks(max_time: f64, info: &TimingInfo) -> Vec<(f64, bool)> {
    let block_secs = info.block_secs();
    let window_blocks = (info.window_size / info.block_size).max(1);
    let mut ticks = Vec::new();

    for index in 0.. {
        let completed_blocks = index + 1;
        let time = completed_blocks as f64 * block_secs;

        if time > max_time {
            break;
        }

        ticks.push((time, completed_blocks % window_blocks == 0));
    }

    ticks
}

fn timing_summary(info: &TimingInfo, eval: &EvalConfig) -> [String; 4] {
    // YIN emits exactly one frame per full window
    let frame_secs = info.window_secs();
    [
        format!(
            "block: {} samples = {:.1} ms (short ticks)",
            info.block_size,
            info.block_secs() * 1000.0
        ),
        format!(
            "YIN window: {} samples = {:.1} ms = {} blocks (long ticks)",
            info.window_size,
            info.window_secs() * 1000.0,
            info.window_size / info.block_size
        ),
        format!(
            "timestamp = block end | confirm: {} frames ({:.1} ms)",
            eval.min_confirm_frames,
            eval.min_confirm_frames as f64 * frame_secs * 1000.0,
        ),
        format!(
            "close: {} gaps + 1 frame ({:.1} ms) | onset tolerance: +/- {:.0} ms",
            eval.max_gap_frames,
            (eval.max_gap_frames + 1) as f64 * frame_secs * 1000.0,
            eval.onset_tolerance * 1000.0,
        ),
    ]
}


#[derive(Parser)]
#[command(name = "lpm", about = "score-driven audio and detection tools")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Render a score to a WAV file
    Render {
        #[arg(long, default_value = DEFAULT_SCORE)]
        score: String,
        #[arg(long, default_value_t = alg::dsp::SR)]
        sample_rate: u32,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Render a score, detect it with YIN, and write audio/events for comparison
    Detect {
        #[arg(long, default_value = DEFAULT_SCORE)]
        score: String,
        #[arg(long, default_value_t = alg::dsp::SR)]
        sample_rate: u32,
        #[arg(long)]
        out_dir: Option<PathBuf>,
        #[arg(long, help = "Play the score and the detected result back to back")]
        play: bool,
        #[arg(long, help = "Annotate the PNG with block/window timing and note delays")]
        timing: bool,
    },
    /// Play a WAV file
    Play { path: PathBuf },
    /// Compare a score with saved events and draw a piano-roll PNG
    Compare {
        #[arg(long, default_value = DEFAULT_SCORE)]
        score: String,
        #[arg(long, help = "Path to events.json produced by `detect`")]
        events: PathBuf,
        #[arg(long, default_value_t = alg::dsp::SR)]
        sample_rate: u32,
        #[arg(long)]
        out: Option<PathBuf>,
        #[arg(long, help = "Annotate the PNG with block/window timing and note delays")]
        timing: bool,
    },
}

fn main() -> AnyResult<()> {
    let cli = Cli::parse();

    match cli.command {
        Command::Render {
            score,
            sample_rate,
            out,
        } => {
            let mut score = Score::parse(&score)?;
            score.sample_rate = sample_rate;
            let path = out.unwrap_or_else(|| out_dir().join("score.wav"));
            fs::create_dir_all(path.parent().unwrap())?;
            write_wav(&path, &score.render(), sample_rate)?;
            println!("wrote {}", path.display());
            println!("play it with: lpm play {}", path.display());
        }
        Command::Detect {
            score,
            sample_rate,
            out_dir: out_dir_arg,
            play,
            timing,
        } => {
            let dir = out_dir_arg.unwrap_or_else(out_dir);
            fs::create_dir_all(&dir)?;

            let mut score = Score::parse(&score)?;
            score.sample_rate = sample_rate;
            let samples = score.render();
            let score_wav = dir.join("score.wav");
            write_wav(&score_wav, &samples, score.sample_rate)?;

            let mut processor = YinProcessor::new(YinConfig::new(sample_rate));
            let frames = run_processor(samples.chunks(BLOCK_SIZE), sample_rate, &mut processor);
            let events = events_from_frames(&frames);
            let comparison = compare_score(&score, &frames);

            let frames_json = dir.join("frames.json");
            fs::write(&frames_json, serde_json::to_string_pretty(&frames)?)?;
            let events_json = dir.join("events.json");
            fs::write(&events_json, serde_json::to_string_pretty(&events)?)?;

            let detected_wav = dir.join("detected.wav");
            write_wav(
                &detected_wav,
                &render_events(&events, score.sample_rate),
                score.sample_rate,
            )?;

            print_comparison(&comparison);
            println!("wrote {}", score_wav.display());
            println!("wrote {}", detected_wav.display());
            println!("wrote {}", frames_json.display());
            println!("wrote {}", events_json.display());

            if timing {
                let path = dir.join("compare.png");
                plot_comparison(
                    &path,
                    &comparison,
                    Some(&TimingInfo::new(sample_rate)),
                )?;
                println!("wrote {}", path.display());
            }

            if play {
                println!("playing score...");
                play_wav(&score_wav)?;
                println!("playing what YIN heard...");
                play_wav(&detected_wav)?;
            }
        }
        Command::Play { path } => {
            play_wav(&path)?;
        }
        Command::Compare {
            score,
            events,
            sample_rate,
            out,
            timing,
        } => {
            let score = Score::parse(&score)?;
            let events: Vec<NoteEvent> = serde_json::from_str(&fs::read_to_string(&events)?)?;
            let comparison = compare_events(&score.expected_events(), &events);
            print_comparison(&comparison);

            let path = out.unwrap_or_else(|| out_dir().join("compare.png"));
            fs::create_dir_all(path.parent().unwrap())?;
            let timing_info = timing.then(|| TimingInfo::new(sample_rate));
            plot_comparison(&path, &comparison, timing_info.as_ref())?;
            println!("wrote {}", path.display());
        }
    }

    Ok(())
}

fn out_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("out")
}

fn print_comparison(comparison: &ScoreComparison) {
    println!("expected: {:?}", comparison.expected);
    println!("actual:   {:?}", comparison.actual);
    if comparison.is_match() {
        println!("MATCH");
    } else {
        println!("MISMATCH ({}):", comparison.mismatches.len());
        for mismatch in &comparison.mismatches {
            println!("  - {mismatch}");
        }
    }
}

fn write_wav(path: &Path, samples: &[f32], sample_rate: u32) -> AnyResult<()> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec)?;
    for &sample in samples {
        writer.write_sample((sample.clamp(-1.0, 1.0) * 32767.0) as i16)?;
    }
    writer.finalize()?;
    Ok(())
}

fn play_wav(path: &Path) -> AnyResult<()> {
    let (_stream, handle) = rodio::OutputStream::try_default()?;
    let sink = rodio::Sink::try_new(&handle)?;
    let file = fs::File::open(path)?;
    sink.append(rodio::Decoder::new(BufReader::new(file))?);
    sink.sleep_until_end();
    Ok(())
}

fn format_ms(ms: f64) -> String {
    if ms >= 0.0 {
        format!("+{ms:.0} ms")
    } else {
        format!("{ms:.0} ms")
    }
}

fn plot_comparison(
    path: &Path,
    comparison: &ScoreComparison,
    timing: Option<&TimingInfo>,
) -> AnyResult<()> {
    let max_time = comparison
        .expected
        .iter()
        .chain(comparison.actual.iter())
        .map(|event| event.end)
        .fold(1.0, f64::max)
        + 0.2;
    let midis: Vec<i32> = comparison
        .expected
        .iter()
        .chain(comparison.actual.iter())
        .map(|event| event.tone.midi())
        .collect();
    let min_midi = midis.iter().copied().min().unwrap_or(60) - 1;
    let max_midi = midis.iter().copied().max().unwrap_or(72) + 1;
    let y_bottom = (min_midi - 1) as f64;

    // addutuibak timing for timing to not overlap with notes
    let y_top = (max_midi + 1) as f64 + if timing.is_some() { 2.5 } else { 0.0 };

    let root = BitMapBackend::new(path, (1100, 700)).into_drawing_area();
    root.fill(&WHITE)?;
    let mut chart = ChartBuilder::on(&root)
        .caption(
            "Expected (blue outline) vs detected (red fill)",
            ("sans-serif", 22),
        )
        .margin(30)
        .x_label_area_size(40)
        .y_label_area_size(50)
        .build_cartesian_2d(0.0..max_time, y_bottom..y_top)?;
    chart
        .configure_mesh()
        .x_desc("time (s)")
        .y_desc("MIDI note")
        .draw()?;


    if let Some(info) = timing {
        let tick_width = max_time * 0.0005;

        for (time, on_window) in block_ticks(max_time, info) {
            chart.draw_series(std::iter::once(Rectangle::new(
                [
                    (time - tick_width, y_bottom),
                    (time + tick_width, y_bottom + if on_window { 0.22 } else { 0.10 }),
                ],
                if on_window {
                    RGBColor(120, 120, 120).filled()
                } else {
                    RGBColor(205, 205, 205).filled()
                },
            )))?;
        }
    }

    for event in &comparison.actual {
        let midi = event.tone.midi() as f64;
        chart.draw_series(std::iter::once(Rectangle::new(
            [
                (event.start, midi - 0.35),
                (event.end.max(event.start + 0.01), midi + 0.35),
            ],
            RED.filled(),
        )))?;
    }
    for event in &comparison.expected {
        let midi = event.tone.midi() as f64;
        chart.draw_series(std::iter::once(Rectangle::new(
            [(event.start, midi - 0.35), (event.end, midi + 0.35)],
            BLUE.stroke_width(2),
        )))?;
    }


    if let Some(info) = timing {
        let line_width = max_time * 0.0006;
        let onset_color = RGBColor(70, 70, 160);
        let end_color = RGBColor(150, 70, 160);

        for (want, got) in comparison.matched() {
            let midi = got.tone.midi() as f64;

            // from time axis to note
            // TODO: improve this
            chart.draw_series(std::iter::once(Rectangle::new(
                [
                    (got.start - line_width, y_bottom),
                    (got.start + line_width, midi - 0.35),
                ],
                onset_color.filled(),
            )))?;
            chart.draw_series(std::iter::once(Circle::new(
                (got.start, midi - 0.35),
                3,
                onset_color.filled(),
            )))?;
            chart.draw_series(std::iter::once(Text::new(
                format!("onset {}", format_ms((got.start - want.start) * 1000.0)),
                (got.start + max_time * 0.008, y_bottom + 0.04),
                ("sans-serif", 11),
            )))?;

            // bracked above notes for expected to detected note ends
            let bracket_y = midi + 0.42;
            chart.draw_series(std::iter::once(Rectangle::new(
                [
                    (want.end.min(got.end), bracket_y - 0.02),
                    (got.end.max(want.end) + max_time * 0.001, bracket_y + 0.02),
                ],
                end_color.filled(),
            )))?;
            chart.draw_series(std::iter::once(Text::new(
                format!("end {}", format_ms((got.end - want.end) * 1000.0)),
                (
                    (want.end + got.end) / 2.0 - max_time * 0.03,
                    bracket_y + 0.12,
                ),
                ("sans-serif", 11),
            )))?;
        }

        let eval = EvalConfig::default();
        let summary = timing_summary(info, &eval);
        for (index, line) in summary.iter().enumerate() {
            chart.draw_series(std::iter::once(Text::new(
                line.clone(),
                (max_time * 0.02, y_top - 0.3 - index as f64 * 0.35),
                ("sans-serif", 12),
            )))?;
        }
    }

    root.present()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_align_with_block_ends_and_highlight_windows() {
        let info = TimingInfo::new(44_100);
        let ticks = block_ticks(info.block_secs() * 2.0, &info);

        assert_eq!(ticks.len(), 2);
        assert!((ticks[0].0 - info.block_secs()).abs() < 1e-12);
        assert!(!ticks[0].1);
        assert!((ticks[1].0 - info.block_secs() * 2.0).abs() < 1e-12);
        assert!(ticks[1].1);
    }

    #[test]
    fn timing_summary_uses_the_window_period_for_frames() {
        let info = TimingInfo::new(44_100);
        let text = timing_summary(&info, &EvalConfig::default()).join(" | ");

        assert!(text.contains("confirm: 2 frames (92.9 ms)"), "{text}");
        assert!(text.contains("close: 1 gaps + 1 frame (92.9 ms)"), "{text}");
        assert!(!text.contains("(46.4 ms)"), "{text}");
    }
}
