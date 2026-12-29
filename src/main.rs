use bevy::{
    camera::RenderTarget,
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::{
        AsBindGroup, Extent3d, ShaderType, TextureDescriptor, TextureDimension, TextureFormat,
        TextureUsages,
    },
    render::view::screenshot::{Screenshot, save_to_disk},
    shader::ShaderRef,
};

const SHADER_ASSET_PATH: &str = "shaders/procedural_wear.wesl";

#[derive(ShaderType, Reflect, Debug, Clone, Copy)]
pub struct ProceduralWearUniform {
    /// x: noise_scale, y: roughness_min, z: roughness_max, w: floor_y
    pub params_a: Vec4,
    /// x: contact_ao_height, y: contact_ao_strength, z: albedo_variation, w: top_dust_strength
    pub params_b: Vec4,
    /// xyz: dust_tint (linear RGB), w: reflectance_cap
    pub dust_tint: Vec4,
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct ProceduralWearExtension {
    #[uniform(100)]
    pub uniform: ProceduralWearUniform,
}

impl Default for ProceduralWearExtension {
    fn default() -> Self {
        Self {
            uniform: ProceduralWearUniform {
                params_a: Vec4::new(1.9, 0.84, 0.97, 0.0),
                params_b: Vec4::new(0.72, 0.58, 0.22, 0.30),
                dust_tint: Vec4::new(0.46, 0.43, 0.37, 0.24),
            },
        }
    }
}

impl MaterialExtension for ProceduralWearExtension {
    fn fragment_shader() -> ShaderRef {
        SHADER_ASSET_PATH.into()
    }
}

type WearMaterial = ExtendedMaterial<StandardMaterial, ProceduralWearExtension>;

#[derive(Resource)]
struct CaptureConfig {
    output_path: Option<String>,
    render_image: Option<Handle<Image>>,
    frames_left: u32,
    requested: bool,
    wait_after_capture: u32,
}

fn parse_capture_arg() -> Option<String> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--capture" {
            return args.next();
        }
    }
    None
}

fn main() {
    let capture_path = parse_capture_arg();

    App::new()
        .insert_resource(ClearColor(Color::srgb(0.14, 0.15, 0.17)))
        .insert_resource(CaptureConfig {
            output_path: capture_path,
            render_image: None,
            frames_left: 30,
            requested: false,
            wait_after_capture: 12,
        })
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Bevy 0.20 Zero-Texture Procedural Wear (Left: StandardMaterial | Right: MaterialExtension)".into(),
                resolution: (1600, 900).into(),
                resizable: false,
                ..default()
            }),
            ..default()
        }))
        .add_plugins(MaterialPlugin::<WearMaterial>::default())
        .add_systems(Startup, setup_scene)
        .add_systems(Update, handle_capture)
        .run();
}

