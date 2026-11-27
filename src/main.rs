use bevy::light::NotShadowCaster;
use bevy::ui::Pressed;
use bevy::{prelude::*, window::WindowResolution};
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass};
//use bevy_mod_outline::{ComputedOutline, OutlineMode, OutlineStencil, OutlineVolume};
use bevy_panorbit_camera::{PanOrbitCamera, PanOrbitCameraPlugin};
use egui::{LayerId, Ui, UiBuilder};
use fuzzy_matcher::{skim::SkimMatcherV2, FuzzyMatcher};
use std::collections::BTreeMap;
//use transform_gizmo_bevy::{enum_set, GizmoCamera, GizmoMode, GizmoOptions, TransformGizmoPlugin};
//use yogamat_wasm::picking::{GizmoPickingPlugin, PickSelection};
use yogamat_wasm::skeleton::{self, make_bone_mesh, BoneCube, JointMatrix};
use yogamat_wasm::AsanaData;

#[derive(Component)]
struct MainMenu;

#[derive(Component)]
struct AsanaName;

#[derive(Component)]
struct ResetViewButton;

#[derive(Component)]
struct UpButton;

#[derive(Component)]
struct DownButton;

#[derive(Resource)]
pub struct YogaAssets {
    font: Handle<Font>,
    font_color: Color,
    current_idx: usize,
    asanas: AsanaData,
    asana_name_entry: String,
    check_sanskrit: bool,
    possible_asanas: Vec<usize>,
}

#[derive(Component)]
struct Bone {
    id: i32,
    skeleton_id: i32,
}

#[derive(Component)]
struct Skeleton {
    id: i32,
}

#[derive(Component)]
struct BoneAxis;

impl YogaAssets {
    fn search(&mut self) {
        let matcher = SkimMatcherV2::default();
        let mut scores: BTreeMap<i64, Vec<usize>> = BTreeMap::new();

        for (i, asana_name) in self
            .asanas
            .asanas
            .iter()
            .map(|asana| {
                if self.check_sanskrit {
                    &asana.sanskrit
                } else {
                    &asana.english
                }
            })
            .enumerate()
        {
            if let Some((score, _indices_into_haystack)) =
                matcher.fuzzy_indices(asana_name, &self.asana_name_entry.to_lowercase())
            {
                let entry = scores.entry(score).or_default();
                entry.push(i);
            }
        }

        self.possible_asanas.clear();
        for (_i, (_score, asanas)) in scores.iter().enumerate().rev() {
            for asana_idx in asanas.iter() {
                self.possible_asanas.push(*asana_idx);
            }
        }
    }
}

fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    let width = 1600;
    #[cfg(not(target_arch = "wasm32"))]
    let height = 900;
    #[cfg(target_arch = "wasm32")]
    let width = 1000;
    #[cfg(target_arch = "wasm32")]
    let height = 700;

    App::new()
        .insert_resource(ClearColor(Color::Srgba(Srgba::hex("292929").unwrap())))
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                resolution: WindowResolution::new(width, height),
                title: "YogaMat".to_string(),
                resizable: true,
                position: WindowPosition::At(IVec2::new(1600, 0)),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(EguiPlugin::default())
        .add_plugins(TransformGizmoPlugin)
        //.add_plugins(GizmoPickingPlugin)
        .add_plugins(PanOrbitCameraPlugin)
        .add_systems(
            Startup,
            (
                spawn_main_skeleton,
                spawn_camera,
                spawn_main_axis,
                setup_ui,
                spawn_mat,
                //export_scene,
            )
                .chain(),
        )
        .add_systems(PreStartup, load_resources)
        .add_systems(PostStartup, initial_pose)
        .add_systems(Update, (keyboard_input_system, button_clicked))
        .add_systems(EguiPrimaryContextPass, pose_egui)
        /*
        .insert_resource(GizmoOptions {
            gizmo_modes: enum_set!(
                GizmoMode::TranslateX
                    | GizmoMode::TranslateY
                    | GizmoMode::TranslateZ
                    | GizmoMode::RotateX
                    | GizmoMode::RotateY
                    | GizmoMode::RotateZ
            ),
            ..default()
        })
        */
        .register_type::<MeshMaterial3d<StandardMaterial>>()
        //.register_type_data::<MeshMaterial3d<StandardMaterial>, ReflectSerialize>()
        .run();
}

