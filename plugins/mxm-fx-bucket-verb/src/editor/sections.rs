//! The four cards, and the sentence each control's tooltip carries.
//!
//! [`all_parameters`] binds `MxmFxBucketVerbParams::all_parameters`, the one list presets walk, so a
//! parameter cannot be in a preset and missing from the panel or the reverse
//! (`every_parameter_is_bound_exactly_once`).
//!
//! # Four cards, following the signal
//!
//! The brief's §4: **Room** (the clock, the matrix and the decay, with the room display), **Lines**
//! (each line's six taps, its Level and Pan, Spread, and the tap motion), **Chip** (what the part
//! does to the signal), **Movement** (Wobble, its Rate, the two LFOs, and Mix). All four are Effects
//! cards on the shared paging renderer, one bar-less page while they fit (§6). The card titles are
//! the brief's; what a player reads on hover is in the descriptions below.
//!
//! # A route sits under the control it moves
//!
//! Each of the ten targets ends its card with its routes, `mxm_modulation_params::ui::stack`, in
//! its knobs' order: *Size ‹ modulate ›* with nothing routed, a row per LFO once one is (the brief,
//! §12; mxm-mono-01's shape). A stack states its own size (`stack_size`), its floor every route
//! revealed, so adding one never widens a card.
//!
//! **Room's routes are a grid, one stack a line at its floor.** Room alone may grow, and only on a
//! split page: where the window cannot hold the four cards side by side, Room takes the width its
//! page leaves, up to two stacks a line, so its six do not push it past a laptop's height (a
//! MacBook's 1440 × 900 points, 2026-12-01; [`page_items`]). The other cards never grow, so theirs
//! stay a stack: a grid's column counts the gap after it, which would widen Chip, whose stacks are
//! its widest row.
//!
//! # The paging renderer gives every card a top-down body
//!
//! As mxm-bucket-delay's editor learned: a card's body is a `mxm_ui::tree`, described once in
//! [`card`] and drawn leaf by leaf in [`paint`], never a hand-rolled horizontal layout.

use std::collections::HashMap;

use egui::{Rect, Ui};
use mxm_fx_bucket_verb_dsp::TAPS;
use mxm_fx_bucket_verb_dsp::routing::{TARGET_NAMES, target};
use mxm_ui::control::{Size, Wave};
use mxm_ui::space::{HAIRLINE, SPACE_3, SPACE_5};
use mxm_ui::theme::Tokens;
use mxm_ui::tree::{self, Font, Height, Kind, Node, Share};
use nice_plug::prelude::ParamSetter;

use super::binding::{Bound, segmented};
use super::display;
use crate::params::MxmFxBucketVerbParams;
use crate::telemetry::Telemetry;

/// The knobs a player reaches for most (the brief, §2: Size, Decay, Couple, Ratio and Mix) take
/// the primary tier; the rest the standard one. One diameter either way (`mxm_ui::control::Size`).
const PRIMARY: Size = Size::Primary;
const SECONDARY: Size = Size::Standard;

/// The cards' titles, in signal order (the brief, §4).
pub const TITLES: [&str; 4] = ["Room", "Lines", "Chip", "Movement"];

/// The parameters drawn bipolar, whose rest is the centre: the trimmer, the tilt and the pans.
const BIPOLAR: [&str; 4] = ["bias", "tone", "a_pan", "b_pan"];