fn setup_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut std_materials: ResMut<Assets<StandardMaterial>>,
    mut wear_materials: ResMut<Assets<WearMaterial>>,
    mut capture_cfg: ResMut<CaptureConfig>,
) {
    // Shared ground plane with subtle matte finish
    let floor_mesh = meshes.add(Plane3d::default().mesh().size(24.0, 16.0));
    let floor_mat = wear_materials.add(ExtendedMaterial {
        base: StandardMaterial {
            base_color: Color::srgb(0.28, 0.27, 0.25),
            perceptual_roughness: 0.92,
            ..default()
        },
        extension: ProceduralWearExtension {
            uniform: ProceduralWearUniform {
                params_a: Vec4::new(0.85, 0.88, 0.98, -1.0),
                params_b: Vec4::new(0.05, 0.0, 0.12, 0.0),
                dust_tint: Vec4::new(0.35, 0.33, 0.29, 0.20),
            },
        },
    });
    commands.spawn((Mesh3d(floor_mesh), MeshMaterial3d(floor_mat)));

    // Center divider strip to separate Left (Before) and Right (After)
    let divider_mesh = meshes.add(Cuboid::new(0.06, 0.02, 10.0));
    let divider_mat = std_materials.add(StandardMaterial {
        base_color: Color::srgb(0.88, 0.42, 0.16),
        unlit: true,
        ..default()
    });
    commands.spawn((
        Mesh3d(divider_mesh),
        MeshMaterial3d(divider_mat),
        Transform::from_xyz(0.0, 0.012, 0.0),
    ));

    // Shared prop meshes (same geometry on both sides)
    let plinth_mesh = meshes.add(Cuboid::new(1.5, 0.42, 1.5));
    let pillar_mesh = meshes.add(Cylinder::new(0.38, 2.2));
    let cap_mesh = meshes.add(Cuboid::new(1.05, 0.24, 1.05));
    let crate_mesh = meshes.add(Cuboid::new(1.05, 1.05, 1.05));
    let orb_mesh = meshes.add(Sphere::new(0.56).mesh().ico(4).unwrap());
    let steps_a = meshes.add(Cuboid::new(1.6, 0.32, 0.9));
    let steps_b = meshes.add(Cuboid::new(1.2, 0.62, 0.65));

    // Three typical untextured free/AI 3D asset colors (stone, terracotta, muted slate)
    let stone_base = StandardMaterial {
        base_color: Color::srgb(0.68, 0.65, 0.60),
        perceptual_roughness: 0.38,
        reflectance: 0.55,
        ..default()
    };
    let clay_base = StandardMaterial {
        base_color: Color::srgb(0.66, 0.34, 0.24),
        perceptual_roughness: 0.36,
        reflectance: 0.58,
        ..default()
    };
    let slate_base = StandardMaterial {
        base_color: Color::srgb(0.36, 0.42, 0.47),
        perceptual_roughness: 0.35,
        reflectance: 0.60,
        ..default()
    };

    // LEFT SIDE (x < 0): Raw StandardMaterial — plastic look
    let left_stone = std_materials.add(stone_base.clone());
    let left_clay = std_materials.add(clay_base.clone());
    let left_slate = std_materials.add(slate_base.clone());

    // RIGHT SIDE (x > 0): Identical geometry + base colors + ProceduralWearExtension (0 textures)
    let wear_ext = ProceduralWearExtension::default();
    let right_stone = wear_materials.add(ExtendedMaterial {
        base: stone_base,
        extension: wear_ext.clone(),
    });
    let right_clay = wear_materials.add(ExtendedMaterial {
        base: clay_base,
        extension: wear_ext.clone(),
    });
    let right_slate = wear_materials.add(ExtendedMaterial {
        base: slate_base,
        extension: wear_ext,
    });

    // Spawn Left cluster (center x = -2.35)
    let lx = -2.35;
    commands.spawn((
        Mesh3d(plinth_mesh.clone()),
        MeshMaterial3d(left_stone.clone()),
        Transform::from_xyz(lx - 0.55, 0.21, -0.4),
    ));
    commands.spawn((
        Mesh3d(pillar_mesh.clone()),
        MeshMaterial3d(left_stone.clone()),
        Transform::from_xyz(lx - 0.55, 1.52, -0.4),
    ));
    commands.spawn((
        Mesh3d(cap_mesh.clone()),
        MeshMaterial3d(left_stone.clone()),
        Transform::from_xyz(lx - 0.55, 2.74, -0.4),
    ));
    commands.spawn((
        Mesh3d(crate_mesh.clone()),
        MeshMaterial3d(left_clay.clone()),
        Transform::from_xyz(lx + 0.85, 0.525, 0.45).with_rotation(Quat::from_rotation_y(0.36)),
    ));
    commands.spawn((
        Mesh3d(orb_mesh.clone()),
        MeshMaterial3d(left_clay.clone()),
        Transform::from_xyz(lx + 0.85, 1.61, 0.45),
    ));
    commands.spawn((
        Mesh3d(steps_a.clone()),
        MeshMaterial3d(left_slate.clone()),
        Transform::from_xyz(lx - 0.25, 0.16, 1.25),
    ));
    commands.spawn((
        Mesh3d(steps_b.clone()),
        MeshMaterial3d(left_slate.clone()),
        Transform::from_xyz(lx - 0.45, 0.31, 0.85),
    ));

    // Spawn Right cluster (exact mirror offset x = +2.35)
    let rx = 2.35;
    commands.spawn((
        Mesh3d(plinth_mesh),
        MeshMaterial3d(right_stone.clone()),
        Transform::from_xyz(rx - 0.55, 0.21, -0.4),
    ));
    commands.spawn((
        Mesh3d(pillar_mesh),
        MeshMaterial3d(right_stone.clone()),
        Transform::from_xyz(rx - 0.55, 1.52, -0.4),
    ));
    commands.spawn((
        Mesh3d(cap_mesh),
        MeshMaterial3d(right_stone),
        Transform::from_xyz(rx - 0.55, 2.74, -0.4),
    ));
    commands.spawn((
        Mesh3d(crate_mesh),
        MeshMaterial3d(right_clay.clone()),
        Transform::from_xyz(rx + 0.85, 0.525, 0.45).with_rotation(Quat::from_rotation_y(0.36)),
    ));
    commands.spawn((
        Mesh3d(orb_mesh),
        MeshMaterial3d(right_clay),
        Transform::from_xyz(rx + 0.85, 1.61, 0.45),
    ));
    commands.spawn((
        Mesh3d(steps_a),
        MeshMaterial3d(right_slate.clone()),
        Transform::from_xyz(rx - 0.25, 0.16, 1.25),
    ));
    commands.spawn((
        Mesh3d(steps_b),
        MeshMaterial3d(right_slate),
        Transform::from_xyz(rx - 0.45, 0.31, 0.85),
    ));

    // Key directional light (warm grazing angle to expose plastic specular vs matte wear)
    commands.spawn((
        DirectionalLight {
            illuminance: 16_000.0,
            shadow_maps_enabled: true,
            color: Color::srgb(1.0, 0.96, 0.89),
            ..default()
        },
        Transform::from_xyz(5.0, 7.5, 6.5).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    // Symmetric cool sky fill light centered on X so both clusters receive identical fill
    commands.spawn((
        PointLight {
            intensity: 110_000.0,
            range: 28.0,
            color: Color::srgb(0.74, 0.85, 1.0),
            ..default()
        },
        Transform::from_xyz(0.0, 5.5, 6.2),
    ));

    // Camera framing both clusters symmetrically (offscreen RenderTarget when --capture is set)
    let mut cam = commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(0.0, 2.75, 6.25).looking_at(Vec3::new(0.0, 1.05, 0.15), Vec3::Y),
    ));
    if capture_cfg.output_path.is_some() {
        let size = Extent3d {
            width: 1600,
            height: 900,
            depth_or_array_layers: 1,
        };
        let mut image = Image {
            texture_descriptor: TextureDescriptor {
                label: Some("capture_target"),
                size,
                dimension: TextureDimension::D2,
                format: TextureFormat::Bgra8UnormSrgb,
                mip_level_count: 1,
                sample_count: 1,
                usage: TextureUsages::TEXTURE_BINDING
                    | TextureUsages::COPY_DST
                    | TextureUsages::COPY_SRC
                    | TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            },
            ..default()
        };
        image.resize(size);
        let handle = images.add(image);
        capture_cfg.render_image = Some(handle.clone());
        cam.insert(RenderTarget::Image(handle.into()));
    }
}

