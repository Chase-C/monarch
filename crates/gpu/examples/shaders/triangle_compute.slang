struct Vertex {
    float2 position;
    float3 color;
};

struct PushConstants {
    Ptr<Vertex> vertexBuffer;
    uint textureIndex;
    uint samplerIndex;
};

[[vk::push_constant]]
PushConstants pushConstants;

[[vk::binding(0, 0)]]
SamplerState samplers[];

[[vk::binding(0, 1)]]
Texture2D textures[];

[shader("compute")]
[numthreads(1, 1, 1)]
void computeMain(uint3 threadId : SV_DispatchThreadID) {
    uint index = threadId.x;
    if (index >= 3) return;

    Vertex vertex;
    if (index == 0) {
        vertex.position = float2(0.0, -0.5);
        vertex.color = float3(1.0, 0.0, 0.0);
    } else if (index == 1) {
        vertex.position = float2(0.5, 0.5);
        vertex.color = float3(0.0, 1.0, 0.0);
    } else {
        vertex.position = float2(-0.5, 0.5);
        vertex.color = float3(0.0, 0.0, 1.0);
    }
    pushConstants.vertexBuffer[index] = vertex;
}

struct VertexOutput {
    float4 position : SV_Position;
    float3 color;
    float2 uv;
};

[shader("vertex")]
VertexOutput vertexMain(uint vertexId : SV_VertexID) {
    Vertex vertex = pushConstants.vertexBuffer[vertexId];
    VertexOutput output;
    output.position = float4(vertex.position, 0.0, 1.0);
    output.color = vertex.color;
    output.uv = vertex.position * float2(0.5, -0.5) + float2(0.5, 0.5);
    return output;
}

[shader("fragment")]
float4 fragmentMain(VertexOutput input) : SV_Target {
    Texture2D tex = textures[pushConstants.textureIndex];
    SamplerState samp = samplers[pushConstants.samplerIndex];
    float4 pattern = tex.Sample(samp, input.uv);
    return float4(pattern.rgb * (0.4 + 0.6 * input.color), 1.0);
}
