use std::time::Duration;

use bevy::ecs::relationship::RelationshipSourceCollection;
use bevy::prelude::*;
use bevy::core_pipeline::core_2d::Camera2d;
use bevy::dev_tools::fps_overlay::FpsOverlayPlugin;
use bevy::window::{PrimaryWindow, Window};
use bevy_pancam::{PanCamPlugin, PanCam};
use bevy_slippy_tiles::{
    world_coords_to_world_pixel, world_pixel_to_world_coords, Coordinates,
    DownloadSlippyTilesEvent, MapTile, Radius, SlippyTilesPlugin, SlippyTilesSettings, TileSize,
    ZoomLevel,
};
const LATITUDE: f64 = 52.455040534960574;
const LONGITUDE: f64 = 13.509400840651349;

#[derive(Resource)]
struct CurrentZoom {
    level: ZoomLevel,
    changed: bool,       // Track if zoom level has changed
    last_zoom_time: f32, // Time of last zoom operation
}

impl Default for CurrentZoom {
    fn default() -> Self {
        Self {
            level: ZoomLevel::L12,
            changed: false,
            last_zoom_time: 0.0,
        }
    }
}

#[derive(Component)]
struct TileBorder;


fn setup(
    mut commands: Commands,
    mut download_slippy_tile_events: EventWriter<DownloadSlippyTilesEvent>,
    current_zoom: Res<CurrentZoom>,
) {
    commands.spawn((
        Camera2d,
        PanCam::default(),
    ));

    let slippy_tile_event = DownloadSlippyTilesEvent {
        tile_size: TileSize::Normal,
        zoom_level: current_zoom.level,
        coordinates: Coordinates::from_latitude_longitude(LATITUDE, LONGITUDE),
        radius: Radius(10),
        use_cache: true,
    };
    download_slippy_tile_events.write(slippy_tile_event);

    commands.spawn((
        Text::new("Debug Info\nZoom Level: \n Scale: \nCoords: "),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(5.0),
            right: Val::Px(5.0),
            ..default()
        },
        TextShadow::default(),
        TextLayout::new_with_justify(JustifyText::Right),
        DebugText
    ));

}

fn update(
    mut commands: Commands,
    query: Query<(&PanCam, &Transform, &Projection), With<Camera2d>>,
    mut tile_query: Query<Entity, With<MapTile>>,
    mut current_zoom: ResMut<CurrentZoom>,
    mut download_slippy_tile_events: EventWriter<DownloadSlippyTilesEvent>,
    settings: Res<SlippyTilesSettings>,
) {
    for (pan_cam, transform, projection) in query.iter() {

        match projection {
            Projection::Orthographic(ortho) => {
                let scale = ortho.scale;
                let new_zoom = ((-scale.log2() + 8.0).round() as i32).clamp(4, 19);
                if new_zoom != current_zoom.level.to_u8() as i32 {
                    current_zoom.level = ZoomLevel::try_from(new_zoom as u8).unwrap_or(ZoomLevel::L19);
                    current_zoom.changed = true;
                    current_zoom.last_zoom_time = 0.0;
                }
            }
            _ => {}
        }
        if current_zoom.changed {
            current_zoom.last_zoom_time += 1.0 / 60.0; // Assuming 60 FPS, adjust as needed
            if current_zoom.last_zoom_time >= 0.2 { // 200 ms delay
                let transform_pos = vec2(transform.translation.x, transform.translation.y);
                let (ref_x, ref_y) = world_coords_to_world_pixel(
                                &bevy_slippy_tiles::LatitudeLongitudeCoordinates {
                                    latitude: settings.reference_latitude,
                                    longitude: settings.reference_longitude,
                                },
                                TileSize::Normal,
                                current_zoom.level,
                            );
                let offset = settings
                    .transform_offset
                    .map_or(Vec3::ZERO, |t| t.translation);
                let adjusted_position = transform_pos + offset.truncate();
                let world_coords = world_pixel_to_world_coords(
                    adjusted_position.x as f64 + ref_x,
                    adjusted_position.y as f64 + ref_y,
                    TileSize::Normal,
                    current_zoom.level,
                );
                // Clear existing tiles
                for entity in tile_query.iter_mut() {
                    commands.entity(entity).despawn();
                }
                let slippy_tile_event = DownloadSlippyTilesEvent {
                    tile_size: TileSize::Normal,
                    zoom_level: current_zoom.level,
                    coordinates: Coordinates::from_latitude_longitude(world_coords.latitude, world_coords.longitude),
                    radius: Radius(10),
                    use_cache: true,
                };
                download_slippy_tile_events.write(slippy_tile_event);
                current_zoom.changed = false; // Reset change flag after processing
            }
        }
    }
}

