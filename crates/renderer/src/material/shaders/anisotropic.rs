//! Anisotropic material shaders.

/// Anisotropic material vertex shader (same as standard).
pub const ANISOTROPIC_VERTEX: &str = r#"#version 450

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

/// Anisotropic material fragment shader.
pub const ANISOTROPIC_FRAGMENT: &str = r#"#version 450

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
    // Standard material uniforms
    vec4 u_baseColor;
    float u_metallic;
    float u_roughness;
    float u_reflectance;
    float u_ambientOcclusion;
    vec4 u_emissive;
    // Anisotropic specific
    float u_anisotropy;
    vec3 _pad;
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
#ifdef ANISOTROPY_TEXTURE
layout(set = 1, binding = 6) uniform sampler2D u_anisotropyTex;
#endif
#ifdef ANISOTROPY_DIRECTION_MAP
layout(set = 1, binding = 7) uniform sampler2D u_anisotropyDirTex;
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

float fetchMetallic() {
#ifdef METALLIC_TEXTURE
    return texture(u_metallicTex, v_uv).r;
#else
    return u_metallic;
#endif
}

float fetchRoughness() {
#ifdef ROUGHNESS_TEXTURE
    return texture(u_roughnessTex, v_uv).r;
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
    return texture(u_aoTex, v_uv).r;
#else
    return u_ambientOcclusion;
#endif
}

float fetchAnisotropy() {
#ifdef ANISOTROPY_TEXTURE
    return texture(u_anisotropyTex, v_uv).r * 2.0 - 1.0;  // Map [0,1] to [-1,1]
#else
    return u_anisotropy;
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

// Anisotropic GGX distribution
float D_GGX_Anisotropic(float at, float ab, float ToH, float BoH, float NoH) {
    float a2 = at * ab;
    vec3 d = vec3(ab * ToH, at * BoH, a2 * NoH);
    float d2 = dot(d, d);
    float b2 = a2 / d2;
    return a2 * b2 * b2 * INV_PI;
}

// Anisotropic visibility function
float V_SmithGGXCorrelated_Anisotropic(float at, float ab, float ToV, float BoV, float ToL, float BoL, float NoV, float NoL) {
    float lambdaV = NoL * length(vec3(at * ToV, ab * BoV, NoV));
    float lambdaL = NoV * length(vec3(at * ToL, ab * BoL, NoL));
    return 0.5 / max(lambdaV + lambdaL, EPSILON);
}

// Evaluate a single light with anisotropic BRDF
vec3 evaluateAnisotropicLight(
    Light light,
    vec3 worldPos,
    vec3 N,
    vec3 T,
    vec3 B,
    vec3 V,
    vec3 diffuseColor,
    vec3 f0,
    float at,
    float ab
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
    float VoH = saturate(dot(V, H));
    float ToH = dot(T, H);
    float BoH = dot(B, H);
    float ToL = dot(T, L);
    float BoL = dot(B, L);
    float ToV = dot(T, V);
    float BoV = dot(B, V);

    if (NoL <= 0.0) return vec3(0.0);

    // Anisotropic specular BRDF
    float D = D_GGX_Anisotropic(at, ab, ToH, BoH, NoH);
    float V_term = V_SmithGGXCorrelated_Anisotropic(at, ab, ToV, BoV, ToL, BoL, NoV, NoL);
    vec3 F = F_Schlick(f0, VoH);
    vec3 Fr = D * V_term * F;

    // Diffuse
    vec3 Fd = Fd_Lambert(diffuseColor);

    return (Fd + Fr) * light.color * light.intensity * intensityScale * attenuation * NoL;
}

void main() {
    // Fetch material parameters
    vec4 baseColor = fetchBaseColor();
    float metallic = fetchMetallic();
    float roughness = max(fetchRoughness(), 0.045);
    float reflectance = u_reflectance;
    vec3 emissive = fetchEmissive();
    float ao = fetchAO();
    float anisotropy = fetchAnisotropy();
    vec3 N = fetchNormal();

    // Tangent and bitangent
#ifdef HAS_TANGENTS
    vec3 T = normalize(v_tangent);
    vec3 B = normalize(v_bitangent);
#else
    // Fallback: generate tangent frame from normal
    vec3 T = normalize(cross(N, vec3(0.0, 1.0, 0.0)));
    if (length(T) < 0.001) {
        T = normalize(cross(N, vec3(1.0, 0.0, 0.0)));
    }
    vec3 B = cross(N, T);
#endif

#ifdef ANISOTROPY_DIRECTION_MAP
    // Rotate tangent frame by direction map
    vec3 dirSample = texture(u_anisotropyDirTex, v_uv).rgb * 2.0 - 1.0;
    T = normalize(T * dirSample.x + B * dirSample.y);
    B = cross(N, T);
#endif

    // Compute anisotropic roughness
    float at = max(roughness * (1.0 + anisotropy), 0.001);
    float ab = max(roughness * (1.0 - anisotropy), 0.001);

    // Derive material properties
    vec3 diffuseColor = computeDiffuseColor(baseColor.rgb, metallic);
    vec3 f0 = computeF0(baseColor.rgb, metallic, reflectance);

    // View direction
    vec3 V = normalize(u_cameraPos - v_worldPos);

    // Evaluate all lights with anisotropic BRDF
    vec3 directLighting = vec3(0.0);
    for (uint i = 0u; i < u_lightCount && i < MAX_LIGHTS; i++) {
        directLighting += evaluateAnisotropicLight(
            u_lights[i], v_worldPos, N, T, B, V,
            diffuseColor, f0, at, ab
        );
    }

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
