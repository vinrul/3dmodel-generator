//! Headless interaction tests for the custom Dark Studio Pro controls.
//!
//! These drive `egui::Context` with synthetic pointer events so the stepper's
//! press/commit contract is verified independently of window automation.

use egui::{Event, PointerButton, Pos2, RawInput, Rect, Vec2};
use hf_ui::{apply_theme, hf_stepper, StepperConfig, ThemeTokens, WidgetResponse};

const SCREEN: Vec2 = Vec2::new(400.0, 200.0);
const UP_ARROW_CENTER: Pos2 = Pos2::new(380.0, 15.0);
const VALUE_CENTER: Pos2 = Pos2::new(120.0, 15.0);

fn raw_input(time: f64, events: Vec<Event>) -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)),
        time: Some(time),
        events,
        ..Default::default()
    }
}

fn ready_context() -> egui::Context {
    let ctx = egui::Context::default();
    apply_theme(&ctx, &ThemeTokens::default());
    // The custom "mono" family is bound on the pass after `set_fonts`.
    let _ = ctx.run(raw_input(0.0, Vec::new()), |_| {});
    ctx
}

fn frame(ctx: &egui::Context, time: f64, events: Vec<Event>, value: &mut f32) -> WidgetResponse {
    let mut response = WidgetResponse::NONE;
    let theme = ThemeTokens::default();
    let _ = ctx.run(raw_input(time, events), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            response = hf_stepper(
                ui,
                &theme,
                value,
                StepperConfig {
                    label: None,
                    range: 2.0..=85.0,
                    step: 1.0,
                    default_value: 30.0,
                    suffix: "thn",
                    decimals: 0,
                },
            );
        });
    });
    response
}

#[test]
fn stepper_up_click_steps_once_and_commits_on_release() {
    let ctx = ready_context();
    let mut value = 40.0_f32;

    frame(&ctx, 0.1, Vec::new(), &mut value);
    assert_eq!(value, 40.0);

    let press = vec![
        Event::PointerMoved(UP_ARROW_CENTER),
        Event::PointerButton {
            pos: UP_ARROW_CENTER,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::default(),
        },
    ];
    let pressed = frame(&ctx, 0.2, press, &mut value);
    assert_eq!(value, 41.0, "a press on ▲ must step exactly once");
    assert!(pressed.changed);
    assert!(!pressed.committed, "commit happens on release");

    let release = vec![Event::PointerButton {
        pos: UP_ARROW_CENTER,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::default(),
    }];
    let released = frame(&ctx, 0.3, release, &mut value);
    assert_eq!(value, 41.0);
    assert!(
        released.committed,
        "releasing the ▲ click must commit one undo snapshot"
    );
}

#[test]
fn stepper_hold_auto_repeats_only_after_the_initial_delay() {
    let ctx = ready_context();
    let mut value = 40.0_f32;

    frame(&ctx, 0.1, Vec::new(), &mut value);
    let press = vec![
        Event::PointerMoved(UP_ARROW_CENTER),
        Event::PointerButton {
            pos: UP_ARROW_CENTER,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::default(),
        },
    ];
    frame(&ctx, 0.2, press, &mut value);
    assert_eq!(value, 41.0);

    // Still held, but inside the 350 ms delay: no repeat yet.
    frame(&ctx, 0.3, Vec::new(), &mut value);
    frame(&ctx, 0.4, Vec::new(), &mut value);
    assert_eq!(value, 41.0);

    // Once the delay elapses a repeat fires at most every 60 ms.
    frame(&ctx, 0.6, Vec::new(), &mut value);
    assert_eq!(value, 42.0);
    frame(&ctx, 0.66, Vec::new(), &mut value);
    assert_eq!(value, 43.0);

    let release = vec![Event::PointerButton {
        pos: UP_ARROW_CENTER,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::default(),
    }];
    let released = frame(&ctx, 0.72, release, &mut value);
    assert!(released.committed);
}

#[test]
fn stepper_right_click_resets_to_default() {
    let ctx = ready_context();
    let mut value = 70.0_f32;

    frame(&ctx, 0.1, Vec::new(), &mut value);
    let press = vec![
        Event::PointerMoved(VALUE_CENTER),
        Event::PointerButton {
            pos: VALUE_CENTER,
            button: PointerButton::Secondary,
            pressed: true,
            modifiers: egui::Modifiers::default(),
        },
    ];
    frame(&ctx, 0.2, press, &mut value);
    let release = vec![Event::PointerButton {
        pos: VALUE_CENTER,
        button: PointerButton::Secondary,
        pressed: false,
        modifiers: egui::Modifiers::default(),
    }];
    let released = frame(&ctx, 0.3, release, &mut value);

    assert!(released.committed, "right-click reset is a discrete commit");
    assert_eq!(value, 30.0);
}