/// The sentence each control's tooltip carries (design system §7.1): **only the plugin has them**,
/// since CLAP carries no such field.
fn description(id: &str) -> &'static str {
    match id {
        "size" => {
            "How big the room is: both lines' lengths together. Bigger rooms are darker, noisier and grainier, and turning it bends the pitch."
        }
        "size_sync" | "rate_sync" | "lfo1_sync" | "lfo2_sync" | "tap_sync" => {
            super::binding::SYNC_DESCRIPTION
        }
        "ratio" => {
            "How the two lines' lengths compare. At φ their echoes rarely meet; at simple ratios they meet often and ring."
        }
        "couple" => {
            "Joins the two lines: at zero two separate echoes, at the top one room whose echoes feed each other."
        }
        "sign" => "Whether the room's echoes cancel where they meet, or pile up and ring.",
        "decay" => "How long the room rings before it dies away.",
        "diffusion" => {
            "Blurs each echo into a burst before it reaches the room, so the first reflections wash instead of slapping."
        }
        "density" => {
            "Blurs the echoes inside the room, so the tail thickens sooner, more with every pass."
        }
        "chip" => {
            "Which delay line both sides use: its length, hiss, brightness and grit together."
        }
        "filter" => "How the echoes' tone follows the room's size.",
        "bias" => "Centred, the room is cleanest; either way it gets grittier.",
        "spread" => "Spreads each line's earlier echoes out, or bunches them onto its last.",
        "tone" => "Tilts the sound going into the room: darker to the left, brighter to the right.",
        "drive" => {
            "Pushes the sound harder into the lines: more grit and less hiss, at the same level."
        }
        "wobble" => "How much the room's length wobbles: smoother at a little, seasick at a lot.",
        "rate" => "How fast the room's length wobbles.",
        "mix" => "The balance of the dry sound and the room; at zero the effect is off.",
        "a_tap1" | "b_tap1" => "The line's first echo, the earliest reflection.",
        "a_tap2" | "b_tap2" => "The line's second echo.",
        "a_tap3" | "b_tap3" => "The line's third echo.",
        "a_tap4" | "b_tap4" => "The line's fourth echo.",
        "a_tap5" | "b_tap5" => "The line's fifth echo.",
        "a_tap6" | "b_tap6" => {
            "The line's last echo, at its whole length; on its own, the plain room."
        }
        "a_level" => "How loud line A is in the room's sound.",
        "b_level" => "How loud line B is in the room's sound.",
        "a_pan" => "Where line A sits, from left to right.",
        "b_pan" => "Where line B sits, from left to right.",
        "lfo1_rate" | "lfo2_rate" => {
            "How fast this LFO moves the controls it is routed to, from their cards."
        }
        "lfo1_shape" | "lfo2_shape" => "The shape this LFO moves the controls it reaches in.",
        "tap_motion" => {
            "How far each echo's level wanders from its fader, up and down, every echo on its own."
        }
        "tap_rate" => "How often each echo's level takes a new value.",
        "tap_smooth" => "At zero each echo jumps to its new level; turned up, it glides there.",
        _ => unreachable!("`{id}` has no description"),
    }
}

/// The LFO shapes, in `LfoShapeChoice`'s order, drawn rather than named (design system §7.3), as
/// MXM Modal Synth draws the same LFO's.
pub const LFO_SHAPES: [(Wave, &str); 7] = [
    (Wave::Sine, "Sine"),
    (Wave::Triangle, "Triangle"),
    (Wave::RampUp, "Saw up"),
    (Wave::RampDown, "Saw down"),
    (Wave::Square, "Square"),
    (Wave::Random, "Sample and hold"),
    (Wave::SmoothRandom, "Smooth random"),
];

/// What each option of a stepped control does, one sentence per cell in the parameter's own order
/// (design system §7.3; the owner, 2026-09-27: the cells of a row do not share one sentence).
fn details_of(id: &str) -> &'static [&'static str] {
    match id {
        "sign" => &[
            "The echoes cancel where they meet, so the tail dies away evenly.",
            "The echoes pile up where they meet: a metallic ring, on purpose.",
        ],
        "chip" => &[
            "The shortest line: at any size the darkest and grainiest room.",
            "The middle line, the cleanest: a clear room.",
            "The longest line: at any size the brightest room, with a little more grit.",
        ],
        "filter" => &[
            "The tone follows the room's size, so small rooms stay bright.",
            "A fixed dark tone whose treble dies within a few echoes.",
        ],
        "lfo1_shape" | "lfo2_shape" => &[
            "A smooth wobble.",
            "Rises and falls in straight lines.",
            "Rises, then snaps back down.",
            "Falls, then snaps back up.",
            "Jumps between two values, like a trill.",
            "A new random value on every cycle, held until the next.",
            "Glides from one random value to the next.",
        ],
        _ => &[],
    }
}

/// What a control paints where its card already says the rest (design system §7.1): a tap its
/// number, a line's Level and Pan their short names, an LFO's controls under its row's name, the tap
/// motion's on the card of the taps it moves. Everything else paints its own name.
fn label(id: &str) -> Option<&'static str> {
    match id {
        "lfo1_rate" | "lfo2_rate" | "tap_rate" => return Some("Rate"),
        "lfo1_shape" | "lfo2_shape" => return Some("Shape"),
        "tap_motion" => return Some("Motion"),
        "tap_smooth" => return Some("Smooth"),
        _ => {}
    }
    let (line, rest) = id.split_once('_')?;
    if !matches!(line, "a" | "b") {
        return None;
    }
    match rest {
        "tap1" => Some("1"),
        "tap2" => Some("2"),
        "tap3" => Some("3"),
        "tap4" => Some("4"),
        "tap5" => Some("5"),
        "tap6" => Some("6"),
        "level" => Some("Level"),
        "pan" => Some("Pan"),
        _ => None,
    }
}

