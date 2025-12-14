//! Clear coat material shaders.

/// Clear coat material vertex shader (same as standard).
pub const CLEARCOAT_VERTEX: &str = r#"#version 450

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

/// Clear coat material fragment shader.
pub const CLEARCOAT_FRAGMENT: &str = r#"#version 450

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

// Clear coat F0 (IOR 1.5 = polyurethane)
const float CLEAR_COAT_F0 = 0.04;

// Material uniforms (set 0)
layout(set = 0, binding = 0) uniform MaterialUniforms {
    // Standard material uniforms
    vec4 u_baseColor;
    float u_metallic;
    float u_roughness;
    float u_reflectance;
    float u_ambientOcclusion;
    vec4 u_emissive;
    // Clear coat specific
    float u_clearCoat;
    float u_clearCoatRoughness;
    vec2 _pad;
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
#ifdef CLEAR_COAT_TEXTURE
layout(set = 1, binding = 6) uniform sampler2D u_clearCoatTex;
#endif
#ifdef CLEAR_COAT_NORMAL_MAP
layout(set = 1, binding = 7) uniform sampler2D u_clearCoatNormalTex;
#endif

// Camera uniforms (set 2, binding 0 - provided by renderer)
layout(set = 2, binding = 0) uniform CameraUniforms {
    mat4 u_viewProj;
    vec3 u_cameraPos;
    float _cameraPad;
};

// Light uniforms are provided by LIGHT_GLSL (set 2, binding 1)

// Fetch functions (same as standard)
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

float fetchClearCoat() {
#ifdef CLEAR_COAT_TEXTURE
    return texture(u_clearCoatTex, v_uv).r;
#else
    return u_clearCoat;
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

vec3 fetchClearCoatNormal() {
#ifdef CLEAR_COAT_NORMAL_MAP
    #ifdef HAS_TANGENTS
        vec3 normalSample = texture(u_clearCoatNormalTex, v_uv).rgb;
        return applyNormalMap(normalSample, normalize(v_normal), normalize(v_tangent), normalize(v_bitangent));
    #else
        return normalize(v_normal);
    #endif
#else
    return normalize(v_normal);
#endif
}

// Clear coat visibility function (Kelemen)
float V_Kelemen(float VoH) {
    return 0.25 / (VoH * VoH + EPSILON);
}

// Evaluate a single light with clear coat BRDF
vec3 evaluateClearCoatLight(
    Light light,
    vec3 worldPos,
    vec3 N,
    vec3 clearCoatN,
    vec3 V,
    vec3 diffuseColor,
    vec3 f0,
    float roughness,
    float clearCoat,
    float clearCoatRoughness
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

    float clearCoatNoL = saturate(dot(clearCoatN, L));
    float clearCoatNoH = saturate(dot(clearCoatN, H));

    if (NoL <= 0.0) return vec3(0.0);

    // Base layer BRDF
    vec3 Fr = specularBRDF(roughness, f0, NoH, NoV, NoL, VoH);
    vec3 Fd = Fd_Lambert(diffuseColor);

    // Clear coat BRDF (isotropic GGX with fixed IOR)
    float Dc = D_GGX(clearCoatRoughness, clearCoatNoH);
    float Vc = V_Kelemen(VoH);
    float Fc = F_Schlick(CLEAR_COAT_F0, 1.0, VoH) * clearCoat;

    // Energy conservation
    float clearCoatAttenuation = 1.0 - Fc;

    // Base layer contribution (attenuated by clear coat)
    vec3 baseLighting = (Fd + Fr) * clearCoatAttenuation;

    // Clear coat contribution
    vec3 clearCoatLighting = vec3(Dc * Vc * Fc);

    return (baseLighting + clearCoatLighting) * light.color * light.intensity * intensityScale * attenuation * NoL;
}

void main() {
    // Fetch material parameters
    vec4 baseColor = fetchBaseColor();
    float metallic = fetchMetallic();
    float roughness = max(fetchRoughness(), 0.045);
    float reflectance = u_reflectance;
    vec3 emissive = fetchEmissive();
    float ao = fetchAO();
    float clearCoat = fetchClearCoat();
    float clearCoatRoughness = max(u_clearCoatRoughness, 0.045);
    vec3 N = fetchNormal();
    vec3 clearCoatN = fetchClearCoatNormal();

    // Derive material properties
    vec3 diffuseColor = computeDiffuseColor(baseColor.rgb, metallic);
    vec3 f0 = computeF0(baseColor.rgb, metallic, reflectance);

    // View direction
    vec3 V = normalize(u_cameraPos - v_worldPos);

    // Evaluate all lights with clear coat BRDF
    vec3 directLighting = vec3(0.0);
    for (uint i = 0u; i < u_lightCount && i < MAX_LIGHTS; i++) {
        directLighting += evaluateClearCoatLight(
            u_lights[i], v_worldPos, N, clearCoatN, V,
            diffuseColor, f0, roughness, clearCoat, clearCoatRoughness
        );
    }

    // Ambient lighting (attenuated by clear coat Fresnel at grazing angle)
    float NoV = saturate(dot(N, V));
    float ambientFc = F_Schlick(CLEAR_COAT_F0, 1.0, NoV) * clearCoat;
    vec3 ambient = diffuseColor * u_ambientColor * u_ambientIntensity * ao * (1.0 - ambientFc);

    // Final color
    vec3 color = directLighting + ambient + emissive;

    // Tone mapping and gamma correction
    color = tonemapACES(color);
    color = linearToSRGB(color);

    outColor = vec4(color, baseColor.a);
}
"#;
