use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use bevy::app::AppExit;
use bevy::prelude::*;
use bevy::window::WindowCloseRequested;
use bevy_egui::{egui, EguiContexts};
use hf_core::{embed_image_bytes, DirtyFlags};
use hf_ui::{
    apply_theme, draw_studio, draw_toast, ModalChoice, StudioContext, StudioTab, TemplateCard,
    ThemeTokens, TimelineClip, ViewportStats,
};

use crate::camera::OrbitCamera;
use crate::preview::PreviewModel;
use crate::preview_materials::PreviewTextures;
use crate::session::{
    create_logo_decal, new_project, open_project_path, randomize_human, resume_recovery, save_as,
    save_current, write_recovery, AppRequests, ModularCatalog, PendingIntent, PresetCatalog,
    Session, UiSession,
};

pub fn keyboard_shortcuts(
    keys: Res<ButtonInput<KeyCode>>,
    mut contexts: EguiContexts,
    mut requests: ResMut<AppRequests>,
) {
    // While an egui text field holds focus the keyboard belongs to it —
    // no studio shortcut may fire mid-typing.
    let typing = contexts
        .try_ctx_mut()
        .is_some_and(|context| context.wants_keyboard_input());
    let control = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight);
    if !typing && !control && keys.just_pressed(KeyCode::Space) {
        requests.toggle_playback = true;
    }
    if typing {
        return;
    }
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);

    if control && keys.just_pressed(KeyCode::KeyS) {
        if shift {
            requests.save_as = true;
        } else {
            requests.save = true;
        }
    }
    if control && keys.just_pressed(KeyCode::KeyO) {
        requests.open_project = true;
    }
    if control && keys.just_pressed(KeyCode::KeyN) {
        requests.new_project = true;
    }
    if control && keys.just_pressed(KeyCode::KeyQ) {
        requests.quit = true;
    }
    if control && keys.just_pressed(KeyCode::KeyZ) {
        requests.undo = true;
    }
    if control && keys.just_pressed(KeyCode::KeyY) {
        requests.redo = true;
    }

    if keys.just_pressed(KeyCode::Digit1) {
        requests.focus = Some(hf_ui::CameraFocus::Full);
    }
    if keys.just_pressed(KeyCode::Digit2) {
        requests.focus = Some(hf_ui::CameraFocus::Face);
    }
    if keys.just_pressed(KeyCode::Digit3) {
        requests.focus = Some(hf_ui::CameraFocus::Torso);
    }
    if keys.just_pressed(KeyCode::KeyT) {
        requests.toggle_turntable = true;
    }
    if keys.just_pressed(KeyCode::KeyG) {
        requests.toggle_grid = true;
    }
}

pub fn handle_close_requests(
    mut events: EventReader<WindowCloseRequested>,
    mut session: ResMut<Session>,
    mut ui: ResMut<UiSession>,
    orbit: Res<OrbitCamera>,
    mut exit: EventWriter<AppExit>,
) {
    for _event in events.read() {
        if session.has_unsaved_changes {
            session.pending_intent = Some(PendingIntent::Exit);
            ui.state.settings_modal_open = false;
            ui.state.export_modal_open = false;
            ui.state.unsaved_modal_open = true;
            write_recovery(&mut session, &orbit);
        } else {
            exit.send(AppExit::Success);
        }
    }
}

pub fn autosave_system(time: Res<Time>, orbit: Res<OrbitCamera>, mut session: ResMut<Session>) {
    if !session.has_unsaved_changes {
        session.autosave_elapsed = 0.0;
        return;
    }
    session.autosave_elapsed += time.delta_secs();
    let interval = session.app_state.effective_autosave_interval_secs() as f32;
    if session.autosave_elapsed >= interval {
        write_recovery(&mut session, &orbit);
        session.autosave_elapsed = 0.0;
    }
}

