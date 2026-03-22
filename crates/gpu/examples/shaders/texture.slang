struct Vertex {
    float4 pos;
    float2 uv;
};

struct MvpBuffer {
    float4x4 mvpMatrix;
};

struct PushConstants {
    Ptr<Vertex> vertexBuffer;
    Ptr<MvpBuffer> mvpBuffer;
    uint textureIndex;
    uint samplerIndex;
};

[[vk::push_constant]]
PushConstants pushConstants;

[[vk::binding(0, 0)]]
SamplerState samplers[];

[[vk::binding(0, 1)]]
Texture2D textures[];

struct VertexOutput {
    float4 position : SV_Position;
    float2 uv;
};

[shader("vertex")]
VertexOutput vertexMain(uint vertexId : SV_VertexID) {
    Vertex vertex = pushConstants.vertexBuffer[vertexId];
    MvpBuffer mvp = *pushConstants.mvpBuffer;

    VertexOutput output;
    output.position = mul(mvp.mvpMatrix, vertex.pos);
    output.uv = vertex.uv;
    return output;
}

[shader("fragment")]
float4 fragmentMain(VertexOutput input) : SV_Target {
    Texture2D tex = textures[pushConstants.textureIndex];
    SamplerState samp = samplers[pushConstants.samplerIndex];
    return tex.Sample(samp, input.uv);
}
