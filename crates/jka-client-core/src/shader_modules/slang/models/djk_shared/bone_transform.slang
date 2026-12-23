
float3 transform_point(BoneMatrix bone, float3 point_) {
    let p = float4(point_, 1.0);
    return float3(dot(bone.row0, p), dot(bone.row1, p), dot(bone.row2, p));
}

float3 transform_vector(BoneMatrix bone, float3 vector_) {
    let v = float4(vector_, 0.0);
    return float3(dot(bone.row0, v), dot(bone.row1, v), dot(bone.row2, v));
}