/// Every control of the panel, in declaration order, with the sentence its tooltip carries: the one
/// list, bound. The routes are not among them: the shared stack under each target draws them.
pub fn all_parameters(params: &MxmFxBucketVerbParams) -> Vec<Bound<'_>> {
    params
        .controls()
        .into_iter()
        .map(|(id, param)| {
            let bound = Bound::new(id, param, description(id));
            let bound = match label(id) {
                Some(painted) => bound.labelled(painted),
                None => bound,
            };
            if BIPOLAR.contains(&id) {
                bound.bipolar()
            } else {
                bound
            }
        })
        .collect()
}

fn binding_for<'a>(id: &str, params: &'a MxmFxBucketVerbParams) -> Bound<'a> {
    all_parameters(params)
        .into_iter()
        .find(|b| b.id == id)
        .expect("every drawn control is a bound parameter")
}

/// What a leaf of this editor's cards draws. Hashed by what it names, which keeps its widget ids
/// stable when a card is re-paged.
#[derive(Clone, Debug, Hash)]
pub enum Leaf {
    Knob(&'static str, Size),
    /// A stepped parameter's segmented switch, beside a knob of this size or on its own line.
    Switch(&'static str, Option<Size>),
    /// A control's tempo sync, the quarter note beside it.
    Picture(&'static str),
    /// A line's letter at the head of its row on the Lines card: 0 is A, 1 is B.
    LineName(usize),
    /// An LFO's name at the head of its row on the Movement card: 0 is LFO 1.
    LfoName(usize),
    /// An LFO's shapes, drawn.
    Shape(&'static str),
    /// A target's routes, by its index in the room's target order (the brief, §12).
    Routes(usize),
    /// The room display (the brief, §8).
    Room,
}

/// The letter each line is known by, on the Lines card and in the display.
pub const LINE_NAMES: [&str; 2] = ["A", "B"];

/// Each LFO's name, at the head of its row.
pub const LFO_NAMES: [&str; 2] = ["LFO 1", "LFO 2"];

/// Each LFO's three, by permanent id: its Rate, its sync and its Shape.
const LFO_IDS: [[&str; 3]; 2] = [
    ["lfo1_rate", "lfo1_sync", "lfo1_shape"],
    ["lfo2_rate", "lfo2_sync", "lfo2_shape"],
];

/// A segmented switch's cells: every option of the stepped parameter, as its own formatted text, so
/// a host's list and the switch cannot disagree.
fn options(params: &MxmFxBucketVerbParams, id: &str) -> Vec<String> {
    let param = binding_for(id, params).param;
    let last = param
        .steps()
        .unwrap_or_else(|| unreachable!("`{id}` is not a switch"));
    (0..=last)
        .map(|option| param.format(option as f32 / last as f32))
        .collect()
}

/// The ladder of the control `id`, if it has a tempo sync.
fn ladder_of(id: &str) -> Option<mxm_tempo::Ladder> {
    match id {
        "size" => Some(crate::params::SIZE_SYNC),
        "rate" | "lfo1_rate" | "lfo2_rate" | "tap_rate" => Some(crate::params::RATE_SYNC),
        _ => None,
    }
}

/// A knob in a column `column` wide. A syncable control's column holds its free readings and its
/// divisions.
fn knob(params: &MxmFxBucketVerbParams, id: &'static str, size: Size, column: f32) -> Node<Leaf> {
    let bound = binding_for(id, params);
    let param = bound.param;
    let widest = match ladder_of(id) {
        Some(ladder) => super::binding::synced_widest(param, ladder.span),
        None => mxm_ui::control::widest_value(|n| param.format(n as f32)),
    };
    tree::leaf(
        Leaf::Knob(id, size),
        Kind::Knob {
            name: bound.painted().to_owned(),
            widest,
            size,
            column,
        },
    )
}

/// Knobs of one size in the collection's knob row.
fn knobs(ui: &Ui, params: &MxmFxBucketVerbParams, ids: &[&'static str], size: Size) -> Node<Leaf> {
    tree::knob_row(
        ui,
        ids.iter()
            .map(|&id| (size, knob(params, id, size, 0.0)))
            .collect(),
    )
}

/// **The division a synced knob reads**, or `None` for its free value: sync off, or no tempo. Both
/// ladders span their knob's own range (`params::SIZE_SYNC`, `params::RATE_SYNC`).
fn shown_division(
    params: &MxmFxBucketVerbParams,
    id: &str,
    tempo: Option<f64>,
) -> Option<mxm_tempo::Division> {
    use nice_plug::prelude::Param as _;
    let (on, ladder, param) = match id {
        "size" => (
            params.size_sync.value(),
            crate::params::SIZE_SYNC,
            &params.size,
        ),
        "rate" => (
            params.rate_sync.value(),
            crate::params::RATE_SYNC,
            &params.rate,
        ),
        "lfo1_rate" | "lfo2_rate" => {
            let lfo = params.lfo(usize::from(id == "lfo2_rate"));
            (lfo.sync.value(), crate::params::RATE_SYNC, &lfo.rate)
        }
        "tap_rate" => (
            params.tap_sync.value(),
            crate::params::RATE_SYNC,
            &params.tap_rate,
        ),
        _ => return None,
    };
    if !on {
        return None;
    }
    ladder.shown(
        param.unmodulated_normalized_value(),
        tempo,
        f64::from(param.preview_plain(0.0)),
        f64::from(param.preview_plain(1.0)),
    )
}

/// A segmented switch, its painted label the parameter's name.
fn switch(params: &MxmFxBucketVerbParams, id: &'static str, beside: Option<Size>) -> Node<Leaf> {
    tree::leaf(
        Leaf::Switch(id, beside),
        Kind::Segmented {
            label: binding_for(id, params).param.name().to_owned(),
            options: options(params, id),
            beside,
        },
    )
}

/// One line's row on the Lines card: its letter on the knobs' circle line, its six taps, then its
/// Level and Pan.
fn line_row(ui: &Ui, params: &MxmFxBucketVerbParams, line: usize) -> Node<Leaf> {
    let ids: [[&'static str; 8]; 2] = [
        [
            "a_tap1", "a_tap2", "a_tap3", "a_tap4", "a_tap5", "a_tap6", "a_level", "a_pan",
        ],
        [
            "b_tap1", "b_tap2", "b_tap3", "b_tap4", "b_tap5", "b_tap6", "b_level", "b_pan",
        ],
    ];
    let (taps, place) = ids[line].split_at(6);
    tree::row(vec![
        tree::beside_knob(
            SECONDARY,
            tree::leaf(
                Leaf::LineName(line),
                Kind::Text {
                    text: LINE_NAMES[line].to_owned(),
                    font: Font::Heading,
                    flow: tree::Flow::Line,
                },
            ),
        ),
        knobs(ui, params, taps, SECONDARY),
        knobs(ui, params, place, SECONDARY),
    ])
}

/// One LFO's row on the Movement card: its name on the knobs' circle line, its Rate with the tempo
/// sync beside it, then its shapes on the Rate's grid (mxm-mono-01's LFO row).
fn lfo_row(ui: &Ui, params: &MxmFxBucketVerbParams, n: usize) -> Node<Leaf> {
    let [rate, sync, shape] = LFO_IDS[n];
    tree::row_gap(
        ui.spacing().item_spacing.x,
        vec![
            tree::beside_knob(
                SECONDARY,
                tree::leaf(
                    Leaf::LfoName(n),
                    Kind::Text {
                        text: LFO_NAMES[n].to_owned(),
                        font: Font::Heading,
                        flow: tree::Flow::Line,
                    },
                ),
            ),
            knobs(ui, params, &[rate], SECONDARY),
            tree::switch_beside_knob(SECONDARY, tree::leaf(Leaf::Picture(sync), Kind::SyncToggle)),
            tree::pad_all(
                0.0,
                SPACE_3,
                0.0,
                tree::leaf(
                    Leaf::Shape(shape),
                    Kind::Waves {
                        label: Some(binding_for(shape, params).painted().to_owned()),
                        count: LFO_SHAPES.len(),
                        marks: Vec::new(),
                        beside: Some(SECONDARY),
                    },
                ),
            ),
        ],
    )
}

/// One target's routes, `SPACE_3` below what precedes it. A route stack is a composite with a rule
/// of its own, its floor every route revealed, so it states its size (`stack_size`).
fn routes_leaf(ui: &Ui, params: &MxmFxBucketVerbParams, target: usize) -> Node<Leaf> {
    let size = mxm_modulation_params::ui::stack_size(
        ui,
        TARGET_NAMES[target],
        &params.routes.each()[target].routes(target),
    );
    tree::pad(
        SPACE_3,
        tree::leaf(
            Leaf::Routes(target),
            Kind::Custom {
                min_width: size.x,
                height: Height::Fixed(size.y),
                fills: true,
            },
        ),
    )
}

/// A card's routes, its targets' stacks in its knobs' order. Room's are a grid: one a line at its
/// floor, as many a line as its width holds, a divisor of their count; every other card's a stack.
fn routes(ui: &Ui, params: &MxmFxBucketVerbParams, index: usize) -> Vec<Node<Leaf>> {
    let children: Vec<_> = CARD_TARGETS[index]
        .iter()
        .map(|&target| routes_leaf(ui, params, target))
        .collect();
    if index != 0 {
        return children;
    }
    vec![Node::Grid {
        gap: tree::GAP,
        // A line under a line as a stack under a stack: one a line is the card as it always was.
        row_gap: tree::GAP,
        column: route_column(ui, &children),
        even: true,
        children,
    }]
}

/// The grid's column, its gap included: the widest stack's floor and the gap after it.
fn route_column(ui: &Ui, stacks: &[Node<Leaf>]) -> f32 {
    stacks
        .iter()
        .map(|stack| stack.min_width(ui))
        .fold(0.0, f32::max)
        + tree::GAP
}

/// The targets each card ends with, in its knobs' order (the brief, §12).
pub const CARD_TARGETS: [&[usize]; 4] = [
    &[
        target::SIZE,
        target::RATIO,
        target::COUPLE,
        target::DECAY,
        target::DIFFUSION,
        target::DENSITY,
    ],
    &[],
    &[target::BIAS, target::DRIVE, target::TONE],
    &[target::WOBBLE, target::RATE, target::MIX],
];

/// Card `index`'s body, as a tree: described once, and that one description is both measured, the
/// card's floor and height, and drawn, leaf by leaf, through the bindings ([`paint`]). Nothing in it
/// follows telemetry: a synced knob's column already holds every division it can read, and the
/// display states its own size. It does follow the routes present, which are parameters.
pub fn card(ui: &Ui, index: usize, params: &MxmFxBucketVerbParams) -> Node<Leaf> {
    let mut body = controls(ui, index, params);
    if let Node::Stack { children, .. } = &mut body {
        children.extend(routes(ui, params, index));
    }
    body
}

/// Card `index`'s own controls, before its routes.
fn controls(ui: &Ui, index: usize, params: &MxmFxBucketVerbParams) -> Node<Leaf> {
    let gap = ui.spacing().item_spacing.x;
    let wide = mxm_ui::control::knob_column(PRIMARY);
    match index {
        // Room: the display over the four controls that make the room, Size with its tempo sync
        // beside it, Diffusion and Density under Decay (the brief, §13), then Sign.
        0 => tree::stack(vec![
            tree::leaf(
                Leaf::Room,
                Kind::Custom {
                    min_width: display::MIN_WIDTH,
                    height: Height::Fixed(display::HEIGHT),
                    fills: true,
                },
            ),
            tree::row_gap(
                gap,
                vec![
                    knob(params, "size", PRIMARY, wide),
                    tree::switch_beside_knob(
                        PRIMARY,
                        tree::leaf(Leaf::Picture("size_sync"), Kind::SyncToggle),
                    ),
                    knobs(ui, params, &["ratio", "couple", "decay"], PRIMARY),
                ],
            ),
            knobs(ui, params, &["diffusion", "density"], SECONDARY),
            switch(params, "sign", None),
        ]),
        // Lines: each line's row, A over B, then Spread, which stretches both, and the tap motion,
        // which moves all twelve, its Rate's tempo sync beside it.
        1 => tree::stack(vec![
            line_row(ui, params, 0),
            line_row(ui, params, 1),
            tree::row_gap(
                gap,
                vec![
                    knobs(ui, params, &["spread", "tap_motion", "tap_rate"], SECONDARY),
                    tree::switch_beside_knob(
                        SECONDARY,
                        tree::leaf(Leaf::Picture("tap_sync"), Kind::SyncToggle),
                    ),
                    knobs(ui, params, &["tap_smooth"], SECONDARY),
                ],
            ),
        ]),
        // Chip: the part and its filters, one cell width so they read as a pair, then what the
        // circuit around it does to the signal.
        2 => tree::stack(vec![
            tree::share(
                Share::Cells,
                tree::stack(vec![
                    switch(params, "chip", None),
                    switch(params, "filter", None),
                ]),
            ),
            knobs(ui, params, &["bias", "drive", "tone"], SECONDARY),
        ]),
        // Movement: Wobble and its Rate, with Rate's tempo sync beside it, the two LFOs, then Mix.
        _ => tree::stack(vec![
            tree::row_gap(
                gap,
                vec![
                    knobs(ui, params, &["wobble", "rate"], SECONDARY),
                    tree::switch_beside_knob(
                        SECONDARY,
                        tree::leaf(Leaf::Picture("rate_sync"), Kind::SyncToggle),
                    ),
                ],
            ),
            lfo_row(ui, params, 0),
            lfo_row(ui, params, 1),
            knobs(ui, params, &["mix"], PRIMARY),
        ]),
    }
}

/// The authored cards, each floor computed from its tree in `ui`'s fonts. Also what the keyboard
/// cursor is given: `mxm_ui::navigation::paged` reads the plan's own order from the last frame's
/// report and falls back to these before one exists.
///
/// **Every card is as wide as its controls and no wider, but Room on a split page** (`split`, from
/// [`side_by_side`]): there it may take the width its page leaves, up to two route stacks a line.
/// Its six stacks, one a line, are what make it the tallest card, 735 points; two a line, 603.
/// A split page has a navigation bar above it, so the card that sets the opening height cannot fit
/// under the bar at that height: on a MacBook's 1440 × 900 points the editor opened 1440 × 780,
/// its cards on two pages, and Room scrolled (the platform check, 2026-12-01). Where they stand
/// side by side, as at the opening size, nothing changes, so neither does the size it opens at.
pub fn page_items(
    ui: &Ui,
    params: &MxmFxBucketVerbParams,
    split: bool,
) -> Vec<mxm_ui::paging::Item<'static>> {
    use mxm_ui::paging::{Category, Item, Key};
    TITLES
        .iter()
        .enumerate()
        .map(|(index, title)| {
            let body = card(ui, index, params);
            let floor = tree::card_floor(ui, title, &body);
            let ceiling = if split && index == 0 {
                let stacks: Vec<_> = CARD_TARGETS[index]
                    .iter()
                    .map(|&target| routes_leaf(ui, params, target))
                    .collect();
                let least = body.min_width(ui);
                floor - least + least.max(2.0 * route_column(ui, &stacks))
            } else {
                floor
            };
            Item {
                key: Key(index as u64),
                card: mxm_ui::flow::Card::new(title, floor).capped(ceiling),
                category: Category::Effects,
                kind: title,
            }
        })
        .collect()
}

/// Whether the window `ui` offers holds the four cards side by side at their floors, in its width
/// and in its height, as the opening size does. When it does not, the renderer splits them onto
/// pages, and Room may widen ([`page_items`]). Measured as the renderer measures a card: its tree in
/// the card body's style, under the card's own title row.
pub fn side_by_side(ui: &mut Ui, params: &MxmFxBucketVerbParams) -> bool {
    let body = mxm_ui::shell::body_ui(ui);
    let chrome = mxm_ui::shell::card_height(ui, "", 0.0);
    let frame = 2.0 * (SPACE_5 + HAIRLINE);
    let mut width = mxm_ui::flow::GAP * (TITLES.len() - 1) as f32;
    let mut tallest = 0.0_f32;
    for (index, item) in page_items(ui, params, false).iter().enumerate() {
        let tree = card(&body, index, params);
        width += item.card.floor;
        let drawn = tree.drawn_width(&body, item.card.floor - frame);
        tallest = tallest.max(chrome + tree.reserved_height(&body, drawn));
    }
    width <= ui.available_width() && tallest <= ui.available_height()
}

/// Everything a leaf draws with, and the telemetry read once before the frame
/// (mxm-kit's `docs/plugin-conventions.md`, *Editor contract*: destructive telemetry is read once).
pub struct Live<'a, 'b> {
    pub params: &'a MxmFxBucketVerbParams,
    pub setter: &'a ParamSetter<'b>,
    pub text_entry: &'a mut HashMap<&'static str, Option<String>>,
    /// The paths' brightness: the wet the audio thread added since the last frame.
    pub ring: f32,
    /// The host tempo in force: a synced knob reads its division with one and its free value
    /// without, and the display draws the Size in force.
    pub tempo: Option<f64>,
    /// The rate the room runs at, which clamps the clocks of a small room.
    pub sample_rate: f32,
    /// The taps' levels in force, or `None` while the room is quiet and each stands at its fader.
    pub levels: Option<[[f32; TAPS]; 2]>,
}

/// Draws one leaf, in the `Ui` the tree bounded to `rect`, through the bindings, so the controls,
/// their gestures and their names are exactly the binding's.
pub fn paint(ui: &mut Ui, tokens: &Tokens, leaf: &Leaf, rect: Rect, live: &mut Live<'_, '_>) {
    let params = live.params;
    match *leaf {
        // Synced, a knob reads the division in force; the host still reads its value.
        Leaf::Knob(id, size) => {
            let bound = binding_for(id, params);
            match shown_division(params, id, live.tempo) {
                Some(division) => bound.knob_with_reading(
                    ui,
                    tokens,
                    live.setter,
                    size,
                    rect.width(),
                    live.text_entry,
                    division.label(),
                ),
                None => bound.knob(ui, tokens, live.setter, size, rect.width(), live.text_entry),
            }
        }
        Leaf::Switch(id, beside) => {
            let bound = binding_for(id, params);
            let labels = options(params, id);
            let options: Vec<&str> = labels.iter().map(String::as_str).collect();
            segmented(
                ui,
                tokens,
                id,
                bound.param,
                &options,
                beside,
                details_of(id),
                live.setter,
            );
        }
        Leaf::Picture(id) => {
            super::binding::sync_picture(ui, tokens, id, binding_for(id, params).param, live.setter)
        }
        Leaf::LineName(line) => {
            ui.painter().text(
                rect.left_top(),
                egui::Align2::LEFT_TOP,
                LINE_NAMES[line],
                tree::font_id(ui, Font::Heading),
                tokens.text_secondary,
            );
        }
        Leaf::LfoName(n) => {
            ui.painter().text(
                rect.left_top(),
                egui::Align2::LEFT_TOP,
                LFO_NAMES[n],
                tree::font_id(ui, Font::Heading),
                tokens.text_secondary,
            );
        }
        Leaf::Shape(id) => {
            let bound = binding_for(id, params);
            super::binding::segmented_waves_named(
                ui,
                tokens,
                bound.id,
                bound.param,
                Some(bound.painted()),
                &LFO_SHAPES,
                Some(SECONDARY),
                details_of(id),
                live.setter,
            );
        }
        Leaf::Routes(target) => {
            let entry = live.text_entry.entry("routes").or_default();
            mxm_modulation_params::ui::stack(
                ui,
                tokens,
                TARGET_NAMES[target],
                // Nothing to drop: a target's name is its control's own.
                TARGET_NAMES[target],
                &params.routes.each()[target].routes(target),
                entry,
                live.setter,
            );
        }
        Leaf::Room => display::room(
            ui,
            tokens,
            params,
            &display::Feed {
                ring: live.ring,
                tempo: live.tempo,
                sample_rate: live.sample_rate,
                levels: live.levels,
            },
        ),
    }
}

/// The whole view: four cards in wrapping rows, in signal order. Returns the bottom of what the
/// flow drew.
pub fn cards(
    ui: &mut Ui,
    tokens: &Tokens,
    params: &MxmFxBucketVerbParams,
    telemetry: &Telemetry,
    setter: &ParamSetter<'_>,
    text_entry: &mut HashMap<&'static str, Option<String>>,
) -> f32 {
    let split = !side_by_side(ui, params);
    let items = page_items(ui, params, split);
    let text_editing = text_entry.values().any(Option::is_some);
    let mut live = Live {
        params,
        setter,
        text_entry,
        // Read once, before anything is drawn: the ring is cleared by reading it.
        ring: telemetry.take_ring(),
        tempo: telemetry.tempo(),
        sample_rate: telemetry.sample_rate(),
        levels: telemetry.tap_levels(),
    };
    let report = mxm_ui::paging::editor::show(
        ui,
        tokens,
        &items,
        &[],
        text_editing,
        &mut |ui, index| card(ui, index, params),
        &mut |ui, _, leaf, rect| paint(ui, tokens, leaf, rect, &mut live),
    );

    // **Measured from the cards the flow drew**, not from `ui.min_rect()` alone: the flow lays out
    // through taffy, whose children do not necessarily extend the parent's rect.
    report
        .visible
        .iter()
        .map(|(_, rect)| rect.bottom())
        .fold(ui.min_rect().bottom(), f32::max)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nice_plug::prelude::Params;

    /// Every parameter but the routes is bound exactly once, and the routes are every other one.
    /// One missing from here falls silently out of the panel and the keyboard's reach.
    #[test]
    fn every_parameter_is_bound_exactly_once() {
        let params = MxmFxBucketVerbParams::default();
        let bound: Vec<&str> = all_parameters(&params).iter().map(|b| b.id).collect();
        for (id, _, _) in params.param_map() {
            assert!(
                bound.contains(&id.as_str()) != crate::routes::route_of(&id).is_some(),
                "{id} is not bound to a control, or is a route bound as one"
            );
        }
        assert_eq!(
            bound.len() + 2 * mxm_fx_bucket_verb_dsp::routing::TARGETS * 2,
            params.param_map().len(),
            "a control is bound that is not a parameter"
        );
        for (i, id) in bound.iter().enumerate() {
            assert!(!bound[i + 1..].contains(id), "{id} is bound twice");
        }
    }

    /// **Every parameter is drawn exactly once**: each card's leaves, all four together, name every
    /// parameter once, a target's routes by its stack, so nothing is left off the panel and nothing
    /// is drawn twice.
    #[test]
    fn every_parameter_is_drawn_exactly_once() {
        let params = MxmFxBucketVerbParams::default();
        let ctx = egui::Context::default();
        let mut drawn: Vec<&'static str> = Vec::new();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            for index in 0..TITLES.len() {
                for leaf in card(ui, index, &params).keys() {
                    match leaf {
                        Leaf::Knob(id, _)
                        | Leaf::Switch(id, _)
                        | Leaf::Picture(id)
                        | Leaf::Shape(id) => drawn.push(*id),
                        Leaf::Routes(target) => {
                            for (amount, presence) in crate::routes::ROUTE_IDS[*target] {
                                drawn.extend([amount, presence]);
                            }
                        }
                        Leaf::LineName(_) | Leaf::LfoName(_) | Leaf::Room => {}
                    }
                }
            }
        });
        // A first frame uploads the font atlas; a test has no renderer to hand it to.
        output.textures_delta.clear();
        let mut want: Vec<&str> = params.all_parameters().iter().map(|(id, _)| *id).collect();
        want.sort_unstable();
        drawn.sort_unstable();
        assert_eq!(drawn, want);
    }

    /// **A target's routes are on the card of the control they move**, every target once (the
    /// brief, §4 and §12).
    #[test]
    fn every_targets_routes_are_on_its_controls_card() {
        let params = MxmFxBucketVerbParams::default();
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let mut seen = Vec::new();
            for (index, targets) in CARD_TARGETS.iter().enumerate() {
                let tree = card(ui, index, &params);
                let keys = tree.keys();
                for &target in *targets {
                    let id = crate::routes::ROUTE_IDS[target][0]
                        .0
                        .trim_start_matches("mod_")
                        .trim_end_matches("_lfo1");
                    assert!(
                        keys.iter()
                            .any(|leaf| matches!(leaf, Leaf::Knob(k, _) if *k == id)),
                        "{id}'s routes are on {} without its knob",
                        TITLES[index]
                    );
                    seen.push(target);
                }
            }
            seen.sort_unstable();
            assert_eq!(
                seen,
                (0..mxm_fx_bucket_verb_dsp::routing::TARGETS).collect::<Vec<_>>()
            );
        });
        output.textures_delta.clear();
    }

