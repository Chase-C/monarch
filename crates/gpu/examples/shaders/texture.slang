struct Vertex {
    float4 pos;
    float2 uv;
    float2 _padding;
};

struct UniformBuffer {
    float4x4 mvpMatrix;
};

struct PushConstants {
    Ptr<Vertex> vertexBuffer;
    Ptr<UniformBuffer> uniformBuffer;
    uint textureIndex;
    uint samplerIndex;
};

[[vk::push_constant]]
PushConstants pushConstants;

[[vk::binding(0, 0)]]
SamplerState samplers[];

[[vk::binding(1, 0)]]
Texture2D textures[];

struct VertexOutput {
    float4 position : SV_Position;
    float2 uv;
};

[shader("vertex")]
VertexOutput vertexMain(uint vertexId : SV_VertexID) {
    Vertex vertex = pushConstants.vertexBuffer[vertexId];
    UniformBuffer ubo = *pushConstants.uniformBuffer;

    VertexOutput output;
    output.position = mul(ubo.mvpMatrix, vertex.pos);
    output.uv = vertex.uv;
    return output;
}

[shader("fragment")]
float4 fragmentMain(VertexOutput input) : SV_Target {
    Texture2D tex = textures[pushConstants.textureIndex];
    SamplerState samp = samplers[pushConstants.samplerIndex];
    return tex.Sample(samp, input.uv);
}
