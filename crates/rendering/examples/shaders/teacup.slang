// Teacup shader - lit rendering with push-constant-driven bindless resources

struct Vertex {
    float3 position;
    float3 normal;
    float2 uv;
};

struct CameraData {
    float4x4 viewProj;
    float3 cameraPos;
    float _pad;
};

struct ModelData {
    float4x4 model;
    float4x4 normalMatrix;
};

struct GpuLight {
    float3 position;  uint light_type;
    float3 direction; float inv_radius;
    float3 color;     float intensity;
    float spot_scale;  float spot_offset;
    float2 _pad;
};

struct LightData {
    GpuLight lights[8];
    float3 ambientColor; float ambientIntensity;
    uint lightCount; float3 _pad;
};

struct PushConstants {
    Ptr<Vertex> vertexBuffer;
    Ptr<CameraData> camera;
    Ptr<ModelData> model;
    Ptr<LightData> lights;
    float4 baseColor;
};

[[vk::push_constant]]
PushConstants pushConstants;

struct VertexOutput {
    float4 position : SV_Position;
    float3 worldPos;
    float3 normal;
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
    return output;
}

float3 evaluateLight(GpuLight light, float3 worldPos, float3 normal) {
    float3 L;
    float attenuation = 1.0;

    if (light.light_type == 0) {
        // Directional
        L = -normalize(light.direction);
    } else {
        // Point or Spot
        float3 toLight = light.position - worldPos;
        float dist = length(toLight);
        L = toLight / max(dist, 1e-4);

        // Inverse-square falloff windowed by radius
        float distNorm = dist * light.inv_radius;
        float distNorm2 = distNorm * distNorm;
        float factor = saturate(1.0 - distNorm2 * distNorm2);
        attenuation = (factor * factor) / max(dist * dist, 1e-4);

        if (light.light_type == 2) {
            // Spot cone attenuation
            float cosTheta = dot(-L, normalize(light.direction));
            float spotAtten = saturate(cosTheta * light.spot_scale + light.spot_offset);
            attenuation *= spotAtten * spotAtten;
        }
    }

    float NdotL = max(dot(normal, L), 0.0);
    return light.color * light.intensity * NdotL * attenuation;
}

[shader("fragment")]
float4 fragmentMain(VertexOutput input) : SV_Target {
    float3 normal = normalize(input.normal);
    LightData ld = *pushConstants.lights;

    // Accumulate direct lighting
    float3 lighting = float3(0.0);
    for (uint i = 0; i < ld.lightCount; i++) {
        lighting += evaluateLight(ld.lights[i], input.worldPos, normal);
    }

    // Add ambient
    lighting += ld.ambientColor * ld.ambientIntensity;

    float3 finalColor = pushConstants.baseColor.rgb * lighting;
    return float4(finalColor, pushConstants.baseColor.a);
}
