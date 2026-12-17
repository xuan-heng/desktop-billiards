use std::f32::consts::TAU;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

#[derive(Debug, Clone, Copy)]
pub enum SoundEffect {
    CueStrike,
    BallClack,
    RailBounce,
    PocketScore,
    ScratchFoul,
}

pub struct SoundEngine {
    muted: bool,
    player_cmd: Option<&'static str>,
    sfx_dir: PathBuf,
    last_clack: Instant,
    last_rail: Instant,
}

impl SoundEngine {
    pub fn new() -> Self {
        let sfx_dir = std::env::temp_dir().join("desktop-billiards-sfx-v1");
        let _ = fs::create_dir_all(&sfx_dir);

        let player_cmd = detect_player();
        if player_cmd.is_some() {
            let _ = ensure_wav_files(&sfx_dir);
        }

        let now = Instant::now();
        Self {
            muted: false,
            player_cmd,
            sfx_dir,
            last_clack: now,
            last_rail: now,
        }
    }

    pub fn is_muted(&self) -> bool {
        self.muted
    }

    pub fn toggle_mute(&mut self) -> bool {
        self.muted = !self.muted;
        self.muted
    }

    pub fn play(&mut self, sfx: SoundEffect) {
        if self.muted {
            return;
        }
        let Some(cmd) = self.player_cmd else {
            return;
        };

        let now = Instant::now();
        match sfx {
            SoundEffect::BallClack => {
                if now.duration_since(self.last_clack).as_millis() < 35 {
                    return;
                }
                self.last_clack = now;
            }
            SoundEffect::RailBounce => {
                if now.duration_since(self.last_rail).as_millis() < 45 {
                    return;
                }
                self.last_rail = now;
            }
            _ => {}
        }

        let file = self.sfx_dir.join(sfx_filename(sfx));
        if !file.is_file() {
            return;
        }

        spawn_playback(cmd, &file);
    }
}

fn sfx_filename(sfx: SoundEffect) -> &'static str {
    match sfx {
        SoundEffect::CueStrike => "cue.wav",
        SoundEffect::BallClack => "clack.wav",
        SoundEffect::RailBounce => "rail.wav",
        SoundEffect::PocketScore => "pocket.wav",
        SoundEffect::ScratchFoul => "scratch.wav",
    }
}

fn detect_player() -> Option<&'static str> {
    #[cfg(target_os = "linux")]
    {
        for bin in ["paplay", "pw-play", "aplay"] {
            if Command::new("which")
                .arg(bin)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
            {
                return Some(bin);
            }
        }
        None
    }

    #[cfg(target_os = "macos")]
    {
        Some("afplay")
    }

    #[cfg(target_os = "windows")]
    {
        Some("powershell")
    }
}

fn spawn_playback(cmd: &'static str, file: &Path) {
    #[cfg(target_os = "windows")]
    {
        let script = format!(
            "(New-Object Media.SoundPlayer '{}').PlaySync()",
            file.display()
        );
        let _ = Command::new(cmd)
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = Command::new(cmd)
            .arg(file)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
}

fn ensure_wav_files(dir: &Path) -> std::io::Result<()> {
    let sr = 22050u32;

    // 1. Crisp wooden cue strike
    write_wav_if_missing(
        &dir.join("cue.wav"),
        sr,
        &synth_sweep(sr, 0.075, 290.0, 82.0, 0.55),
    )?;
    // 2. Phenolic ball-to-ball clack
    write_wav_if_missing(
        &dir.join("clack.wav"),
        sr,
        &synth_sweep(sr, 0.038, 1820.0, 560.0, 0.48),
    )?;
    // 3. Soft rubber rail bounce
    write_wav_if_missing(
        &dir.join("rail.wav"),
        sr,
        &synth_sweep(sr, 0.07, 135.0, 52.0, 0.42),
    )?;
    // 4. Pleasant pocket chime arpeggio
    write_wav_if_missing(
        &dir.join("pocket.wav"),
        sr,
        &synth_chime(sr, &[523.25, 659.25, 783.99], 0.06, 0.35),
    )?;
    // 5. Low scratch foul tone
    write_wav_if_missing(
        &dir.join("scratch.wav"),
        sr,
        &synth_chime(sr, &[260.0, 185.0], 0.09, 0.30),
    )?;

    Ok(())
}

fn synth_sweep(sr: u32, dur: f32, f_start: f32, f_end: f32, amp: f32) -> Vec<i16> {
    let n = (sr as f32 * dur) as usize;
    let mut out = Vec::with_capacity(n);
    let mut phase = 0.0f32;
    for i in 0..n {
        let t = i as f32 / n.max(1) as f32;
        let freq = f_start * (f_end / f_start).powf(t);
        phase += TAU * freq / sr as f32;
        let env = (1.0 - t).powf(2.4);
        let sample = (phase.sin() * env * amp).clamp(-1.0, 1.0);
        out.push((sample * i16::MAX as f32) as i16);
    }
    out
}

fn synth_chime(sr: u32, freqs: &[f32], step_dur: f32, amp: f32) -> Vec<i16> {
    let total_dur = step_dur * freqs.len() as f32 + 0.14;
    let n = (sr as f32 * total_dur) as usize;
    let mut out = vec![0.0f32; n];
    for (idx, &freq) in freqs.iter().enumerate() {
        let start = (idx as f32 * step_dur * sr as f32) as usize;
        let note_len = (0.16 * sr as f32) as usize;
        for j in 0..note_len {
            let pos = start + j;
            if pos >= n {
                break;
            }
            let t = j as f32 / note_len as f32;
            let env = (1.0 - t).powf(1.8) * (t * 25.0).min(1.0);
            let s = (TAU * freq * (j as f32 / sr as f32)).sin() * env * amp;
            out[pos] += s;
        }
    }
    out.into_iter()
        .map(|s| (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16)
        .collect()
}

fn write_wav_if_missing(path: &Path, sample_rate: u32, samples: &[i16]) -> std::io::Result<()> {
    if path.is_file() {
        return Ok(());
    }
    let data_bytes = (samples.len() * 2) as u32;
    let mut buf = Vec::with_capacity(44 + data_bytes as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
    buf.extend_from_slice(&1u16.to_le_bytes()); // Mono
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    buf.extend_from_slice(&2u16.to_le_bytes());
    buf.extend_from_slice(&16u16.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        buf.extend_from_slice(&s.to_le_bytes());
    }
    fs::write(path, buf)
}