#[derive(Resource, Deref, DerefMut)]
struct OriginalCameraTransform(Transform);

fn pose_egui(
    mut contexts: EguiContexts,
    mut yoga_assets: ResMut<YogaAssets>,
    bones: Query<(Entity, &mut Transform, &Bone)>,
    asana_text: Query<&mut Text, With<AsanaName>>,
) {
    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };

    let mut viewport_ui = Ui::new(
        ctx.clone(),
        "viewport".into(),
        UiBuilder::new()
            .layer_id(LayerId::background())
            .max_rect(ctx.viewport_rect()),
    );

    egui::Panel::left("left_panel")
        .resizable(true)
        .show(&mut viewport_ui, |ui| {
            ui.vertical(|ui| {
                if ui
                    .checkbox(&mut yoga_assets.check_sanskrit, "Search in Sanskrit")
                    .clicked()
                {
                    yoga_assets.search();
                };
                let edit = egui::TextEdit::singleline(&mut yoga_assets.asana_name_entry);
                let response = ui.add(edit);
                if response.changed() {
                    yoga_assets.search();
                }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let initial_idx = yoga_assets.current_idx;
                    let mut current_idx = yoga_assets.current_idx;
                    for asana_idx in &yoga_assets.possible_asanas {
                        let asana = &yoga_assets.asanas.asanas[*asana_idx];
                        let mut text = asana.sanskrit.clone();
                        text += &format!("\n({})", asana.english.clone());
                        if ui.button(text).clicked() {
                            current_idx = *asana_idx;
                        }
                    }
                    if initial_idx != current_idx {
                        yoga_assets.current_idx = current_idx;
                        set_pose(yoga_assets, bones, asana_text);
                    }
                });
            });
        });
}

fn initial_pose(
    mut yoga_assets: ResMut<YogaAssets>,
    bones: Query<(Entity, &mut Transform, &Bone)>,
    asana_text: Query<&mut Text, With<AsanaName>>,
) {
    yoga_assets.current_idx = 127;
    set_pose(yoga_assets, bones, asana_text);
}

fn set_pose(
    yoga_assets: ResMut<YogaAssets>,
    mut bones: Query<(Entity, &mut Transform, &Bone)>,
    mut asana_text: Query<&mut Text, With<AsanaName>>,
) {
    let name = yoga_assets.asanas.asanas[yoga_assets.current_idx]
        .sanskrit
        .clone();

    let mut change_me = asana_text.single_mut().unwrap();
    *change_me = Text::new(&name);

    let tadasana = load_pose("Tadasana", &yoga_assets);
    let pose_joints = load_pose(&name, &yoga_assets);
    let virasana = load_pose("Virasana", &yoga_assets);
    let matsyendrasana = load_pose("Ardha Matsyendrasana", &yoga_assets);

    for (_entity, mut transform, bone) in bones.iter_mut() {
        if bone.skeleton_id == 0 {
            let pose_mat = tadasana.iter().find(|j| j.joint_id == bone.id).unwrap();
            *transform = Transform::from_matrix(pose_mat.mat);
        }
        if bone.skeleton_id == 1 {
            let pose_mat = pose_joints.iter().find(|j| j.joint_id == bone.id).unwrap();
            *transform = Transform::from_matrix(pose_mat.mat);
        }
        if bone.skeleton_id == 2 {
            let pose_mat = virasana.iter().find(|j| j.joint_id == bone.id).unwrap();
            *transform = Transform::from_matrix(pose_mat.mat);
        }
        if bone.skeleton_id == 3 {
            let pose_mat = matsyendrasana
                .iter()
                .find(|j| j.joint_id == bone.id)
                .unwrap();
            *transform = Transform::from_matrix(pose_mat.mat);
        }
    }
}

fn load_resources(mut commands: Commands, asset_server: Res<AssetServer>) {
    //serialize_db();
    let asana_data: AsanaData = deserialize_db();
    commands.insert_resource(YogaAssets {
        font: asset_server.load("fonts/Roboto-Regular.ttf"),
        font_color: Color::srgb_u8(207, 207, 207),
        possible_asanas: (0..asana_data.asanas.len()).collect::<Vec<usize>>(),
        asanas: asana_data,
        current_idx: 0,
        asana_name_entry: String::new(),
        check_sanskrit: false,
    });
}

