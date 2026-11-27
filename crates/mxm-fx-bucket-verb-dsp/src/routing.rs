//! What the room can modulate, and with what: the brief's §12 on the collection's shared routing.
//!
//! The machinery is [`mxm_modulation`]'s, as every instrument's is (mxm-kit's
//! `docs/plugin-conventions.md`, *Every instrument's modulation is the shared routing*): this module
//! is the room's own declaration, its **source list**, its **target list** and each target's
//! **full scale**, with [`Graph`], the frame and compacted routes a running room sums.
//!
//! # A route moves its target along the knob's whole travel
//!
//! An amount of one takes a target the whole of its travel, in its own curve ([`crate::travel`]),
//! held to it: a route is a hand on the knob, so a Size route bends the clock as a turned Size
//! does, and a Decay route reads in the Decay knob's own seconds. **Every pair is a generator's**
//! (the two LFOs copy no machine and are no performance source), so the standard offers each both
//! halves and its reach is the target's whole range, `FULL_SCALE`.
//!
//! **The targets are the twelve continuous controls off the Lines card** (the brief, §12, and §13's
//! Diffusion and Density): not the
//! switches (an LFO flipping one would be a structural fade at every edge), not the Lines card's
//! faders (the tap motion is theirs), not the LFOs' own controls.

use mxm_modulation::standard::{self, Law, Offer, Performance};
use mxm_modulation::{Compacted, SourceFrame};

/// The sources, in evaluation order: both LFOs, produced before any target reads them.
pub mod source {
    /// LFO 1, free-running.
    pub const LFO1: usize = 0;
    /// LFO 2, free-running.
    pub const LFO2: usize = 1;
}

/// How many sources the room declares.
pub const SOURCES: usize = 2;

/// Their names, in source order: what each route's row reads.
pub const SOURCE_NAMES: [&str; SOURCES] = ["LFO 1", "LFO 2"];

/// The targets: the twelve continuous controls off the Lines card, in the cards' order (the brief,
/// §12 and §13): the Room card's six, the Chip card's three, the Movement card's three. **An index
/// is the room's own**, never stored: a route's parameters are named by its target's id.
pub mod target {
    pub const SIZE: usize = 0;
    pub const RATIO: usize = 1;
    pub const COUPLE: usize = 2;
    pub const DECAY: usize = 3;
    /// The input diffusers' share (the brief, §13).
    pub const DIFFUSION: usize = 4;
    /// The loop allpasses' share (the brief, §13).
    pub const DENSITY: usize = 5;
    pub const BIAS: usize = 6;
    pub const DRIVE: usize = 7;
    pub const TONE: usize = 8;
    pub const WOBBLE: usize = 9;
    /// Wobble's Rate.
    pub const RATE: usize = 10;
    pub const MIX: usize = 11;
}

/// How many targets the room declares.
pub const TARGETS: usize = 12;

/// Their names, in target order: each one its parameter's, so a route reads *Size from LFO 1*.
pub const TARGET_NAMES: [&str; TARGETS] = [
    "Size",
    "Ratio",
    "Couple",
    "Decay",
    "Diffusion",
    "Density",
    "Bias",
    "Drive",
    "Tone",
    "Wobble",
    "Rate",
    "Mix",
];

/// Which of the standard's performance sources each source is: neither, both being the room's own
/// generators.
pub const PERFORMANCE: [Option<Performance>; SOURCES] = [None, None];

/// Every target sums its routes into a move along its travel.
pub const LAW: Law = Law::Sum;

/// Each route's full scale, a fraction of its target's travel at an amount of one: **the whole
/// travel**, for every pair (the brief, §12: −100…+100 % of the target's whole travel).
pub const FULL_SCALE: [[f32; SOURCES]; TARGETS] = [[1.0; SOURCES]; TARGETS];

/// How far the routes into one target may sum, a fraction of its travel: both at full. The travel
/// itself holds the result ([`crate::travel::Travel::moved`]).
const SUM_BOUND: f32 = SOURCES as f32;

/// Whether and how a pair is offered: `standard::offer` for a generator, both halves everywhere.
#[must_use]
pub const fn offer(_target: usize, source: usize) -> Offer {
    standard::offer(LAW, PERFORMANCE[source], false)
}

/// Which routes exist, and how much of each.
///
/// **Presence is what the room reads**: an absent route contributes nothing whatever its amount
/// holds, which is what makes removing a source one parameter write and re-adding it restore the
/// depth the player last set.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Routing {
    /// Per target, per source: whether that route exists.
    pub present: [[bool; SOURCES]; TARGETS],
    /// Per target, per source: how much, signed, −1…1 of the target's whole travel.
    pub amounts: [[f32; SOURCES]; TARGETS],
}