#[allow(clippy::too_many_arguments)]
pub fn studio_ui_system(
    mut contexts: EguiContexts,
    mut session: ResMut<Session>,
    mut ui: ResMut<UiSession>,
    presets: Res<PresetCatalog>,
    modular: Res<ModularCatalog>,
    mut textures: ResMut<PreviewTextures>,
    mut export_jobs: ResMut<crate::export::ExportJobs>,
    mut thumbnails: Local<HashMap<String, egui::TextureHandle>>,
    preview: Res<PreviewModel>,
    mut orbit: ResMut<OrbitCamera>,
    mut requests: ResMut<AppRequests>,
    mut exit: EventWriter<AppExit>,
) {
    let Some(context) = contexts.try_ctx_mut() else {
        return;
    };
    if !ui.theme_applied {
        apply_theme(context, &ui.theme);
        ui.theme_applied = true;
        // egui swaps font definitions at the start of the next pass, so defer
        // the first painted frame until the custom "mono" family is bound.
        return;
    }

    let keyboard = std::mem::take(&mut *requests);
    if keyboard.toggle_turntable {
        ui.state.turntable = !ui.state.turntable;
    }
    if keyboard.toggle_grid {
        ui.state.show_grid = !ui.state.show_grid;
    }
    if keyboard.toggle_playback
        && preview.model.skeleton.is_some()
        && !ui.state.unsaved_modal_open
        && !ui.state.settings_modal_open
        && !ui.state.export_modal_open
    {
        let focused = context.memory(|memory| memory.focused());
        let editing = focused.is_some_and(|id| egui::TextEdit::load_state(context, id).is_some());
        if !editing && !preview.model.animations.is_empty() {
            context.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Space));
            ui.state.toggle_playback(true);
        }
    }

    let before = session.project.payload.clone();
    let recent_projects = session.app_state.recent_projects.clone();
    let current_path = session.path.clone();
    let blender_path = session.app_state.blender_path.clone();
    let stats = ViewportStats {
        triangles: preview.model.stats.total_triangles,
        vertices: preview.model.stats.total_vertices,
        bones: preview.model.stats.bone_count,
    };
    let templates: Vec<_> = modular
        .0
        .entries
        .iter()
        .map(|asset| TemplateCard {
            id: &asset.metadata.id,
            name: &asset.metadata.display_name,
            category: asset.metadata.category.id(),
        })
        .collect();
    if ui.state.active_tab == StudioTab::Logo {
        let assets = &session.project.embedded_assets;
        thumbnails.retain(|id, _| assets.contains_key(id));
        if let Some(human) = session.project.payload.as_human() {
            for asset in human
                .decals
                .iter()
                .filter_map(|decal| decal.asset_id.as_ref().and_then(|id| assets.get(id)))
            {
                if thumbnails.contains_key(&asset.asset_id) {
                    continue;
                }
                if let Ok(image) = textures.logos.image(asset) {
                    let thumbnail = hf_texture::logo_thumbnail(image);
                    let pixels = egui::ColorImage::from_rgba_unmultiplied(
                        [thumbnail.width() as usize, thumbnail.height() as usize],
                        thumbnail.as_raw(),
                    );
                    thumbnails.insert(
                        asset.asset_id.clone(),
                        context.load_texture(&asset.asset_id, pixels, egui::TextureOptions::LINEAR),
                    );
                }
            }
        }
    }
    let timeline_clips: Vec<_> = preview
        .model
        .animations
        .iter()
        .map(|clip| TimelineClip {
            name: &clip.name,
            duration: clip.duration,
        })
        .collect();
    // Owned locally so `StudioContext::recovery` never borrows `session`
    // while the project payload is being drawn mutably.
    let recovery_project = session.recovery_project.clone();
    let studio_context = StudioContext {
        active_generator: session.project.payload.kind(),
        presets: &presets.0,
        recent_projects: &recent_projects,
        current_path: current_path.as_deref(),
        stats,
        is_rigged: preview.model.skeleton.is_some(),
        timeline_clips: &timeline_clips,
        templates: &templates,
        logo_previews: &thumbnails,
        can_undo: session.history.can_undo(),
        can_redo: session.history.can_redo(),
        has_unsaved_changes: session.has_unsaved_changes,
        has_recovery: session.recovery_available,
        recovery: recovery_project.as_ref(),
        blender_path: blender_path.as_deref(),
        autosave_interval_secs: session.app_state.effective_autosave_interval_secs(),
    };
    let theme = ui.theme.clone();
    let mut actions = draw_studio(
        context,
        &theme,
        &mut ui.state,
        &mut session.project,
        studio_context,
    );
    actions.new_project |= keyboard.new_project;
    actions.open_project |= keyboard.open_project;
    actions.save |= keyboard.save;
    actions.save_as |= keyboard.save_as;
    actions.quit |= keyboard.quit;
    actions.undo |= keyboard.undo;
    actions.redo |= keyboard.redo;
    if let Some(focus) = keyboard.focus {
        actions.focus = Some(focus);
    }

    let mut history_handled = false;

    if let Some(choice) = actions.modal_choice {
        matching_modal_choice(
            choice,
            &mut session,
            &mut orbit,
            &mut ui,
            context,
            &mut exit,
        );
        actions = hf_ui::UiActions::default();
    }

    if actions.undo {
        if session.undo_payload() {
            session.dirty |= DirtyFlags::ALL;
            session.has_unsaved_changes = true;
            session.drag_snapshot = None;
            ui.toast.info(context, "Undo");
        } else {
            ui.toast.warning(context, "Tidak ada aksi untuk di-undo");
        }
        history_handled = true;
    }
    if actions.redo {
        if session.redo_payload() {
            session.dirty |= DirtyFlags::ALL;
            session.has_unsaved_changes = true;
            session.drag_snapshot = None;
            ui.toast.info(context, "Redo");
        } else {
            ui.toast.warning(context, "Tidak ada aksi untuk di-redo");
        }
        history_handled = true;
    }

    if let Some(preset_id) = actions.apply_preset.clone() {
        if let Some(preset) = presets.0.iter().find(|preset| preset.id == preset_id) {
            let snapshot = session
                .drag_snapshot
                .take()
                .unwrap_or_else(|| before.clone());
            session.history.record(&snapshot);
            session.apply_preset(preset);
            ui.state.active_tab = StudioTab::Wardrobe;
            ui.toast.success(
                context,
                format!("Preset {} diterapkan", preset.display_name),
            );
            history_handled = true;
        } else {
            ui.toast.warning(context, "Preset instansi tidak ditemukan");
        }
    }

    if actions.randomize {
        let snapshot = session
            .drag_snapshot
            .take()
            .unwrap_or_else(|| before.clone());
        if let Some(human) = session.project.payload.as_human_mut() {
            randomize_human(human, &presets.0);
        }
        session.history.record(&snapshot);
        session.mark_edited(DirtyFlags::ALL);
        ui.toast
            .info(context, "Penampilan diacak (Ctrl+Z untuk membatalkan)");
        history_handled = true;
    }

    if actions.upload_logo {
        upload_logo(&mut session, &mut ui, context);
        history_handled = true;
    }

    if let Some(settings) = actions.settings_saved.take() {
        let path = settings.blender_path.trim();
        session.app_state.blender_path = if path.is_empty() {
            None
        } else {
            Some(PathBuf::from(path))
        };
        session.app_state.autosave_interval_secs = settings.autosave_interval_secs.max(10);
        session.persist_app_state();
        ui.toast.success(
            context,
            format!(
                "Pengaturan disimpan — auto-save tiap {}s",
                session.app_state.autosave_interval_secs
            ),
        );
    }

    if actions.detect_blender {
        match hf_export::find_blender(None) {
            Ok(path) => {
                ui.state.blender_path_buffer = path.display().to_string();
                ui.toast
                    .success(context, format!("Blender terdeteksi: {}", path.display()));
            }
            Err(error) => {
                ui.toast.warning(context, format!("Deteksi gagal: {error}"));
            }
        }
    }

    if actions.reload_theme {
        ui.theme = ThemeTokens::load_or_default(&hf_core::theme_path());
        ui.theme_applied = false;
        ui.toast
            .success(context, "theme.json dimuat ulang — tema diterapkan");
    }

    if actions.export {
        crate::export::begin_export(
            &mut session,
            &preview,
            &mut textures,
            &mut ui,
            context,
            &mut export_jobs,
        );
    }

    if actions.recovery_resume {
        resume_recovery(&mut session, &mut orbit, &mut ui.toast, context);
        ui.state.recovery_banner_visible = false;
        ui.state.active_tab = StudioTab::Profile;
    }
    if actions.recovery_dismiss {
        let _ = hf_core::clear_autosave();
        session.recovery_available = false;
        ui.state.recovery_banner_visible = false;
        ui.toast.info(context, "Sesi autosave diabaikan");
    }

    if actions.changed || actions.committed {
        if actions.committed && !history_handled {
            let snapshot = session
                .drag_snapshot
                .take()
                .unwrap_or_else(|| before.clone());
            if snapshot != session.project.payload {
                session.history.record(&snapshot);
            }
        } else if actions.changed
            && !actions.committed
            && !history_handled
            && session.drag_snapshot.is_none()
        {
            session.drag_snapshot = Some(before.clone());
        }
        session.has_unsaved_changes = true;
        session.project.touch();
        session.dirty |= actions.dirty;
        // The user started modeling — the Quick Start card is no longer needed.
        ui.state.quick_start_dismissed = true;
    }

    if let Some(focus) = actions.focus {
        orbit.focus(focus, preview.height);
    }

    if actions.save_as {
        save_as(&mut session, &orbit, &mut ui.toast, context);
    } else if actions.save {
        save_current(&mut session, &orbit, &mut ui.toast, context);
    }

    if actions.quit {
        if session.has_unsaved_changes {
            session.pending_intent = Some(PendingIntent::Exit);
            ui.state.settings_modal_open = false;
            ui.state.export_modal_open = false;
            ui.state.unsaved_modal_open = true;
            write_recovery(&mut session, &orbit);
        } else {
            exit.send(AppExit::Success);
        }
    }

    if actions.new_project {
        if session.has_unsaved_changes {
            session.pending_intent = Some(PendingIntent::NewProject);
            ui.state.settings_modal_open = false;
            ui.state.export_modal_open = false;
            ui.state.unsaved_modal_open = true;
            write_recovery(&mut session, &orbit);
        } else {
            new_project(&mut session, &mut orbit, &mut ui.toast, context);
            ui.state.quick_start_dismissed = false;
        }
    }

    if actions.open_project {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("HumanForge Project", &["json"])
            .pick_file()
        {
            request_open(&mut session, &mut ui, &mut orbit, context, path);
        } else {
            ui.toast.info(context, "Buka proyek dibatalkan");
        }
    }
    if let Some(path) = actions.open_recent.clone() {
        request_open(&mut session, &mut ui, &mut orbit, context, path);
    }

    let bottom_offset = if preview.model.skeleton.is_some() {
        theme.layout.timeline_height + 20.0
    } else {
        20.0
    };
    draw_toast(context, &theme, &ui.toast, bottom_offset);
}