fn keyboard_input_system(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut yoga_assets: ResMut<YogaAssets>,
    bones: Query<(Entity, &mut Transform, &Bone)>,
    asana_text: Query<&mut Text, With<AsanaName>>,
) {
    if keyboard_input.just_pressed(KeyCode::ArrowUp) {
        yoga_assets.current_idx = (yoga_assets.current_idx + 1) % yoga_assets.asanas.asanas.len();
        set_pose(yoga_assets, bones, asana_text);
    } else if keyboard_input.just_pressed(KeyCode::ArrowDown) {
        let length = yoga_assets.asanas.asanas.len();
        yoga_assets.current_idx = (yoga_assets.current_idx + length - 1) % length;
        set_pose(yoga_assets, bones, asana_text);
    }
}

fn deserialize_db() -> AsanaData {
    // asanas: Vec<AsanaDB>,
    // poses: HashMap<i32, Vec<Joint>>,
    let db = include_bytes!("../out_db");
    bincode::decode_from_slice(db, bincode::config::legacy())
        .unwrap()
        .0
}

fn load_pose(sanskrit: &str, yoga: &YogaAssets) -> Vec<JointMatrix> {
    let asana = yoga
        .asanas
        .asanas
        .iter()
        .find(|asana| asana.sanskrit == sanskrit)
        .unwrap();
    let joints = yoga.asanas.poses.get(&asana.pose_id).unwrap();
    joints
        .iter()
        .map(|joint| JointMatrix {
            mat: joint.matrix(),
            joint_id: joint.joint_id,
        })
        .collect::<Vec<JointMatrix>>()
}

fn default_viewpoint() -> (Transform, Vec3) {
    let mut transform = Transform::default();
    transform.translation.x = 108.36059;
    transform.translation.y = -6.946327;
    transform.translation.z = -190.86304;
    transform.rotation.x = -0.019470416;
    transform.rotation.y = 0.96626204;
    transform.rotation.z = 0.076762356;
    transform.rotation.w = 0.2450841;
    let focus = Vec3 {
        x: 0.87379193,
        y: -43.005276,
        z: 7.39,
    };
    (transform, focus)
}

fn spawn_camera(mut commands: Commands) {
    let (transform, focus) = default_viewpoint();
    commands.spawn((
        Name::new("Camera"),
        Camera3d::default(),
        transform,
        PanOrbitCamera {
            focus,
            radius: Some((transform.translation - focus).length()),
            button_orbit: MouseButton::Right,
            modifier_pan: Some(KeyCode::ShiftLeft),
            ..Default::default()
        },
        //GizmoCamera,
    ));

    commands.insert_resource(OriginalCameraTransform(transform));
}

fn spawn_mat(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let material = StandardMaterial {
        base_color: Color::Srgba(Srgba::rgb(0.1, 0.1, 0.5)),
        reflectance: 0.2,
        perceptual_roughness: 0.95,
        ..Default::default()
    };
    let material_handle = materials.add(material);

    commands
        .spawn((
            Mesh3d(meshes.add(Cuboid::new(57.35 * 2.0, 0.5 * 2.0, 21.7 * 2.0))),
            Transform::from_xyz(0.0, -109.5, 0.0),
            MeshMaterial3d(material_handle),
        ))
        .observe(bone_click);

    let height = 75.0;
    let x = 50.0;
    let z = 25.0;
    let lights = vec![
        Vec3::new(-x, height, z),
        Vec3::new(x, height, z),
        Vec3::new(-x, height, -z),
        Vec3::new(x, height, -z),
    ];
    for (light_number, light_translation) in lights.into_iter().enumerate() {
        let rotation = Quat::from_rotation_x((-90.0_f32).to_radians());
        let light = commands
            .spawn((
                SpotLight {
                    shadow_maps_enabled: true,
                    intensity: 1_000_000_000.0,
                    range: 250.0,
                    radius: 45.0,
                    ..Default::default()
                },
                Transform::from_translation(light_translation).with_rotation(rotation),
                Name::from(format!("my spot {light_number}")),
            ))
            .id();

        let axis = spawn_entity_axis(
            &mut commands,
            &mut meshes,
            &mut materials,
            Visibility::Visible,
        );
        commands.entity(light).add_child(axis);
    }
}