impl Routing {
    /// Nothing routed anywhere.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            present: [[false; SOURCES]; TARGETS],
            amounts: [[0.0; SOURCES]; TARGETS],
        }
    }

    /// Whether any route into `target` exists.
    #[must_use]
    pub fn routed(&self, target: usize) -> bool {
        self.present[target].iter().any(|&on| on)
    }

    /// **The furthest the routes can take `target` up or down its travel**, a fraction of it: the
    /// present amounts' magnitudes summed, every source at its peak. What the snap waits for on
    /// Decay (the brief, §12: the tail and the snap use the longest Decay the routes can reach).
    #[must_use]
    pub fn swing(&self, target: usize) -> f32 {
        self.present[target]
            .iter()
            .zip(&self.amounts[target])
            .filter(|(on, _)| **on)
            .map(|(_, a)| a.abs() * FULL_SCALE[target][0])
            .sum()
    }
}

/// The room's routing state: one frame, and one compacted list per target.
///
/// Compaction runs when the topology changes, never per control period, and a source nothing reads
/// is not published; with nothing routed the room runs the arithmetic it ran before routing existed.
#[derive(Debug, Clone)]
pub struct Graph {
    frame: SourceFrame<SOURCES>,
    live: [Compacted<SOURCES>; TARGETS],
    needed: [bool; SOURCES],
    any: bool,
}

impl Default for Graph {
    fn default() -> Self {
        Self::new()
    }
}

impl Graph {
    /// Nothing routed.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            frame: SourceFrame::new(),
            live: [const { Compacted::new() }; TARGETS],
            needed: [false; SOURCES],
            any: false,
        }
    }

    /// Rebuilds which routes are live from `routing`'s presences. **A source that becomes needed
    /// starts from silence** (`mxm-modulation`'s *A gated publication owes a clear*), so a route
    /// added reads a deterministic zero until its LFO is next published.
    pub fn set_topology(&mut self, routing: &Routing) {
        for (live, present) in self.live.iter_mut().zip(routing.present.iter()) {
            live.build(present);
        }
        self.any = self.live.iter().any(|l| !l.is_empty());
        let was_needed = self.needed;
        self.needed = [false; SOURCES];
        for present in routing.present.iter() {
            for (needed, &on) in self.needed.iter_mut().zip(present.iter()) {
                *needed |= on;
            }
        }
        for (source, (&needed, &before)) in self.needed.iter().zip(was_needed.iter()).enumerate() {
            if needed && !before {
                self.frame.clear(source);
            }
        }
    }

    /// Whether anything reads this source.
    #[inline]
    #[must_use]
    pub fn needs(&self, source: usize) -> bool {
        self.needed[source]
    }

    /// Whether anything is routed at all.
    #[inline]
    #[must_use]
    pub fn any_live(&self) -> bool {
        self.any
    }

    /// Whether any route into `target` is live.
    #[inline]
    #[must_use]
    pub fn routed(&self, target: usize) -> bool {
        !self.live[target].is_empty()
    }

    /// Opens a control period.
    #[inline]
    pub fn begin_sample(&mut self) {
        self.frame.begin_sample();
    }

    /// Publishes a source's value, if anything reads it.
    #[inline]
    pub fn write(&mut self, source: usize, value: f32) {
        if self.needed[source] {
            self.frame.write(source, value);
        }
    }

    /// `target`'s routes summed, a fraction of its travel, at `amounts`.
    #[inline]
    #[must_use]
    pub fn sum(&self, target: usize, amounts: &[[f32; SOURCES]; TARGETS]) -> f32 {
        mxm_modulation::sum_scaled(
            &self.frame,
            &self.live[target],
            &amounts[target],
            &FULL_SCALE[target],
            SUM_BOUND,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **An absent route contributes nothing whatever its amount holds**, a present one its amount
    /// times its source, and the swing is the present amounts' magnitudes.
    #[test]
    fn presence_is_what_the_graph_reads() {
        let mut routing = Routing::new();
        routing.amounts[target::DECAY] = [0.75, -0.5];
        let mut graph = Graph::new();
        graph.set_topology(&routing);
        assert!(!graph.any_live());
        assert_eq!(routing.swing(target::DECAY), 0.0);

        routing.present[target::DECAY][source::LFO2] = true;
        graph.set_topology(&routing);
        graph.begin_sample();
        graph.write(source::LFO1, 1.0);
        graph.write(source::LFO2, 0.5);
        assert!(graph.routed(target::DECAY) && !graph.routed(target::SIZE));
        assert_eq!(graph.sum(target::DECAY, &routing.amounts), -0.25);
        assert_eq!(routing.swing(target::DECAY), 0.5);
        routing.present[target::DECAY][source::LFO1] = true;
        assert_eq!(routing.swing(target::DECAY), 1.25);
    }

    /// Every pair is offered on both halves: two generators, summed.
    #[test]
    fn every_pair_is_offered_both_ways() {
        for t in 0..TARGETS {
            for s in 0..SOURCES {
                assert_eq!(offer(t, s), Offer::Both);
            }
        }
    }
}
