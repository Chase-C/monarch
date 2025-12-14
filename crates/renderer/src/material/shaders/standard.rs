//! Standard PBR material shaders.

/// Standard material vertex shader.
pub const STANDARD_VERTEX: &str = r#"#version 450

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

/// Standard material fragment shader.
pub const STANDARD_FRAGMENT: &str = r#"#version 450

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
    float u_metallic;
    float u_roughness;
    float u_reflectance;
    float u_ambientOcclusion;
    vec4 u_emissive;  // xyz = color, w unused
};

// Material textures (set 1) - only present if defines are set
#ifdef BASE_COLOR_TEXTURE
layout(set = 1, binding = 0) uniform sampler2D u_baseColorTex;
#endif
#ifdef METALLIC_TEXTURE
layout(set = 1, binding = 1) uniform sampler2D u_metallicTex;
#endif
#ifdef ROUGHNESS_TEXTURE
layout(set = 1, binding = 2) uniform sampler2D u_roughnessTex;
#endif
#ifdef NORMAL_MAP
layout(set = 1, binding = 3) uniform sampler2D u_normalMapTex;
#endif
#ifdef EMISSIVE_TEXTURE
layout(set = 1, binding = 4) uniform sampler2D u_emissiveTex;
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

// Fetch material parameters (texture or uniform based on defines)
vec4 fetchBaseColor() {
#ifdef BASE_COLOR_TEXTURE
    vec4 texColor = texture(u_baseColorTex, v_uv);
    #ifdef BASE_COLOR_CHANNEL_R
        return vec4(texColor.r);
    #elif defined(BASE_COLOR_CHANNEL_G)
        return vec4(texColor.g);
    #elif defined(BASE_COLOR_CHANNEL_B)
        return vec4(texColor.b);
    #elif defined(BASE_COLOR_CHANNEL_A)
        return vec4(texColor.a);
    #else
        return texColor;
    #endif
#else
    return u_baseColor;
#endif
}

float fetchMetallic() {
#ifdef METALLIC_TEXTURE
    vec4 texValue = texture(u_metallicTex, v_uv);
    #ifdef METALLIC_CHANNEL_R
        return texValue.r;
    #elif defined(METALLIC_CHANNEL_G)
        return texValue.g;
    #elif defined(METALLIC_CHANNEL_B)
        return texValue.b;
    #elif defined(METALLIC_CHANNEL_A)
        return texValue.a;
    #else
        return texValue.r;
    #endif
#else
    return u_metallic;
#endif
}

float fetchRoughness() {
#ifdef ROUGHNESS_TEXTURE
    vec4 texValue = texture(u_roughnessTex, v_uv);
    #ifdef ROUGHNESS_CHANNEL_R
        return texValue.r;
    #elif defined(ROUGHNESS_CHANNEL_G)
        return texValue.g;
    #elif defined(ROUGHNESS_CHANNEL_B)
        return texValue.b;
    #elif defined(ROUGHNESS_CHANNEL_A)
        return texValue.a;
    #else
        return texValue.r;
    #endif
#else
    return u_roughness;
#endif
}

vec3 fetchEmissive() {
#ifdef EMISSIVE_TEXTURE
    return texture(u_emissiveTex, v_uv).rgb;
#else
    return u_emissive.rgb;
#endif
}

float fetchAO() {
#ifdef AO_TEXTURE
    vec4 texValue = texture(u_aoTex, v_uv);
    #ifdef AO_CHANNEL_R
        return texValue.r;
    #elif defined(AO_CHANNEL_G)
        return texValue.g;
    #elif defined(AO_CHANNEL_B)
        return texValue.b;
    #elif defined(AO_CHANNEL_A)
        return texValue.a;
    #else
        return texValue.r;
    #endif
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

void main() {
    // Fetch material parameters
    vec4 baseColor = fetchBaseColor();
    float metallic = fetchMetallic();
    float roughness = fetchRoughness();
    float reflectance = u_reflectance;  // Always from uniform
    vec3 emissive = fetchEmissive();
    float ao = fetchAO();
    vec3 N = fetchNormal();

    // Clamp roughness to avoid divide by zero (Filament minimum)
    roughness = max(roughness, 0.045);

    // Derive material properties
    vec3 diffuseColor = computeDiffuseColor(baseColor.rgb, metallic);
    vec3 f0 = computeF0(baseColor.rgb, metallic, reflectance);

    // View direction
    vec3 V = normalize(u_cameraPos - v_worldPos);

    // Evaluate all lights
    vec3 directLighting = evaluateAllLights(v_worldPos, N, V, diffuseColor, f0, roughness);

    // Ambient lighting
    vec3 ambient = diffuseColor * u_ambientColor * u_ambientIntensity * ao;

    // Final color
    vec3 color = directLighting + ambient + emissive;

    // Tone mapping and gamma correction
    color = tonemapACES(color);
    color = linearToSRGB(color);

    outColor = vec4(color, baseColor.a);
}
"#;
