use bevy::input::mouse::{MouseMotion, MouseWheel};
use bevy::prelude::*;
use bevy_egui::{egui, EguiContexts};
use hf_core::CameraBookmark;
use hf_ui::CameraFocus;

use crate::preview::PreviewModel;
use crate::session::UiSession;

#[derive(Component)]
pub struct MainCamera;

#[derive(Resource, Debug, Clone)]
pub struct OrbitCamera {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub target: Vec3,
    pub desired_yaw: f32,
    pub desired_pitch: f32,
    pub desired_distance: f32,
    pub desired_target: Vec3,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        Self {
            yaw: 0.40,
            pitch: 0.10,
            distance: 3.4,
            target: Vec3::new(0.0, 0.96, 0.0),
            desired_yaw: 0.40,
            desired_pitch: 0.10,
            desired_distance: 3.4,
            desired_target: Vec3::new(0.0, 0.96, 0.0),
        }
    }
}

impl OrbitCamera {
    #[must_use]
    pub fn from_bookmark(bookmark: Option<&CameraBookmark>) -> Self {
        let mut camera = Self::default();
        if let Some(bookmark) = bookmark {
            camera.apply_bookmark(Some(bookmark));
        }
        camera
    }

    pub fn apply_bookmark(&mut self, bookmark: Option<&CameraBookmark>) {
        let Some(bookmark) = bookmark else {
            let defaults = Self::default();
            *self = defaults;
            return;
        };
        self.yaw = bookmark.yaw;
        self.pitch = bookmark.pitch;
        self.distance = bookmark.distance.clamp(0.6, 10.0);
        self.target = Vec3::from_array(bookmark.target);
        self.desired_yaw = self.yaw;
        self.desired_pitch = self.pitch;
        self.desired_distance = self.distance;
        self.desired_target = self.target;
    }

    #[must_use]
    pub fn bookmark(&self) -> CameraBookmark {
        CameraBookmark {
            yaw: self.yaw,
            pitch: self.pitch,
            distance: self.distance,
            target: self.target.to_array(),
        }
    }

    pub fn focus(&mut self, focus: CameraFocus, height: f32) {
        let height = height.max(0.5);
        match focus {
            CameraFocus::Full => {
                self.desired_target = Vec3::new(0.0, height * 0.55, 0.0);
                self.desired_distance = height * 1.95;
                self.desired_pitch = 0.10;
            }
            CameraFocus::Face => {
                self.desired_target = Vec3::new(0.0, height * 0.92, 0.0);
                self.desired_distance = height * 0.56;
                self.desired_pitch = 0.02;
            }
            CameraFocus::Torso => {
                self.desired_target = Vec3::new(0.0, height * 0.66, 0.0);
                self.desired_distance = height * 1.16;
                self.desired_pitch = 0.07;
            }
        }
    }

    pub fn update(&mut self, delta_secs: f32) {
        let t = 1.0 - (-10.0 * delta_secs).exp();
        self.yaw += (self.desired_yaw - self.yaw) * t;
        self.pitch += (self.desired_pitch - self.pitch) * t;
        self.distance += (self.desired_distance - self.distance) * t;
        self.target = self.target.lerp(self.desired_target, t);
    }

    #[must_use]
    pub fn camera_transform(&self) -> Transform {
        let cos_pitch = self.pitch.cos();
        let offset = Vec3::new(
            self.yaw.sin() * cos_pitch,
            self.pitch.sin(),
            self.yaw.cos() * cos_pitch,
        ) * self.distance;
        Transform::from_translation(self.target + offset).looking_at(self.target, Vec3::Y)
    }
}

pub fn camera_input(
    mut contexts: EguiContexts,
    ui: Res<UiSession>,
    preview: Res<PreviewModel>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut motion: EventReader<MouseMotion>,
    mut wheel: EventReader<MouseWheel>,
    mut orbit: ResMut<OrbitCamera>,
) {
    let Some(context) = contexts.try_ctx_mut() else {
        return;
    };
    let pointer_over_ui = context
        .input(|input| input.pointer.hover_pos())
        .is_some_and(|position| {
            let screen = context.screen_rect();
            let layout = &ui.theme.layout;
            let over_panel = position.y < screen.top() + layout.topbar_height
                || position.x < screen.left() + layout.nav_rail_width
                || (ui.state.inspector_open
                    && position.x > screen.right() - layout.inspector_width)
                || (preview.model.skeleton.is_some()
                    && position.y > screen.bottom() - layout.timeline_height);
            let over_foreground = context
                .layer_id_at(position)
                .is_some_and(|layer| layer.order != egui::Order::Background);
            over_panel || over_foreground
        });
    if pointer_over_ui {
        let _ = motion.read().count();
        let _ = wheel.read().count();
        return;
    }

    let mut delta = Vec2::ZERO;
    for event in motion.read() {
        delta += event.delta;
    }
    if mouse.pressed(MouseButton::Left) {
        orbit.desired_yaw += delta.x * 0.005;
        orbit.desired_pitch = (orbit.desired_pitch + delta.y * 0.004).clamp(-0.35, 1.15);
    } else if mouse.pressed(MouseButton::Right) || mouse.pressed(MouseButton::Middle) {
        let rotation = Quat::from_euler(EulerRot::YXZ, orbit.desired_yaw, 0.0, 0.0);
        let right = rotation * Vec3::X;
        let up = Vec3::Y;
        let scale = orbit.desired_distance * 0.0015;
        orbit.desired_target -= right * (delta.x * scale) - up * (delta.y * scale);
        orbit.desired_target.y = orbit.desired_target.y.clamp(0.05, 3.0);
    }

    let mut scroll = 0.0_f32;
    for event in wheel.read() {
        scroll += event.y;
    }
    if scroll.abs() > 0.0 {
        orbit.desired_distance =
            (orbit.desired_distance * (1.0 - scroll * 0.08)).clamp(0.55, 8.0);
    }
}

pub fn update_camera(
    time: Res<Time>,
    mut orbit: ResMut<OrbitCamera>,
    mut cameras: Query<&mut Transform, With<MainCamera>>,
) {
    orbit.update(time.delta_secs());
    let transform = orbit.camera_transform();
    for mut camera in &mut cameras {
        *camera = transform;
    }
}
