// The water surfaces' mesh (crates/blue-water-gpu/src/cdlod.rs): places the vertices of its grid patches and morphs
// each level of detail into the next. Shared by Tidewater, the lakes, lava and slime; ninja_host.wgsl has the same in
// WGSL. Before including it the surface defines
//   CDLOD_LEVELS     rows of the morph table
//   CDLOD_ROW(j)     row j: (start, 1 / span, vertex spacing, -)
//   CDLOD_DETAIL(w)  extra levels of detail wanted at w (float2); 0 for none

struct CdlodVertex { float2 worldXZ; float spacing; float morphK; float lod; float size;};

// Morph parameters of LOD `lod`: (start, 1 / span, vertex spacing, -). Extra
// levels (lod < 0): range r0 / 2^-lod, morph over its outer 17%.
float4 cdlodLevel( int lod ) {
	var m = CDLOD_ROW( max( 0, lod ) );
	if ( lod < 0 ) {
		let r = ( m.x + 1. / m.y ) * exp2( float( lod ) );
		m = float4( .83 * r, 1. / ( .17 * r ), m.z * exp2( float( lod ) ), 0. );
	}
	return m;
}

// LOD distance of a vertex at `w` with `n` extra levels.
float cdlodDistance( float2 w, float3 viewPos, float y0, float n ) {
	return length( viewPos - float3( w.x, y0, w.y ) ) * exp2( -n );
}

// Place a point on LOD `lod`'s vertex lattice and morph it toward the next coarser
// lattice, continuing level by level while a level is fully collapsed. The distance
// is divided by 2^n (n = CDLOD_DETAIL); an extra level j < 0 also collapses
// while n < -j, at any distance, so its nodes fold onto the regular mesh until
// the detail is wanted there. Every node covering a point computes the same position: the
// cell size (cdlod.rs grid_for) need not be a power of two, so positions are always
// a whole cell number times the spacing, never a sum of steps.
CdlodVertex cdlodPlace( float2 origin, float2 offset, int lod, float3 viewPos, float y0 ) {
	var m = cdlodLevel( lod );
	let h = m.z;
	var w = floor( round( origin / h * 64. ) / 64. + offset / h + 1. / 256. ) * h;
	let n = CDLOD_DETAIL( w );
	var dist = cdlodDistance( w, viewPos, y0, n );
	var spacing = h;
	var morphK = 0.;
	for ( int j = lod; j < CDLOD_LEVELS; j++ ) {
		if ( j != lod ) { m = cdlodLevel( j ); }
		var k = clamp( ( dist - m.x ) * m.y, 0.0, 1.0 );
		if ( j < 0 ) { k = max( k, saturate( float( -j ) - n ) ); }
		if ( j == lod ) { morphK = k; }
		spacing = m.z * ( k + 1.0 );
		if ( k <= 0. ) { break; }
		let cell = round( w / m.z );
		w = ( cell - frac( cell * 0.5 ) * 2.0 * k ) * m.z;
		// A partly collapsed level leaves every coarser level uncollapsed.
		if ( k < 1. ) { break; }
		// Now a vertex of the next level: morph on from its place, as a node of that
		// level does, or the seam between the two opens.
		dist = cdlodDistance( w, viewPos, y0, n );
	}
	CdlodVertex o = {};
	o.worldXZ = w;
	o.spacing = spacing;
	o.morphK = morphK;
	o.lod = float( lod );
	return o;
}

// node.w = lod + 8 + 32 * edges (cdlod.rs node_array). Quarter nodes of a partially
// subdivided parent carry the parent's LOD, so their extra vertices first snap onto
// that lattice. A vertex on an edge whose neighbour is coarser (edges, 4 bits each:
// -x, +x, -z, +z) is placed as that neighbour's vertex, closing the T-junctions the
// extra levels' bias leaves.
CdlodVertex cdlodMorph( float4 node, float2 grid, float3 viewPos, float y0 ) {
	let packed = int( node.w );
	let lod = ( packed & 31 ) - 8;
	let edges = packed >> 5;
	int coarser = 0;
	if ( grid.x <= 0. ) { coarser = max( coarser, edges & 15 ); }
	if ( grid.x >= 1. ) { coarser = max( coarser, ( edges >> 4 ) & 15 ); }
	if ( grid.y <= 0. ) { coarser = max( coarser, ( edges >> 8 ) & 15 ); }
	if ( grid.y >= 1. ) { coarser = max( coarser, ( edges >> 12 ) & 15 ); }
	var o = cdlodPlace( node.xy, grid * node.z, lod + coarser, viewPos, y0 );
	o.size = node.z;
	return o;
}

// A node that is one plain rectangle (cdlod.rs rect_node): w is its depth, negative.
bool cdlodIsRect( float4 node ) { return node.w < 0.; }
float2 cdlodRect( float4 node, float2 grid ) { return node.xy + grid * float2( node.z, -node.w ); }
