use std::time::Duration;

use bevy::{
    audio::{PlaybackMode, Volume},
    color::palettes::css,
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    input::common_conditions::input_pressed,
    math::{
        bounding::{Aabb2d, BoundingCircle, IntersectsVolume},
        ops::powf,
    },
    post_process::bloom::Bloom,
    prelude::*,
    time::common_conditions::on_timer,
    ui_widgets::{Activate, Button, UiWidgetsPlugins, observe},
    window::WindowResolution,
};
use rand::Rng;

const RED: Color = Color::srgb(3.0, 0.0, 1.0);
const CYAN: Color = Color::srgb(0.0, 3.0, 3.0);

const PLAYER_SIZE: Vec2 = Vec2::splat(64.0);
const ENEMY_RADIUS: f32 = 24.0;

#[derive(States, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
enum GameState {
    #[default]
    Loading,
    MainMenu,
    Playing,
    GameOver,
}

#[derive(Resource, Deref, DerefMut)]
struct SoundEffect(Handle<AudioSource>);

fn main() {
    App::new()
        .add_plugins((
            DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window {
                    resolution: WindowResolution::new(1200, 1200),
                    ..default()
                }),
                ..default()
            }),
            UiWidgetsPlugins,
        ))
        .insert_resource(Score(0))
        .init_state::<GameState>()
        .add_systems(OnEnter(GameState::Loading), setup)
        .add_systems(OnEnter(GameState::MainMenu), setup_main_menu_system)
        .add_systems(OnExit(GameState::MainMenu), cleanup_main_menu_system)
        .add_systems(OnEnter(GameState::Playing), setup_game)
        // At the start of the frame, restore the camera's transform to its unshaken state.
        .add_systems(PreUpdate, reset_transform)
        .add_systems(
            Update,
            (
                player_movement_system,
                player_switch_system,
                enemy_movement_system,
                sprite_color_system,
                update_score_system,
            )
                .run_if(in_state(GameState::Playing)),
        )
        .add_systems(Update, particle_animation_system)
        .add_systems(
            FixedUpdate,
            (
                enemy_spawn_system,
                collision_system,
                increase_difficulty_system.run_if(on_timer(Duration::from_secs(10))),
            )
                .run_if(in_state(GameState::Playing)),
        )
        // Just before the end of the frame, apply the shake.
        // This is ordered so that the transform propagation produces correct values for the global transform, which is used by Bevy's rendering.
        .add_systems(PostUpdate, shake_camera.before(TransformSystems::Propagate))
        .add_systems(OnEnter(GameState::GameOver), show_game_over_system)
        .add_systems(OnExit(GameState::GameOver), cleanup_game_system)
        // Press Space to start the game from the main menu or restart it from the game over screen.
        .add_systems(
            Update,
            (|mut next_state: ResMut<NextState<GameState>>| {
                next_state.set(GameState::Playing);
            })
            .run_if(
                (in_state(GameState::MainMenu).or(in_state(GameState::GameOver)))
                    .and(input_pressed(KeyCode::Space)),
            ),
        )
        .run();
}

fn setup(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    // Camera
    commands.spawn((
        Camera2d,
        Camera {
            clear_color: ClearColorConfig::Custom(Color::BLACK),
            ..default()
        },
        CameraShakeConfig {
            trauma_decay_per_second: TRAUMA_DECAY_PER_SECOND,
            exponent: TRAUMA_EXPONENT,
            max_angle: MAX_ANGLE,
            max_translation: MAX_TRANSLATION,
            noise_speed: NOISE_SPEED,
        },
        Bloom::NATURAL,
        Tonemapping::TonyMcMapface,
        DebandDither::Enabled,
    ));

    // UI
    commands.spawn((
        Text::default(),
        TextShadow::default(),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(10.0),
            left: Val::Px(10.0),
            ..default()
        },
    ));

    // Prepare assets for enemies
    let enemy_mesh = meshes.add(Circle::new(24.0));
    let red_material = materials.add(ColorMaterial::from(RED));
    let cyan_material = materials.add(ColorMaterial::from(CYAN));

    commands.insert_resource(EnemySpawnPrefabs {
        enemy_mesh,
        red_material,
        cyan_material,
    });

    commands.insert_resource(SoundEffect(asset_server.load("sfx/laser5.mp3")));

    // Play soundtrack
    let soundtrack = asset_server.load::<AudioSource>("music/SkyVibe-HighFrequency.ogg");
    commands.spawn((
        AudioPlayer(soundtrack),
        PlaybackSettings {
            mode: PlaybackMode::Loop,
            volume: Volume::Decibels(-25.),
            ..default()
        },
    ));

    next_state.set(GameState::MainMenu);
}

