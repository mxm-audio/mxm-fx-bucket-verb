//! The room's routing as the collection's modulation standard checks it
//! (`mxm_modulation::conformance`), mxm-mono-01's pattern.
//!
//! Behind the `conformance` feature, which only `[dev-dependencies]` enable (this crate's own tests,
//! and the plugin's, whose route parameters `mxm_plugin_test::routing_checks::amounts` holds to
//! [`Declared`]), so no shipped graph carries it. [`Declared`] answers every question through
//! [`crate::routing`]'s own tables and a real [`Graph`], never a copy of them.
//!
//! Both sources are the room's own generators, so the standard's performance checks (a route at its
//! source's rest, the standard reach, the publishers, release silence) have nothing to hold here:
//! what is proved is that every pair is offered as the standard offers a generator's, and that its
//! parameter travels and reads as that offer says.

use mxm_modulation::conformance::{Declaration, Kind};
use mxm_modulation::standard::{Offer, Performance};

use crate::routing::{self, Graph, Routing, SOURCE_NAMES, SOURCES, TARGET_NAMES, TARGETS};

/// The room's routing declaration.
#[derive(Debug, Clone, Copy, Default)]
pub struct Declared;

impl Declaration for Declared {
    fn sources(&self) -> usize {
        SOURCES
    }

    fn targets(&self) -> usize {
        TARGETS
    }

    fn performance(&self, source: usize) -> Option<Performance> {
        routing::PERFORMANCE[source]
    }

    /// Every target is a control moved in its own range: a fraction of its knob's travel.
    fn kind(&self, _target: usize) -> Kind {
        Kind::Control
    }

    fn machine(&self, _target: usize, _source: usize) -> bool {
        false
    }

    fn offered(&self, target: usize, source: usize) -> Offer {
        routing::offer(target, source)
    }

    /// No Key source: the unit is unused.
    fn key_unit(&self) -> f32 {
        1.0
    }

    /// One route alone through a room's own [`Graph`], its source publishing `raw`: the move along
    /// the target's travel, a fraction of it.
    fn deliver(&self, target: usize, source: usize, amount: f32, raw: f32) -> f32 {
        let mut routing = Routing::new();
        routing.present[target][source] = true;
        routing.amounts[target][source] = amount;
        let mut graph = Graph::new();
        graph.set_topology(&routing);
        graph.begin_sample();
        graph.write(source, raw);
        graph.sum(target, &routing.amounts)
    }

    fn name(&self, target: usize, source: usize) -> String {
        format!("{} from {}", TARGET_NAMES[target], SOURCE_NAMES[source])
    }
}

#[cfg(test)]
mod tests {
    use mxm_modulation::conformance;

    use super::*;

    /// **Every pair means what the standard says**: offered as `standard::offer` offers a
    /// generator's pair, both halves.
    #[test]
    fn every_pair_means_what_the_standard_says() {
        if let Err(failures) = conformance::check_declaration(&Declared) {
            panic!("{} failure(s):\n{}", failures.len(), failures.join("\n"));
        }
    }

    /// **A route delivers its amount of the whole travel**, at both ends of its amount and either
    /// sign of its source, and nothing at a source of zero.
    #[test]
    fn a_route_delivers_its_amount_of_the_travel() {
        for t in 0..TARGETS {
            for s in 0..SOURCES {
                for amount in [-1.0, -0.25, 0.5, 1.0] {
                    assert_eq!(Declared.deliver(t, s, amount, 1.0), amount);
                    assert_eq!(Declared.deliver(t, s, amount, -1.0), -amount);
                    assert_eq!(Declared.deliver(t, s, amount, 0.0), 0.0);
                }
            }
        }
    }
}
