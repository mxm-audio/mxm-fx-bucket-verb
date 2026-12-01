//! mxm-fx-bucket-verb's editor.
//!
//! Built to `docs/briefs/mxm-fx-bucket-verb.md`, which is the gating document: this module
//! implements it and does not re-decide it. It follows the shape mxm-bucket-delay's editor set for
//! this family: **no view bar while the cards fit**, the collection accent rather than an identity
//! hue (§7), and one display, here the room (§8, [`display`]).
//!
//! # It is a panel, not a window
//!
//! [`panel`] takes a `Ui` and draws into it. The window opens through `mxm_editor`, whose app
//! applies the theme, the fonts and the shared keymap.
//!
//! # Gestures
//!
//! Every edit is bracketed, `begin_set_parameter`, `set_parameter_normalized`,
//! `end_set_parameter`, in exactly one place: the collection's binding (`binding`).
//!
//! # No developer channel
//!
//! It arrives as MIDI CC and an effect has no note port (`plugins/AGENTS.md`).

pub mod binding;
pub mod display;
pub mod sections;

use std::collections::HashMap;
use std::sync::Arc;

use egui::Ui;
use mxm_ui::space::SPACE_5;
use mxm_ui::theme::Tokens;
use nice_plug::context::gui::GuiContext;
use nice_plug::prelude::*;

use crate::params::MxmFxBucketVerbParams;
use crate::telemetry::Telemetry;

/// The opening size: the quarter-4K budget hugged to the four cards on one row, which
/// `tests::the_opening_size_is_the_budget_hugged` holds and `tests::the_panel_fits_the_editor` pins
/// the height of.
const REFERENCE: (u32, u32) = (1471, 813);

/// The smallest the window may be: the widest card and the app bar at its last compact step
/// (`tests::the_minimum_window_holds_the_widest_card`, `tests::the_app_bar_holds_in_the_minimum_window`).
/// Below the opening width the cards wrap onto further rows, and a short window onto pages.
const MINIMUM: (u32, u32) = (498, 420);

/// Builds the editor. Called from `Plugin::editor`.
pub fn create(
    params: Arc<MxmFxBucketVerbParams>,
    telemetry: Arc<Telemetry>,
) -> Option<MxmFxBucketVerbEditor> {
    mxm_editor::create(
        crate::NAME,
        REFERENCE,
        MINIMUM,
        MxmFxBucketVerbApp::new(params, telemetry),
    )
}

/// The editor type the plugin exposes.
pub type MxmFxBucketVerbEditor = mxm_editor::Editor<MxmFxBucketVerbApp>;

/// Where the panel records the bottom of its content, for the fit test to read.
///
/// **Not `globally_used_rect`**: the central panel fills the window whatever is in it, so that
/// measure only exceeds the window once something is already cut off.
pub(crate) fn content_bottom_id() -> egui::Id {
    egui::Id::new("mxm-fx-bucket-verb-content-bottom")
}

/// The editor's own state: what the plugin does not own and the host does not need.
pub struct MxmFxBucketVerbApp {
    params: Arc<MxmFxBucketVerbParams>,
    telemetry: Arc<Telemetry>,
    /// Open text-entry buffers, keyed by parameter id.
    text_entry: HashMap<&'static str, Option<String>>,
    /// The preset library and everything the browser needs across frames.
    presets: PresetUi,
    /// Where the keyboard is: a card, and a parameter inside it. Transient, like the text
    /// buffers: it is not a parameter and nothing durable reads it.
    nav: mxm_ui::navigation::State,
}

pub use mxm_preset::PresetUi;

impl MxmFxBucketVerbApp {
    pub fn new(params: Arc<MxmFxBucketVerbParams>, telemetry: Arc<Telemetry>) -> Self {
        let presets = PresetUi::new(params.as_ref());
        Self {
            params,
            telemetry,
            text_entry: HashMap::new(),
            presets,
            nav: mxm_ui::navigation::State::default(),
        }
    }
}

impl mxm_editor::Panel for MxmFxBucketVerbApp {
    fn ui(&mut self, ui: &mut Ui, gui_context: &GuiContext) {
        panel(
            ui,
            &self.params,
            &self.telemetry,
            &gui_context.param_setter(),
            &mut self.text_entry,
            &mut self.presets,
            &mut self.nav,
        );
    }
}

