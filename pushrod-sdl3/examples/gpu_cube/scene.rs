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

//! A textured cube for a [`GpuCanvas`](pushrod_sdl3::gpu_canvas::GpuCanvas): the shaders in the
//! three formats `SDL3`'s GPU API takes, the pipeline, the mesh, a checkerboard texture, and the
//! render pass that draws it at an angle.
//!
//! The shaders are written once, in HLSL (`shaders/cube.vert.hlsl`, `shaders/cube.frag.hlsl`),
//! and compiled to SPIR-V, DXIL, and MSL by `shaders/compile.sh`.  The compiled files are checked
//! in, so building needs no shader compiler.

use pushrod_sdl3::gpu_canvas::{COLOR_FORMAT, DEPTH_FORMAT, GpuFrame};
use pushrod_sdl3::sdl3::Error;
use pushrod_sdl3::sdl3::gpu::{
    Buffer, BufferBinding, BufferRegion, BufferUsageFlags, ColorTargetDescription, ColorTargetInfo,
    CompareOp, CullMode, DepthStencilState, DepthStencilTargetInfo, Device, FillMode, Filter,
    GraphicsPipeline, GraphicsPipelineTargetInfo, IndexElementSize, LoadOp, PrimitiveType,
    RasterizerState, SampleCount, Sampler, SamplerAddressMode, SamplerCreateInfo, Shader,
    ShaderFormat, ShaderStage, StoreOp, Texture, TextureCreateInfo, TextureFormat, TextureRegion,
    TextureSamplerBinding, TextureTransferInfo, TextureType, TextureUsage, TransferBufferLocation,
    TransferBufferUsage, VertexAttribute, VertexBufferDescription, VertexElementFormat,
    VertexInputRate, VertexInputState,
};
use pushrod_sdl3::sdl3::pixels::Color;
use std::ffi::CStr;

/// The width and height of the checkerboard texture, in pixels.
const PICTURE: u32 = 64;

/// The width and height of one square of the checkerboard, in pixels.
const SQUARE: u32 = 16;

/// The color behind the cube.
const BACKGROUND: Color = Color::RGB(230, 230, 230);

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

/// One shader in one format: the code, and the name of its entry point.
struct ShaderCode {
    /// The format of `code`.
    format: ShaderFormat,
    /// The compiled shader, or its MSL source.
    code: &'static [u8],
    /// The entry point.
    entry: &'static CStr,
}

/// The vertex shader in each format, in the order they are tried.
const VERTEX_SHADERS: [ShaderCode; 3] = [
    ShaderCode {
        format: ShaderFormat::SPIRV,
        code: include_bytes!("shaders/cube.vert.spv"),
        entry: c"main",
    },
    ShaderCode {
        format: ShaderFormat::MSL,
        code: include_bytes!("shaders/cube.vert.msl"),
        entry: c"main0",
    },
    ShaderCode {
        format: ShaderFormat::DXIL,
        code: include_bytes!("shaders/cube.vert.dxil"),
        entry: c"main",
    },
];

/// The fragment shader in each format, in the order they are tried.
const FRAGMENT_SHADERS: [ShaderCode; 3] = [
    ShaderCode {
        format: ShaderFormat::SPIRV,
        code: include_bytes!("shaders/cube.frag.spv"),
        entry: c"main",
    },
    ShaderCode {
        format: ShaderFormat::MSL,
        code: include_bytes!("shaders/cube.frag.msl"),
        entry: c"main0",
    },
    ShaderCode {
        format: ShaderFormat::DXIL,
        code: include_bytes!("shaders/cube.frag.dxil"),
        entry: c"main",
    },
];

/// Returns the shader formats the cube ships, for
/// [`use_gpu_device`](pushrod_sdl3::gpu_canvas::use_gpu_device).
///
/// # Returns
///
/// SPIR-V, MSL, and DXIL.
pub fn shader_formats() -> ShaderFormat {
    ShaderFormat::SPIRV | ShaderFormat::MSL | ShaderFormat::DXIL
}

/// A textured cube, ready to draw on one GPU device.
pub struct Cube {
    /// Draws textured triangles with a depth test.
    pipeline: GraphicsPipeline,
    /// The cube's 24 corners: four for each face.
    vertices: Buffer,
    /// The cube's 12 triangles.
    indices: Buffer,
    /// How many indices there are.
    index_count: u32,
    /// The checkerboard on every face.
    picture: Texture<'static>,
    /// Reads the checkerboard without smoothing, so its squares stay sharp.
    sampler: Sampler,
}

