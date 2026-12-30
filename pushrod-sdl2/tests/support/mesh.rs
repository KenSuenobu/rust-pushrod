//! The mesh scene that the golden-image tests of `pushrod-sdl2` and `pushrod-sdl3` draw on each
//! backend (issue #789), so the same mesh is compared on SDL2, SDL3 and headless.

use pushrod::color::Color;
use pushrod::geometry::{Rect, Size, vector};
use pushrod::paint::{MeshVertex, Painter};

/// The scene's size in logical pixels.
pub const SIZE: Size = Size { w: 160, h: 120 };

/// A corner with no texture coordinate.
///
/// # Arguments
///
/// * `x`, `y` - The position.
/// * `color` - The color.
///
/// # Returns
///
/// The corner.
fn plain(x: f32, y: f32, color: Color) -> MeshVertex {
    MeshVertex::new(vector(x, y), color, vector(0.0, 0.0))
}

/// A white corner with a texture coordinate.
///
/// # Arguments
///
/// * `x`, `y` - The position.
/// * `u`, `v` - The texture coordinate.
///
/// # Returns
///
/// The corner.
fn textured(x: f32, y: f32, u: f32, v: f32) -> MeshVertex {
    MeshVertex::new(vector(x, y), Color::WHITE, vector(u, v))
}

/// An 8 by 8 texture: a black and white checkerboard of 2 by 2 squares, with a red texel in the
/// upper left-hand corner and a transparent column at the right.
///
/// # Returns
///
/// The texture's RGBA bytes.
fn checkerboard() -> Vec<u8> {
    (0..8)
        .flat_map(|y| {
            (0..8).flat_map(move |x| match (x, y) {
                (0, 0) => [220, 40, 40, 255],
                (7, _) => [0, 0, 0, 0],
                _ if (x / 2 + y / 2) % 2 == 0 => [20, 20, 20, 255],
                _ => [250, 250, 250, 255],
            })
        })
        .collect()
}

/// Draws the scene: a light background; a triangle with a red, a green and a blue corner; a
/// textured diamond; a textured square copied at twice its size; a half-transparent square; a
/// triangle that reaches past the surface; and a fan cut by a clip rectangle.
///
/// The texture is created, changed, drawn and freed inside the scene, so drawing it leaves no
/// texture behind.
///
/// # Arguments
///
/// * `p` - The painter.
///
/// # Panics
///
/// If a mesh call fails.
pub fn paint(p: &mut dyn Painter) {
    p.fill(Color::RGB(232, 232, 232));

    // A triangle whose colors blend between its corners.
    let shaded = [
        plain(8.0, 52.0, Color::RGB(220, 30, 30)),
        plain(44.0, 6.0, Color::RGB(30, 180, 60)),
        plain(70.0, 58.0, Color::RGB(40, 60, 220)),
    ];

    p.draw_mesh(&shaded, &[0, 1, 2], None).unwrap();

    let texture = p
        .create_mesh_texture(Size::new(8, 8), &checkerboard())
        .unwrap();

    // Changes the texel at (1, 1) from black to blue, through the painter.
    p.update_mesh_texture(texture, Rect::new(1, 1, 1, 1), &[30, 60, 220, 255])
        .unwrap();

    // A textured diamond: two triangles, drawn by the rasterizer.
    let diamond = [
        textured(110.0, 4.0, 0.0, 0.0),
        textured(150.0, 34.0, 1.0, 0.0),
        textured(110.0, 64.0, 1.0, 1.0),
        textured(76.0, 34.0, 0.0, 1.0),
    ];

    p.draw_mesh(&diamond, &[0, 1, 2, 0, 2, 3], Some(texture))
        .unwrap();

    // A textured square with its sides along the axes: copied from the texture, twice its size.
    let square = [
        textured(10.0, 66.0, 0.0, 0.0),
        textured(26.0, 66.0, 1.0, 0.0),
        textured(26.0, 82.0, 1.0, 1.0),
        textured(10.0, 82.0, 0.0, 1.0),
    ];

    p.draw_mesh(&square, &[0, 1, 2, 0, 2, 3], Some(texture))
        .unwrap();

    // A half-transparent square over the shaded triangle.
    let tint = Color::RGBA(250, 200, 0, 128);
    let overlay = [
        plain(30.0, 30.0, tint),
        plain(60.0, 30.0, tint),
        plain(60.0, 70.0, tint),
        plain(30.0, 70.0, tint),
    ];

    p.draw_mesh(&overlay, &[0, 1, 2, 0, 2, 3], None).unwrap();

    // A triangle reaching past the bottom right-hand corner of the surface.
    let past = [
        plain(120.0, 80.0, Color::RGB(40, 40, 40)),
        plain(200.0, 100.0, Color::RGB(40, 40, 40)),
        plain(130.0, 160.0, Color::RGB(160, 160, 160)),
    ];

    p.draw_mesh(&past, &[0, 1, 2], None).unwrap();

    // A fan of four triangles, cut by a clip rectangle.
    let fan = [
        plain(72.0, 94.0, Color::RGB(0, 0, 0)),
        plain(40.0, 72.0, Color::RGB(200, 60, 60)),
        plain(104.0, 72.0, Color::RGB(60, 200, 60)),
        plain(104.0, 116.0, Color::RGB(60, 60, 200)),
        plain(40.0, 116.0, Color::RGB(200, 200, 60)),
    ];

    p.clip(Some(Rect::new(48, 78, 48, 32)));
    p.draw_mesh(&fan, &[0, 1, 2, 0, 2, 3, 0, 3, 4, 0, 4, 1], None)
        .unwrap();
    p.clip(None);

    p.free_mesh_texture(texture);
}
