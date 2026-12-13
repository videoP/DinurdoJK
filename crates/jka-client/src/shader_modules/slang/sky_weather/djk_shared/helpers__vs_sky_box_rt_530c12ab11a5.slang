
[shader("vertex")]
SkyBoxOut vs_sky_box_rt(uint i : SV_VertexID) { return sky_box_vertex(0u, i); }
[shader("vertex")]
SkyBoxOut vs_sky_box_bk(uint i : SV_VertexID) { return sky_box_vertex(1u, i); }
[shader("vertex")]
SkyBoxOut vs_sky_box_lf(uint i : SV_VertexID) { return sky_box_vertex(2u, i); }
[shader("vertex")]
SkyBoxOut vs_sky_box_ft(uint i : SV_VertexID) { return sky_box_vertex(3u, i); }
[shader("vertex")]
SkyBoxOut vs_sky_box_up(uint i : SV_VertexID) { return sky_box_vertex(4u, i); }
[shader("vertex")]
SkyBoxOut vs_sky_box_dn(uint i : SV_VertexID) { return sky_box_vertex(5u, i); }
