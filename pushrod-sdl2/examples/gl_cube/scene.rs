// Pushrod
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
// http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! A textured cube for a [`GlCanvas`](pushrod_sdl2::gl_canvas::GlCanvas), drawn with OpenGL
//! through the [`glow`] crate: the shaders, the mesh, a checkerboard texture, and the draw call
//! that shows it at an angle.  It is the cube of `pushrod-sdl3`'s `gpu_cube` example, drawn the
//! OpenGL way.
//!
//! The shaders are GLSL 1.50, the version of the OpenGL 3.2 core profile the canvas's context
//! has, and are compiled by the driver when the cube is created.

use glow::HasContext;
use pushrod_sdl2::gl_canvas::GlFrame;

/// The width and height of the checkerboard texture, in pixels.
const PICTURE: u32 = 64;

/// The width and height of one square of the checkerboard, in pixels.
const SQUARE: u32 = 16;

/// The color behind the cube, from 0 to 1.
const BACKGROUND: [f32; 3] = [230.0 / 255.0, 230.0 / 255.0, 230.0 / 255.0];

/// The vertex shader: places each corner with one matrix, and passes its texture coordinate on.
const VERTEX_SHADER: &str = r"#version 150
uniform mat4 transform;
in vec3 position;
in vec2 uv;
out vec2 picture_uv;

void main() {
    picture_uv = uv;
    gl_Position = transform * vec4(position, 1.0);
}
";

/// The fragment shader: the color of the texture at each pixel.
const FRAGMENT_SHADER: &str = r"#version 150
uniform sampler2D picture;
in vec2 picture_uv;
out vec4 color;

void main() {
    color = texture(picture, picture_uv);
}
";

/// One corner of a face: where it is, and which point of the texture it shows.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
struct Vertex {
    /// The corner, with the cube's center at the origin.
    position: [f32; 3],
    /// The texture coordinate, from 0 to 1.
    uv: [f32; 2],
}

/// A 4 by 4 matrix, column by column.
type Matrix = [f32; 16];

/// A textured cube, ready to draw in one canvas's OpenGL context.
pub struct Cube {
    /// The OpenGL functions of the canvas's context.
    gl: glow::Context,
    /// The two shaders, linked.
    program: glow::Program,
    /// The vertex and index buffers, and how the vertices are laid out.
    vertex_array: glow::VertexArray,
    /// How many indices there are.
    index_count: i32,
    /// The checkerboard on every face.
    picture: glow::Texture,
    /// Where the matrix goes in the program.
    transform: Option<glow::UniformLocation>,
}

