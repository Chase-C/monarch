// Sponza scene shader - textured rendering with per-mesh model transforms
//
// Uses separate Camera and Model buffers from monarch-rendering.
// Vertex buffer is read bindlessly via push constant pointer.

struct Vertex {
    float3 position;
    float3 normal;
    float2 uv;
};

// Matches GpuCamera layout from monarch-rendering (80 bytes)
struct CameraData {
    float4x4 viewProj;
    float3 cameraPos;
    float _pad;
};

// Matches GpuModel layout from monarch-rendering (128 bytes)
struct ModelData {
    float4x4 model;
    float4x4 normalMatrix;
};

struct PushConstants {
    Ptr<Vertex> vertexBuffer;
    Ptr<CameraData> camera;
    Ptr<ModelData> model;
    uint textureIndex;
    uint samplerIndex;
    float4 baseColorFactor;
    float alphaCutoff;
};

[[vk::push_constant]]
PushConstants pushConstants;

[[vk::binding(0, 0)]]
SamplerState samplers[];

[[vk::binding(1, 0)]]
Texture2D textures[];

struct VertexOutput {
    float4 position : SV_Position;
    float3 worldPos;
    float3 normal;
    float2 uv;
};

[shader("vertex")]
VertexOutput vertexMain(uint vertexId : SV_VertexID) {
    Vertex vertex = pushConstants.vertexBuffer[vertexId];
    ModelData md = *pushConstants.model;

    float4 worldPos = mul(md.model, float4(vertex.position, 1.0));

    VertexOutput output;
    output.position = mul(pushConstants.camera->viewProj, worldPos);
    output.worldPos = worldPos.xyz;
    output.normal = mul((float3x3)md.normalMatrix, vertex.normal);
    output.uv = vertex.uv;
    return output;
}

[shader("fragment")]
float4 fragmentMain(VertexOutput input) : SV_Target {
    // Sample base color texture
    Texture2D tex = textures[pushConstants.textureIndex];
    SamplerState samp = samplers[pushConstants.samplerIndex];
    float4 baseColor = tex.Sample(samp, input.uv) * pushConstants.baseColorFactor;

    // Alpha masking
    if (pushConstants.alphaCutoff > 0.0 && baseColor.a < pushConstants.alphaCutoff)
        discard;

    // Simple directional lighting
    float3 normal = normalize(input.normal);
    float3 lightDir = normalize(float3(0.5, 1.0, 0.3));
    float ndotl = max(dot(normal, lightDir), 0.0);

    // Ambient + diffuse
    float3 ambient = 0.3;
    float3 diffuse = ndotl * 0.7;

    float3 finalColor = baseColor.rgb * (ambient + diffuse);

    return float4(finalColor, baseColor.a);
}