fn spawn_bone(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    material: Handle<StandardMaterial>,
    materials: &mut ResMut<Assets<StandardMaterial>>,
    bone_cube: &BoneCube,
    bone_id: i32,
    bone_parent: Entity,
    skeleton_id: i32,
) -> Entity {
    let pickable = false;
    let make_bone_axis = true;
    let new_bone = if pickable {
        commands
            .spawn((
                Mesh3d(meshes.add(make_bone_mesh(bone_cube))),
                MeshMaterial3d(material),
                bone_cube.transform,
                //Transform::IDENTITY,
                Pickable {
                    should_block_lower: false,
                    is_hoverable: true,
                },
                //PickSelection { is_selected: false },
                /*
                                OutlineVolume {
                                    visible: false,
                                    colour: Color::WHITE,
                                    width: 2.0,
                                },
                                OutlineStencil::default(),
                                OutlineMode::default(),
                                ComputedOutline::default(),
                */
                Name::from(bone_cube.name.clone()),
                Bone {
                    id: bone_id,
                    skeleton_id,
                },
            ))
            .observe(bone_click)
            .id()
    } else {
        commands
            .spawn((
                Mesh3d(meshes.add(make_bone_mesh(bone_cube))),
                Transform::IDENTITY,
                MeshMaterial3d(material),
                Name::from(bone_cube.name.clone()),
                Bone {
                    id: bone_id,
                    skeleton_id,
                },
            ))
            .id()
    };
    commands.entity(bone_parent).add_child(new_bone);
    if make_bone_axis {
        let axis = spawn_entity_axis(commands, meshes, materials, Visibility::Visible);
        commands.entity(new_bone).add_child(axis);
    }
    new_bone
}

fn spawn_main_skeleton(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    spawn_skeleton(
        commands.reborrow(),
        &mut meshes,
        &mut materials,
        0,
        Transform::IDENTITY,
    );
    let trans = Transform::from_translation(Vec3::new(50.0, 0.0, 0.0)).with_scale(Vec3::splat(0.5));
    spawn_skeleton(commands.reborrow(), &mut meshes, &mut materials, 1, trans);
    let trans =
        Transform::from_translation(Vec3::new(-50.0, 0.0, 0.0)).with_scale(Vec3::splat(0.5));
    spawn_skeleton(commands.reborrow(), &mut meshes, &mut materials, 2, trans);
    let trans =
        Transform::from_translation(Vec3::new(100.0, 0.0, 0.0)).with_scale(Vec3::splat(0.5));
    spawn_skeleton(commands, &mut meshes, &mut materials, 3, trans);
}

