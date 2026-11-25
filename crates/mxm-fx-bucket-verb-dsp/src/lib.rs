//! A reverb made of two bucket brigades, as plain Rust: the room of `mxm-fx-bucket-verb`.
//!
//! Two of mxm-bucket-delay's lines (its `mxm-bucket-delay-dsp`, used as it is), clocked at a locked
//! ratio, each with its six taps, joined through an orthogonal 2×2 matrix and decayed by Jot's rule.
//! The plan is ops' `plans/plan-mxm-fx-bucket-verb.md`; the device is
//! `research:effects/bucket-brigade-delay.md`, the technique `research:effects/feedback-delay-network-reverb.md`.
//!
//! - **The feedback delay network**: Stautner & Puckette, *Designing Multi-Channel Reverberators*,
//!   Computer Music Journal 6(1), 1982 (a unitary matrix times gains below one is stable);
//!   Jot & Chaigne, *Digital Delay Networks for Designing Artificial Reverberators*, AES 90th
//!   Convention, 1991 (each line's gain set from its length so every mode decays at one rate).
//! - **The line**: Holters & Parker, DAFx-18, and Raffel & Smith, DAFx-10, as the delay implements
//!   them.
//! - **The ideas** (two lines at an irrational clock ratio, one inverted return, one Decay and one
//!   Size for both, the tone outside the loop) are from Moritz Klein's video *This analog circuit can
//!   sound like any room* (2026); none of its circuit is used.
//!
//! # The thesis, carried over from the delay
//!
//! Size is the clock. A bigger room is a slower sampler, so it is darker, noisier and grainier, as
//! the chips are; nothing here sets a delay time apart from a clock.

#![forbid(unsafe_code)]

pub mod matrix;
pub mod room;
pub mod tilt;

pub use matrix::{Sign, matrix};
pub use mxm_bucket_delay_dsp::Line;
pub use mxm_bucket_delay_dsp::bbd::{FilterMode, TAPS};
pub use room::{
    Activity, Controls, LineDelays, LineReading, PHI, Room, SNAP_K, Shape, delays_in_force,
};