impl Cube {
    /// Creates the cube's pipeline, mesh, and texture on a device.  Call it once, the first
    /// time the canvas is drawn.
    ///
    /// # Arguments
    ///
    /// * `device` - The GPU device the window is drawn with.
    ///
    /// # Returns
    ///
    /// The cube.
    ///
    /// # Errors
    ///
    /// Returns an error if the device takes none of the cube's shader formats, or the `SDL3`
    /// error if anything cannot be created.
    pub fn new(device: &Device) -> Result<Self, Box<dyn std::error::Error>> {
        let vertex = shader(device, &VERTEX_SHADERS, ShaderStage::Vertex)?;
        let fragment = shader(device, &FRAGMENT_SHADERS, ShaderStage::Fragment)?;
        let pipeline = device
            .create_graphics_pipeline()
            .with_primitive_type(PrimitiveType::TriangleList)
            .with_vertex_shader(&vertex)
            .with_fragment_shader(&fragment)
            .with_vertex_input_state(
                VertexInputState::new()
                    .with_vertex_buffer_descriptions(&[VertexBufferDescription::new()
                        .with_slot(0)
                        .with_pitch(size_of::<Vertex>() as u32)
                        .with_input_rate(VertexInputRate::Vertex)
                        .with_instance_step_rate(0)])
                    .with_vertex_attributes(&[
                        VertexAttribute::new()
                            .with_format(VertexElementFormat::Float3)
                            .with_location(0)
                            .with_buffer_slot(0)
                            .with_offset(0),
                        VertexAttribute::new()
                            .with_format(VertexElementFormat::Float2)
                            .with_location(1)
                            .with_buffer_slot(0)
                            .with_offset(size_of::<[f32; 3]>() as u32),
                    ]),
            )
            .with_rasterizer_state(
                RasterizerState::new()
                    .with_fill_mode(FillMode::Fill)
                    // The depth test hides the far faces, whichever way they wind.
                    .with_cull_mode(CullMode::None),
            )
            .with_depth_stencil_state(
                DepthStencilState::new()
                    .with_enable_depth_test(true)
                    .with_enable_depth_write(true)
                    .with_compare_op(CompareOp::Less),
            )
            .with_target_info(
                GraphicsPipelineTargetInfo::new()
                    .with_color_target_descriptions(&[
                        ColorTargetDescription::new().with_format(COLOR_FORMAT)
                    ])
                    .with_has_depth_stencil_target(true)
                    .with_depth_stencil_format(DEPTH_FORMAT),
            )
            .build()?;
        let (corners, triangles) = mesh();
        let pixels = checkerboard();
        let vertices = device
            .create_buffer()
            .with_size(size_of_val(&corners[..]) as u32)
            .with_usage(BufferUsageFlags::VERTEX)
            .build()?;
        let indices = device
            .create_buffer()
            .with_size(size_of_val(&triangles[..]) as u32)
            .with_usage(BufferUsageFlags::INDEX)
            .build()?;
        let picture = device.create_texture(
            TextureCreateInfo::new()
                .with_type(TextureType::_2D)
                .with_format(TextureFormat::R8g8b8a8Unorm)
                .with_usage(TextureUsage::SAMPLER)
                .with_width(PICTURE)
                .with_height(PICTURE)
                .with_layer_count_or_depth(1)
                .with_num_levels(1)
                .with_sample_count(SampleCount::NoMultiSampling),
        )?;
        let sampler = device.create_sampler(
            SamplerCreateInfo::new()
                .with_min_filter(Filter::Nearest)
                .with_mag_filter(Filter::Nearest)
                .with_address_mode_u(SamplerAddressMode::ClampToEdge)
                .with_address_mode_v(SamplerAddressMode::ClampToEdge),
        )?;

        // One copy pass sends the mesh and the texture to the GPU.
        let commands = device.acquire_command_buffer()?;
        let copy = device.begin_copy_pass(&commands)?;
        let upload = |bytes: &[u8]| {
            let transfer = device
                .create_transfer_buffer()
                .with_size(bytes.len() as u32)
                .with_usage(TransferBufferUsage::UPLOAD)
                .build()?;
            let mut map = transfer.map::<u8>(device, false);

            map.mem_mut().copy_from_slice(bytes);
            map.unmap();
            Ok::<_, Error>(transfer)
        };
        let corner_bytes = upload(as_bytes(&corners))?;
        let triangle_bytes = upload(as_bytes(&triangles))?;
        let pixel_bytes = upload(&pixels)?;

        copy.upload_to_gpu_buffer(
            TransferBufferLocation::new().with_transfer_buffer(&corner_bytes),
            BufferRegion::new()
                .with_buffer(&vertices)
                .with_size(vertices.len()),
            false,
        );
        copy.upload_to_gpu_buffer(
            TransferBufferLocation::new().with_transfer_buffer(&triangle_bytes),
            BufferRegion::new()
                .with_buffer(&indices)
                .with_size(indices.len()),
            false,
        );
        copy.upload_to_gpu_texture(
            TextureTransferInfo::new().with_transfer_buffer(&pixel_bytes),
            TextureRegion::new()
                .with_texture(&picture)
                .with_width(PICTURE)
                .with_height(PICTURE)
                .with_depth(1),
            false,
        );
        device.end_copy_pass(copy);
        commands.submit()?;

        Ok(Self {
            pipeline,
            vertices,
            indices,
            index_count: triangles.len() as u32,
            picture,
            sampler,
        })
    }

