use num_complex::Complex32;
use std::f32::consts::PI;
use std::num::NonZeroUsize;

use voice::filter::{Deemphasis, Resampler, Rotator};
use voice::flow_graph::ReceiveBuilder;
use voice::modulation::fsk::FSKDemodulator;

// Pre-demodulation: downsample complex signal from 8 MHz to 640 kHz (32/400).
const INTERP: NonZeroUsize = NonZeroUsize::new(32).unwrap();
const DECIM: NonZeroUsize = NonZeroUsize::new(400).unwrap();

// Post-demodulation: downsample real audio from 640 kHz to 32 kHz (1/20).
const AUDIO_INTERP: NonZeroUsize = NonZeroUsize::new(1).unwrap();
const AUDIO_DECIM: NonZeroUsize = NonZeroUsize::new(20).unwrap();

const INPUT_RATE: f32 = 8_000_000.0;
const CHANNEL_RATE: f32 = 640_000.0; // INPUT_RATE * INTERP / DECIM
const MAX_DEVIATION: f32 = 75_000.0; // standard FM broadcast max deviation

fn main() {
    let rotator = Rotator::new(1_100_000.0, INPUT_RATE);

    // Channel filter prototype for the polyphase resampler.
    //
    // The polyphase bank conceptually operates at the interpolated rate
    // (INTERP * INPUT_RATE = 256 MHz), so the cutoff must be expressed at
    // that rate: 75 kHz / 256 MHz ≈ 0.000293 normalised.
    //
    // 512 taps = 16 taps per branch × 32 branches.
    let channel_taps = voice::filter::taps::low_pass(
        512,
        MAX_DEVIATION,
        INPUT_RATE * 32.0, // interpolated rate: 256 MHz
    );
    // Resampler<f32, Complex32> is a complex filter: it belongs before the
    // demodulator so that the channel is isolated before FM discrimination.
    let channel_resampler = Resampler::<f32, Complex32>::new(INTERP, DECIM, &channel_taps);

    // Normalise discriminator output so that ±max_deviation maps to ±1.0.
    // atan2 returns radians; a phase step of 2π·f/fs at the channel rate
    // gives 1.0 when f = max_deviation with gain = channel_rate / (2π·f_dev).
    let fm_gain = CHANNEL_RATE / (2.0 * PI * MAX_DEVIATION);
    let demod = FSKDemodulator::new(fm_gain);

    // Audio LPF: low-pass at 15 kHz then decimate 640 kHz → 32 kHz.
    let audio_taps = voice::filter::taps::low_pass(160, 15_000.0, CHANNEL_RATE);
    let audio_resampler = Resampler::<f32, f32>::new(AUDIO_INTERP, AUDIO_DECIM, &audio_taps);

    // De-emphasis: inverse of the transmitter's pre-emphasis (75 µs, North America).
    // Rolls off at ~2.1 kHz to cancel the pre-emphasis boost and suppress hiss.
    // Use 50e-6 instead of 75e-6 for European broadcasts.
    let deemphasis = Deemphasis::new(75e-6, 32_000.0);

    let mut flow = ReceiveBuilder::new()
        .add_complex_filter(rotator)
        .add_complex_filter(channel_resampler) // channel-filter + decimate before demod
        .set_demodulator(demod)
        .add_real_filter(audio_resampler) // audio LPF + decimate to 32 kHz
        .add_real_filter(deemphasis) // undo transmitter pre-emphasis
        .build();

    let data = std::fs::read("/home/jaj/Documents/repos/voice/fm_c96M_s8M.iq").unwrap();
    let complex =
        unsafe { std::slice::from_raw_parts(data.as_ptr() as *const Complex32, data.len() / 8) };
    let fm_demod = flow.process(complex);

    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 32_000,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };

    let mut writer = hound::WavWriter::create("fm_demod.wav", spec).unwrap();
    for samp in fm_demod {
        writer.write_sample(*samp).unwrap();
    }

    writer.finalize().unwrap();
}
