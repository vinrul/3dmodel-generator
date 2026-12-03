use bevy::prelude::*;

use crate::camera::{MainCamera, OrbitCamera};
use crate::preview::ModelRoot;

#[derive(Component)]
pub struct Turntable;

#[derive(Component)]
pub struct StudioGrid;

const GRID_HALF_LINES: i32 = 8;
const GRID_LINE_LENGTH: f32 = 16.0;

pub fn setup_scene(
    mut commands: Commands,
    orbit: Res<OrbitCamera>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        Camera3d::default(),
        orbit.camera_transform(),
        MainCamera,
    ));

    spawn_lights(&mut commands);
    spawn_floor(&mut commands, &mut meshes, &mut materials);
    spawn_grid(&mut commands, &mut meshes, &mut materials);

    commands
        .spawn((Transform::default(), Visibility::default(), Turntable))
        .with_children(|parent| {
            parent.spawn((Transform::default(), Visibility::default(), ModelRoot));
        });

    info!("Phase 1 studio ready: seamless human preview, 3-point lighting, orbit camera");
}

fn spawn_lights(commands: &mut Commands) {
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.95, 0.88),
            illuminance: 7_500.0,
            shadows_enabled: true,
            ..default()
        },
        Transform::from_xyz(-4.0, 6.5, 4.5).looking_at(Vec3::new(0.0, 1.0, 0.0), Vec3::Y),
        Visibility::default(),
    ));
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(0.62, 0.74, 1.0),
            illuminance: 2_700.0,
            shadows_enabled: false,
            ..default()
        },
        Transform::from_xyz(4.5, 3.0, 3.5).looking_at(Vec3::new(0.0, 1.1, 0.0), Vec3::Y),
        Visibility::default(),
    ));
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(0.55, 0.72, 1.0),
            illuminance: 4_500.0,
            shadows_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.5, 4.2, -5.0).looking_at(Vec3::new(0.0, 1.2, 0.0), Vec3::Y),
        Visibility::default(),
    ));
}

fn spawn_floor(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let floor_mesh = meshes.add(Plane3d::default().mesh().size(40.0, 40.0));
    let floor_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.072, 0.082, 0.102),
        metallic: 0.12,
        perceptual_roughness: 0.88,
        ..default()
    });
    commands.spawn((
        Mesh3d(floor_mesh),
        MeshMaterial3d(floor_material),
        Transform::from_xyz(0.0, -0.012, 0.0),
    ));
}

fn spawn_grid(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let line_z = meshes.add(Cuboid::new(0.007, 0.0025, GRID_LINE_LENGTH));
    let line_x = meshes.add(Cuboid::new(GRID_LINE_LENGTH, 0.0025, 0.007));
    let minor = materials.add(StandardMaterial {
        base_color: Color::srgb(0.155, 0.185, 0.235),
        unlit: true,
        ..default()
    });
    let major = materials.add(StandardMaterial {
        base_color: Color::srgb(0.245, 0.300, 0.390),
        unlit: true,
        ..default()
    });

    commands
        .spawn((Transform::default(), Visibility::default(), StudioGrid))
        .with_children(|parent| {
            for line in -GRID_HALF_LINES..=GRID_HALF_LINES {
                let offset = line as f32;
                let material = if line % 5 == 0 {
                    major.clone()
                } else {
                    minor.clone()
                };
                let thickness = if line % 5 == 0 { 2.2 } else { 1.0 };
                parent.spawn((
                    Mesh3d(line_z.clone()),
                    MeshMaterial3d(material.clone()),
                    Transform::from_xyz(offset, 0.002, 0.0)
                        .with_scale(Vec3::new(thickness, 1.0, 1.0)),
                ));
                parent.spawn((
                    Mesh3d(line_x.clone()),
                    MeshMaterial3d(material),
                    Transform::from_xyz(0.0, 0.002, offset)
                        .with_scale(Vec3::new(1.0, 1.0, thickness)),
                ));
            }
        });
}

pub fn spin_turntable(
    time: Res<Time>,
    ui: Res<crate::session::UiSession>,
    mut turntables: Query<&mut Transform, With<Turntable>>,
) {
    if !ui.state.turntable {
        return;
    }
    let delta = time.delta_secs();
    for mut transform in &mut turntables {
        transform.rotate_y(0.22 * delta);
    }
}

pub fn sync_grid(ui: Res<crate::session::UiSession>, mut grids: Query<&mut Visibility, With<StudioGrid>>) {
    let target = if ui.state.show_grid {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for mut visibility in &mut grids {
        if *visibility != target {
            *visibility = target;
        }
    }
}