fn spawn_skeleton(
    mut commands: Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    materials: &mut ResMut<Assets<StandardMaterial>>,
    skeleton_id: i32,
    hips_transform: Transform,
) {
    let make_bone_axis = true;
    let material = StandardMaterial {
        base_color: Color::srgba_u8(166, 116, 51, 255),
        reflectance: 0.2,
        perceptual_roughness: 0.95,
        ..Default::default()
    };
    let material_handle = materials.add(material);

    let skeleton_parts = skeleton::skelly();
    let mut bone_id = 1;
    let axis_visible = Visibility::Visible;

    let name = "Hips".to_string();
    let mut bone = skeleton_parts.get(&name).unwrap();
    let mesh = make_bone_mesh(bone);
    let hips = commands
        .spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(material_handle.clone()),
            bone.transform,
            //Transform::IDENTITY,
            Pickable {
                should_block_lower: false,
                is_hoverable: true,
            },
            //PickSelection { is_selected: false },
            /*
                        OutlineVolume {
                            visible: false,
                            colour: Color::WHITE,
                            width: 2.0,
                        },
                        OutlineStencil::default(),
                        OutlineMode::default(),
                        ComputedOutline::default(),
            */
            Name::from(name),
            Bone {
                id: bone_id,
                skeleton_id,
            },
        ))
        .observe(bone_click)
        .id();

    let empty: Entity = commands
        .spawn((
            Skeleton { id: skeleton_id },
            hips_transform,
            Visibility::Visible,
            InheritedVisibility::default(),
            Name::from("bone axis"),
        ))
        .id();

    commands.entity(empty).add_child(hips);

    if make_bone_axis {
        let axis = spawn_entity_axis(&mut commands, meshes, materials, axis_visible);
        commands.entity(hips).add_child(axis);
    }
    bone_id += 1;

    let name = "Left Femur".to_string();
    bone = skeleton_parts.get(&name).unwrap();
    let mut prev_entity = spawn_bone(
        &mut commands,
        meshes,
        material_handle.clone(),
        materials,
        bone,
        bone_id,
        hips,
        skeleton_id,
    );
    bone_id += 1;

    let name = "Left Calf".to_string();
    let bone = skeleton_parts.get(&name).unwrap();
    prev_entity = spawn_bone(
        &mut commands,
        meshes,
        material_handle.clone(),
        materials,
        bone,
        bone_id,
        prev_entity,
        skeleton_id,
    );
    bone_id += 1;

    let name = "Left Foot".to_string();
    let bone = skeleton_parts.get(&name).unwrap();
    _ = spawn_bone(
        &mut commands,
        meshes,
        material_handle.clone(),
        materials,
        bone,
        bone_id,
        prev_entity,
        skeleton_id,
    );
    bone_id += 1;

    let name = "Right Femur".to_string();
    let bone = skeleton_parts.get(&name).unwrap();
    prev_entity = spawn_bone(
        &mut commands,
        meshes,
        material_handle.clone(),
        materials,
        bone,
        bone_id,
        hips,
        skeleton_id,
    );
    bone_id += 1;

    let name = "Right Calf".to_string();
    let bone = skeleton_parts.get(&name).unwrap();
    prev_entity = spawn_bone(
        &mut commands,
        meshes,
        material_handle.clone(),
        materials,
        bone,
        bone_id,
        prev_entity,
        skeleton_id,
    );
    bone_id += 1;

    let name = "Right Foot".to_string();
    let bone = skeleton_parts.get(&name).unwrap();
    _ = spawn_bone(
        &mut commands,
        meshes,
        material_handle.clone(),
        materials,
        bone,
        bone_id,
        prev_entity,
        skeleton_id,
    );
    bone_id += 1;

    let name = "Lumbar".to_string();
    let bone = skeleton_parts.get(&name).unwrap();
    prev_entity = hips;
    let _l_spine_length = 9.0;

    for _i in (1..=5).rev() {
        prev_entity = spawn_bone(
            &mut commands,
            meshes,
            material_handle.clone(),
            materials,
            bone,
            bone_id,
            prev_entity,
            skeleton_id,
        );
        bone_id += 1;
    }

    let name = "Thoracic".to_string();
    let bone = skeleton_parts.get(&name).unwrap();
    let _t_spine_length = 19.0;
    for _i in (1..=12).rev() {
        prev_entity = spawn_bone(
            &mut commands,
            meshes,
            material_handle.clone(),
            materials,
            bone,
            bone_id,
            prev_entity,
            skeleton_id,
        );
        bone_id += 1;
    }

    let name = "Cervical".to_string();
    let mut bone = skeleton_parts.get(&name).unwrap().clone();
    let _c_spine_length = 8.0;
    let mut c7 = prev_entity;
    for i in (1..=7).rev() {
        bone.name = format!("{name} {i}");
        prev_entity = spawn_bone(
            &mut commands,
            meshes,
            material_handle.clone(),
            materials,
            &bone,
            bone_id,
            prev_entity,
            skeleton_id,
        );
        if i == 7 {
            c7 = prev_entity;
        }
        bone_id += 1;
    }

    let name = "Head".to_string();
    let bone = skeleton_parts.get(&name).unwrap();
    _ = spawn_bone(
        &mut commands,
        meshes,
        material_handle.clone(),
        materials,
        bone,
        bone_id,
        c7,
        skeleton_id,
    );
    bone_id += 1;

    let name = "Left Clavical".to_string();
    let bone = skeleton_parts.get(&name).unwrap();
    prev_entity = spawn_bone(
        &mut commands,
        meshes,
        material_handle.clone(),
        materials,
        bone,
        bone_id,
        c7,
        skeleton_id,
    );
    bone_id += 1;

    let name = "Left Arm".to_string();
    let bone = skeleton_parts.get(&name).unwrap();
    prev_entity = spawn_bone(
        &mut commands,
        meshes,
        material_handle.clone(),
        materials,
        bone,
        bone_id,
        prev_entity,
        skeleton_id,
    );
    bone_id += 1;

    let name = "Left Forearm".to_string();
    let bone = skeleton_parts.get(&name).unwrap();
    prev_entity = spawn_bone(
        &mut commands,
        meshes,
        material_handle.clone(),
        materials,
        bone,
        bone_id,
        prev_entity,
        skeleton_id,
    );
    bone_id += 1;

    let name = "Left Hand".to_string();
    let bone = skeleton_parts.get(&name).unwrap();
    _ = spawn_bone(
        &mut commands,
        meshes,
        material_handle.clone(),
        materials,
        bone,
        bone_id,
        prev_entity,
        skeleton_id,
    );
    bone_id += 1;

    prev_entity = c7;

    let name = "Right Clavical".to_string();
    let bone = skeleton_parts.get(&name).unwrap();
    prev_entity = spawn_bone(
        &mut commands,
        meshes,
        material_handle.clone(),
        materials,
        bone,
        bone_id,
        prev_entity,
        skeleton_id,
    );
    bone_id += 1;

    let name = "Right Arm".to_string();
    let bone = skeleton_parts.get(&name).unwrap();
    prev_entity = spawn_bone(
        &mut commands,
        meshes,
        material_handle.clone(),
        materials,
        bone,
        bone_id,
        prev_entity,
        skeleton_id,
    );
    bone_id += 1;

    let name = "Right Forearm".to_string();
    let bone = skeleton_parts.get(&name).unwrap();
    prev_entity = spawn_bone(
        &mut commands,
        meshes,
        material_handle.clone(),
        materials,
        bone,
        bone_id,
        prev_entity,
        skeleton_id,
    );
    bone_id += 1;

    let name = "Right Hand".to_string();
    let bone = skeleton_parts.get(&name).unwrap();
    _ = spawn_bone(
        &mut commands,
        meshes,
        material_handle.clone(),
        materials,
        bone,
        bone_id,
        prev_entity,
        skeleton_id,
    );
}

