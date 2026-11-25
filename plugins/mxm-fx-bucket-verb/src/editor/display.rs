//! **The room**: the brief's one display (§8). Both lines' tap constellations on one time axis
//! that does not rescale itself, at the delays in force, and the matrix that joins them.
//!
//! - **Ratio is visible** as the two lanes' lengths, A over B, and where their marks line up;
//! - **Size moves both together**, which teaches that one clock drives them;
//! - **each mark's brightness is its level in force** (and its height), its fader and the tap motion
//!   together, from telemetry, so a preset's early reflections read at a glance and the motion is
//!   seen moving; while the room is quiet there is no level in force and each mark is its fader;
//! - **the last marks join through the matrix**: each line's return to its own input, weighted by
//!   the matrix's diagonal, and two crossing returns into the other line's, weighted by Couple, the
//!   inverted one dashed and marked `−` while Sign is Minus.
//!
//! **The geometry is the DSP's own**: the clocks after their clamps come from
//! `mxm_fx_bucket_verb_dsp::delays_in_force` and the weights from its `matrix`, the functions the
//! room runs, so display and sound cannot disagree. A Size the chip cannot reach is drawn where the
//! clock stopped, and the caption names the delays in force, not the knob.
//!
//! **The paths' brightness is telemetry**, the wet the audio thread added (`Telemetry::take_ring`),
//! read on a decibel scale so a tail is seen dying away, so a room that has parked goes dark. Off
//! (Mix at zero, the brief's §11) draws the marks in the rail's colour and paints an **Off** badge in
//! the corner, two channels and never hue alone. Its size is the constants below, never a value from
//! telemetry: switching Off moves nothing.
//!
//! # The axis
//!
//! Fixed from nought to the longest delay the controls reach, `params::MAX_SIZE_S / MIN_RATIO`, but
//! warped by `asinh(t / KNEE_S)`: linear below the knee, logarithmic above it. A linear axis over a
//! second would put Init's two lines, 50 and 31 ms, in its first twentieth; a logarithmic one has no
//! nought, so a lane could not show a line's length. Ticks at 10 and 100 ms name the scale.

use egui::{Align2, Color32, FontId, Pos2, Stroke, Ui, pos2, vec2};
use mxm_fx_bucket_verb_dsp::{Sign, TAPS, delays_in_force, matrix};
use mxm_ui::space::SPACE_4;
use mxm_ui::theme::Tokens;

use crate::params::{MAX_SIZE_S, MIN_RATIO, MxmFxBucketVerbParams};

/// The display's height, which its card's tree states (`Kind::Custom`).
pub const HEIGHT: f32 = 136.0;
/// The narrowest it may be before the two lanes' marks stop reading as positions.
pub const MIN_WIDTH: f32 = 280.0;

/// The axis's full scale: the longest delay any line reaches, B's at the largest Size and the
/// lowest Ratio.
const FULL_SCALE_S: f64 = MAX_SIZE_S as f64 / MIN_RATIO as f64;
/// Where the axis turns from linear to logarithmic.
const KNEE_S: f64 = 0.010;
/// The ticks under the lanes, and what each says.
const TICKS: [(f64, &str); 4] = [
    (0.0, "0"),
    (0.010, "10 ms"),
    (0.100, "100 ms"),
    (1.0, "1 s"),
];

/// The paths are lit from this level of wet, and fully lit from the next.
const LIT_FLOOR_DB: f32 = -60.0;
const LIT_FULL_DB: f32 = -12.0;
/// How fast the lit paths fall back between blocks, per second of the editor's frames: a host's
/// large buffer leaves frames with no block in them, which would otherwise flicker.
const FALL_PER_S: f32 = 2.0;

/// Where things sit, from the display's top edge.
const CAPTION_Y: f32 = 11.0;
const LOOP_A_Y: f32 = 26.0;
const LANE_A_Y: f32 = 44.0;
const LANE_B_Y: f32 = 84.0;
const LOOP_B_Y: f32 = 102.0;
const AXIS_Y: f32 = 113.0;
/// Room on the left for the lanes' letters.
const LETTERS: f32 = 22.0;

