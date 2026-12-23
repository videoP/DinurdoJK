#ifndef TW_SHARED_D976FCCC786E
#define TW_SHARED_D976FCCC786E
// ---- waterQuery

float4 waterQueryResult( uint slot ) { return waterQueryResults[ slot ]; }
float waterQueryHeightAt( uint slot ) { return waterQueryResults[ slot ].x; }
float4 waterQueryCameraState(  ) { return waterQueryResults[ 0 ]; }
#endif
