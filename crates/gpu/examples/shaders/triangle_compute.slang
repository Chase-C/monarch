struct Vertex {
    float2 position;
    float3 color;
};

struct PushConstants {
    Ptr<Vertex> vertexBuffer;
};

[[vk::push_constant]]
PushConstants pushConstants;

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
    vertex.padding = 0.0;
    pushConstants.vertexBuffer[index] = vertex;
}

struct VertexOutput {
    float4 position : SV_Position;
    float3 color;
};

[shader("vertex")]
VertexOutput vertexMain(uint vertexId : SV_VertexID) {
    Vertex vertex = pushConstants.vertexBuffer[vertexId];
    VertexOutput output;
    output.position = float4(vertex.position, 0.0, 1.0);
    output.color = vertex.color;
    return output;
}

[shader("fragment")]
float4 fragmentMain(VertexOutput input) : SV_Target {
    return float4(input.color, 1.0);
}