fn button_clicked(
    mut cam_query: Query<(&mut PanOrbitCamera, &mut Transform)>,
    interactions: Query<&Pressed, (With<ResetViewButton>, Changed<Pressed>)>,
) {
    for _pressed in interactions {
        let (default_transform, default_focus) = default_viewpoint();
        if let Ok((mut pan_orbit, mut transform)) = cam_query.single_mut() {
            pan_orbit.target_focus = default_focus;
            *transform = default_transform;
            pan_orbit.force_update = true;
            pan_orbit.is_upside_down = false;
            pan_orbit.target_radius = (transform.translation - default_focus).length();
        }
    }
}

fn setup_ui(mut commands: Commands, my_assets: Res<YogaAssets>) {
    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(20.0),
                justify_content: JustifyContent::Center, // horizontally
                align_items: AlignItems::Center,         // vertically
                flex_direction: FlexDirection::Column,
                ..default()
            },
            MainMenu,
            Name::new("Yoga Menu"),
        ))
        .with_children(|commands| {
            commands.spawn((
                Name::new("AsanaName"),
                Node {
                    justify_content: JustifyContent::Center, // horizontally
                    align_items: AlignItems::Center,         // vertically
                    margin: UiRect::all(Val::Px(5.0)),
                    ..default()
                },
                children![(
                    AsanaName,
                    Text::new("YogaMat Lives!"),
                    TextFont {
                        font: my_assets.font.clone().into(),
                        font_size: FontSize::Px(30.0),
                        ..default()
                    },
                    TextColor(my_assets.font_color),
                )],
            ));
            commands
                .spawn((
                    bevy::ui_widgets::Button,
                    ResetViewButton,
                    Node {
                        width: Val::Px(100.0),
                        height: Val::Px(40.0),
                        justify_content: JustifyContent::Center, // horizontally
                        align_items: AlignItems::Center,         // vertically
                        margin: UiRect::all(Val::Percent(2.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb_u8(28, 31, 33)),
                ))
                .with_children(|commands| {
                    commands.spawn((
                        Node {
                            width: Val::Px(100.0),
                            height: Val::Px(40.0),
                            justify_content: JustifyContent::Center, // horizontally
                            align_items: AlignItems::Center,         // vertically
                            margin: UiRect::all(Val::Percent(3.0)),
                            ..default()
                        },
                        children![(
                            Text::new("Reset View"),
                            TextFont {
                                font: my_assets.font.clone().into(),
                                font_size: FontSize::Px(18.0),
                                ..default()
                            },
                            TextColor(my_assets.font_color),
                        )],
                    ));
                });
        });
}

fn spawn_entity_axis(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    materials: &mut ResMut<Assets<StandardMaterial>>,
    initial_visibility: Visibility,
) -> Entity {
    let length = 7.0;
    let width = 0.2;
    //let x = Box::new(x_length, y_length, z_length);
    let x = Cuboid::new(length, width, width);
    let y = Cuboid::new(width, length, width);
    let z = Cuboid::new(width, width, length);

    let empty: Entity = commands
        .spawn((
            Transform::IDENTITY,
            initial_visibility,
            InheritedVisibility::default(),
            Name::from("bone axis"),
        ))
        .id();

    let mut transform = Transform::default();
    transform.translation.x = length / 2.0;
    commands.entity(empty).with_children(|parent| {
        parent.spawn((
            Name::from("x-axis"),
            Mesh3d(meshes.add(x)),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb(1.0, 0.0, 0.0),
                ..Default::default()
            })),
            transform,
            BoneAxis,
            NotShadowCaster,
        ));

        let mut transform = Transform::default();
        transform.translation.y = length / 2.0;

        parent.spawn((
            Name::from("y-axis"),
            Mesh3d(meshes.add(y)),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb(0.0, 1.0, 0.0),
                ..Default::default()
            })),
            transform,
            BoneAxis,
            NotShadowCaster,
        ));

        let mut transform = Transform::default();
        transform.translation.z = length / 2.0;

        parent.spawn((
            Name::from("z-axis"),
            Mesh3d(meshes.add(z)),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb(0.0, 0.0, 1.0),
                ..Default::default()
            })),
            transform,
            BoneAxis,
            NotShadowCaster,
        ));
    });
    empty
}

