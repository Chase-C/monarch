struct Vertex {
    float4 pos;
    float4 color;
};

struct PushConstants {
    Ptr<Vertex> vertexBuffer;
};

[[vk::push_constant]]
PushConstants pushConstants;

struct VertexOutput {
    float4 position : SV_Position;
    float3 color;
};

[shader("vertex")]
VertexOutput vertexMain(uint vertexId : SV_VertexID) {
    Vertex vertex = pushConstants.vertexBuffer[vertexId];

    VertexOutput output;
    output.position = vertex.pos;
    output.color = vertex.color.xyz;
    return output;
}

[shader("fragment")]
float4 fragmentMain(VertexOutput input) : SV_Target {
    return float4(input.color, 1.0);
}