/// A mark's width, and its height at a closed and an open fader.
const MARK_WIDTH: f32 = 3.0;
const MARK_CLOSED: f32 = 8.0;
const MARK_OPEN: f32 = 24.0;
/// A return path's width at no weight and at full weight.
const RETURN_THIN: f32 = 0.75;
const RETURN_WIDE: f32 = 2.5;
/// The inverted return's dashes and gaps.
const DASH: f32 = 4.0;
/// Where the inverted return's `−` sits, from the last mark it leaves.
const INVERTED_AT: egui::Vec2 = vec2(9.0, 13.0);
/// The input node at the head of each lane, where the dry and the returns sum.
const NODE_RADIUS: f32 = 3.5;
/// The display's own small text.
const CAPTION_FONT: f32 = 10.0;
const CAPTION_INSET: f32 = 9.0;

/// What a player reads on hover.
const HOVER: &str = "The room: both lines' echoes on one time scale, each echo as bright as its level, and the returns that join the lines.";
/// The Off badge's hover (the brief, §11).
const OFF_HOVER: &str = "Mix is at zero, so the lines are empty and cost no CPU.";

/// What the audio thread said, read once before the frame.
pub struct Feed {
    /// The wet the block added, its peak since the last frame.
    pub ring: f32,
    pub tempo: Option<f64>,
    pub sample_rate: f32,
    /// The taps' levels in force, A's then B's, or `None` while the room is quiet.
    pub levels: Option<[[f32; TAPS]; 2]>,
}

/// Where on the axis, nought to one, a delay of `t` seconds falls.
fn axis(t: f64) -> f32 {
    ((t.max(0.0) / KNEE_S).asinh() / (FULL_SCALE_S / KNEE_S).asinh()).clamp(0.0, 1.0) as f32
}

/// How lit the paths are, nought to one, from the wet's peak: a decibel scale, held against
/// frames with no block in them.
fn lit(ui: &Ui, ring: f32, off: bool) -> f32 {
    let now = if off || !ring.is_finite() || ring <= 0.0 {
        0.0
    } else {
        ((20.0 * ring.log10() - LIT_FLOOR_DB) / (LIT_FULL_DB - LIT_FLOOR_DB)).clamp(0.0, 1.0)
    };
    let id = egui::Id::new("mxm-fx-bucket-verb-room-lit");
    let dt = ui.input(|i| i.stable_dt).clamp(0.0, 0.25);
    ui.ctx().data_mut(|d| {
        let held = if off {
            0.0
        } else {
            now.max(d.get_temp::<f32>(id).unwrap_or(0.0) - FALL_PER_S * dt)
        };
        d.insert_temp(id, held);
        held
    })
}

/// A delay in milliseconds, tenths below a hundred.
fn ms(seconds: f64) -> String {
    let ms = seconds * 1_000.0;
    if format!("{ms:.1}").parse::<f64>().is_ok_and(|v| v >= 100.0) {
        format!("{ms:.0} ms")
    } else {
        format!("{ms:.1} ms")
    }
}

/// A path: the rail underneath, always, and the accent over it as bright as `alpha`; dashed for
/// the inverted return.
fn path(
    painter: &egui::Painter,
    tokens: &Tokens,
    points: &[Pos2],
    width: f32,
    alpha: f32,
    dashed: bool,
) {
    let layer = |colour: Color32| {
        let stroke = Stroke::new(width, colour);
        if dashed {
            painter.extend(egui::Shape::dashed_line(points, stroke, DASH, DASH));
        } else {
            painter.add(egui::Shape::line(points.to_vec(), stroke));
        }
    };
    layer(tokens.track);
    if alpha > 0.0 {
        layer(tokens.accent.gamma_multiply(alpha.min(1.0)));
    }
}