fn matching_modal_choice(
    choice: ModalChoice,
    session: &mut Session,
    orbit: &mut OrbitCamera,
    ui: &mut UiSession,
    context: &egui::Context,
    exit: &mut EventWriter<AppExit>,
) {
    let intent = session.pending_intent.clone();
    match choice {
        ModalChoice::Save => {
            if save_current(session, orbit, &mut ui.toast, context) {
                if let Some(intent) = intent {
                    execute_pending_intent(session, orbit, &mut ui.toast, context, exit, intent);
                }
            } else {
                session.pending_intent = None;
            }
        }
        ModalChoice::Discard => {
            if let Some(intent) = intent {
                execute_pending_intent(session, orbit, &mut ui.toast, context, exit, intent);
            }
        }
        ModalChoice::Cancel => {
            session.pending_intent = None;
        }
    }
    ui.state.unsaved_modal_open = false;
}

fn execute_pending_intent(
    session: &mut Session,
    orbit: &mut OrbitCamera,
    toast: &mut hf_ui::ToastState,
    context: &egui::Context,
    exit: &mut EventWriter<AppExit>,
    intent: PendingIntent,
) {
    match intent {
        PendingIntent::Exit => {
            exit.send(AppExit::Success);
        }
        PendingIntent::NewProject => {
            new_project(session, orbit, toast, context);
        }
        PendingIntent::Open(path) => {
            open_project_path(session, orbit, toast, context, path);
        }
    }
    session.pending_intent = None;
}

