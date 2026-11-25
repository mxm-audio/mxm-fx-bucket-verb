//! A hand on every control, through the shipped panel.
//!
//! mxm-bucket-delay's lesson (2026-09-06): a host vanished while its tap faders were being played
//! with, which is what a panic inside a plugin's editor looks like from outside. The editor's own
//! tests paint the panel at every setting of every control; what they cannot do is **interact**. A
//! drag runs the gesture path (`begin_set_parameter`, a run of `set_parameter_normalized`,
//! `end_set_parameter`), the drag tracking and the host's answers coming back, so this file puts a
//! pointer on every control and moves it, in both themes, and holds every gesture to its end.

use std::collections::HashMap;
use std::sync::Mutex;

use egui::{ThemePreference, vec2};
use mxm_fx_bucket_verb::editor::{self, PresetUi};
use mxm_fx_bucket_verb::params::MxmFxBucketVerbParams;
use mxm_fx_bucket_verb::telemetry::Telemetry;
use nice_plug::prelude::*;

/// A host that applies what the editor asks for, as the real one does — so a drag actually moves
/// the parameter and the next frame draws the moved value.
#[derive(Default)]
struct ApplyingHost(Mutex<Vec<&'static str>>);

impl nice_plug::context::gui::GuiContextInner for ApplyingHost {
    // A test double has no host to ask for a restart (nice-plug 0.4).
    fn request_restart(&self) {}
    fn plugin_api(&self) -> PluginApi {
        PluginApi::Clap
    }
    unsafe fn raw_begin_set_parameter(&self, _param: nice_plug::params::internals::ParamPtr) {
        self.0.lock().unwrap().push("begin");
    }
    unsafe fn raw_set_parameter_normalized(
        &self,
        param: nice_plug::params::internals::ParamPtr,
        value: f32,
    ) {
        self.0.lock().unwrap().push("set");
        unsafe {
            param._internal_set_normalized_value(value);
        }
    }
    unsafe fn raw_end_set_parameter(&self, _param: nice_plug::params::internals::ParamPtr) {
        self.0.lock().unwrap().push("end");
    }
    fn get_state(&self) -> PluginState {
        PluginState {
            version: String::new(),
            params: Default::default(),
            fields: Default::default(),
        }
    }
    fn set_state(&self, _: PluginState) {}
}

/// Drags every control the panel draws, one at a time, in both themes, at the opening size.
/// The editor's opening size (`editor::REFERENCE`), where all four cards are on one page.
const SIZE: egui::Vec2 = vec2(1471.0, 689.0);

/// With every route revealed the cards are taller than the opening size: a canvas that holds them
/// all on one page, so every route's slider and remove is under the sweep.
const REVEALED: egui::Vec2 = vec2(1600.0, 1400.0);

/// Every route on every target present, at a depth, as the `‹ modulate ›` menu would add them.
fn reveal_every_route(params: &MxmFxBucketVerbParams) {
    use nice_plug::params::InternalParamMut;
    for group in params.routes.each() {
        for source in 0..2 {
            unsafe {
                let _ = group
                    .presence_param(source)
                    ._internal_set_normalized_value(1.0);
                let _ = group
                    .amount_param(source)
                    ._internal_set_normalized_value(0.3);
            }
        }
    }
}

#[test]
fn dragging_every_control_through_the_shipped_panel_is_survivable() {
    for (theme, revealed) in [
        (ThemePreference::Light, false),
        (ThemePreference::Dark, false),
        (ThemePreference::Light, true),
        (ThemePreference::Dark, true),
    ] {
        let size = if revealed { REVEALED } else { SIZE };
        let params = MxmFxBucketVerbParams::default();
        if revealed {
            reveal_every_route(&params);
        }
        let telemetry = Telemetry::default();
        let host = ApplyingHost::default();
        let mut text_entry = HashMap::new();
        let mut presets = PresetUi::at(mxm_fx_bucket_verb::preset::Library::at(None), &params);
        let mut nav = mxm_ui::navigation::State::default();

        let mut harness = egui_kittest::Harness::builder()
            .with_size(size)
            .build_ui(|ui| {
                mxm_ui::theme::apply(ui.ctx());
                mxm_ui::typography::apply(ui.ctx());
                ui.ctx().set_theme(theme);
                editor::panel(
                    ui,
                    &params,
                    &telemetry,
                    &ParamSetter::new(&host),
                    &mut text_entry,
                    &mut presets,
                    &mut nav,
                );
            });

        // **Fixed steps, never `run`.** The panel requests a repaint every frame (the room's
        // paths dim with a decaying tail, which egui cannot see coming), so "settled" never
        // arrives and `run` gives up at its step cap.
        harness.run_steps(3);

        // The panel is drawn; now sweep a pointer across the whole of it, pressing and dragging,
        // which lands on every control in turn without needing to know where any of them is.
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        let mut y = 90.0;
        while y < rect.bottom() {
            let mut x = 20.0;
            while x < rect.right() {
                let at = egui::pos2(x, y);
                harness
                    .input_mut()
                    .events
                    .push(egui::Event::PointerMoved(at));
                harness.input_mut().events.push(egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                });
                harness.step();
                // A drag: up, down, and well past the control's own travel in both directions.
                for dy in [-40.0f32, 80.0, -200.0, 400.0] {
                    let to = egui::pos2(x, y + dy);
                    harness
                        .input_mut()
                        .events
                        .push(egui::Event::PointerMoved(to));
                    harness.step();
                }
                harness.input_mut().events.push(egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::default(),
                });
                harness.step();
                x += 44.0;
            }
            y += 40.0;
        }

        // The host saw gestures, and every one of them is closed: an unclosed gesture leaves a
        // DAW's automation lane latched, which is silent until somebody records over it.
        let seen = host.0.lock().unwrap().clone();
        let begins = seen.iter().filter(|e| **e == "begin").count();
        let ends = seen.iter().filter(|e| **e == "end").count();
        assert!(begins > 0, "{theme:?}: no control was actually dragged");
        assert_eq!(
            begins, ends,
            "{theme:?}, routes revealed {revealed}: {begins} gestures began, {ends} ended"
        );
    }
}