fn update_debug_text(
    query: Query<(&PanCam, &Camera, &Transform, &Projection, &GlobalTransform), With<Camera2d>>,
    q_window: Query<&Window, With<PrimaryWindow>>,
    mut text_query: Query<&mut Text, With<DebugText>>,
    current_zoom: Res<CurrentZoom>,
    settings: Res<SlippyTilesSettings>,
) {
    let window = q_window.single();
    let cursor = window.expect("window error").cursor_position().unwrap_or(Vec2::new(-1.0, -1.0));
    for (pan_cam, camera, transform, projection, global_transform) in query.iter() {
        let cursor_world_pos = camera.viewport_to_world_2d(global_transform, cursor).unwrap_or(Vec2::new(-1.0, -1.0));
        let (ref_x, ref_y) = world_coords_to_world_pixel(
                        &bevy_slippy_tiles::LatitudeLongitudeCoordinates {
                            latitude: settings.reference_latitude,
                            longitude: settings.reference_longitude,
                        },
                        TileSize::Normal,
                        current_zoom.level,
                    );
        let offset = settings
            .transform_offset
            .map_or(Vec3::ZERO, |t| t.translation);
        let adjusted_position = cursor_world_pos + offset.truncate();
        let world_coords = world_pixel_to_world_coords(
            adjusted_position.x as f64 + ref_x,
            adjusted_position.y as f64 + ref_y,
            TileSize::Normal,
            current_zoom.level,
        );

        for mut text in text_query.iter_mut() {
            let scale = match projection {
                Projection::Orthographic(ortho) => ortho.scale,
                _ => f32::NAN,
            };
            text.0 = format!(
                "Debug Info\nZoom Level: {}\nScale: {:.2}\ncursor Coords: ({:.3}, {:.3})\ntransform: ({:.3}, {:.3})\ncursor: ({:.3}, {:.3})",
                current_zoom.level.to_u8(),
                scale,
                world_coords.latitude,
                world_coords.longitude,
                transform.translation.x,
                transform.translation.y,
                cursor_world_pos.x,
                cursor_world_pos.y
            );
        }
    }
}

fn draw_tile_borders(
    mut commands: Commands,
    query: Query<(&MapTile, &Transform)>,
    border_query: Query<Entity, With<TileBorder>>,
) {
    // Clear existing borders
    for entity in border_query.iter() {
        commands.entity(entity).despawn();
    }
    for (_map_tile, transform) in query.iter() {
        let size = 256.0; // Assuming tile size is 256x256 pixels
        let half_size = size / 2.0;
        commands.spawn((
            Sprite {
                color: Color::linear_rgb(1.0, 0.0, 0.0),
                custom_size: Some(Vec2::new(size, 2.0)),
                ..Default::default()
            },
            Transform::from_xyz(transform.translation.x, transform.translation.y + half_size, 1.0),
            TileBorder
        ));
        commands.spawn((
            Sprite {
                color: Color::linear_rgb(1.0, 0.0, 0.0),
                custom_size: Some(Vec2::new(size, 2.0)),
                ..Default::default()
            },
            Transform::from_xyz(transform.translation.x, transform.translation.y - half_size, 1.0),
            TileBorder
        ));
        commands.spawn((
            Sprite {
                color: Color::linear_rgb(1.0, 0.0, 0.0),
                custom_size: Some(Vec2::new(2.0, size)),
                ..Default::default()
            },
            Transform::from_xyz(transform.translation.x + half_size, transform.translation.y, 1.0),
            TileBorder
        ));
        commands.spawn((
            Sprite {
                color: Color::linear_rgb(1.0, 0.0, 0.0),
                custom_size: Some(Vec2::new(2.0, size)),
                ..Default::default()
            },
            Transform::from_xyz(transform.translation.x - half_size, transform.translation.y, 1.0),
            TileBorder
        ));
    }
}


#[derive(Component)]
struct DebugText;



fn main() {
    App::new()
        // Configure settings with defaults
        .insert_resource(SlippyTilesSettings {
            endpoint: "https://tile.openstreetmap.org".into(),
            reference_latitude: LATITUDE,
            reference_longitude: LONGITUDE,
            max_concurrent_downloads: 25, // Increased to handle zoom changes better
            rate_limit_window: Duration::from_millis(50),
            ..Default::default()
        })
        .init_resource::<CurrentZoom>()
        .add_plugins(DefaultPlugins)
        .add_plugins(SlippyTilesPlugin)
        .add_plugins(PanCamPlugin::default())
        .add_plugins(FpsOverlayPlugin::default())
        .add_systems(Startup, setup)
        .add_systems(Update, update)
        .add_systems(Update, update_debug_text)
        .add_systems(Update, draw_tile_borders)
        .run();
}