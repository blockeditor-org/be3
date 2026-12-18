use super::*;

#[test]
fn a_wav_decodes_to_its_frames_in_tenths_of_a_second() {
    let track = Track {
        media_type: "audio/wav".to_owned(),
        bytes: wav(2000).into(),
    };
    let mut decoding = Decoding::open(&track).expect("a WAV opens");
    assert_eq!(
        decoding.format,
        Format {
            rate: 8000,
            channels: 2
        }
    );
    assert_eq!(
        decoding.duration,
        Some(250_000),
        "2000 frames at 8 kHz last a quarter second"
    );

    let mut samples = Vec::new();
    while let Some(batch) = decoding.next_batch().expect("it decodes") {
        assert!(
            batch.len() <= 800 * 2 + 4096,
            "a batch is about a tenth of a second"
        );
        samples.extend(batch);
    }
    assert_eq!(
        samples.len(),
        2000 * 2,
        "every frame is decoded, interleaved"
    );
    let step = 1.0 / 32768.0;
    assert!(
        (samples[2] - step).abs() < 1e-6,
        "frame 1's left is 1 in 32768"
    );
    assert!(
        (samples[3] + step).abs() < 1e-6,
        "and its right the negative"
    );
}