fn setup_main_menu_system(mut commands: Commands) {
    commands.spawn((
        MainMenu,
        Node {
            width: percent(100),
            height: percent(100),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            row_gap: px(100),
            ..default()
        },
        children![
            (
                Text::default(),
                Node { ..default() },
                children![
                    (
                        TextSpan::new("Chroma"),
                        TextFont {
                            font_size: 64.0,
                            ..default()
                        },
                        TextColor(Color::srgb(1.0, 0.0, 0.33)),
                    ),
                    (
                        TextSpan::new("Shift"),
                        TextFont {
                            font_size: 64.0,
                            ..default()
                        },
                        TextColor(Color::srgb(0.0, 1.0, 1.0)),
                    )
                ]
            ),
            (
                Button,
                Node {
                    width: px(450.0),
                    height: px(100.0),
                    border: UiRect::all(px(5.0)),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BorderColor::all(Color::WHITE),
                BorderRadius::all(px(12.0)),
                BackgroundColor(css::GRAY.into()),
                observe(
                    |_: On<Activate>, mut next_state: ResMut<NextState<GameState>>| {
                        next_state.set(GameState::Playing);
                    }
                ),
                children![(
                    Text::new("Press Space to Start"),
                    TextFont {
                        font_size: 32.0,
                        ..default()
                    },
                    TextShadow::default(),
                )]
            )
        ],
    ));
}

fn cleanup_main_menu_system(mut commands: Commands, ui: Query<Entity, With<MainMenu>>) {
    for entity in &ui {
        commands.entity(entity).despawn();
    }
}

fn setup_game(mut commands: Commands, mut score: ResMut<Score>) {
    // Player
    commands
        .spawn((
            PlayerOutline,
            Sprite {
                color: Color::WHITE,
                custom_size: Some(PLAYER_SIZE),
                ..default()
            },
            Transform::default(),
        ))
        .with_child((
            Player,
            Sprite {
                color: Color::BLACK,
                custom_size: Some(Vec2::new(56.0, 56.0)),
                ..default()
            },
            Transform::from_xyz(0.0, 0.0, 1.0),
            BodyColor::Red,
        ));

    // Enemy spawn timer
    commands.insert_resource(EnemySpawnTimer(Timer::from_seconds(
        2.0,
        TimerMode::Repeating,
    )));

    commands.insert_resource(EnemyInitialSpeed(100.0));

    // Reset score
    **score = 0;
}

fn player_movement_system(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut player: Single<&mut Transform, With<PlayerOutline>>,
    time: Res<Time>,
) {
    let mut direction = Vec3::ZERO;

    if keyboard_input.pressed(KeyCode::KeyW) {
        direction.y += 1.0;
    }
    if keyboard_input.pressed(KeyCode::KeyS) {
        direction.y -= 1.0;
    }
    if keyboard_input.pressed(KeyCode::KeyA) {
        direction.x -= 1.0;
    }
    if keyboard_input.pressed(KeyCode::KeyD) {
        direction.x += 1.0;
    }

    player.translation += direction.normalize_or_zero() * time.delta_secs() * 400.0;

    // Clamp player position within bounds
    player.translation.x = player.translation.x.clamp(-568.0, 568.0);
    player.translation.y = player.translation.y.clamp(-568.0, 568.0);
}

fn player_switch_system(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    player: Single<&mut BodyColor, With<Player>>,
) {
    let mut body = player.into_inner();

    if keyboard_input.just_pressed(KeyCode::Space) {
        *body = match *body {
            BodyColor::Red => BodyColor::Cyan,
            BodyColor::Cyan => BodyColor::Red,
        };
    }
}

fn sprite_color_system(mut sprites: Query<(&BodyColor, &mut Sprite)>) {
    for (body_color, mut sprite) in sprites.iter_mut() {
        sprite.color = match body_color {
            BodyColor::Red => RED,
            BodyColor::Cyan => CYAN,
        };
    }
}

fn enemy_spawn_system(
    mut commands: Commands,
    mut timer: ResMut<EnemySpawnTimer>,
    enemy_spawn_prefabs: Res<EnemySpawnPrefabs>,
    enemy_initial_speed: Res<EnemyInitialSpeed>,
    time: Res<Time>,
) {
    timer.tick(time.delta());

    if timer.just_finished() {
        let mut rng = rand::rng();

        // Randomly choose spawn position on the edges
        let a = rng.random_range(-660.0..660.0);
        let b = if rng.random::<bool>() { 660.0 } else { -660.0 };

        // Randomly decide which coordinate gets which value
        let (x, y) = if rng.random::<bool>() { (a, b) } else { (b, a) };
        let transform = Transform::from_xyz(x, y, 0.0);

        // Randomly decide enemy color
        let (body, material) = if rng.random::<bool>() {
            (BodyColor::Red, enemy_spawn_prefabs.red_material.clone())
        } else {
            (BodyColor::Cyan, enemy_spawn_prefabs.cyan_material.clone())
        };

        commands.spawn((
            Enemy,
            Mesh2d(enemy_spawn_prefabs.enemy_mesh.clone()),
            MeshMaterial2d(material),
            transform,
            body,
            Speed(enemy_initial_speed.0),
        ));
    }
}

fn increase_difficulty_system(
    mut enemy_timer: ResMut<EnemySpawnTimer>,
    mut enemy_initial_speed: ResMut<EnemyInitialSpeed>,
) {
    // Slightly decrease spawn timer
    let secs = (enemy_timer.duration().as_secs_f32() * 0.9).max(0.25);
    enemy_timer.set_duration(Duration::from_secs_f32(secs));

    // Slightly increase enemy initial speed
    enemy_initial_speed.0 *= 1.1;
}

fn enemy_movement_system(
    player: Single<&GlobalTransform, With<PlayerOutline>>,
    mut enemies: Query<(&Speed, &mut Transform), With<BodyColor>>,
    time: Res<Time>,
) {
    let player_transform = player.into_inner();
    let player_position = player_transform.translation().truncate();

    for (speed, mut transform) in enemies.iter_mut() {
        let direction = (player_position - transform.translation.truncate())
            .normalize_or_zero()
            .extend(0.0);

        transform.translation += direction * speed.0 * time.delta_secs();
    }
}

fn collision_system(
    mut commands: Commands,
    mut next_state: ResMut<NextState<GameState>>,
    mut score: ResMut<Score>,
    mut camera_shake: Single<&mut CameraShakeState, With<Camera>>,
    player: Single<(&ChildOf, &GlobalTransform, &BodyColor), With<Player>>,
    enemies: Query<(Entity, &GlobalTransform, &BodyColor), With<Enemy>>,
    sound_effect: Res<SoundEffect>,
) {
    let (player_entity, player_transform, player_body) = player.into_inner();
    let player_bbox = Aabb2d::new(player_transform.translation().truncate(), PLAYER_SIZE / 2.0);

    for (enemy, enemy_transform, enemy_body) in enemies {
        let enemy_bbox =
            BoundingCircle::new(enemy_transform.translation().truncate(), ENEMY_RADIUS);

        if player_bbox.intersects(&enemy_bbox) {
            let (color, transform) = if player_body == enemy_body {
                commands.entity(enemy).despawn();
                **score += 1;
                (enemy_body, enemy_transform)
            } else {
                commands.entity(player_entity.parent()).despawn();
                next_state.set(GameState::GameOver);
                camera_shake.trauma = 0.5;
                (player_body, player_transform)
            };

            let mut rng = rand::rng();
            let num_particles = rng.random_range(5..15);
            let color = match color {
                BodyColor::Red => RED,
                BodyColor::Cyan => CYAN,
            };

            for _ in 0..num_particles {
                commands.spawn(particle(&mut rng, transform.compute_transform(), color));
            }

            commands.spawn((AudioPlayer(sound_effect.clone()), PlaybackSettings::DESPAWN));
        }
    }
}

fn particle(mut rng: impl rand::Rng, transform: Transform, color: Color) -> impl Bundle {
    let size = rng.random_range(4.0..8.0);
    let life_time = rng.random_range(0.5..1.5);
    let rotation_speed = rng.random_range(-10.0..10.0);
    let velocity = Vec3::new(
        rng.random_range(-50.0..50.0),
        rng.random_range(-50.0..50.0),
        0.0,
    );

    (
        Sprite {
            color,
            custom_size: Some(Vec2::splat(size)),
            ..default()
        },
        transform,
        ParticleEffect {
            age: 0.0,
            life_time,
            rotation_speed,
            velocity,
        },
    )
}

fn particle_animation_system(
    mut commands: Commands,
    mut particles: Query<(Entity, &mut ParticleEffect, &mut Transform, &mut Sprite)>,
    time: Res<Time>,
) {
    for (entity, mut effect, mut transform, mut sprite) in particles.iter_mut() {
        effect.age += time.delta_secs();
        if effect.age >= effect.life_time {
            commands.entity(entity).despawn();
            continue;
        }

        // Update position
        transform.translation += effect.velocity * time.delta_secs();

        // Update rotation
        transform.rotate_z(effect.rotation_speed * time.delta_secs());

        // Update alpha
        let alpha = 1.0 - (effect.age / effect.life_time);
        sprite.color.set_alpha(alpha);
    }
}

fn update_score_system(score: Res<Score>, score_text: Single<&mut Text>) {
    let mut text = score_text.into_inner();
    text.0 = format!("Score: {}", **score);
}

fn show_game_over_system(mut commands: Commands) {
    commands.spawn((
        GameOverUi,
        Node {
            width: percent(100),
            height: percent(100),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        children![(
            Button,
            Node {
                width: px(200.0),
                height: px(100.0),
                border: UiRect::all(px(5.0)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BorderColor::all(Color::WHITE),
            BorderRadius::all(px(12.0)),
            BackgroundColor(css::GRAY.into()),
            observe(
                |_: On<Activate>, mut next_state: ResMut<NextState<GameState>>| {
                    next_state.set(GameState::Playing);
                }
            ),
            children![(
                Text::new("Restart"),
                TextFont {
                    font_size: 32.0,
                    ..default()
                },
                TextShadow::default(),
            )]
        )],
    ));
}

fn cleanup_game_system(
    mut commands: Commands,
    ui: Query<Entity, With<GameOverUi>>,
    enemies: Query<Entity, With<Enemy>>,
) {
    for entity in &ui {
        commands.entity(entity).despawn();
    }
    for entity in &enemies {
        commands.entity(entity).despawn();
    }
}

/// Let's start with the core mechanic: how do we shake the camera?
/// This system runs right at the end of the frame, so that we can sneak in the shake effect before rendering kicks in.
fn shake_camera(
    camera_shake: Single<(&mut CameraShakeState, &CameraShakeConfig, &mut Transform)>,
    time: Res<Time>,
) {
    let (mut camera_shake, config, mut transform) = camera_shake.into_inner();

    // Before we even start thinking about the shake, we save the original transform so it's not lost.
    // At the start of the next frame, we will restore the camera's transform to this original transform.
    camera_shake.original_transform = *transform;

    // To generate the transform offset, we use a noise function. Noise is like a random number generator, but cooler.
    // Let's start with a visual intuition: <https://assets-global.website-files.com/64b6d182aee713bd0401f4b9/64b95974ec292aabac45fc8e_image.png>
    // The image on the left is made from pure randomness, the image on the right is made from a kind of noise called Perlin noise.
    // Notice how the noise has much more "structure" than the randomness? How it looks like it has peaks and valleys?
    // This property makes noise very desirable for a variety of visual effects. In our case, what we want is that the
    // camera does not wildly teleport around the world, but instead *moves* through the world frame by frame.
    // We can use 1D Perlin noise for this, which takes one input and outputs a value between -1.0 and 1.0. If we increase the input by a little bit,
    // like by the time since the last frame, we get a different output that is still "close" to the previous one.

    // This is the input to the noise function. Just using the elapsed time is pretty good input,
    // since it means that noise generations that are close in time will be close in output.
    // We simply multiply it by a constant to be able to "speed up" or "slow down" the noise.
    let t = time.elapsed_secs() * config.noise_speed;

    // Now we generate three noise values. One for the rotation, one for the x-offset, and one for the y-offset.
    // But if we generated those three noise values with the same input, we would get the same output three times!
    // To avoid this, we simply add a random offset to each input.
    // You can think of this as the seed value you would give a random number generator.
    let rotation_noise = perlin_noise::generate(t + 0.0);
    let x_noise = perlin_noise::generate(t + 100.0);
    let y_noise = perlin_noise::generate(t + 200.0);

    // Games often deal with linear increments. For example, if an enemy deals 10 damage and attacks you 2 times, you will take 20 damage.
    // But that's not how impact feels! Human senses are much more attuned to exponential changes.
    // So, we make sure that the `shake` value we use is an exponential function of the trauma.
    // But doesn't this make the value explode? Fortunately not: since `trauma` is between 0.0 and 1.0, exponentiating it will actually make it smaller!
    // See <https://www.wolframalpha.com/input?i=plot+x+and+x%5E2+and+x%5E3+for+x+in+%5B0%2C+1%5D> for a graph.
    let shake = powf(camera_shake.trauma, config.exponent);

    // Now, to get the final offset, we multiply this noise value by the shake value and the maximum value.
    // The noise value is in [-1, 1], so by multiplying it with a maximum value, we get a value in [-max_value, +max_value].
    // Multiply this by the shake value to get the exponential effect, and we're done!
    let roll_offset = rotation_noise * shake * config.max_angle;
    let x_offset = x_noise * shake * config.max_translation;
    let y_offset = y_noise * shake * config.max_translation;

    // Finally, we apply the offset to the camera's transform. Since we already stored the original transform,
    // and this system runs right at the end of the frame, we can't accidentally break any game logic by changing the transform.
    transform.translation.x += x_offset;
    transform.translation.y += y_offset;
    transform.rotate_z(roll_offset);

    // Some bookkeeping at the end: trauma should decay over time.
    camera_shake.trauma -= config.trauma_decay_per_second * time.delta_secs();
    camera_shake.trauma = camera_shake.trauma.clamp(0.0, 1.0);
}

/// Restore the camera's transform to its unshaken state.
/// Runs at the start of the frame, so that gameplay logic doesn't need to care about camera shake.
fn reset_transform(camera_shake: Single<(&CameraShakeState, &mut Transform)>) {
    let (camera_shake, mut transform) = camera_shake.into_inner();
    *transform = camera_shake.original_transform;
}

#[derive(Component)]
struct Player;

#[derive(Component)]
struct PlayerOutline;

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
enum BodyColor {
    Red,
    Cyan,
}

#[derive(Component)]
struct Enemy;

#[derive(Component)]
struct ParticleEffect {
    age: f32,
    life_time: f32,
    rotation_speed: f32,
    velocity: Vec3,
}

#[derive(Component)]
struct Speed(f32);

#[derive(Resource, Deref, DerefMut)]
struct EnemySpawnTimer(Timer);

#[derive(Resource)]
struct EnemyInitialSpeed(f32);

#[derive(Resource)]
struct EnemySpawnPrefabs {
    enemy_mesh: Handle<Mesh>,
    red_material: Handle<ColorMaterial>,
    cyan_material: Handle<ColorMaterial>,
}

#[derive(Resource, Deref, DerefMut)]
struct Score(usize);

#[derive(Component)]
struct GameOverUi;

#[derive(Component)]
struct MainMenu;

/// The trauma decay rate controls how quickly the trauma decays.
/// 0.5 means that a full trauma of 1.0 will decay to 0.0 in 2 seconds.
const TRAUMA_DECAY_PER_SECOND: f32 = 0.5;

/// The trauma exponent controls how the trauma affects the shake.
/// Camera shakes don't feel punchy when they go up linearly, so we use an exponent of 2.0.
/// The higher the exponent, the more abrupt is the transition between no shake and full shake.
const TRAUMA_EXPONENT: f32 = 2.0;

/// The maximum angle the camera can rotate on full trauma.
/// 10.0 degrees is a somewhat high but still reasonable shake. Try bigger values for something more silly and wiggly.
const MAX_ANGLE: f32 = 10.0_f32.to_radians();

/// The maximum translation the camera will move on full trauma in both the x and y directions.
/// 20.0 px is a low enough displacement to not be distracting. Try higher values for an effect that looks like the camera is wandering around.
const MAX_TRANSLATION: f32 = 20.0;

/// How much we are traversing the noise function in arbitrary units per second.
/// This dictates how fast the camera shakes.
/// 20.0 is a fairly fast shake. Try lower values for a more dreamy effect.
const NOISE_SPEED: f32 = 20.0;

/// The current state of the camera shake that is updated every frame.
#[derive(Component, Debug, Default)]
struct CameraShakeState {
    /// The current trauma level in [0.0, 1.0].
    trauma: f32,
    /// The original transform of the camera before applying the shake.
    /// We store this so that we can restore the camera's transform to its original state at the start of the next frame.
    original_transform: Transform,
}

/// Configuration for the camera shake.
/// See the constants at the top of the file for some good default values and detailed explanations.
#[derive(Component, Debug)]
#[require(CameraShakeState)]
struct CameraShakeConfig {
    trauma_decay_per_second: f32,
    exponent: f32,
    max_angle: f32,
    max_translation: f32,
    noise_speed: f32,
}

/// Tiny 1D Perlin noise implementation. The mathematical details are not important here.
mod perlin_noise {
    use super::*;

    pub fn generate(x: f32) -> f32 {
        // Left coordinate of the unit-line that contains the input.
        let x_floor = x.floor() as usize;

        // Input location in the unit-line.
        let xf0 = x - x_floor as f32;
        let xf1 = xf0 - 1.0;

        // Wrap to range 0-255.
        let xi0 = x_floor & 0xFF;
        let xi1 = (x_floor + 1) & 0xFF;

        // Apply the fade function to the location.
        let t = fade(xf0).clamp(0.0, 1.0);

        // Generate hash values for each point of the unit-line.
        let h0 = PERMUTATION_TABLE[xi0];
        let h1 = PERMUTATION_TABLE[xi1];

        // Linearly interpolate between dot products of each gradient with its distance to the input location.
        let a = dot_grad(h0, xf0);
        let b = dot_grad(h1, xf1);
        a.interpolate_stable(&b, t)
    }

    // A cubic curve that smoothly transitions from 0 to 1 as t goes from 0 to 1
    fn fade(t: f32) -> f32 {
        t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
    }

    fn dot_grad(hash: u8, xf: f32) -> f32 {
        // In 1D case, the gradient may be either 1 or -1.
        // The distance vector is the input offset (relative to the smallest bound).
        if hash & 0x1 != 0 { xf } else { -xf }
    }

    // Perlin noise permutation table. This is a random sequence of the numbers 0-255.
    const PERMUTATION_TABLE: [u8; 256] = [
        0x97, 0xA0, 0x89, 0x5B, 0x5A, 0x0F, 0x83, 0x0D, 0xC9, 0x5F, 0x60, 0x35, 0xC2, 0xE9, 0x07,
        0xE1, 0x8C, 0x24, 0x67, 0x1E, 0x45, 0x8E, 0x08, 0x63, 0x25, 0xF0, 0x15, 0x0A, 0x17, 0xBE,
        0x06, 0x94, 0xF7, 0x78, 0xEA, 0x4B, 0x00, 0x1A, 0xC5, 0x3E, 0x5E, 0xFC, 0xDB, 0xCB, 0x75,
        0x23, 0x0B, 0x20, 0x39, 0xB1, 0x21, 0x58, 0xED, 0x95, 0x38, 0x57, 0xAE, 0x14, 0x7D, 0x88,
        0xAB, 0xA8, 0x44, 0xAF, 0x4A, 0xA5, 0x47, 0x86, 0x8B, 0x30, 0x1B, 0xA6, 0x4D, 0x92, 0x9E,
        0xE7, 0x53, 0x6F, 0xE5, 0x7A, 0x3C, 0xD3, 0x85, 0xE6, 0xDC, 0x69, 0x5C, 0x29, 0x37, 0x2E,
        0xF5, 0x28, 0xF4, 0x66, 0x8F, 0x36, 0x41, 0x19, 0x3F, 0xA1, 0x01, 0xD8, 0x50, 0x49, 0xD1,
        0x4C, 0x84, 0xBB, 0xD0, 0x59, 0x12, 0xA9, 0xC8, 0xC4, 0x87, 0x82, 0x74, 0xBC, 0x9F, 0x56,
        0xA4, 0x64, 0x6D, 0xC6, 0xAD, 0xBA, 0x03, 0x40, 0x34, 0xD9, 0xE2, 0xFA, 0x7C, 0x7B, 0x05,
        0xCA, 0x26, 0x93, 0x76, 0x7E, 0xFF, 0x52, 0x55, 0xD4, 0xCF, 0xCE, 0x3B, 0xE3, 0x2F, 0x10,
        0x3A, 0x11, 0xB6, 0xBD, 0x1C, 0x2A, 0xDF, 0xB7, 0xAA, 0xD5, 0x77, 0xF8, 0x98, 0x02, 0x2C,
        0x9A, 0xA3, 0x46, 0xDD, 0x99, 0x65, 0x9B, 0xA7, 0x2B, 0xAC, 0x09, 0x81, 0x16, 0x27, 0xFD,
        0x13, 0x62, 0x6C, 0x6E, 0x4F, 0x71, 0xE0, 0xE8, 0xB2, 0xB9, 0x70, 0x68, 0xDA, 0xF6, 0x61,
        0xE4, 0xFB, 0x22, 0xF2, 0xC1, 0xEE, 0xD2, 0x90, 0x0C, 0xBF, 0xB3, 0xA2, 0xF1, 0x51, 0x33,
        0x91, 0xEB, 0xF9, 0x0E, 0xEF, 0x6B, 0x31, 0xC0, 0xD6, 0x1F, 0xB5, 0xC7, 0x6A, 0x9D, 0xB8,
        0x54, 0xCC, 0xB0, 0x73, 0x79, 0x32, 0x2D, 0x7F, 0x04, 0x96, 0xFE, 0x8A, 0xEC, 0xCD, 0x5D,
        0xDE, 0x72, 0x43, 0x1D, 0x18, 0x48, 0xF3, 0x8D, 0x80, 0xC3, 0x4E, 0x42, 0xD7, 0x3D, 0x9C,
        0xB4,
    ];
}
