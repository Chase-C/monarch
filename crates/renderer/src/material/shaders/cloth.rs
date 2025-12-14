//! Cloth/fabric material shaders.

/// Cloth material vertex shader (same as standard).
pub const CLOTH_VERTEX: &str = r#"#version 450

// Vertex inputs
layout(location = 0) in vec3 a_position;
layout(location = 1) in vec3 a_normal;
layout(location = 2) in vec2 a_uv;
#ifdef HAS_TANGENTS
layout(location = 3) in vec4 a_tangent;
#endif

// Outputs to fragment shader
layout(location = 0) out vec3 v_worldPos;
layout(location = 1) out vec3 v_normal;
layout(location = 2) out vec2 v_uv;
#ifdef HAS_TANGENTS
layout(location = 3) out vec3 v_tangent;
layout(location = 4) out vec3 v_bitangent;
#endif

// Camera uniforms (set 2, binding 0 - provided by renderer)
layout(set = 2, binding = 0) uniform CameraUniforms {
    mat4 u_viewProj;
    vec3 u_cameraPos;
    float _cameraPad;
};

// Model uniforms (set 2, binding 2 - provided by renderer)
layout(set = 2, binding = 2) uniform ModelUniforms {
    mat4 u_model;
    mat4 u_normalMatrix;
};

void main() {
    vec4 worldPos = u_model * vec4(a_position, 1.0);
    v_worldPos = worldPos.xyz;
    v_normal = normalize(mat3(u_normalMatrix) * a_normal);
    v_uv = a_uv;

#ifdef HAS_TANGENTS
    v_tangent = normalize(mat3(u_normalMatrix) * a_tangent.xyz);
    v_bitangent = cross(v_normal, v_tangent) * a_tangent.w;
#endif

    gl_Position = u_viewProj * worldPos;
}
"#;

/// Cloth material fragment shader.
pub const CLOTH_FRAGMENT: &str = r#"#version 450

// Include common BRDF functions
// COMMON_GLSL_PLACEHOLDER

// Inputs from vertex shader
layout(location = 0) in vec3 v_worldPos;
layout(location = 1) in vec3 v_normal;
layout(location = 2) in vec2 v_uv;
#ifdef HAS_TANGENTS
layout(location = 3) in vec3 v_tangent;
layout(location = 4) in vec3 v_bitangent;
#endif

// Output
layout(location = 0) out vec4 outColor;

// Material uniforms (set 0)
layout(set = 0, binding = 0) uniform MaterialUniforms {
    vec4 u_baseColor;
    float u_roughness;
    float u_ambientOcclusion;
    vec2 _pad0;
    vec4 u_sheenColor;      // xyz = color, w unused
    vec4 u_subsurfaceColor; // xyz = color, w unused
};

// Material textures (set 1) - only present if defines are set
#ifdef BASE_COLOR_TEXTURE
layout(set = 1, binding = 0) uniform sampler2D u_baseColorTex;
#endif
#ifdef SHEEN_TEXTURE
layout(set = 1, binding = 1) uniform sampler2D u_sheenTex;
#endif
#ifdef ROUGHNESS_TEXTURE
layout(set = 1, binding = 2) uniform sampler2D u_roughnessTex;
#endif
#ifdef NORMAL_MAP
layout(set = 1, binding = 3) uniform sampler2D u_normalMapTex;
#endif
#ifdef SUBSURFACE_TEXTURE
layout(set = 1, binding = 4) uniform sampler2D u_subsurfaceTex;
#endif
#ifdef AO_TEXTURE
layout(set = 1, binding = 5) uniform sampler2D u_aoTex;
#endif

// Camera uniforms (set 2, binding 0 - provided by renderer)
layout(set = 2, binding = 0) uniform CameraUniforms {
    mat4 u_viewProj;
    vec3 u_cameraPos;
    float _cameraPad;
};

// Light uniforms are provided by LIGHT_GLSL (set 2, binding 1)

// Fetch functions
vec4 fetchBaseColor() {
#ifdef BASE_COLOR_TEXTURE
    return texture(u_baseColorTex, v_uv);
#else
    return u_baseColor;
#endif
}

float fetchRoughness() {
#ifdef ROUGHNESS_TEXTURE
    return texture(u_roughnessTex, v_uv).r;
#else
    return u_roughness;
#endif
}

vec3 fetchSheenColor() {
#ifdef SHEEN_TEXTURE
    return texture(u_sheenTex, v_uv).rgb;
#else
    return u_sheenColor.rgb;
#endif
}

vec3 fetchSubsurfaceColor() {
#ifdef SUBSURFACE_TEXTURE
    return texture(u_subsurfaceTex, v_uv).rgb;
#else
    return u_subsurfaceColor.rgb;
#endif
}

