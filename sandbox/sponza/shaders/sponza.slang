// Sponza scene shader - basic textured rendering with lighting

struct Vertex {
    float4 position;
    float4 normal;
    float2 uv;
    float2 _padding;
};

struct MvpBuffer {
    float4x4 model;
    float4x4 viewProj;
    float3 cameraPos;
    float _pad;
};

struct PushConstants {
    Ptr<Vertex> vertexBuffer;
    Ptr<MvpBuffer> mvpBuffer;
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
    MvpBuffer mvp = *pushConstants.mvpBuffer;

    float4 worldPos = mul(mvp.model, vertex.position);

    VertexOutput output;
    output.position = mul(mvp.viewProj, worldPos);
    output.worldPos = worldPos.xyz;
    // Transform normal (assuming uniform scale for simplicity)
    output.normal = mul((float3x3)mvp.model, vertex.normal.xyz);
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