impl Cube {
    /// Loads OpenGL from the canvas's context, and creates the cube's program, mesh, and texture
    /// in it.  Call it once, the first time the canvas is drawn.
    ///
    /// # Arguments
    ///
    /// * `frame` - What the canvas's draw closure received.
    ///
    /// # Returns
    ///
    /// The cube.
    ///
    /// # Errors
    ///
    /// Returns the driver's message if a shader does not compile or the program does not link,
    /// or a message if an object cannot be created.
    pub fn new(frame: &GlFrame<'_>) -> Result<Self, String> {
        // SAFETY: the canvas's context is current while its draw closure runs, and the loader
        // returns that context's functions.
        let gl =
            unsafe { glow::Context::from_loader_function(|name| frame.get_proc_address(name)) };
        let (corners, triangles) = mesh();

        // SAFETY: the canvas's context is current, and every object named belongs to it.
        unsafe {
            let program = program(&gl)?;
            let vertex_array = gl.create_vertex_array()?;
            let vertices = gl.create_buffer()?;
            let indices = gl.create_buffer()?;

            gl.bind_vertex_array(Some(vertex_array));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vertices));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, as_bytes(&corners), glow::STATIC_DRAW);
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(indices));
            gl.buffer_data_u8_slice(
                glow::ELEMENT_ARRAY_BUFFER,
                as_bytes(&triangles),
                glow::STATIC_DRAW,
            );

            let stride = size_of::<Vertex>() as i32;

            for (name, count, offset) in [("position", 3, 0), ("uv", 2, size_of::<[f32; 3]>())] {
                let location = gl
                    .get_attrib_location(program, name)
                    .ok_or_else(|| format!("the program has no {name}"))?;

                gl.enable_vertex_attrib_array(location);
                gl.vertex_attrib_pointer_f32(
                    location,
                    count,
                    glow::FLOAT,
                    false,
                    stride,
                    offset as i32,
                );
            }

            gl.bind_vertex_array(None);

            let picture = gl.create_texture()?;

            gl.bind_texture(glow::TEXTURE_2D, Some(picture));
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                PICTURE as i32,
                PICTURE as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(&checkerboard())),
            );

            // Without smoothing, so the squares stay sharp.
            for (parameter, value) in [
                (glow::TEXTURE_MIN_FILTER, glow::NEAREST),
                (glow::TEXTURE_MAG_FILTER, glow::NEAREST),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, parameter, value as i32);
            }

            let transform = gl.get_uniform_location(program, "transform");

            gl.use_program(Some(program));
            gl.uniform_1_i32(gl.get_uniform_location(program, "picture").as_ref(), 0);

            Ok(Self {
                gl,
                program,
                vertex_array,
                index_count: triangles.len() as i32,
                picture,
                transform,
            })
        }
    }

    /// Draws the cube into the canvas's framebuffer, clearing it and its depth buffer first.
    ///
    /// # Arguments
    ///
    /// * `frame` - What the canvas's draw closure received.
    /// * `turn` - How far the cube has turned, in turns: 1.0 is once around.
    pub fn draw(&self, frame: &GlFrame<'_>, turn: f32) {
        let gl = &self.gl;
        let (width, height) = frame.pixel_size();
        let [red, green, blue] = BACKGROUND;

        // SAFETY: the canvas's context is current, its framebuffer is bound with the viewport
        // over all of it, and every object named belongs to the context.
        unsafe {
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LESS);
            gl.clear_color(red, green, blue, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
            gl.use_program(Some(self.program));
            gl.uniform_matrix_4_f32_slice(
                self.transform.as_ref(),
                false,
                &transform(turn, width as f32 / height as f32),
            );
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.picture));
            gl.bind_vertex_array(Some(self.vertex_array));
            gl.draw_elements(glow::TRIANGLES, self.index_count, glow::UNSIGNED_SHORT, 0);
            gl.bind_vertex_array(None);
        }
    }
}

/// Compiles the two shaders and links them.
///
/// # Arguments
///
/// * `gl` - The OpenGL functions, with the canvas's context current.
///
/// # Returns
///
/// The program.
///
/// # Errors
///
/// Returns the driver's message if a shader does not compile or the program does not link.
///
/// # Safety
///
/// The context `gl` was loaded from must be current.
unsafe fn program(gl: &glow::Context) -> Result<glow::Program, String> {
    // SAFETY: the caller guarantees the context is current.
    unsafe {
        let program = gl.create_program()?;
        let mut shaders = Vec::new();

        for (kind, source) in [
            (glow::VERTEX_SHADER, VERTEX_SHADER),
            (glow::FRAGMENT_SHADER, FRAGMENT_SHADER),
        ] {
            let shader = gl.create_shader(kind)?;

            gl.shader_source(shader, source);
            gl.compile_shader(shader);

            if !gl.get_shader_compile_status(shader) {
                return Err(gl.get_shader_info_log(shader));
            }

            gl.attach_shader(program, shader);
            shaders.push(shader);
        }

        gl.link_program(program);

        for shader in shaders {
            gl.detach_shader(program, shader);
            gl.delete_shader(shader);
        }

        if !gl.get_program_link_status(program) {
            return Err(gl.get_program_info_log(program));
        }

        Ok(program)
    }
}

