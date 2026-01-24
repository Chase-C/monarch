struct VertexOutput {
    float4 position : SV_Position;
    float3 color;
};

[outputtopology("triangle")]
[numthreads(1, 1, 1)]
[shader("mesh")]
void meshMain(
    uint groupIndex : SV_GroupIndex,
    out vertices VertexOutput verts[3],
    out indices uint3 tris[1]
) {
    SetMeshOutputCounts(3, 1);

    verts[0].position = float4( 0.0, -0.5, 0.0, 1.0);
    verts[0].color = float3(1.0, 0.0, 0.0);
    verts[1].position = float4( 0.5,  0.5, 0.0, 1.0);
    verts[1].color = float3(0.0, 1.0, 0.0);
    verts[2].position = float4(-0.5,  0.5, 0.0, 1.0);
    verts[2].color = float3(0.0, 0.0, 1.0);

    tris[0] = uint3(0, 1, 2);
}

[shader("fragment")]
float4 fragmentMain(VertexOutput input) : SV_Target {
    return float4(input.color, 1.0);
}
