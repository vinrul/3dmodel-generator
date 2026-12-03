use bevy::input::{mouse::MouseButton, ButtonState};
use bevy::prelude::*;
use bevy::window::WindowEvent;
use bevy_egui::input::{EguiContextPointerPosition, EguiInputEvent, ModifierKeysState};
use bevy_egui::{egui, EguiContextSettings, EguiGlobalSettings, EguiInputSet};

pub struct OrderedPointerPlugin;

impl Plugin for OrderedPointerPlugin {
    fn build(&self, app: &mut App) {
        let mut settings = app.world_mut().resource_mut::<EguiGlobalSettings>();
        settings
            .input_system_settings
            .run_write_window_pointer_moved_events_system = false;
        settings
            .input_system_settings
            .run_write_pointer_button_events_system = false;
        app.add_systems(
            PreUpdate,
            forward_pointer_events.in_set(EguiInputSet::FocusContext),
        );
    }
}

/// Read the combined window event stream so a button can retain the cursor
/// position it had before the next motion event in the same frame.
fn forward_pointer_events(
    mut window_events: EventReader<WindowEvent>,
    mut output: EventWriter<EguiInputEvent>,
    mut contexts: Query<(&EguiContextSettings, &mut EguiContextPointerPosition), With<Window>>,
    modifiers: Res<ModifierKeysState>,
) {
    for event in window_events.read() {
        match event {
            WindowEvent::CursorMoved(moved) => {
                let Ok((settings, mut pointer)) = contexts.get_mut(moved.window) else {
                    continue;
                };
                let position = moved.position / settings.scale_factor;
                pointer.position = egui::pos2(position.x, position.y);
                output.send(EguiInputEvent {
                    context: moved.window,
                    event: egui::Event::PointerMoved(pointer.position),
                });
            }
            WindowEvent::MouseButtonInput(input) => {
                let Ok((_, pointer)) = contexts.get(input.window) else {
                    continue;
                };
                let button = match input.button {
                    MouseButton::Left => egui::PointerButton::Primary,
                    MouseButton::Right => egui::PointerButton::Secondary,
                    MouseButton::Middle => egui::PointerButton::Middle,
                    MouseButton::Back => egui::PointerButton::Extra1,
                    MouseButton::Forward => egui::PointerButton::Extra2,
                    _ => continue,
                };
                output.send(EguiInputEvent {
                    context: input.window,
                    event: egui::Event::PointerButton {
                        pos: pointer.position,
                        button,
                        pressed: input.state == ButtonState::Pressed,
                        modifiers: modifiers.to_egui_modifiers(),
                    },
                });
            }
            _ => {}
        }
    }
}
