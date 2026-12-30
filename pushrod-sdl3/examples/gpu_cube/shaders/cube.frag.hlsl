// The cube's fragment shader: the color of the texture at each pixel.
//
// SDL's GPU API finds a fragment shader's textures and samplers in space 2.  On Vulkan a texture
// and its sampler are one binding, which the attribute asks for.

[[vk::combinedImageSampler]]
Texture2D<float4> Picture : register(t0, space2);
[[vk::combinedImageSampler]]
SamplerState PictureSampler : register(s0, space2);

float4 main(float2 uv : TEXCOORD0) : SV_Target0
{
    return Picture.Sample(PictureSampler, uv);
}
