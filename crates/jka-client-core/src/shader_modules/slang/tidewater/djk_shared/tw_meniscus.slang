// The waterline on the lens (Underwater.js composite): a rounded water edge that bends the picture like a
// cylindrical lens, with a dark contact line and a bright rim. Shared by the Tidewater ocean, the lakes and stock
// water (ocean/water_medium.slang) and the rivers (river_underwater.slang).
// line_px: pixels to the waterline, band: half its width in pixels.
static const float TW_MENISCUS_BAND = 9.0; // Underwater.js `band`

// How far (pixels) the picture is read away from the line.
float twMeniscusBend(float line_px, float band) {
	let t = clamp( line_px / band, 0.0, 1.0 );
	return t * sqrt( max( 1.0 - t * t, 0.0 ) ) * band * 0.8;
}
// sky: radiance from above, sun: its illuminance.
float3 twMeniscusLine(float3 color, float line_px, float band, float3 sky, float3 sun) {
	let contact = smoothstep( 2.0, 0.0, line_px );
	let rim = smoothstep( band, band * 0.4, line_px ) * smoothstep( 0.5, 2.5, line_px );
	return color * ( 1.0 - contact * 0.55 ) + rim * 0.15 * ( sky * 2.5 + sun * 0.02 );
}
