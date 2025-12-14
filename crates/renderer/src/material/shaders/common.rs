//! Common GLSL functions shared across all material shaders.
//!
//! Contains BRDF functions following Google Filament's implementation.

/// Common GLSL code included in all material shaders.
///
/// Contains:
/// - Constants (PI, etc.)
/// - BRDF distribution functions (D_GGX)
/// - BRDF geometry functions (V_SmithGGXCorrelated)
/// - Fresnel functions (F_Schlick)
/// - Utility functions (saturate, etc.)
pub const COMMON_GLSL: &str = r#"
// ============================================================================
// Constants
// ============================================================================

const float PI = 3.14159265359;
const float INV_PI = 0.31830988618;
const float EPSILON = 1e-6;

// ============================================================================
// Utility Functions
// ============================================================================

float saturate(float x) {
    return clamp(x, 0.0, 1.0);
}

vec3 saturate(vec3 x) {
    return clamp(x, vec3(0.0), vec3(1.0));
}

// Compute F0 from reflectance parameter (Filament mapping)
// reflectance = 0.5 -> F0 = 0.04 (typical dielectric)
vec3 computeF0(vec3 baseColor, float metallic, float reflectance) {
    vec3 dielectricF0 = vec3(0.16 * reflectance * reflectance);
    return mix(dielectricF0, baseColor, metallic);
}

// Compute diffuse color from base color and metallic
vec3 computeDiffuseColor(vec3 baseColor, float metallic) {
    return baseColor * (1.0 - metallic);
}

// ============================================================================
// Normal Distribution Functions (D)
// ============================================================================

// GGX/Trowbridge-Reitz normal distribution function
// roughness: perceptual roughness squared (alpha = roughness^2)
float D_GGX(float roughness, float NoH) {
    float a = roughness * roughness;
    float a2 = a * a;
    float NoH2 = NoH * NoH;
    float denom = NoH2 * (a2 - 1.0) + 1.0;
    return a2 / (PI * denom * denom);
}

// ============================================================================
// Geometry/Visibility Functions (V)
// ============================================================================

// Height-correlated Smith G2 visibility function
// This is the V term in the Cook-Torrance BRDF (G / (4 * NoV * NoL))
float V_SmithGGXCorrelated(float roughness, float NoV, float NoL) {
    float a = roughness * roughness;
    float a2 = a * a;
    float GGXV = NoL * sqrt(NoV * NoV * (1.0 - a2) + a2);
    float GGXL = NoV * sqrt(NoL * NoL * (1.0 - a2) + a2);
    return 0.5 / max(GGXV + GGXL, EPSILON);
}

// Fast approximation of V_SmithGGXCorrelated
float V_SmithGGXCorrelatedFast(float roughness, float NoV, float NoL) {
    float a = roughness;
    float GGXV = NoL * (NoV * (1.0 - a) + a);
    float GGXL = NoV * (NoL * (1.0 - a) + a);
    return 0.5 / max(GGXV + GGXL, EPSILON);
}

// ============================================================================
// Fresnel Functions (F)
// ============================================================================

// Schlick's approximation for Fresnel reflectance
vec3 F_Schlick(vec3 f0, float VoH) {
    float f = pow(1.0 - VoH, 5.0);
    return f0 + (1.0 - f0) * f;
}

// Schlick's approximation with f90 control (for energy conservation)
vec3 F_Schlick(vec3 f0, vec3 f90, float VoH) {
    return f0 + (f90 - f0) * pow(1.0 - VoH, 5.0);
}

// Scalar version for clear coat
float F_Schlick(float f0, float f90, float VoH) {
    return f0 + (f90 - f0) * pow(1.0 - VoH, 5.0);
}

// ============================================================================
// Diffuse BRDF
// ============================================================================

// Lambertian diffuse
vec3 Fd_Lambert(vec3 diffuseColor) {
    return diffuseColor * INV_PI;
}

// Burley diffuse (Disney diffuse with roughness-dependent Fresnel)
vec3 Fd_Burley(vec3 diffuseColor, float roughness, float NoV, float NoL, float VoH) {
    float f90 = 0.5 + 2.0 * roughness * VoH * VoH;
    float lightScatter = F_Schlick(1.0, f90, NoL);
    float viewScatter = F_Schlick(1.0, f90, NoV);
    return diffuseColor * (lightScatter * viewScatter * INV_PI);
}

// ============================================================================
// Specular BRDF
// ============================================================================

// Cook-Torrance specular BRDF
// Returns the specular contribution (D * V * F)
vec3 specularBRDF(float roughness, vec3 f0, float NoH, float NoV, float NoL, float VoH) {
    float D = D_GGX(roughness, NoH);
    float V = V_SmithGGXCorrelated(roughness, NoV, NoL);
    vec3 F = F_Schlick(f0, VoH);
    return D * V * F;
}

// ============================================================================
// Normal Mapping
// ============================================================================

// Decode normal from tangent-space normal map
vec3 decodeNormal(vec3 normalSample) {
    return normalize(normalSample * 2.0 - 1.0);
}

// Apply normal map to world normal using TBN matrix
vec3 applyNormalMap(vec3 normalSample, vec3 N, vec3 T, vec3 B) {
    vec3 tangentNormal = decodeNormal(normalSample);
    return normalize(mat3(T, B, N) * tangentNormal);
}

// ============================================================================
// Tone Mapping
// ============================================================================

// Reinhard tone mapping
vec3 tonemapReinhard(vec3 color) {
    return color / (color + vec3(1.0));
}

// ACES filmic tone mapping approximation
vec3 tonemapACES(vec3 color) {
    float a = 2.51;
    float b = 0.03;
    float c = 2.43;
    float d = 0.59;
    float e = 0.14;
    return saturate((color * (a * color + b)) / (color * (c * color + d) + e));
}

