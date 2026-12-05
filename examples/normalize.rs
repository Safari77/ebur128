/*
wget https://github.com/thewh1teagle/vibe/raw/main/samples/multi.wav
cargo run --example normalize multi.wav normalized.wav
*/
use ebur128::{EbuR128, Mode};
use hound::{WavReader, WavSpec, WavWriter};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let input_path = std::env::args()
        .nth(1)
        .ok_or("Please specify input wav path")?;
    let output_path = std::env::args()
        .nth(2)
        .ok_or("Please specify output wav path")?;
    let target_loudness = -23.0; // EBU R128 standard target loudness

    let mut reader = WavReader::open(&input_path)?;

    let spec = reader.spec();
    let channels = usize::from(spec.channels);
    let rate = spec.sample_rate;
    let mut ebur128 = EbuR128::new(u32::from(spec.channels), rate, Mode::all())?;

    let samples: Vec<f32> = reader
        .samples::<i16>()
        .map(|s| s.map(|sample| f32::from(sample) / f32::from(i16::MAX)))
        .collect::<Result<_, _>>()?;
    let chunk_size = rate; // 1s

    // Compute loudness
    for chunk in samples.chunks(chunk_size as usize * channels) {
        ebur128.add_frames_f32(chunk)?;
        let _ = ebur128.loudness_global()?;
    }

    let global_loudness = ebur128.loudness_global()?;

    // Convert dB difference to linear gain
    #[expect(
        clippy::cast_possible_truncation,
        reason = "f32 precision is sufficient for audio gain scaling"
    )]
    let gain = 10f32.powf(((target_loudness - global_loudness) / 20.0) as f32);

    let mut writer = WavWriter::create(
        output_path,
        WavSpec {
            channels: spec.channels,
            sample_rate: spec.sample_rate,
            bits_per_sample: spec.bits_per_sample,
            sample_format: spec.sample_format,
        },
    )?;

    for sample in samples {
        let normalized_sample = (sample * gain).clamp(-1.0, 1.0);
        #[expect(
            clippy::cast_possible_truncation,
            reason = "normalized_sample is clamped to [-1.0, 1.0] before scaling to i16 range"
        )]
        let pcm = (normalized_sample * f32::from(i16::MAX)) as i16;
        writer.write_sample(pcm)?;
    }

    Ok(())
}