    /// Every binding carries a sentence, because design system §7.1 requires one in every tooltip
    /// and CLAP has no field a host could supply it from; every stepped one a sentence per option.
    #[test]
    fn every_binding_carries_a_description() {
        let params = MxmFxBucketVerbParams::default();
        for bound in all_parameters(&params) {
            assert!(
                bound.description.len() > 20 && bound.description.ends_with('.'),
                "{} has no usable description",
                bound.id
            );
            if let Some(last) = bound.param.steps()
                && last > 1
            {
                assert_eq!(
                    details_of(bound.id).len(),
                    last + 1,
                    "{} needs a sentence per option",
                    bound.id
                );
            }
        }
        for id in ["sign", "chip", "filter"] {
            assert_eq!(details_of(id).len(), options(&params, id).len(), "{id}");
        }
    }

    /// The bipolar controls are the ones whose rest is the centre: a half-filled arc would read as
    /// "half on" where it means "centred".
    #[test]
    fn the_centred_controls_are_drawn_bipolar() {
        let params = MxmFxBucketVerbParams::default();
        let bipolar: Vec<&str> = all_parameters(&params)
            .iter()
            .filter(|b| b.bipolar)
            .map(|b| b.id)
            .collect();
        assert_eq!(bipolar, BIPOLAR);
    }
}