// sRGB gamma correction
vec3 linearToSRGB(vec3 linear) {
    return pow(linear, vec3(1.0 / 2.2));
}

vec3 sRGBToLinear(vec3 srgb) {
    return pow(srgb, vec3(2.2));
}

// ============================================================================
// Light Attenuation (Filament)
// ============================================================================

// Squared falloff with smooth windowing at influence radius boundary.
// Returns attenuation factor [0..1] based on distance and light radius.
// posToLight: vector from surface to light position
// invRadius: 1.0 / light radius
float getSquareFalloffAttenuation(vec3 posToLight, float invRadius) {
    float distanceSquare = dot(posToLight, posToLight);
    float factor = distanceSquare * invRadius * invRadius;
    float smoothFactor = max(1.0 - factor * factor, 0.0);
    return (smoothFactor * smoothFactor) / max(distanceSquare, 1e-4);
}

// Spot light cone attenuation.
// l: normalized direction from surface to light
// lightDir: normalized direction the light is pointing
// scale: precomputed 1 / (cos(inner) - cos(outer))
// offset: precomputed -cos(outer) * scale
float getSpotAngleAttenuation(vec3 l, vec3 lightDir, float scale, float offset) {
    float cd = dot(normalize(-lightDir), l);
    float attenuation = saturate(cd * scale + offset);
    return attenuation * attenuation;
}
"#;

/// Camera uniform block.
///
/// Set 2, Binding 0 - view-projection matrix and camera position.
/// Included in both vertex and fragment shaders.
pub const CAMERA_GLSL: &str = r#"
// Camera uniforms (set 2, binding 0 - provided by renderer)
layout(set = 2, binding = 0) uniform CameraUniforms {
    mat4 u_viewProj;
    vec3 u_cameraPos;
    float _cameraPad;
};
"#;

/// Model uniform block.
///
/// Set 2, Binding 2 - model matrix and normal matrix.
/// Included in vertex shaders.
pub const MODEL_GLSL: &str = r#"
// Model uniforms (set 2, binding 2 - provided by renderer)
layout(set = 2, binding = 2) uniform ModelUniforms {
    mat4 u_model;
    mat4 u_normalMatrix;
};
"#;

/// Light uniform block and evaluation functions.
///
/// This is included in fragment shaders after COMMON_GLSL.
pub const LIGHT_GLSL: &str = r#"
// ============================================================================
// Light Types and Uniforms
// ============================================================================

const uint MAX_LIGHTS = 8u;
const uint LIGHT_DIRECTIONAL = 0u;
const uint LIGHT_POINT = 1u;
const uint LIGHT_SPOT = 2u;

struct Light {
    vec3 position;
    uint lightType;
    vec3 direction;
    float invRadius;
    vec3 color;
    float intensity;
    float spotScale;
    float spotOffset;
    vec2 _pad;
};

// Light uniforms (set 2, binding 1 - provided by renderer)
layout(set = 2, binding = 1) uniform LightUniforms {
    Light u_lights[MAX_LIGHTS];
    vec3 u_ambientColor;
    float u_ambientIntensity;
    uint u_lightCount;
    uint _lightPad[3];
};

// ============================================================================
// Light Evaluation
// ============================================================================

// Evaluate a single light's contribution.
// Returns the outgoing radiance from this light.
vec3 evaluateLight(
    Light light,
    vec3 worldPos,
    vec3 N,
    vec3 V,
    vec3 diffuseColor,
    vec3 f0,
    float roughness
) {
    vec3 L;
    float attenuation = 1.0;
    float intensityScale = 1.0;

    if (light.lightType == LIGHT_DIRECTIONAL) {
        // Directional: use direction directly, no attenuation
        L = normalize(-light.direction);
        // Intensity is in lux, no scaling needed
    }
    else if (light.lightType == LIGHT_POINT) {
        // Point: direction from surface to light, inverse-square falloff
        vec3 posToLight = light.position - worldPos;
        L = normalize(posToLight);
        attenuation = getSquareFalloffAttenuation(posToLight, light.invRadius);
        intensityScale = INV_PI * 0.25;  // 1/(4*PI) for point source
    }
    else {
        // Spot: point + cone attenuation
        vec3 posToLight = light.position - worldPos;
        L = normalize(posToLight);
        attenuation = getSquareFalloffAttenuation(posToLight, light.invRadius);
        attenuation *= getSpotAngleAttenuation(L, light.direction,
                                                light.spotScale, light.spotOffset);
        intensityScale = INV_PI;  // 1/PI for spot
    }

    // Compute BRDF terms
    vec3 H = normalize(V + L);
    float NoL = saturate(dot(N, L));
    float NoH = saturate(dot(N, H));
    float NoV = saturate(dot(N, V));
    float VoH = saturate(dot(V, H));

    // Early out for backfacing
    if (NoL <= 0.0) return vec3(0.0);

    // BRDF evaluation
    vec3 Fr = specularBRDF(roughness, f0, NoH, NoV, NoL, VoH);
    vec3 Fd = Fd_Lambert(diffuseColor);

    // Combine BRDF with light parameters
    return (Fd + Fr) * light.color * light.intensity * intensityScale * attenuation * NoL;
}

// Evaluate all active lights.
// Returns total direct lighting contribution.
vec3 evaluateAllLights(
    vec3 worldPos,
    vec3 N,
    vec3 V,
    vec3 diffuseColor,
    vec3 f0,
    float roughness
) {
    vec3 Lo = vec3(0.0);

    for (uint i = 0u; i < u_lightCount && i < MAX_LIGHTS; i++) {
        Lo += evaluateLight(u_lights[i], worldPos, N, V, diffuseColor, f0, roughness);
    }

    return Lo;
}
"#;