/// Draws the room into the width `ui` offers, at [`HEIGHT`].
pub fn room(ui: &mut Ui, tokens: &Tokens, params: &MxmFxBucketVerbParams, feed: &Feed) {
    let width = ui.available_width().max(MIN_WIDTH);
    let (rect, response) = ui.allocate_exact_size(vec2(width, HEIGHT), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, tokens.surface_2);

    let off = params.mix.value() <= 0.0;
    let lit = lit(ui, feed.ring, off);

    // The delays in force and the matrix, from the DSP's own functions.
    let delays = delays_in_force(
        params.chip.value().line(),
        params.size_s(feed.tempo),
        f64::from(params.ratio.value()),
        params.spread.value(),
        feed.sample_rate,
    );
    let sign = params.sign.value().sign();
    let m = matrix(f64::from(params.couple.value()), sign);

    let left = rect.left() + LETTERS;
    let right = rect.right() - SPACE_4;
    let x = |t: f64| left + (right - left).max(1.0) * axis(t);
    let y = |offset: f32| rect.top() + offset;
    let lanes = [y(LANE_A_Y), y(LANE_B_Y)];
    let ends = [x(delays[0].taps_s[TAPS - 1]), x(delays[1].taps_s[TAPS - 1])];
    let caption = FontId::proportional(CAPTION_FONT);

    // The axis: a hairline and its ticks, under everything.
    painter.line_segment(
        [pos2(left, y(AXIS_Y)), pos2(right, y(AXIS_Y))],
        Stroke::new(1.0, tokens.border),
    );
    for (seconds, label) in TICKS {
        let at = x(seconds);
        painter.line_segment(
            [pos2(at, y(AXIS_Y) - 3.0), pos2(at, y(AXIS_Y) + 3.0)],
            Stroke::new(1.0, tokens.border_strong),
        );
        let align = if seconds <= 0.0 {
            Align2::LEFT_TOP
        } else if seconds >= FULL_SCALE_S {
            Align2::RIGHT_TOP
        } else {
            Align2::CENTER_TOP
        };
        painter.text(
            pos2(at, y(AXIS_Y) + 4.0),
            align,
            label,
            caption.clone(),
            tokens.text_secondary,
        );
    }

    // The returns. Each line's own: out of its last mark, round the outside of its lane and back
    // to its input, weighted by the matrix's diagonal.
    let weight = |w: f64| (w.abs() as f32).clamp(0.0, 1.0);
    let width_of = |w: f32| RETURN_THIN + (RETURN_WIDE - RETURN_THIN) * w;
    for (line, loop_y) in [(0, y(LOOP_A_Y)), (1, y(LOOP_B_Y))] {
        let w = weight(m[line][line]);
        if w > 0.0 {
            path(
                &painter,
                tokens,
                &[
                    pos2(ends[line], lanes[line]),
                    pos2(ends[line], loop_y),
                    pos2(left, loop_y),
                    pos2(left, lanes[line]),
                ],
                width_of(w),
                lit * (0.35 + 0.65 * w),
                false,
            );
        }
    }
    // And the two crossing returns: out of each line's last mark into the other's input, weighted
    // by Couple. `m[1][0]`, A into B, is the one Minus inverts.
    for (to, from) in [(1usize, 0usize), (0, 1)] {
        let w = weight(m[to][from]);
        if w <= 1e-3 {
            continue;
        }
        let start = pos2(ends[from], lanes[from]);
        let end = pos2(left, lanes[to]);
        let inverted = m[to][from] < 0.0 && sign == Sign::Minus;
        path(
            &painter,
            tokens,
            &[start, end],
            width_of(w),
            lit * (0.35 + 0.65 * w),
            inverted,
        );
        if inverted {
            // Dashed, and a `−` beside where it leaves A's last mark, on the open side of it and
            // away from where the two returns cross.
            let at = start + INVERTED_AT;
            painter.circle(
                at,
                6.0,
                tokens.surface_2,
                Stroke::new(1.0, tokens.border_strong),
            );
            painter.text(
                at,
                Align2::CENTER_CENTER,
                "−",
                FontId::proportional(CAPTION_FONT + 1.0),
                tokens.text_primary,
            );
        }
    }

    // The lanes: each line's path from its input to its last tap, its length the line's.
    for line in 0..2 {
        path(
            &painter,
            tokens,
            &[pos2(left, lanes[line]), pos2(ends[line], lanes[line])],
            1.5,
            lit,
            false,
        );
    }

    // The marks: each tap at its delay in force, as bright and as tall as its level in force, or
    // its fader while the room is quiet. Off draws them in the rail's colour.
    for line in 0..2 {
        let levels = match feed.levels {
            Some(levels) => levels[line].map(|level| level.clamp(0.0, 1.0)),
            None => params.taps(line).map(|tap| tap.value().clamp(0.0, 1.0)),
        };
        for (t, &delay) in delays[line].taps_s.iter().enumerate() {
            let at = x(delay);
            let half = 0.5 * (MARK_CLOSED + (MARK_OPEN - MARK_CLOSED) * levels[t]);
            let colour = if off {
                tokens.track
            } else {
                tokens.accent.gamma_multiply(0.25 + 0.75 * levels[t])
            };
            painter.line_segment(
                [pos2(at, lanes[line] - half), pos2(at, lanes[line] + half)],
                Stroke::new(MARK_WIDTH, colour),
            );
        }
    }

    // The input nodes, where the dry and the returns sum, and the lanes' letters.
    for (&lane, name) in lanes.iter().zip(super::sections::LINE_NAMES) {
        painter.circle(
            pos2(left, lane),
            NODE_RADIUS,
            tokens.surface_2,
            Stroke::new(1.0, tokens.border_strong),
        );
        painter.text(
            pos2(rect.left() + CAPTION_INSET, lane),
            Align2::LEFT_CENTER,
            name,
            caption.clone(),
            tokens.text_secondary,
        );
    }

    // The delays in force, which a clamp can make other than the knob's.
    painter.text(
        pos2(left, y(CAPTION_Y)),
        Align2::LEFT_CENTER,
        format!(
            "A {}   B {}",
            ms(delays[0].taps_s[TAPS - 1]),
            ms(delays[1].taps_s[TAPS - 1])
        ),
        caption.clone(),
        tokens.text_secondary,
    );

    // §11: Off, in words in the corner as well as in the marks' colour.
    if off {
        let galley = painter.layout_no_wrap("Off".to_owned(), caption, tokens.text_primary);
        let size = galley.size() + vec2(10.0, 4.0);
        let badge = egui::Rect::from_min_size(
            pos2(
                rect.right() - CAPTION_INSET - size.x,
                y(CAPTION_Y) - size.y / 2.0,
            ),
            size,
        );
        painter.rect(
            badge,
            size.y / 2.0,
            tokens.surface_3,
            Stroke::new(1.0, tokens.border_strong),
            egui::StrokeKind::Inside,
        );
        painter.galley(
            badge.center() - galley.size() / 2.0,
            galley,
            Color32::PLACEHOLDER,
        );
    }

    response.on_hover_text(if off { OFF_HOVER } else { HOVER });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The axis does not rescale itself**, starts at nought, ends at the longest delay any line
    /// reaches, and keeps the order of every delay it is given.
    #[test]
    fn the_axis_is_fixed_and_keeps_order() {
        assert_eq!(axis(0.0), 0.0);
        assert_eq!(axis(FULL_SCALE_S), 1.0);
        assert!((FULL_SCALE_S - 1.0).abs() < 1e-9, "B's longest is a second");
        let mut last = 0.0;
        for ms in 1..=1000 {
            let at = axis(ms as f64 / 1000.0);
            assert!(at > last, "{ms} ms");
            last = at;
        }
        // Init's two lines sit well into the axis, not in its first twentieth.
        assert!(axis(0.050) > 0.35 && axis(0.0309) > 0.3);
    }

    /// **The longest delay the controls reach is on the axis**: every chip at the largest Size and
    /// the lowest Ratio, at every host rate, lands at or inside the full scale.
    #[test]
    fn every_delay_the_controls_reach_is_on_the_axis() {
        use mxm_fx_bucket_verb_dsp::Line;
        for chip in [Line::S1024, Line::S3328, Line::S4096] {
            for rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
                for spread in [0.0, 2.0] {
                    let [a, b] = delays_in_force(
                        chip,
                        f64::from(MAX_SIZE_S),
                        f64::from(MIN_RATIO),
                        spread,
                        rate,
                    );
                    for t in a.taps_s.iter().chain(&b.taps_s) {
                        assert!(*t <= FULL_SCALE_S * (1.0 + 1e-6), "{chip:?} {rate}: {t}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_delay_reads_in_tenths_below_a_hundred_milliseconds() {
        assert_eq!(ms(0.050), "50.0 ms");
        assert_eq!(ms(0.0309), "30.9 ms");
        assert_eq!(ms(0.09996), "100 ms");
        assert_eq!(ms(0.25), "250 ms");
    }
}