fn handle_capture(
    mut commands: Commands,
    mut cfg: ResMut<CaptureConfig>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(path) = cfg.output_path.clone() else {
        return;
    };
    if !cfg.requested {
        if cfg.frames_left > 0 {
            cfg.frames_left -= 1;
            return;
        }
        cfg.requested = true;
        let target = match cfg.render_image.clone() {
            Some(img) => Screenshot::image(img),
            None => Screenshot::primary_window(),
        };
        commands.spawn(target).observe(save_to_disk(path));
    } else if cfg.wait_after_capture > 0 {
        cfg.wait_after_capture -= 1;
    } else {
        exit.write(AppExit::Success);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uniform_layout_is_48_bytes_aligned() {
        assert_eq!(std::mem::size_of::<ProceduralWearUniform>(), 48);
    }

    #[test]
    fn default_wear_params_stay_in_matte_dielectric_range() {
        let ext = ProceduralWearExtension::default();
        let rough_min = ext.uniform.params_a.y;
        let rough_max = ext.uniform.params_a.z;
        let reflectance_cap = ext.uniform.dust_tint.w;
        assert!(rough_min >= 0.80 && rough_max <= 1.0 && rough_min < rough_max);
        assert!(reflectance_cap > 0.0 && reflectance_cap <= 0.35);
    }

    #[test]
    fn shader_declares_zero_texture_or_sampler_bindings() {
        let src = include_str!("../assets/shaders/procedural_wear.wesl");
        assert!(!src.contains("texture_2d"), "shader must not bind textures");
        assert!(
            !src.contains("texture_3d"),
            "shader must not bind 3d textures"
        );
        assert!(!src.contains("var<") || src.contains("var<uniform>"));
        assert!(!src.contains(": sampler"), "shader must not bind samplers");
        assert!(
            src.contains("@binding(100)"),
            "expected extension uniform at binding 100"
        );
    }
}
