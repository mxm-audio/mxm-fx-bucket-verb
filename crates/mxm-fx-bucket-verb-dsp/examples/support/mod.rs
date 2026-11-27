//! What P1's examples share: the stimuli, synthesised here so nothing third-party is involved; WAV
//! writing; rendering through a room; windowed levels.

#![allow(dead_code)]

use mxm_fx_bucket_verb_dsp::{Controls, Room, Shape};
use std::f64::consts::PI;
use std::fs;
use std::path::Path;

pub const FS: u32 = 48_000;
/// Every stimulus's peak, under the chips' full scale.
pub const PEAK: f32 = 0.4;

pub fn samples(seconds: f64) -> usize {
    (seconds * FS as f64) as usize
}

pub struct Rng(pub u32);

impl Rng {
    pub fn next(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x as f64 / u32::MAX as f64 * 2.0 - 1.0) as f32
    }
}

/// An RBJ biquad.
pub struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    x: [f64; 2],
    y: [f64; 2],
}

impl Biquad {
    pub fn bandpass(f: f64, q: f64) -> Self {
        let w = 2.0 * PI * f / FS as f64;
        let alpha = w.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self::from(
            [alpha / a0, 0.0, -alpha / a0],
            [-2.0 * w.cos() / a0, (1.0 - alpha) / a0],
        )
    }
    pub fn highpass(f: f64, q: f64) -> Self {
        let w = 2.0 * PI * f / FS as f64;
        let (cw, alpha) = (w.cos(), w.sin() / (2.0 * q));
        let a0 = 1.0 + alpha;
        Self::from(
            [
                (1.0 + cw) / 2.0 / a0,
                -(1.0 + cw) / a0,
                (1.0 + cw) / 2.0 / a0,
            ],
            [-2.0 * cw / a0, (1.0 - alpha) / a0],
        )
    }
    fn from(b: [f64; 3], a: [f64; 2]) -> Self {
        Self {
            b,
            a,
            x: [0.0; 2],
            y: [0.0; 2],
        }
    }
    pub fn process(&mut self, x: f32) -> f32 {
        let x = x as f64;
        let y = self.b[0] * x + self.b[1] * self.x[0] + self.b[2] * self.x[1]
            - self.a[0] * self.y[0]
            - self.a[1] * self.y[1];
        self.x = [x, self.x[0]];
        self.y = [y, self.y[0]];
        y as f32
    }
}

pub fn normalise(mut x: Vec<f32>, peak: f32) -> Vec<f32> {
    let p = x.iter().fold(0f32, |m, v| m.max(v.abs()));
    if p > 0.0 {
        x.iter_mut().for_each(|v| *v *= peak / p);
    }
    x
}

pub fn clap() -> Vec<f32> {
    let mut rng = Rng(0x2545_f491);
    let mut bp = Biquad::bandpass(1100.0, 1.2);
    let starts = [0.0, 0.010, 0.021, 0.034];
    let x = (0..samples(0.35))
        .map(|i| {
            let t = i as f64 / FS as f64;
            let mut env = 0.0;
            for (k, &s0) in starts.iter().enumerate() {
                if t >= s0 {
                    env += (-(t - s0) / if k < 3 { 0.0035 } else { 0.075 }).exp();
                }
            }
            bp.process(rng.next()) * env as f32
        })
        .collect();
    normalise(x, PEAK)
}

pub fn snare() -> Vec<f32> {
    let mut rng = Rng(0x1357_9bdf);
    let mut hp = Biquad::highpass(1800.0, 0.7);
    let mut phase = 0.0f64;
    let x = (0..samples(0.4))
        .map(|i| {
            let t = i as f64 / FS as f64;
            phase += 2.0 * PI * (175.0 + 60.0 * (-t / 0.02).exp()) / FS as f64;
            let body = (phase.sin() + 0.5 * (1.6 * phase).sin()) * (-t / 0.09).exp();
            let wires = hp.process(rng.next()) as f64 * 0.9 * (-t / 0.14).exp();
            (body + wires) as f32
        })
        .collect();
    normalise(x, PEAK)
}

fn kick() -> Vec<f32> {
    let mut phase = 0.0f64;
    let x = (0..samples(0.5))
        .map(|i| {
            let t = i as f64 / FS as f64;
            phase += 2.0 * PI * (48.0 + 90.0 * (-t / 0.035).exp()) / FS as f64;
            (phase.sin() * (-t / 0.32).exp()) as f32
        })
        .collect();
    normalise(x, 1.0)
}

fn hat(seed: u32, decay: f64) -> Vec<f32> {
    let mut rng = Rng(seed);
    let mut hp = Biquad::highpass(7000.0, 0.7);
    let x = (0..samples(0.25))
        .map(|i| hp.process(rng.next()) * (-(i as f64 / FS as f64) / decay).exp() as f32)
        .collect();
    normalise(x, 1.0)
}

fn add(into: &mut [f32], at: usize, what: &[f32], gain: f32) {
    for (k, v) in what.iter().enumerate() {
        if let Some(d) = into.get_mut(at + k) {
            *d += gain * v;
        }
    }
}

