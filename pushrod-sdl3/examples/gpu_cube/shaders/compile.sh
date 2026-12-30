#!/bin/sh
# Compiles the cube's shaders from HLSL into the three formats SDL's GPU API takes: SPIR-V
# (Vulkan), DXIL (Direct3D 12), and MSL (Metal).  The compiled files are checked in, so this is
# run only after a shader changes.
#
# It needs two tools on the PATH:
#   dxc          Microsoft's DirectX Shader Compiler
#                (https://github.com/microsoft/DirectXShaderCompiler)
#   spirv-cross  Khronos's SPIR-V translator (https://github.com/KhronosGroup/SPIRV-Cross)
#
# The Vulkan SDK has both.
#
# Usage: sh pushrod-sdl3/examples/gpu_cube/shaders/compile.sh

set -e
cd "$(dirname "$0")"

for stage in vert frag; do
    case "$stage" in
        vert) profile=vs_6_0 ;;
        frag) profile=ps_6_0 ;;
    esac

    dxc -T "$profile" -E main -spirv -Fo "cube.$stage.spv" "cube.$stage.hlsl"
    # Direct3D has no combined samplers, so the attribute that asks Vulkan for one is ignored.
    dxc -T "$profile" -E main -Wno-ignored-attributes -Fo "cube.$stage.dxil" "cube.$stage.hlsl"
    # Metal takes each texture, sampler, and buffer at the index of its SPIR-V binding, and names
    # the entry point main0.
    spirv-cross "cube.$stage.spv" --msl --stage "$stage" --msl-decoration-binding \
        --output "cube.$stage.msl"
done