/// Returns the cube's corners and triangles: a cube one unit wide around the origin, with four
/// corners for each face so every face shows the whole texture.
///
/// # Returns
///
/// The 24 vertices, and the 36 indices of the 12 triangles.
fn mesh() -> ([Vertex; 24], [u16; 36]) {
    // Each face: the direction it faces, and the two directions across it.
    const FACES: [([f32; 3], [f32; 3], [f32; 3]); 6] = [
        ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        ([0.0, 0.0, -1.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        ([1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]),
        ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
        ([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]),
        ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
    ];
    // The four corners of a face, as steps across it, with their texture coordinates.
    const CORNERS: [(f32, f32); 4] = [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)];

    let mut vertices = [Vertex {
        position: [0.0; 3],
        uv: [0.0; 2],
    }; 24];
    let mut indices = [0u16; 36];

    for (face, (out, right, up)) in FACES.iter().enumerate() {
        for (corner, (across, along)) in CORNERS.iter().enumerate() {
            let position = std::array::from_fn(|axis| {
                out[axis] * 0.5 + right[axis] * across + up[axis] * along
            });

            vertices[face * 4 + corner] = Vertex {
                position,
                // The texture's first row is its top.
                uv: [across + 0.5, 0.5 - along],
            };
        }

        let first = (face * 4) as u16;

        for (at, step) in [0, 1, 2, 0, 2, 3].into_iter().enumerate() {
            indices[face * 6 + at] = first + step;
        }
    }

    (vertices, indices)
}

/// Returns the checkerboard texture: black and white squares, as RGBA bytes row by row.
///
/// # Returns
///
/// `PICTURE` by `PICTURE` pixels.
fn checkerboard() -> Vec<u8> {
    (0..PICTURE * PICTURE)
        .flat_map(|at| {
            let (x, y) = (at % PICTURE, at / PICTURE);
            let value = if (x / SQUARE + y / SQUARE).is_multiple_of(2) {
                255
            } else {
                0
            };

            [value, value, value, 255]
        })
        .collect()
}

/// Returns the bytes of a slice of plain numbers.
///
/// # Arguments
///
/// * `values` - Vertices or indices: `repr(C)` values with no padding.
///
/// # Returns
///
/// The same memory, as bytes.
fn as_bytes<T: Copy>(values: &[T]) -> &[u8] {
    // SAFETY: the slice is valid for `size_of_val` bytes, `u8` has no alignment requirement, and
    // the callers pass `[Vertex]` (five `f32`s, no padding) and `[u16]`, which have no
    // uninitialized bytes.
    unsafe { std::slice::from_raw_parts(values.as_ptr().cast(), size_of_val(values)) }
}

/// Multiplies two matrices.
///
/// # Arguments
///
/// * `a` - The matrix applied second.
/// * `b` - The matrix applied first.
///
/// # Returns
///
/// `a` times `b`.
fn multiply(a: &Matrix, b: &Matrix) -> Matrix {
    std::array::from_fn(|at| {
        let (column, row) = (at / 4, at % 4);

        (0..4).map(|k| a[k * 4 + row] * b[column * 4 + k]).sum()
    })
}

/// Returns the matrix that places the cube: turned around its vertical axis and tipped toward
/// the viewer, three units away, seen in perspective.
///
/// # Arguments
///
/// * `turn` - How far the cube has turned, in turns.
/// * `aspect` - The canvas's width divided by its height.
///
/// # Returns
///
/// Projection times view times model.
fn transform(turn: f32, aspect: f32) -> Matrix {
    let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
    let (tip_sin, tip_cos) = 0.5f32.sin_cos();
    #[rustfmt::skip]
    let around: Matrix = [
        cos, 0.0, -sin, 0.0,
        0.0, 1.0, 0.0, 0.0,
        sin, 0.0, cos, 0.0,
        0.0, 0.0, 0.0, 1.0,
    ];
    #[rustfmt::skip]
    let tip: Matrix = [
        1.0, 0.0, 0.0, 0.0,
        0.0, tip_cos, tip_sin, 0.0,
        0.0, -tip_sin, tip_cos, 0.0,
        0.0, 0.0, 0.0, 1.0,
    ];
    #[rustfmt::skip]
    let away: Matrix = [
        1.0, 0.0, 0.0, 0.0,
        0.0, 1.0, 0.0, 0.0,
        0.0, 0.0, 1.0, 0.0,
        0.0, 0.0, -3.0, 1.0,
    ];
    // A 45 degree field of view, with depth from -1 (near) to 1 (far), as OpenGL has it.
    let (near, far) = (0.1f32, 10.0f32);
    let focal = 1.0 / (std::f32::consts::FRAC_PI_4 / 2.0).tan();
    #[rustfmt::skip]
    let projection: Matrix = [
        focal / aspect, 0.0, 0.0, 0.0,
        0.0, focal, 0.0, 0.0,
        0.0, 0.0, (far + near) / (near - far), -1.0,
        0.0, 0.0, 2.0 * near * far / (near - far), 0.0,
    ];

    multiply(&projection, &multiply(&away, &multiply(&tip, &around)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Applies a matrix to a point and divides by the last coordinate.
    fn project(matrix: &Matrix, point: [f32; 3]) -> [f32; 3] {
        let [x, y, z] = point;
        let at = |row: usize| {
            matrix[row] * x + matrix[4 + row] * y + matrix[8 + row] * z + matrix[12 + row]
        };

        [at(0) / at(3), at(1) / at(3), at(2) / at(3)]
    }

    #[test]
    fn the_mesh_is_a_unit_cube_with_two_triangles_a_face() {
        let (vertices, indices) = mesh();

        for vertex in vertices {
            assert!(vertex.position.iter().all(|at| at.abs() == 0.5));
            assert!(vertex.uv.iter().all(|at| *at == 0.0 || *at == 1.0));
        }

        assert!(indices.iter().all(|index| *index < 24));

        for face in 0..6 {
            let used = &indices[face * 6..face * 6 + 6];

            assert!(used.iter().all(|index| usize::from(*index) / 4 == face));
        }
    }

    #[test]
    fn the_checkerboard_alternates_black_and_white_squares() {
        let pixels = checkerboard();
        let value = |x: u32, y: u32| pixels[((y * PICTURE + x) * 4) as usize];

        assert_eq!(pixels.len(), (PICTURE * PICTURE * 4) as usize);
        assert_eq!(value(0, 0), 255);
        assert_eq!(value(SQUARE, 0), 0);
        assert_eq!(value(SQUARE, SQUARE), 255);
        assert!(pixels.chunks(4).all(|pixel| pixel[3] == 255));
    }

    #[test]
    fn the_whole_cube_is_inside_the_view_at_every_angle() {
        let (vertices, _) = mesh();

        for step in 0..16 {
            let matrix = transform(step as f32 / 16.0, 4.0 / 3.0);

            for vertex in vertices {
                let [x, y, z] = project(&matrix, vertex.position);

                assert!(x.abs() < 1.0 && y.abs() < 1.0, "{x}, {y} at step {step}");
                assert!((-1.0..1.0).contains(&z), "depth {z} at step {step}");
            }
        }
    }

    #[test]
    fn a_wider_canvas_does_not_stretch_the_cube() {
        let square = project(&transform(0.0, 1.0), [0.5, 0.5, 0.5]);
        let wide = project(&transform(0.0, 2.0), [0.5, 0.5, 0.5]);

        assert!((wide[0] * 2.0 - square[0]).abs() < 1e-5);
        assert!((wide[1] - square[1]).abs() < 1e-5);
    }

    #[test]
    fn the_shaders_are_glsl_1_50_for_the_canvas_context() {
        for source in [VERTEX_SHADER, FRAGMENT_SHADER] {
            assert!(source.starts_with("#version 150\n"));
        }
    }
}
