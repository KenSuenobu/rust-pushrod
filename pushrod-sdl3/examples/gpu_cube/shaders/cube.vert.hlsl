// The cube's vertex shader: places each corner with one matrix, and passes its texture
// coordinate on.
//
// SDL's GPU API finds a vertex shader's uniform buffers in space 1, and its vertex attributes
// under TEXCOORD followed by their location.

cbuffer Uniforms : register(b0, space1)
{
    // Model, view, and projection in one, as columns.
    float4x4 transform;
};

struct Input
{
    float3 position : TEXCOORD0;
    float2 uv : TEXCOORD1;
};

struct Output
{
    float2 uv : TEXCOORD0;
    float4 position : SV_Position;
};

Output main(Input input)
{
    Output output;

    output.uv = input.uv;
    output.position = mul(transform, float4(input.position, 1.0));
    return output;
}