fn request_open(
    session: &mut Session,
    ui: &mut UiSession,
    orbit: &mut OrbitCamera,
    context: &egui::Context,
    path: PathBuf,
) {
    if session.has_unsaved_changes {
        session.pending_intent = Some(PendingIntent::Open(path));
        ui.state.settings_modal_open = false;
        ui.state.export_modal_open = false;
        ui.state.unsaved_modal_open = true;
        write_recovery(session, orbit);
    } else {
        open_project_path(session, orbit, &mut ui.toast, context, path);
    }
}

fn upload_logo(session: &mut Session, ui: &mut UiSession, context: &egui::Context) {
    let Some(path) = rfd::FileDialog::new()
        .add_filter("Gambar Logo", &["png", "jpg", "jpeg", "webp"])
        .pick_file()
    else {
        ui.toast.info(context, "Upload logo dibatalkan");
        return;
    };
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            ui.toast
                .danger(context, format!("Gagal membaca gambar: {error}"));
            return;
        }
    };
    if let Err(error) = hf_texture::decode_logo_bytes(&bytes) {
        ui.toast
            .danger(context, format!("Gambar tidak dapat dibuka: {error}"));
        return;
    }
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("logo.png")
        .to_owned();
    let embedded = match embed_image_bytes(&mut session.project.embedded_assets, &file_name, &bytes)
    {
        Ok(asset) => asset,
        Err(error) => {
            ui.toast
                .danger(context, format!("Gambar tidak didukung: {error}"));
            return;
        }
    };
    let label = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("Logo")
        .to_owned();
    let snapshot = session
        .drag_snapshot
        .take()
        .unwrap_or_else(|| session.project.payload.clone());
    session.history.record(&snapshot);
    if let Some(human) = session.project.payload.as_human_mut() {
        create_logo_decal(human, embedded.asset_id.clone(), label.clone(), Some(path));
        ui.state.selected_decal_index = human.decals.len().saturating_sub(1);
    }
    session.mark_edited(DirtyFlags::MESH | DirtyFlags::TEXTURE);
    ui.state.active_tab = StudioTab::Logo;
    ui.toast
        .success(context, format!("Logo '{label}' di-embed ke proyek"));
}
