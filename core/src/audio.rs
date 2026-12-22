//! Decodes the audio track of an mp4/m4a/mp3/ogg/wav/mkv file into the
//! 16 kHz mono f32 samples that Whisper expects. Pure Rust (symphonia).

use crate::error::{Error, Result};
use std::io::Cursor;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

pub const TARGET_RATE: u32 = 16_000;
/// Cap on audio length. Recipes rarely need more and phones have limited patience.
pub const MAX_SECONDS: usize = 10 * 60;

pub fn decode_to_16k_mono(bytes: Vec<u8>) -> Result<Vec<f32>> {
    let mss = MediaSourceStream::new(Box::new(Cursor::new(bytes)), Default::default());
    let probed = symphonia::default::get_probe()
        .format(&Hint::new(), mss, &FormatOptions::default(), &MetadataOptions::default())
        .map_err(|e| Error::Audio(format!("unrecognised media format ({e})")))?;
    let mut format = probed.format;

    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL && t.codec_params.sample_rate.is_some())
        .ok_or_else(|| Error::Audio("this file has no audio track".into()))?;
    let track_id = track.id;
    let sample_rate = track.codec_params.sample_rate.unwrap();
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| Error::Audio(format!("unsupported audio codec ({e})")))?;

    let max_src_samples = MAX_SECONDS * sample_rate as usize;
    let mut mono: Vec<f32> = Vec::new();
    let mut sbuf: Option<SampleBuffer<f32>> = None;

    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(SymError::ResetRequired) => break,
            Err(e) => {
                if mono.is_empty() {
                    return Err(Error::Audio(e.to_string()));
                }
                break;
            }
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            Err(SymError::DecodeError(_)) => continue,
            Err(SymError::IoError(_)) => continue,
            Err(e) => return Err(Error::Audio(e.to_string())),
        };
        let spec = *decoded.spec();
        let channels = spec.channels.count().max(1);
        if sbuf.as_ref().map_or(true, |b| b.capacity() < decoded.capacity()) {
            sbuf = Some(SampleBuffer::<f32>::new(decoded.capacity() as u64, spec));
        }
        let buf = sbuf.as_mut().unwrap();
        buf.copy_interleaved_ref(decoded);
        for frame in buf.samples().chunks(channels) {
            mono.push(frame.iter().sum::<f32>() / channels as f32);
        }
        if mono.len() >= max_src_samples {
            break;
        }
    }

    if mono.len() < sample_rate as usize / 2 {
        return Err(Error::Audio("the audio is too short or silent".into()));
    }
    Ok(resample(&mono, sample_rate, TARGET_RATE))
}

/// Box-filter downsampler / linear upsampler. Plenty for speech recognition.
pub fn resample(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to {
        return input.to_vec();
    }
    let ratio = from as f64 / to as f64;
    let out_len = (input.len() as f64 / ratio).floor() as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let start = i as f64 * ratio;
        let end = start + ratio;
        if ratio > 1.0 {
            let (s, e) = (start.floor() as usize, (end.ceil() as usize).min(input.len()));
            let mut acc = 0.0f64;
            let mut wsum = 0.0f64;
            for (j, &x) in input[s..e].iter().enumerate() {
                let pos = (s + j) as f64;
                let w = (end.min(pos + 1.0) - start.max(pos)).max(0.0);
                acc += x as f64 * w;
                wsum += w;
            }
            out.push(if wsum > 0.0 { (acc / wsum) as f32 } else { 0.0 });
        } else {
            let idx = start.floor() as usize;
            let frac = (start - idx as f64) as f32;
            let a = input[idx];
            let b = *input.get(idx + 1).unwrap_or(&a);
            out.push(a + (b - a) * frac);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav_bytes(rate: u32, channels: u16, secs: f32) -> Vec<u8> {
        let n = (rate as f32 * secs) as usize;
        let mut data: Vec<u8> = Vec::new();
        for i in 0..n {
            let s = ((i as f32 / rate as f32 * 440.0 * std::f32::consts::TAU).sin() * 12000.0) as i16;
            for _ in 0..channels {
                data.extend_from_slice(&s.to_le_bytes());
            }
        }
        let mut w = Vec::new();
        w.extend_from_slice(b"RIFF");
        w.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
        w.extend_from_slice(b"WAVEfmt ");
        w.extend_from_slice(&16u32.to_le_bytes());
        w.extend_from_slice(&1u16.to_le_bytes());
        w.extend_from_slice(&channels.to_le_bytes());
        w.extend_from_slice(&rate.to_le_bytes());
        w.extend_from_slice(&(rate * channels as u32 * 2).to_le_bytes());
        w.extend_from_slice(&(channels * 2).to_le_bytes());
        w.extend_from_slice(&16u16.to_le_bytes());
        w.extend_from_slice(b"data");
        w.extend_from_slice(&(data.len() as u32).to_le_bytes());
        w.extend_from_slice(&data);
        w
    }

    #[test]
    fn decodes_and_resamples_stereo_44k() {
        let out = decode_to_16k_mono(wav_bytes(44_100, 2, 2.0)).unwrap();
        let expected = 32_000usize;
        assert!((out.len() as i64 - expected as i64).abs() < 50, "len {}", out.len());
        let peak = out.iter().cloned().fold(0.0f32, f32::max);
        assert!(peak > 0.2 && peak < 0.5, "peak {peak}");
    }

    #[test]
    fn passes_through_16k_mono() {
        let out = decode_to_16k_mono(wav_bytes(16_000, 1, 1.0)).unwrap();
        assert_eq!(out.len(), 16_000);
    }

    #[test]
    fn rejects_garbage() {
        assert!(decode_to_16k_mono(vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10]).is_err());
    }

    #[test]
    fn upsample_8k() {
        let input = vec![0.5f32; 8000];
        let out = resample(&input, 8000, 16000);
        assert_eq!(out.len(), 16000);
    }
}
