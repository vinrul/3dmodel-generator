mod animation;
mod camera;
mod export;
mod interaction;
mod pointer;
mod preview;
mod preview_materials;
mod scene;
mod session;

use bevy::prelude::*;
use bevy_egui::EguiPlugin;
use hf_core::HumanParams;

use camera::OrbitCamera;
use preview::{PreviewModel, PreviewPlugin};
use scene::{setup_scene, spin_turntable, sync_grid};
use session::{AppRequests, ModularCatalog, PresetCatalog, Session, UiSession};

fn main() {
    let session = Session::new();
    let modular_catalog = ModularCatalog::load();
    let preview = match session.project.payload.as_human() {
        Some(human) => PreviewModel::build(human),
        None => PreviewModel::build(&HumanParams::default()),
    };
    let orbit = OrbitCamera::from_bookmark(session.project.camera_bookmark.as_ref());

    App::new()
        .insert_resource(ClearColor(Color::srgb(0.047, 0.055, 0.071)))
        .insert_resource(AmbientLight {
            color: Color::srgb(0.62, 0.70, 0.86),
            brightness: 180.0,
        })
        .insert_resource(session)
        .insert_resource(preview)
        .insert_resource(orbit)
        .insert_resource(UiSession::new())
        .insert_resource(PresetCatalog::load())
        .insert_resource(modular_catalog)
        .insert_resource(export::ExportJobs::default())
        .insert_resource(AppRequests::default())
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "HumanForge".to_owned(),
                resolution: (1480.0_f32, 920.0_f32).into(),
                resizable: true,
                ..default()
            }),
            close_when_requested: false,
            ..default()
        }))
        .add_plugins((EguiPlugin, pointer::OrderedPointerPlugin))
        .add_plugins(PreviewPlugin)
        .add_systems(Startup, setup_scene)
        .add_systems(
            Update,
            (
                interaction::keyboard_shortcuts,
                animation::advance_playback,
                interaction::studio_ui_system,
                export::poll_export_jobs,
                camera::camera_input,
                camera::update_camera,
                spin_turntable,
                sync_grid,
                interaction::autosave_system,
                interaction::handle_close_requests,
            )
                .chain(),
        )
        .run();
}
