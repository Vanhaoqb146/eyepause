use eyepause_core::SoundPreset;
use std::f32::consts::TAU;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

const SAMPLE_RATE: u32 = 44_100;

/// Keeps the active WAV buffer alive for the entire duration of asynchronous PlaySoundW playback.
#[derive(Default)]
pub struct AudioPlayer {
    current_wav: Option<Vec<u8>>,
}

impl AudioPlayer {
    pub fn play(&mut self, preset: SoundPreset, volume_pct: u8) {
        if volume_pct == 0 {
            self.stop();
            return;
        }
        // Stop any running async sound before dropping the previous buffer.
        self.stop();
        let wav = synthesize_wav(preset, (volume_pct.min(100) as f32) / 100.0);
        let ptr = wav.as_ptr() as *const u16;
        self.current_wav = Some(wav);
        unsafe {
            PlaySoundW(ptr, null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
        }
    }

    pub fn stop(&mut self) {
        unsafe {
            PlaySoundW(null(), null_mut(), 0);
        }
        self.current_wav = None;
    }
}

impl Drop for AudioPlayer {
    fn drop(&mut self) {
        unsafe {
            PlaySoundW(null(), null_mut(), 0);
        }
    }
}

fn synthesize_wav(preset: SoundPreset, volume: f32) -> Vec<u8> {
    let duration_s = match preset {
        SoundPreset::SoftChime => 0.85,
        SoundPreset::Woodblock => 0.30,
        SoundPreset::CalmBowl => 1.25,
    };
    let num_samples = (SAMPLE_RATE as f32 * duration_s) as usize;
    let mut pcm = Vec::with_capacity(num_samples);

    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let sample = match preset {
            SoundPreset::SoftChime => {
                // Warm E5 + B5 harmonic bell with gentle attack and silky decay
                let env = smooth_env(t, 0.012, 3.6);
                let s1 = (TAU * 659.25 * t).sin() * 0.60;
                let s2 = (TAU * 987.77 * t).sin() * 0.25 * (-t * 2.5).exp();
                let s3 = (TAU * 1318.51 * t).sin() * 0.12 * (-t * 5.0).exp();
                (s1 + s2 + s3) * env
            }
            SoundPreset::Woodblock => {
                // Soft resonant marimba/wood tap
                let env = smooth_env(t, 0.004, 15.0);
                let s1 = (TAU * 523.25 * t).sin() * 0.72;
                let s2 = (TAU * 1046.5 * t).sin() * 0.22 * (-t * 28.0).exp();
                (s1 + s2) * env
            }
            SoundPreset::CalmBowl => {
                // Gentle C5 + G5 singing bowl shimmer
                let env = smooth_env(t, 0.04, 2.2);
                let vibrato = 1.0 + 0.002 * (TAU * 3.8 * t).sin();
                let s1 = (TAU * 523.25 * vibrato * t).sin() * 0.55;
                let s2 = (TAU * 783.99 * t).sin() * 0.28 * (-t * 1.6).exp();
                let s3 = (TAU * 1567.98 * t).sin() * 0.08 * (-t * 3.8).exp();
                (s1 + s2 + s3) * env
            }
        };

        let scaled = (sample * volume * 0.52).clamp(-1.0, 1.0);
        pcm.push((scaled * i16::MAX as f32) as i16);
    }

    encode_wav_mono_16(&pcm)
}

fn smooth_env(t: f32, attack_s: f32, decay_rate: f32) -> f32 {
    let attack = if t < attack_s {
        (t / attack_s).powi(1)
    } else {
        1.0
    };
    attack * (-(t - attack_s).max(0.0) * decay_rate).exp()
}

fn encode_wav_mono_16(samples: &[i16]) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 36 + data_bytes;
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM format
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes()); // byte rate
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}