/// The whole editor, as a panel.
pub fn panel(
    ui: &mut Ui,
    params: &MxmFxBucketVerbParams,
    telemetry: &Telemetry,
    setter: &ParamSetter<'_>,
    text_entry: &mut HashMap<&'static str, Option<String>>,
    presets: &mut PresetUi,
    nav: &mut mxm_ui::navigation::State,
) {
    let tokens = &tokens_for(ui);

    // **The room's paths brighten and dim without input, so the frames come without input too.**
    // egui repaints when something happens; a tail decaying is not something egui can see.
    ui.ctx().request_repaint();

    // One question, and both layers suspend on it: the paging renderer's `hold` and the cursor's
    // `inert` both ask whether another surface owns this frame's keyboard.
    let busy = presets.holds_the_keyboard() || text_entry.values().any(Option::is_some);
    mxm_ui::paging::editor::hold(ui.ctx(), busy);
    // **The cursor moves before anything is drawn**, so a navigation arrow is consumed here rather
    // than also walking egui's own focus ring.
    mxm_ui::navigation::paged(ui.ctx(), nav, busy);

    mxm_ui::AppBar::new(crate::NAME).show_with(
        ui,
        tokens,
        |ui| mxm_preset::ui::preset_row(ui, tokens, params, setter, presets),
        |ui| {
            mxm_ui::shell::peak_meter(ui, tokens, &telemetry.meter);
            mxm_ui::shell::zoom_control(ui);
            // §3.1 slot 5: at the left end of the bar's right-hand group, remembered for every MXM
            // editor.
            mxm_ui::shell::editor_theme_control(ui);
        },
    );

    mxm_preset::ui::overlays(ui, tokens, params, setter, presets);

    // The shared renderer derives any navigation below the app bar.
    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(tokens.canvas)
                .inner_margin(egui::Margin::same(SPACE_5 as i8)),
        )
        .show(ui, |ui| {
            let bottom = sections::cards(ui, tokens, params, telemetry, setter, text_entry);
            ui.data_mut(|d| d.insert_temp(content_bottom_id(), bottom + SPACE_5));
        });
}

/// The collection's tokens, unchanged. **No identity accent** (the brief, §7): an effect is told
/// apart by its name in a chain.
fn tokens_for(ui: &Ui) -> Tokens {
    if ui.visuals().dark_mode {
        mxm_ui::DARK
    } else {
        mxm_ui::LIGHT
    }
}

/// The paging items as the editor computes them where the four cards stand side by side, from a
/// context set up as an editor's is, three passes in so the weighted font cuts are bound, for tests,
/// which have no editor `Ui` to hand.
#[cfg(test)]
pub(crate) fn test_items(params: &MxmFxBucketVerbParams) -> Vec<mxm_ui::paging::Item<'static>> {
    items_for(params, false)
}

/// The same where the window splits them, Room free to widen.
#[cfg(test)]
pub(crate) fn split_items(params: &MxmFxBucketVerbParams) -> Vec<mxm_ui::paging::Item<'static>> {
    items_for(params, true)
}