    /// Draws the cube into a canvas's frame, in one render pass that clears the color and depth
    /// textures first.
    ///
    /// # Arguments
    ///
    /// * `frame` - What the canvas's draw closure received.
    /// * `turn` - How far the cube has turned, in turns: 1.0 is once around.
    ///
    /// # Errors
    ///
    /// Returns the `SDL3` error if the command buffer or the render pass cannot be created, or
    /// the commands cannot be submitted.
    pub fn draw(&self, frame: &GpuFrame<'_>, turn: f32) -> Result<(), Error> {
        let device = frame.device();
        let (width, height) = frame.pixel_size();
        let mut commands = device.acquire_command_buffer()?;
        let colors = [ColorTargetInfo::default()
            .with_texture(frame.color())
            .with_load_op(LoadOp::CLEAR)
            .with_store_op(StoreOp::STORE)
            .with_clear_color(BACKGROUND)];
        let depth = DepthStencilTargetInfo::new()
            .with_texture(frame.depth())
            .with_cycle(true)
            .with_clear_depth(1.0)
            .with_load_op(LoadOp::CLEAR)
            .with_store_op(StoreOp::DONT_CARE)
            .with_stencil_load_op(LoadOp::DONT_CARE)
            .with_stencil_store_op(StoreOp::DONT_CARE);
        let pass = match device.begin_render_pass(&commands, &colors, Some(&depth)) {
            Ok(pass) => pass,
            Err(error) => {
                // A command buffer is either submitted or cancelled.
                commands.cancel();

                return Err(error);
            }
        };

        commands.push_vertex_uniform_data(0, &transform(turn, width as f32 / height as f32));
        pass.bind_graphics_pipeline(&self.pipeline);
        pass.bind_vertex_buffers(0, &[BufferBinding::new().with_buffer(&self.vertices)]);
        pass.bind_index_buffer(
            &BufferBinding::new().with_buffer(&self.indices),
            IndexElementSize::_16BIT,
        );
        pass.bind_fragment_samplers(
            0,
            &[TextureSamplerBinding::new()
                .with_texture(&self.picture)
                .with_sampler(&self.sampler)],
        );
        pass.draw_indexed_primitives(self.index_count, 1, 0, 0, 0);
        device.end_render_pass(pass);
        commands.submit()
    }
}

/// Creates a shader from the first of its formats the device takes.
///
/// # Arguments
///
/// * `device` - The GPU device.
/// * `codes` - The shader in each format the application ships.
/// * `stage` - Whether it is the vertex or the fragment shader.
///
/// # Returns
///
/// The shader.
///
/// # Errors
///
/// Returns an `SDL3` error if the device takes none of the formats, or rejects the code.
fn shader(
    device: &Device,
    codes: &[ShaderCode],
    stage: ShaderStage,
) -> Result<Shader, Box<dyn std::error::Error>> {
    let taken = device.get_shader_formats();
    let code = codes
        .iter()
        .find(|code| (taken & code.format) == code.format)
        .ok_or("the GPU device takes none of the cube's shaders")?;
    let builder = device
        .create_shader()
        .with_code(code.format, code.code, stage)
        .with_entrypoint(code.entry);

    let builder = match stage {
        // The matrix.
        ShaderStage::Vertex => builder.with_uniform_buffers(1),
        // The checkerboard.
        _ => builder.with_samplers(1),
    };

    Ok(builder.build()?)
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
    // A 45 degree field of view, with depth from 0 (near) to 1 (far).
    let (near, far) = (0.1f32, 10.0f32);
    let focal = 1.0 / (std::f32::consts::FRAC_PI_4 / 2.0).tan();
    #[rustfmt::skip]
    let projection: Matrix = [
        focal / aspect, 0.0, 0.0, 0.0,
        0.0, focal, 0.0, 0.0,
        0.0, 0.0, far / (near - far), -1.0,
        0.0, 0.0, near * far / (near - far), 0.0,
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
                assert!((0.0..1.0).contains(&z), "depth {z} at step {step}");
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
    fn every_shader_ships_in_every_format() {
        for codes in [&VERTEX_SHADERS, &FRAGMENT_SHADERS] {
            let formats = codes
                .iter()
                .fold(ShaderFormat::INVALID, |all, code| all | code.format);

            assert!(formats == shader_formats());
            assert!(codes.iter().all(|code| !code.code.is_empty()));
        }
    }
}
