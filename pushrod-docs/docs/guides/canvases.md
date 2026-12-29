---
sidebar_position: 14
title: "Canvases: SDL, egui and 3D"
description: Draw triangle meshes with colors and a texture through the painter, the way libraries such as egui draw, identically on SDL2, SDL3 and the headless backend.
---

# Canvases: SDL, egui and 3D

Some drawing doesn't come from Pushrod's own widgets: an immediate-mode library such as egui, a chart library, or your own vector shapes. Most of them hand over what they draw as a **mesh**: a list of corners (vertices) and a list of indices that joins them three at a time into triangles. `Painter::draw_mesh` draws such a mesh inside any widget, on every backend.

```mermaid
flowchart LR
    library["A library, or your paint code"] -->|vertices, indices, texture| painter["Painter::draw_mesh"]
    painter --> sdl2["pushrod-sdl2: SDL_RenderGeometry"]
    painter --> sdl3["pushrod-sdl3: SDL_RenderGeometry"]
    painter --> headless["HeadlessBackend: software rasterizer"]
```

![A light gray picture: a triangle that fades from red at the lower left through green at the top to blue at the lower right, with a half-transparent yellow square over it; a black and white checkerboard diamond with a red square at its top and a blue square below it; a small checkerboard square at the left; a dark triangle at the lower right, cut off by the edge; and a fan of four triangles fading to black at its center, cut to a rectangle](/img/screenshots/mesh.png)

## Drawing a mesh

Each corner is a `MeshVertex`: a position in logical pixels from the widget's upper left-hand corner (fractions are allowed), a color, and a texture coordinate. Each three entries of the index list name the corners of one triangle.

```rust checked
use pushrod::color::Color;
use pushrod::geometry::vector;
use pushrod::paint::{MeshVertex, Painter};

fn paint_triangle(p: &mut dyn Painter) {
    let corners = [
        MeshVertex::new(vector(10.0, 60.0), Color::RED, vector(0.0, 0.0)),
        MeshVertex::new(vector(50.0, 10.0), Color::GREEN, vector(0.0, 0.0)),
        MeshVertex::new(vector(90.0, 60.0), Color::BLUE, vector(0.0, 0.0)),
    ];

    p.draw_mesh(&corners, &[0, 1, 2], None).unwrap();
}
```

- **Colors** are blended smoothly across each triangle. They have straight (not premultiplied) alpha, and each pixel is blended over what is already there by its alpha.
- **Drawing stays inside the widget**, and inside a rectangle set with `Painter::clip`, like every other painter call. A mesh larger than its widget is cut off at the widget's edges.
- **On a high-DPI display** the positions are multiplied by the scale factor, so a mesh is drawn at physical resolution.
- Each corner lands on a whole physical pixel. A pixel is drawn when its center is inside a triangle, and two triangles that share an edge never both draw a pixel on it.
- **Nothing is drawn when the call fails.** `draw_mesh` returns `Error::Texture` if the number of indices is not a multiple of three, an index is past the last vertex, a position or texture coordinate is not a finite number, or the texture is unknown.

## Textures

A mesh can be drawn with a texture. Create it through the painter, from RGBA pixels, and keep the `MeshTexture` handle: the backend keeps the pixels across paints until you free them.

```rust checked
use pushrod::color::Color;
use pushrod::geometry::{Rect, Size, vector};
use pushrod::paint::{MeshTexture, MeshVertex, Painter};
use pushrod::widget::{Widget, WidgetCore};
use std::cell::Cell;

#[derive(Debug)]
struct Checkerboard {
    core: WidgetCore,
    texture: Cell<Option<MeshTexture>>,
}

impl Widget for Checkerboard {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    fn paint(&self, p: &mut dyn Painter) {
        // Made on the first paint, and drawn with on every paint after.
        let texture = match self.texture.get() {
            Some(texture) => texture,
            None => {
                let pixels: Vec<u8> = (0..4)
                    .flat_map(|i| if i % 3 == 0 { [0, 0, 0, 255] } else { [255; 4] })
                    .collect();
                let texture = p.create_mesh_texture(Size::new(2, 2), &pixels).unwrap();

                self.texture.set(Some(texture));
                texture
            }
        };
        let corner = |x: f32, y: f32, u: f32, v: f32| {
            MeshVertex::new(vector(x, y), Color::WHITE, vector(u, v))
        };
        let square = [
            corner(0.0, 0.0, 0.0, 0.0),
            corner(40.0, 0.0, 1.0, 0.0),
            corner(40.0, 40.0, 1.0, 1.0),
            corner(0.0, 40.0, 0.0, 1.0),
        ];

        p.draw_mesh(&square, &[0, 1, 2, 0, 2, 3], Some(texture)).unwrap();
    }
}
```

| Call | What it does |
|---|---|
| `create_mesh_texture(size, rgba)` | Makes a texture from `size.w * size.h * 4` bytes: red, green, blue and straight alpha, row by row from the top. Returns its `MeshTexture`. |
| `update_mesh_texture(texture, area, rgba)` | Replaces the pixels of `area`, which must lie inside the texture, as egui does when it adds glyphs to its font texture. |
| `free_mesh_texture(texture)` | Frees the texture. Drawing with it afterward fails; freeing it twice does nothing. |

- **Texture coordinates** go from `(0, 0)` at the texture's upper left-hand corner to `(1, 1)` at its lower right-hand corner.
- The texture's pixel at each point is the **nearest** one (not smoothed), multiplied by the color there. White corners show the texture as it is; a colored corner tints it.
- A texture belongs to the window whose painter made it.
- After the GPU loses its textures (a device reset), the backend makes them again from the pixels it keeps. You don't have to do anything.
- A texture lives until you free it. A widget that makes one should free it when it no longer needs it.

## The same picture on every backend

| Backend | How it draws a mesh |
|---|---|
| `pushrod-sdl2` | `SDL_RenderGeometry` |
| `pushrod-sdl3` | `SDL_RenderGeometry` |
| `HeadlessBackend` | A software rasterizer that follows the rules of SDL's software renderer, so `render_to_image` gives the same picture as SDL. `RecordingPainter` records `PaintCall::Mesh` and the texture calls. |
| A painter that draws no meshes | `Error::Backend` |

The same mesh draws the same on SDL2, SDL3 and headless. The golden-image tests `pushrod-sdl2/tests/mesh.rs` and `pushrod-sdl3/tests/mesh.rs` draw one mesh scene, at 1x and 2x, and compare all three backends with the same golden images.

Under high contrast ([System preferences](./system-preferences.md)), meshes are drawn as they are, like images: a mesh is another library's picture.

## Try it

Open **Meshes** in the [Showcase](./showcase.md) (`cargo run -p pushrod-showcase`): blended colors, a textured diamond, a texture changed through the painter, and drawing cut off by the widget and by a clip rectangle.

## Planned

The SDL canvas (drawing with the SDL renderer inside a widget), egui inside a Pushrod widget, and 3D canvases will be described on this page as they are added.