#[cfg(test)]
fn items_for(params: &MxmFxBucketVerbParams, split: bool) -> Vec<mxm_ui::paging::Item<'static>> {
    let ctx = egui::Context::default();
    mxm_ui::typography::apply(&ctx);
    mxm_ui::theme::apply(&ctx);
    let mut items = Vec::new();
    for _ in 0..3 {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            items = sections::page_items(ui, params, split);
        });
        output.textures_delta.clear();
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    use mxm_plugin_test::NoHost;
    use mxm_plugin_test::{keyboard_checks, opening_size, paging_checks, tree_checks};
    use nice_plug::params::InternalParamMut;

    /// Everything a panel is drawn with, rooted nowhere: a layout test must never touch the real
    /// config directory.
    struct Rig {
        params: MxmFxBucketVerbParams,
        telemetry: Telemetry,
        text_entry: HashMap<&'static str, Option<String>>,
        presets: PresetUi,
        nav: mxm_ui::navigation::State,
    }

    impl Rig {
        fn new() -> Self {
            Self::with(MxmFxBucketVerbParams::default())
        }

        fn with(params: MxmFxBucketVerbParams) -> Self {
            let presets = PresetUi::at(crate::preset::Library::at(None), &params);
            Self {
                params,
                telemetry: Telemetry::default(),
                text_entry: HashMap::new(),
                presets,
                nav: mxm_ui::navigation::State::default(),
            }
        }

        fn draw(&mut self, ui: &mut Ui, setter: &ParamSetter<'_>) {
            panel(
                ui,
                &self.params,
                &self.telemetry,
                setter,
                &mut self.text_entry,
                &mut self.presets,
                &mut self.nav,
            );
        }
    }

    fn context() -> egui::Context {
        let ctx = egui::Context::default();
        mxm_ui::theme::apply(&ctx);
        mxm_ui::typography::apply(&ctx);
        ctx.set_theme(egui::ThemePreference::Light);
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        ctx
    }

    fn input(width: f32, height: f32) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width, height),
            )),
            ..Default::default()
        }
    }

    fn reference() -> egui::Vec2 {
        egui::vec2(REFERENCE.0 as f32, REFERENCE.1 as f32)
    }

    /// Straight into a parameter by its normalised value: a check has no host.
    fn normalised<P: InternalParamMut>(param: &P, value: f32) {
        unsafe {
            let _ = param._internal_set_normalized_value(value);
            param._internal_update_smoother(48_000.0, true);
        }
    }

    /// Lays the panel out headlessly at Mix `mix` and returns the context and the bottom of its
    /// content.
    fn lay_out(width: f32, height: f32, mix: f32) -> (egui::Context, f32) {
        let ctx = context();
        let mut rig = Rig::new();
        normalised(&rig.params.mix, rig.params.mix.preview_normalized(mix));
        let host = NoHost;
        let setter = ParamSetter::new(&host);
        for _ in 0..3 {
            let mut output = ctx.run_ui(input(width, height), |ui| rig.draw(ui, &setter));
            output.textures_delta.clear();
        }
        let bottom = ctx
            .memory(|m| m.data.get_temp::<f32>(content_bottom_id()))
            .expect("the panel records where its content ends");
        (ctx, bottom)
    }

    /// What this editor keeps behind a disclosure, opened so the checks see it. Nothing here:
    /// every control is on a card (the brief, §5). A route is drawn once it is present, which is a
    /// parameter: [`reveal_every_route`].
    const REVEAL: fn(&egui::Context) = |_| {};

    /// Every route on every target present, at `amount` (plain, −1…1), as the `‹ modulate ›` menu
    /// would add them one at a time: an absent route draws nothing at all.
    fn reveal_every_route(params: &MxmFxBucketVerbParams, amount: f32) {
        for group in params.routes.each() {
            for source in 0..2 {
                normalised(group.presence_param(source), 1.0);
                let param = group.amount_param(source);
                normalised(param, param.preview_normalized(amount));
            }
        }
    }

    /// Every id the panel binds a control to, and every route's two.
    fn every_id(params: &MxmFxBucketVerbParams) -> Vec<&'static str> {
        let mut ids: Vec<&str> = sections::all_parameters(params)
            .iter()
            .map(|bound| bound.id)
            .collect();
        ids.extend(
            crate::routes::ROUTE_IDS
                .iter()
                .flatten()
                .flat_map(|(amount, presence)| [*amount, *presence]),
        );
        ids
    }

    /// **The editor opens at the quarter-4K budget, hugged**: `REFERENCE` is derived, not typed, and
    /// this holds it.
    #[test]
    fn the_opening_size_is_the_budget_hugged() {
        let mut rig = Rig::new();
        let host = NoHost;
        let setter = ParamSetter::new(&host);
        opening_size::is_the_budget_hugged(reference(), &REVEAL, &mut |ui| rig.draw(ui, &setter));
    }

    /// **The app bar holds in the narrowest window**: its `…` menu whole and nothing drawn over
    /// anything else, from `MINIMUM` up.
    #[test]
    fn the_app_bar_holds_in_the_minimum_window() {
        let mut rig = Rig::new();
        let host = NoHost;
        let setter = ParamSetter::new(&host);
        opening_size::bar_holds_from_the_minimum(
            egui::vec2(MINIMUM.0 as f32, MINIMUM.1 as f32),
            &mut |ui| rig.draw(ui, &setter),
        );
    }

    /// A control whose `navigation::at` scope was forgotten paints exactly as before and is simply
    /// unreachable from the keyboard. Nothing else would say so.
    #[test]
    fn the_keyboard_cursor_reaches_and_operates_every_parameter() {
        let mut rig = Rig::new();
        // Every route present, because an absent one draws nothing at all.
        reveal_every_route(&rig.params, 0.5);
        let host = keyboard_checks::Recorder::default();
        let setter = ParamSetter::new(&host);
        let ids = every_id(&rig.params);
        let items = test_items(&rig.params);
        keyboard_checks::the_cursor_reaches_and_operates(
            reference(),
            &items,
            keyboard_checks::Coverage::Exactly(&ids),
            &REVEAL,
            &host,
            &mut |ui| rig.draw(ui, &setter),
        );
    }

    /// **The pages hold at every scale**: at the opening size and the minimum, at 1× and 2×, in
    /// both themes, every card is reachable, in category order, at or above its floor, never
    /// clipped, and rows end level (`paging_checks::verify`). **And in a laptop's window, no page
    /// scrolls** (the check's own rule, at least 700 × 760 at 1×), where the cards split onto pages
    /// and Room widens: a MacBook's, 1440 × 780 as the platform check measured it under macOS's
    /// menu bar and title bar (2026-12-01), a 1920 × 1080 laptop's at 125 % under Windows' taskbar,
    /// a 1280-point one, and the narrowest the rule covers. The items are a split window's, so Room's
    /// ceiling is the width it may widen to.
    #[test]
    fn the_pages_hold_at_one_and_two_times() {
        let mut rig = Rig::new();
        let host = NoHost;
        let setter = ParamSetter::new(&host);
        let items = split_items(&rig.params);
        paging_checks::verify(
            &items,
            &[
                reference(),
                egui::vec2(MINIMUM.0 as f32, MINIMUM.1 as f32),
                egui::vec2(1440.0, 780.0),
                egui::vec2(1536.0, 786.0),
                egui::vec2(1280.0, 760.0),
                egui::vec2(700.0, 760.0),
            ],
            |ui| rig.draw(ui, &setter),
        );
    }

    /// **Room widens only where the cards are split**: at the opening size it is its floor, and in
    /// a MacBook's window, its cards on pages, it takes the width its page leaves, two route stacks
    /// a line, and the page holds it without scrolling.
    #[test]
    fn room_widens_only_where_the_cards_are_split() {
        let floor = test_items(&MxmFxBucketVerbParams::default())[0].card.floor;
        let (ctx, _) = lay_out(
            REFERENCE.0 as f32,
            REFERENCE.1 as f32,
            crate::params::DEFAULT_MIX,
        );
        let room = paging_checks::all_rects(&ctx, 1)[0];
        assert!(
            (room.width() - floor).abs() < 0.75,
            "Room is {:.1} wide at the opening size; its floor is {floor:.1}",
            room.width()
        );
        let (ctx, _) = lay_out(1440.0, 780.0, crate::params::DEFAULT_MIX);
        let report = mxm_ui::paging::editor::report(&ctx).expect("the panel pages");
        assert!(report.plan.pages.len() > 1, "{report:?}");
        assert!(!report.scrolling, "Room's page scrolls: {report:?}");
        let room = paging_checks::all_rects(&ctx, 1)[0];
        assert!(
            room.width() > floor + 100.0,
            "Room stayed {:.1} wide on a split page: {report:?}",
            room.width()
        );
    }

    /// **The panel fits the window it opens at**, with no more than a row's slack.
    #[test]
    fn the_panel_fits_the_editor() {
        let (_, used) = lay_out(
            REFERENCE.0 as f32,
            REFERENCE.1 as f32,
            crate::params::DEFAULT_MIX,
        );
        eprintln!("the panel needs {used} points of height");
        assert!(
            used <= REFERENCE.1 as f32,
            "the panel needs {used} points of height in a {} point window; it will be clipped",
            REFERENCE.1
        );
        assert!(
            used > REFERENCE.1 as f32 - 40.0,
            "the panel needs only {used} points in a {} point window; the window is taller than it has to be",
            REFERENCE.1
        );
    }

    /// **The brief's §6: one bar-less page while the cards fit**, and at the opening size they do:
    /// one page, all four cards on one row, left to right in signal order.
    #[test]
    fn the_opening_size_is_one_page_of_four_cards_in_a_row() {
        let (ctx, _) = lay_out(
            REFERENCE.0 as f32,
            REFERENCE.1 as f32,
            crate::params::DEFAULT_MIX,
        );
        let report = mxm_ui::paging::editor::report(&ctx).expect("the panel pages");
        assert_eq!(report.plan.pages.len(), 1, "{report:?}");
        let rects = paging_checks::all_rects(&ctx, sections::TITLES.len());
        for pair in rects.windows(2) {
            assert!(
                (pair[0].top() - pair[1].top()).abs() < 0.75 && pair[0].right() <= pair[1].left(),
                "the cards are not one row in signal order: {rects:?}"
            );
        }
    }

    /// The Off state is a *layout* no-op: the display changes what it paints, never how much room
    /// it takes, or the window would reflow when Mix reached zero.
    #[test]
    fn switching_off_does_not_move_anything() {
        let (_, engaged) = lay_out(
            REFERENCE.0 as f32,
            REFERENCE.1 as f32,
            crate::params::DEFAULT_MIX,
        );
        let (_, off) = lay_out(REFERENCE.0 as f32, REFERENCE.1 as f32, 0.0);
        assert!(
            (engaged - off).abs() < 0.5,
            "the panel is {engaged} points engaged and {off} off; the Off state must not reflow"
        );
    }

    /// Every word the panel paints, with the box it landed in, read off egui's own shape list
    /// (`MXM_DUMP=1` prints them): a panel can allocate the right height and paint nothing into
    /// it, which is what an empty editor *is*.
    fn painted(width: f32, height: f32, mix: f32) -> Vec<(String, egui::Rect)> {
        let ctx = context();
        let mut rig = Rig::new();
        normalised(&rig.params.mix, rig.params.mix.preview_normalized(mix));
        let host = NoHost;
        let setter = ParamSetter::new(&host);
        let mut found = Vec::new();
        for pass in 0..3 {
            let mut output = ctx.run_ui(input(width, height), |ui| rig.draw(ui, &setter));
            if pass == 2 {
                for clipped in &output.shapes {
                    collect(&clipped.shape, &mut found);
                }
            }
            output.textures_delta.clear();
        }
        found
    }

    fn collect(shape: &egui::epaint::Shape, out: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::epaint::Shape::Text(text) => {
                let r = text.galley.rect.translate(text.pos.to_vec2());
                if std::env::var("MXM_DUMP").is_ok() {
                    eprintln!(
                        "{:>8.1},{:>7.1} {:>6.1}x{:<6.1} {:?}",
                        r.left(),
                        r.top(),
                        r.width(),
                        r.height(),
                        text.galley.text()
                    );
                }
                out.push((text.galley.text().to_owned(), r));
            }
            egui::epaint::Shape::Vec(shapes) => {
                for shape in shapes {
                    collect(shape, out);
                }
            }
            _ => {}
        }
    }

    /// **The editor draws its controls**, each by its own painted label, and the four cards'
    /// titles: the difference between a laid-out panel and a visible one.
    #[test]
    fn the_panel_paints_every_card_and_every_control() {
        let words: Vec<String> = painted(
            REFERENCE.0 as f32,
            REFERENCE.1 as f32,
            crate::params::DEFAULT_MIX,
        )
        .into_iter()
        .map(|(text, _)| text)
        .collect();
        assert!(!words.is_empty(), "the panel painted no text at all");
        let count = |w: &str| words.iter().filter(|x| *x == w).count();
        for expected in sections::TITLES.iter().copied().chain([
            "Size", "Ratio", "Couple", "Decay", "Sign", "Minus", "Plus", "1024", "3328", "4096",
            "Filter", "Tracking", "Fixed", "Bias", "Drive", "Tone", "Spread", "Wobble", "Rate",
            "Mix", "A", "B",
        ]) {
            assert!(
                count(expected) >= 1,
                "the editor never painted {expected:?}; it painted {words:?}"
            );
        }
        // Each line's six taps by number, its Level and its Pan: twice each, A's and B's.
        for expected in ["1", "2", "3", "4", "5", "6", "Level", "Pan"] {
            assert!(
                count(expected) >= 2,
                "{expected:?} painted {} times: {words:?}",
                count(expected)
            );
        }
        // The display's delays in force, at Init's 50 ms and φ.
        assert!(
            words.iter().any(|w| w == "A 50.0 ms   B 30.9 ms"),
            "the display names the delays in force: {words:?}"
        );
        assert!(!words.iter().any(|w| w == "Off"), "Init is not Off");
        // The movement (the brief, §12): the two LFOs' rows, the tap motion, and every target's
        // `‹ modulate ›` line under its card.
        for expected in ["LFO 1", "LFO 2", "Shape", "Motion", "Smooth"] {
            assert!(
                count(expected) >= 1,
                "the editor never painted {expected:?}; it painted {words:?}"
            );
        }
        assert!(
            count("Rate") >= 4,
            "Wobble's, both LFOs' and the tap motion's Rate: {words:?}"
        );
    }

    /// **Every route revealed paints a row per source under each target**, each named by its
    /// source alone. In a window that holds the four cards side by side even so: Room, every route
    /// revealed, is 1467 points tall, and a shorter window splits the cards onto pages.
    #[test]
    fn every_route_paints_its_row_under_its_target() {
        let ctx = context();
        let mut rig = Rig::new();
        reveal_every_route(&rig.params, -1.0);
        let host = NoHost;
        let setter = ParamSetter::new(&host);
        let mut words = Vec::new();
        for pass in 0..3 {
            let mut output = ctx.run_ui(input(1600.0, 1600.0), |ui| rig.draw(ui, &setter));
            if pass == 2 {
                for clipped in &output.shapes {
                    collect(&clipped.shape, &mut words);
                }
            }
            output.textures_delta.clear();
        }
        let count = |w: &str| words.iter().filter(|(x, _)| x == w).count();
        // Each LFO's row under each of the ten targets, its name on the Movement card besides.
        for source in mxm_fx_bucket_verb_dsp::routing::SOURCE_NAMES {
            assert!(
                count(source) >= 10,
                "{source} painted {} times: {words:?}",
                count(source)
            );
        }
        assert!(count("-100 %") >= 20, "every row reads its depth");
    }

    /// **Off is said in words** (the brief, §11), at the display's corner: two channels, never hue
    /// alone.
    #[test]
    fn off_paints_its_badge() {
        let words = painted(REFERENCE.0 as f32, REFERENCE.1 as f32, 0.0);
        assert!(
            words.iter().any(|(w, _)| w == "Off"),
            "Mix at zero painted no Off badge"
        );
    }

    /// **No label is squeezed into a column of letters**: a control given too little width wraps
    /// its name one character per line, and the row still reports a sensible height.
    #[test]
    fn no_painted_label_is_wrapped_into_a_column_of_letters() {
        for (text, rect) in painted(
            REFERENCE.0 as f32,
            REFERENCE.1 as f32,
            crate::params::DEFAULT_MIX,
        ) {
            if text.chars().count() < 2 {
                continue;
            }
            assert!(
                rect.height() <= 3.0 * rect.width().max(1.0),
                "{text:?} was painted {:.1} wide and {:.1} tall: squeezed into a column of letters",
                rect.width(),
                rect.height()
            );
        }
    }

    /// Nothing is painted outside the window it opens at: the other axis from the fit test.
    #[test]
    fn nothing_is_painted_outside_the_reference_window() {
        let (w, h) = (REFERENCE.0 as f32, REFERENCE.1 as f32);
        for (text, rect) in painted(w, h, crate::params::DEFAULT_MIX) {
            assert!(
                rect.right() <= w && rect.bottom() <= h && rect.left() >= 0.0,
                "{text:?} was painted at {rect:?}, outside the {w} x {h} window"
            );
        }
    }

    /// The window sizes a host may give the editor, far narrower and far wider than it opens at.
    #[test]
    fn the_panel_draws_at_every_window_size_a_host_may_give_it() {
        for (w, h) in [
            (MINIMUM.0 as f32, MINIMUM.1 as f32),
            (200.0, 150.0),
            (REFERENCE.0 as f32, REFERENCE.1 as f32),
            (3000.0, 2000.0),
            (640.0, 1400.0),
            (1900.0, 300.0),
        ] {
            let words = painted(w, h, crate::params::DEFAULT_MIX);
            assert!(!words.is_empty(), "nothing was painted at {w} x {h}");
        }
    }

    /// The window's floor is **one card**, the widest, because the cards wrap.
    #[test]
    fn the_minimum_window_holds_the_widest_card() {
        let cards: Vec<_> = test_items(&MxmFxBucketVerbParams::default())
            .iter()
            .map(|item| item.card)
            .collect();
        let floor = mxm_ui::flow::minimum_width(&cards) + 2.0 * SPACE_5;
        assert!(
            MINIMUM.0 as f32 >= floor,
            "the window may shrink to {} points and the widest card needs {floor}",
            MINIMUM.0
        );
        assert!(
            MINIMUM.0 as f32 <= floor + 40.0,
            "the minimum is {} points where the widest card needs {floor}",
            MINIMUM.0
        );
    }

    /// Every continuous parameter, for the states that take them all to one end: the routes'
    /// amounts too.
    fn floats(params: &MxmFxBucketVerbParams) -> Vec<&FloatParam> {
        let mut out = vec![
            &params.size,
            &params.ratio,
            &params.couple,
            &params.decay,
            &params.bias,
            &params.spread,
            &params.tone,
            &params.drive,
            &params.wobble,
            &params.rate,
            &params.mix,
            &params.a_level,
            &params.b_level,
            &params.a_pan,
            &params.b_pan,
            &params.lfo1.rate,
            &params.lfo2.rate,
            &params.tap_motion,
            &params.tap_rate,
            &params.tap_smooth,
        ];
        out.extend(params.taps(0));
        out.extend(params.taps(1));
        for group in params.routes.each() {
            out.extend([group.amount_param(0), group.amount_param(1)]);
        }
        out
    }

    /// Every switch, for the states that sweep them: the syncs and the routes' presences.
    fn switches(params: &MxmFxBucketVerbParams) -> Vec<&BoolParam> {
        let mut out = vec![
            &params.size_sync,
            &params.rate_sync,
            &params.lfo1.sync,
            &params.lfo2.sync,
            &params.tap_sync,
        ];
        for group in params.routes.each() {
            out.extend([group.presence_param(0), group.presence_param(1)]);
        }
        out
    }

    /// The taps' levels in force a moving room would report: each fader moved, some to the ends.
    fn moving_levels(step: usize) -> [[f32; mxm_fx_bucket_verb_dsp::TAPS]; 2] {
        std::array::from_fn(|line| {
            std::array::from_fn(|t| ((line * 6 + t + step) % 7) as f32 / 6.0)
        })
    }

    /// **The panel drawn across the whole parameter space**: a panic inside a plugin's editor takes
    /// the host down with it, so every control is swept over its travel, every switch through its
    /// options, and the ring through its extremes, and the panel drawn at each.
    #[test]
    fn the_panel_draws_at_every_setting_of_every_control() {
        let ctx = context();
        let mut rig = Rig::new();
        let host = NoHost;
        let setter = ParamSetter::new(&host);
        for step in 0..=20 {
            let v = step as f32 / 20.0;
            for param in floats(&rig.params) {
                normalised(param, v);
            }
            normalised(&rig.params.sign, (step % 2) as f32);
            normalised(&rig.params.filter, ((step / 2) % 2) as f32);
            normalised(&rig.params.chip, (step % 3) as f32 / 2.0);
            for (k, switch) in switches(&rig.params).into_iter().enumerate() {
                normalised(switch, (((step + k) / 3) % 2) as f32);
            }
            normalised(&rig.params.lfo1.shape, (step % 7) as f32 / 6.0);
            normalised(&rig.params.lfo2.shape, ((step + 3) % 7) as f32 / 6.0);
            rig.telemetry
                .publish_levels((step % 3 != 0).then(|| moving_levels(step)));
            rig.telemetry.publish_tempo(if step % 5 == 0 {
                None
            } else {
                Some(60.0 + 10.0 * step as f64)
            });
            rig.telemetry
                .publish_sample_rate([44_100.0, 48_000.0, 96_000.0, 192_000.0][step % 4]);
            rig.telemetry.publish_ring(match step % 4 {
                0 => 0.0,
                1 => 1e-9,
                2 => 1.0,
                _ => 40.0,
            });
            let mut output = ctx.run_ui(input(REFERENCE.0 as f32, REFERENCE.1 as f32), |ui| {
                rig.draw(ui, &setter)
            });
            output.textures_delta.clear();
        }
    }

    /// Takes `params` and the telemetry to one state of the structural-state matrix: the ring, the
    /// tempo and the host's rate the display and the synced knobs read, and the taps' levels in
    /// force (`moving`).
    fn enter(params: &MxmFxBucketVerbParams, state: &str) -> (f32, Option<f64>, f32) {
        use crate::params::{ChipChoice, SignChoice};
        let set_plain =
            |param: &FloatParam, plain: f32| normalised(param, param.preview_normalized(plain));
        match state {
            "every control at its top, ringing" => {
                floats(params).into_iter().for_each(|p| normalised(p, 1.0));
                normalised(&params.sign, 1.0);
                normalised(&params.filter, 1.0);
                normalised(&params.chip, 1.0);
                (40.0, None, 48_000.0)
            }
            "every control at its bottom, Off" => {
                floats(params).into_iter().for_each(|p| normalised(p, 0.0));
                normalised(&params.chip, 0.0);
                (0.0, None, 48_000.0)
            }
            // A row's reading at its widest: signed and every digit.
            "every route revealed at full negative depth" => {
                reveal_every_route(params, -1.0);
                (0.5, None, 48_000.0)
            }
            "every route revealed, the taps moving" => {
                reveal_every_route(params, 0.37);
                set_plain(&params.tap_motion, 1.0);
                normalised(&params.lfo1.shape, 1.0);
                normalised(&params.lfo2.shape, 4.0 / 6.0);
                (0.5, None, 48_000.0)
            }
            "two corridors, Sign Plus" => {
                set_plain(&params.couple, 0.0);
                normalised(
                    &params.sign,
                    params.sign.preview_normalized(SignChoice::Plus),
                );
                (0.5, None, 48_000.0)
            }
            "the smallest room clamped at 44.1 kHz" => {
                set_plain(&params.size, crate::params::MIN_SIZE_S);
                normalised(
                    &params.chip,
                    params.chip.preview_normalized(ChipChoice::S4096),
                );
                set_plain(&params.ratio, crate::params::MAX_RATIO);
                (1e-4, None, 44_100.0)
            }
            "the longest line at 192 kHz" => {
                set_plain(&params.size, crate::params::MAX_SIZE_S);
                set_plain(&params.ratio, crate::params::MIN_RATIO);
                set_plain(&params.spread, 2.0);
                (0.01, None, 192_000.0)
            }
            "synced with no host tempo" => {
                switches(params)
                    .into_iter()
                    .take(5)
                    .for_each(|s| normalised(s, 1.0));
                (0.1, None, 48_000.0)
            }
            "synced to a host tempo" => {
                switches(params)
                    .into_iter()
                    .take(5)
                    .for_each(|s| normalised(s, 1.0));
                (0.1, Some(120.0), 48_000.0)
            }
            _ => (0.0, None, 48_000.0),
        }
    }

    /// The states that change what a card holds or paints: what a synced knob reads, its free
    /// value or a division of the host's tempo; and what the display paints, every control at its
    /// top with the ring overdriven, everything at its bottom and Off, the two corridors under
    /// Plus with no inverted return, a room the clamps hold, and the longest line.
    const STATES: [&str; 10] = [
        "init",
        "every control at its top, ringing",
        "every control at its bottom, Off",
        "two corridors, Sign Plus",
        "the smallest room clamped at 44.1 kHz",
        "the longest line at 192 kHz",
        "synced with no host tempo",
        "synced to a host tempo",
        "every route revealed at full negative depth",
        "every route revealed, the taps moving",
    ];

    /// Whether a state's room is running with the taps moving, so the display reads levels in
    /// force from telemetry.
    fn levels_of(state: &str) -> Option<[[f32; mxm_fx_bucket_verb_dsp::TAPS]; 2]> {
        state.ends_with("the taps moving").then(|| moving_levels(2))
    }

    /// **Every card passes the tree checks in every state** (`tree_checks::card`): its computed
    /// floor holds its content with nothing painted outside the card, the content floor is exact,
    /// the height its tree states is the height it draws, and every leaf stays in its own room.
    #[test]
    fn every_card_passes_the_tree_checks_in_every_state() {
        for state in STATES {
            let params = MxmFxBucketVerbParams::default();
            let (ring, tempo, sample_rate) = enter(&params, state);
            // Each card at its floor, and Room again as wide as a split page lets it grow, its
            // routes two a line.
            let mut floors: Vec<(usize, f32)> = test_items(&params)
                .iter()
                .enumerate()
                .map(|(index, item)| (index, item.card.floor))
                .collect();
            floors.extend(
                split_items(&params)[0]
                    .card
                    .ceiling
                    .map(|ceiling| (0, ceiling)),
            );
            let host = NoHost;
            let setter = ParamSetter::new(&host);
            for (index, floor) in floors {
                let mut text_entry = HashMap::new();
                let mut live = sections::Live {
                    params: &params,
                    setter: &setter,
                    text_entry: &mut text_entry,
                    ring,
                    tempo,
                    sample_rate,
                    levels: levels_of(state),
                };
                tree_checks::card(
                    &|_| {},
                    state,
                    sections::TITLES[index],
                    floor,
                    &|ui| sections::card(ui, index, &params),
                    &mut |ui, leaf, rect| {
                        sections::paint(ui, &mxm_ui::LIGHT, leaf, rect, &mut live);
                    },
                );
            }
        }
    }

    /// Every page at the opening size, light and dark, for review:
    /// `$CARGO_TARGET_DIR/layout-tree/mxm-fx-bucket-verb/<tag>/`, where `MXM_PICTURES` names the tag,
    /// Init and, beside it, Off, the two corridors under Plus, every route revealed with the taps
    /// moving (and again in a window tall enough for every row), and every rate synced; then Init
    /// and every route revealed in a MacBook's window, the cards split.
    ///
    /// `MXM_PICTURES=p5 cargo test -p mxm-fx-bucket-verb --lib tree_pictures -- --ignored`
    #[test]
    #[ignore = "renders through wgpu; run by hand"]
    fn tree_pictures() {
        let tag = std::env::var("MXM_PICTURES").unwrap_or_else(|_| "after".to_owned());
        let target = std::env::var_os("CARGO_TARGET_DIR").map_or_else(
            || std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"),
            std::path::PathBuf::from,
        );
        let root = target.join("layout-tree/mxm-fx-bucket-verb").join(tag);
        // Every route revealed is taller than the opening size, which scrolls it: a tall window
        // shows each row too.
        let tall = egui::vec2(REFERENCE.0 as f32, 1500.0);
        for (name, state, size) in [
            ("init", "init", reference()),
            ("off", "every control at its bottom, Off", reference()),
            ("corridors", "two corridors, Sign Plus", reference()),
            (
                "moving",
                "every route revealed, the taps moving",
                reference(),
            ),
            ("moving-tall", "every route revealed, the taps moving", tall),
            // A MacBook's window: the cards on two pages, Room widened on the first.
            ("macbook", "init", egui::vec2(1440.0, 780.0)),
            (
                "macbook-moving",
                "every route revealed, the taps moving",
                egui::vec2(1440.0, 780.0),
            ),
            ("synced", "synced to a host tempo", reference()),
        ] {
            let mut rig = Rig::new();
            let (ring, tempo, rate) = enter(&rig.params, state);
            rig.telemetry.publish_tempo(tempo);
            rig.telemetry.publish_sample_rate(rate);
            rig.telemetry.publish_levels(levels_of(state));
            let host = NoHost;
            let setter = ParamSetter::new(&host);
            let dir = root.join(name);
            tree_checks::pictures(&|_| {}, size, &dir, &mut |ui| {
                // The ring is cleared by each frame's read; a picture shows the room playing.
                rig.telemetry
                    .publish_ring(ring.max(if name == "off" { 0.0 } else { 0.05 }));
                rig.draw(ui, &setter)
            });
            for entry in std::fs::read_dir(&dir).expect("pictures written").flatten() {
                println!("LOOK: {}", entry.path().display());
            }
        }
    }
}