#[test]
fn decal_canvas_updates_during_drag_and_commits_once_on_release() {
    let ctx = ready_context();
    let theme = ThemeTokens::default();
    let mut decal = hf_core::LogoDecal::default();
    let mut draw = |time, events| {
        let mut response = WidgetResponse::NONE;
        let _ = ctx.run(raw_input(time, events), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .drag_to_scroll(false)
                    .show(ui, |ui| {
                        response =
                            hf_ui::hf_decal_canvas(ui, &theme, "test_logo", &mut decal, None);
                    });
            });
        });
        (response, decal.offset_x, decal.offset_y)
    };

    let start = Pos2::new(100.0, 90.0);
    let end = Pos2::new(130.0, 75.0);
    draw(0.10, vec![Event::PointerMoved(start)]);
    draw(
        0.20,
        vec![Event::PointerButton {
            pos: start,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    let (moving, x, y) = draw(0.30, vec![Event::PointerMoved(end)]);
    assert!(moving.changed && !moving.committed);
    assert!(x > 0.30 && y < -0.10);
    let (released, final_x, final_y) = draw(
        0.40,
        vec![Event::PointerButton {
            pos: end,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert!(released.committed);
    assert_eq!([x, y], [final_x, final_y]);
    let reverse = |pos, pressed| Event::PointerButton {
        pos, button: PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE,
    };
    let (quick, x, y) = draw(0.50, vec![reverse(end, true), Event::PointerMoved(start), reverse(start, false)]);
    assert!(quick.changed && quick.committed);
    assert!(x.abs() < 0.001 && y.abs() < 0.001);
}

#[test]
fn modal_buttons_and_escape_work_above_backdrop() {
    use std::collections::HashMap;
    use hf_core::{GeneratorKind, GeneratorPayload, HumanParams, ProjectFile};
    use hf_ui::{draw_studio, ModalChoice, StudioContext, StudioUiState, ViewportStats};

    let ctx = ready_context();
    let theme = ThemeTokens::default();
    let mut project = ProjectFile::new("Test", GeneratorPayload::Human(HumanParams::default()));
    let logos = HashMap::new();

    let run_studio = |time: f64,
                      events: Vec<Event>,
                      state: &mut StudioUiState,
                      project: &mut ProjectFile| {
        let mut actions = hf_ui::UiActions::default();
        let mut raw = raw_input(time, events);
        raw.screen_rect = Some(egui::Rect::from_min_size(Pos2::ZERO, egui::Vec2::new(1280.0, 800.0)));
        let _ = ctx.run(raw, |ctx| {
            let studio = StudioContext {
                active_generator: GeneratorKind::Human,
                presets: &[],
                recent_projects: &[],
                current_path: None,
                stats: ViewportStats::default(),
                is_rigged: true,
                timeline_clips: &[],
                templates: &[],
                logo_previews: &logos,
                can_undo: false,
                can_redo: false,
                has_unsaved_changes: true,
                has_recovery: false,
                recovery: None,
                blender_path: None,
                autosave_interval_secs: 60,
            };
            actions = draw_studio(ctx, &theme, state, project, studio);
        });
        actions
    };

    // 1. Unsaved modal: clicking "Simpan" (left button inside centered 410px modal) must NOT be swallowed by backdrop
    let mut state = StudioUiState::default();
    state.unsaved_modal_open = true;
    run_studio(0.10, Vec::new(), &mut state, &mut project);
    // Modal is centered at (640, 400); "Simpan" button sits near left-bottom of modal (~x=505, y=430)
    let simpan_pos = Pos2::new(500.0, 430.0);
    run_studio(0.15, vec![Event::PointerMoved(simpan_pos)], &mut state, &mut project);
    run_studio(
        0.20,
        vec![Event::PointerButton {
            pos: simpan_pos,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }],
        &mut state,
        &mut project,
    );
    let act = run_studio(
        0.25,
        vec![Event::PointerButton {
            pos: simpan_pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
        &mut state,
        &mut project,
    );
    assert_eq!(act.modal_choice, Some(ModalChoice::Save));
    assert!(!state.unsaved_modal_open, "unsaved modal must close after clicking Simpan");

    // 2. Settings modal: Escape key must cleanly close settings modal
    state.settings_modal_open = true;
    state.autosave_interval_buffer = 60.0;
    run_studio(0.30, Vec::new(), &mut state, &mut project);
    run_studio(
        0.35,
        vec![Event::Key {
            key: egui::Key::Escape,
            physical_key: Some(egui::Key::Escape),
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
        &mut state,
        &mut project,
    );
    assert!(!state.settings_modal_open, "settings modal must close on Escape");
}