/// Two bars at 120 BPM: kick, snare on 2 and 4, eighth hats.
pub fn drums() -> Vec<f32> {
    let step = samples(0.125);
    let mut out = vec![0f32; step * 32 + samples(0.5)];
    let (k, s) = (kick(), normalise(snare(), 1.0));
    for bar in 0..2 {
        let o = bar * 16;
        for st in [0, 8, 11] {
            add(&mut out, (o + st) * step, &k, 1.0);
        }
        for st in [4, 12] {
            add(&mut out, (o + st) * step, &s, 0.8);
        }
        for st in (0..16).step_by(2) {
            let h = hat(
                0x0bad_cafe ^ (o + st) as u32,
                if st == 14 { 0.12 } else { 0.028 },
            );
            add(
                &mut out,
                (o + st) * step,
                &h,
                if st % 4 == 0 { 0.3 } else { 0.2 },
            );
        }
    }
    normalise(out, PEAK)
}

/// A held Cmaj9 of band-limited saws, darkened above 2.5 kHz.
pub fn chord() -> Vec<f32> {
    let notes = [48.0, 52.0, 55.0, 59.0, 62.0];
    let detune = [-3.0, 2.0, -1.0, 3.0, 0.0];
    let mut out = vec![0f32; samples(2.4)];
    for (m, d) in notes.iter().zip(detune) {
        let f0 = 440.0 * 2f64.powf((m - 69.0 + d / 100.0) / 12.0);
        for k in 1..=((0.45 * FS as f64) / f0) as usize {
            let fk = f0 * k as f64;
            let amp = 1.0 / k as f64 / (1.0 + (fk / 2500.0).powi(2));
            if amp < 1e-4 {
                break;
            }
            let w = 2.0 * PI * fk / FS as f64;
            for (i, v) in out.iter_mut().enumerate() {
                *v += (amp * (w * i as f64).sin()) as f32;
            }
        }
    }
    for (i, v) in out.iter_mut().enumerate() {
        let t = i as f64 / FS as f64;
        *v *= ((t / 0.02).min(1.0)
            * if t < 1.6 {
                1.0
            } else {
                (-(t - 1.6) / 0.25).exp()
            }) as f32;
    }
    normalise(out, PEAK)
}

pub fn stimuli() -> Vec<(&'static str, &'static str, Vec<f32>)> {
    vec![
        ("clap", "Clap", clap()),
        ("snare", "Snare", snare()),
        ("drums", "Drum loop", drums()),
        ("chord", "Held chord", chord()),
    ]
}

pub fn write_wav(path: &Path, channels: &[&[f32]]) {
    let frames = channels[0].len();
    let nc = channels.len() as u16;
    let mut data = Vec::with_capacity(frames * channels.len() * 4);
    for i in 0..frames {
        for c in channels {
            data.extend_from_slice(&c[i].to_le_bytes());
        }
    }
    let mut h = Vec::with_capacity(44 + data.len());
    h.extend_from_slice(b"RIFF");
    h.extend_from_slice(&((36 + data.len()) as u32).to_le_bytes());
    h.extend_from_slice(b"WAVEfmt ");
    h.extend_from_slice(&16u32.to_le_bytes());
    h.extend_from_slice(&3u16.to_le_bytes());
    h.extend_from_slice(&nc.to_le_bytes());
    h.extend_from_slice(&FS.to_le_bytes());
    h.extend_from_slice(&(FS * 4 * nc as u32).to_le_bytes());
    h.extend_from_slice(&(4 * nc).to_le_bytes());
    h.extend_from_slice(&32u16.to_le_bytes());
    h.extend_from_slice(b"data");
    h.extend_from_slice(&(data.len() as u32).to_le_bytes());
    h.extend_from_slice(&data);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, h).unwrap();
}

/// A fresh room; `silent`: the chips' noise off, the lines' and the diffusers' (the delay's
/// `test-hooks`).
pub fn room(shape: Shape, c: &Controls, silent: bool) -> Room {
    let mut r = Room::new(FS as f32, shape, c);
    if silent {
        for l in r.lines_mut() {
            l.silence_noise();
        }
        for ap in r.diffusers_mut() {
            ap.chip_mut().silence_noise();
        }
    }
    r
}

/// Render `input` (mono layout) and `extra` samples of silence; `automate` may change the controls
/// at each sample before it is processed.
pub fn render(
    room: &mut Room,
    input: &[f32],
    extra: usize,
    mut automate: impl FnMut(usize, &mut Room),
) -> (Vec<f32>, Vec<f32>) {
    let n = input.len() + extra;
    let (mut l, mut r) = (Vec::with_capacity(n), Vec::with_capacity(n));
    for i in 0..n {
        automate(i, room);
        let x = input.get(i).copied().unwrap_or(0.0);
        let (a, b) = room.process(x, x, true);
        l.push(a);
        r.push(b);
    }
    (l, r)
}

/// The two channels' power summed, as windowed RMS in dB, one value per `hop`, each over `win`
/// samples ending there.
pub fn envelope_db(l: &[f32], r: &[f32], win: usize, hop: usize) -> Vec<f64> {
    let p: Vec<f64> = l
        .iter()
        .zip(r)
        .map(|(a, b)| (*a as f64).powi(2) + (*b as f64).powi(2))
        .collect();
    let mut acc = vec![0.0f64; p.len() + 1];
    for i in 0..p.len() {
        acc[i + 1] = acc[i] + p[i];
    }
    (0..p.len() / hop)
        .map(|k| {
            let end = (k + 1) * hop;
            let start = end.saturating_sub(win);
            let mean = (acc[end] - acc[start]) / (end - start).max(1) as f64;
            10.0 * (mean + 1e-30).log10()
        })
        .collect()
}
