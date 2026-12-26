use super::*;

mod a_wav_decodes_to_its_frames_in_tenths_of_a_second;

/// A WAV of `frames` frames of 16-bit stereo at 8 kHz, each frame's left sample its index and
/// its right the negative.
pub(crate) fn wav(frames: u32) -> Vec<u8> {
    let data = frames * 4;
    let mut wav = Vec::new();
    wav.extend(b"RIFF");
    wav.extend((36 + data).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(2u16.to_le_bytes());
    wav.extend(8000u32.to_le_bytes());
    wav.extend(32000u32.to_le_bytes());
    wav.extend(4u16.to_le_bytes());
    wav.extend(16u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend(data.to_le_bytes());
    for frame in 0..frames {
        let sample = frame as i16;
        wav.extend(sample.to_le_bytes());
        wav.extend((-sample).to_le_bytes());
    }
    wav
}