float fetchAO() {
#ifdef AO_TEXTURE
    return texture(u_aoTex, v_uv).r;
#else
    return u_ambientOcclusion;
#endif
}

vec3 fetchNormal() {
#ifdef NORMAL_MAP
    #ifdef HAS_TANGENTS
        vec3 normalSample = texture(u_normalMapTex, v_uv).rgb;
        return applyNormalMap(normalSample, normalize(v_normal), normalize(v_tangent), normalize(v_bitangent));
    #else
        return normalize(v_normal);
    #endif
#else
    return normalize(v_normal);
#endif
}

// Charlie sheen distribution (Estevez and Kulla)
// This is a soft, fabric-like specular distribution
float D_Charlie(float roughness, float NoH) {
    float invAlpha = 1.0 / roughness;
    float cos2h = NoH * NoH;
    float sin2h = max(1.0 - cos2h, 0.0078125);  // Prevent division by zero
    return (2.0 + invAlpha) * pow(sin2h, invAlpha * 0.5) / (2.0 * PI);
}

// Neubelt visibility for cloth (Neubelt and Pettineo)
float V_Neubelt(float NoV, float NoL) {
    return 1.0 / (4.0 * (NoL + NoV - NoL * NoV) + EPSILON);
}

// Cloth BRDF with sheen
vec3 BRDF_Cloth(vec3 diffuseColor, vec3 sheenColor, float roughness, float NoH, float NoV, float NoL) {
    // Diffuse
    vec3 Fd = diffuseColor * INV_PI;

    // Sheen specular (Charlie distribution with Neubelt visibility)
    float D = D_Charlie(roughness, NoH);
    float V = V_Neubelt(NoV, NoL);
    vec3 Fr = sheenColor * D * V;

    return Fd + Fr;
}

// Evaluate a single light with cloth BRDF
vec3 evaluateClothLight(
    Light light,
    vec3 worldPos,
    vec3 N,
    vec3 V,
    vec3 baseColor,
    vec3 sheenColor,
    vec3 subsurfaceColor,
    float roughness
) {
    vec3 L;
    float attenuation = 1.0;
    float intensityScale = 1.0;

    if (light.lightType == LIGHT_DIRECTIONAL) {
        L = normalize(-light.direction);
    }
    else if (light.lightType == LIGHT_POINT) {
        vec3 posToLight = light.position - worldPos;
        L = normalize(posToLight);
        attenuation = getSquareFalloffAttenuation(posToLight, light.invRadius);
        intensityScale = INV_PI * 0.25;
    }
    else {
        vec3 posToLight = light.position - worldPos;
        L = normalize(posToLight);
        attenuation = getSquareFalloffAttenuation(posToLight, light.invRadius);
        attenuation *= getSpotAngleAttenuation(L, light.direction,
                                                light.spotScale, light.spotOffset);
        intensityScale = INV_PI;
    }

    vec3 H = normalize(V + L);
    float NoL = saturate(dot(N, L));
    float NoH = saturate(dot(N, H));
    float NoV = saturate(dot(N, V));

    if (NoL <= 0.0) return vec3(0.0);

    // Cloth BRDF
    vec3 brdf = BRDF_Cloth(baseColor, sheenColor, roughness, NoH, NoV, NoL);

    // Direct lighting
    vec3 direct = brdf * light.color * light.intensity * intensityScale * attenuation * NoL;

    // Subsurface scattering approximation (wrap lighting)
    float wrap = 0.5;
    float NoLWrap = saturate((dot(N, L) + wrap) / (1.0 + wrap));
    vec3 subsurface = subsurfaceColor * baseColor * NoLWrap * light.color * light.intensity * intensityScale * attenuation;

    return direct + subsurface;
}

void main() {
    // Fetch material parameters
    vec4 baseColor = fetchBaseColor();
    float roughness = max(fetchRoughness(), 0.045);
    vec3 sheenColor = fetchSheenColor();
    vec3 subsurfaceColor = fetchSubsurfaceColor();
    float ao = fetchAO();
    vec3 N = fetchNormal();

    // View direction
    vec3 V = normalize(u_cameraPos - v_worldPos);

    // Evaluate all lights with cloth BRDF
    vec3 directLighting = vec3(0.0);
    for (uint i = 0u; i < u_lightCount && i < MAX_LIGHTS; i++) {
        directLighting += evaluateClothLight(
            u_lights[i], v_worldPos, N, V,
            baseColor.rgb, sheenColor, subsurfaceColor, roughness
        );
    }

    // Ambient lighting
    vec3 ambient = baseColor.rgb * u_ambientColor * u_ambientIntensity * ao;

    // Final color
    vec3 color = directLighting + ambient;

    // Tone mapping and gamma correction
    color = tonemapACES(color);
    color = linearToSRGB(color);

    outColor = vec4(color, baseColor.a);
}
"#;
