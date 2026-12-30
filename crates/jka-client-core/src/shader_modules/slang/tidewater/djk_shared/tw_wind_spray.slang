#ifndef TW_WIND_SPRAY
#define TW_WIND_SPRAY
// r_tidewaterSpray, DinurdoJK's own: drops torn off folding crests and the mist they leave, blown with the wind.
// The drops are drawn as ShoreBreak's (WindSpray__Drops); the mist is a layer on the water's mesh, marched as the
// ground fog's (WindSpray__Mist). Metres, Y up.
struct SprayBurst {
	float3 pos; float start;
	int2 cell; float strength; uint seed; // strength 0: none in the air
};
struct SprayParams {
	float4 bounds;                                          // the pool's footprint, xz min / max
	float2 windDir; float wind; float emit;                 // m/s, share of the crests that throw spray
	float2 mistOffset; int2 mistBase;                       // the mist's grid drifts with the wind: at = cell * MIST_CELL + mistOffset
	int2 mistMoved; float mistDt; float lift;               // cells the window moved, seconds, size of the throw
	float cell; uint side; float bounded; float roomLight;
	float extent; float waves; float mist; float pad;       // the bursts' square, wave height, mist density
};
static const uint MIST_CELLS = 384u;
static const float MIST_CELL = 0.75;
static const float MIST_SIZE = 288.0;
static const float MIST_THICK = 2.4;

static const uint DROPS = 192u;       // of a burst
static const float BURST_EMIT = 0.6; // seconds it throws them
static const float DROP_LIFE = 1.7;  // the longest

// A crest squeezed to this share of its area throws spray.
static const float FOLDING = 0.65;
#endif
