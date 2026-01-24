struct Vertex {
    float4 pos;
};

struct InstanceData {
    float4x4 modelMatrix;
    float4 color;
};

struct ViewProj {
    float4x4 matrix;
};

struct PushConstants {
    Ptr<Vertex> vertexBuffer;
    Ptr<InstanceData> instanceBuffer;
    Ptr<ViewProj> viewProj;
    float time;
    float _pad0;
};

[[vk::push_constant]]
PushConstants pushConstants;

struct VertexOutput {
    float4 position : SV_Position;
    float3 worldPos;
    float4 color;
};

// Build a rotation matrix around the Y axis
float4x4 rotationY(float angle) {
    float c = cos(angle);
    float s = sin(angle);
    return float4x4(
        c,    0.0, -s,   0.0,
        0.0,  1.0,  0.0, 0.0,
        s,    0.0,  c,   0.0,
        0.0,  0.0,  0.0, 1.0
    );
}

[shader("vertex")]
VertexOutput vertexMain(
    uint vertexId : SV_VertexID,
    uint instanceId : SV_InstanceID,
    uint baseInstance : SV_StartInstanceLocation)
{
    // SV_InstanceID is local (0 for each draw since instance_count=1)
    // SV_StartInstanceLocation is first_instance from the draw command
    // Together they give us the global instance index
    uint globalInstanceId = instanceId + baseInstance;

    Vertex v = pushConstants.vertexBuffer[vertexId];
    InstanceData inst = pushConstants.instanceBuffer[globalInstanceId];

    // Each instance gets unique animation rates based on its ID
    float idFloat = float(globalInstanceId);
    float rotationSpeed = 0.5 + frac(idFloat * 0.618033) * 1.5;  // 0.5 to 2.0
    float bobSpeed = 1.0 + frac(idFloat * 0.414213) * 2.0;       // 1.0 to 3.0
    float bobAmount = 0.3 + frac(idFloat * 0.732050) * 0.4;      // 0.3 to 0.7

    // Apply rotation animation
    float4x4 animRotation = rotationY(pushConstants.time * rotationSpeed);
    float4x4 animatedModel = mul(inst.modelMatrix, animRotation);

    // Transform vertex to world space
    float4 worldPos = mul(animatedModel, v.pos);

    // Apply vertical bobbing
    worldPos.y += sin(pushConstants.time * bobSpeed + idFloat * 0.1) * bobAmount;

    VertexOutput output;
    output.position = mul(pushConstants.viewProj->matrix, worldPos);
    output.worldPos = worldPos.xyz;
    output.color = inst.color;
    return output;
}

[shader("fragment")]
float4 fragmentMain(VertexOutput input) : SV_Target {
    // Compute flat face normal from screen-space derivatives
    float3 dPdx = ddx(input.worldPos);
    float3 dPdy = ddy(input.worldPos);
    float3 normal = normalize(cross(dPdx, dPdy));

    // Simple directional light from upper-right-front
    float3 lightDir = normalize(float3(0.5, 0.8, 0.3));

    // Diffuse lighting with ambient
    float ambient = 0.3;
    float diffuse = max(dot(normal, lightDir), 0.0);
    float lighting = ambient + diffuse * 0.7;

    return float4(input.color.rgb * lighting, input.color.a);
}