fn spawn_main_axis(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let length = 200.0;
    let width = 0.2;
    //let x = Cuboid::new(x_length, y_length, z_length);
    let x = Cuboid::new(length, width, width);
    let y = Cuboid::new(width, length, width);
    let z = Cuboid::new(width, width, length);

    let empty: Entity = commands
        .spawn((
            Transform::from_translation(Vec3::ZERO),
            Visibility::Hidden,
            InheritedVisibility::default(),
            Name::from("Main Axis"),
        ))
        .id();

    let mut transform = Transform::default();
    transform.translation.x = length / 2.0;

    commands.entity(empty).with_children(|parent| {
        parent.spawn((
            Name::from("x-axis"),
            Mesh3d(meshes.add(x)),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb(1.0, 0.0, 0.0),
                ..Default::default()
            })),
            transform,
        ));

        let mut transform = Transform::default();
        transform.translation.y = length / 2.0;
        parent.spawn((
            Name::from("y-axis"),
            Mesh3d(meshes.add(y)),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb(0.0, 1.0, 0.0),
                ..Default::default()
            })),
            transform,
        ));

        let mut transform = Transform::default();
        transform.translation.z = length / 2.0;
        parent.spawn((
            Name::from("z-axis"),
            Mesh3d(meshes.add(z)),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb(0.0, 0.0, 1.0),
                ..Default::default()
            })),
            transform,
        ));
    });
}

fn bone_click(
    mut click: On<PointerRelease>,
    bones: Query<(Entity, &Bone /*, &mut PickSelection*/, &Name)>,
) {
    click.propagate(false);
    let len = bones.iter().len();
    info!("click bone query len {}", len);
    for (_entity, _bone /*, mut pick*/, _name) in bones {
        //pick.is_selected = entity == click.entity;
    }
}
