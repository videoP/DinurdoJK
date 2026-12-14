// Three.js r187 - Node System

// directives


// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms
@binding( 1 ) @group( 0 ) var nodeUniform12 : texture_2d<f32>;
@binding( 2 ) @group( 0 ) var nodeUniform14_sampler : sampler;
@binding( 3 ) @group( 0 ) var nodeUniform14 : texture_2d<f32>;
@binding( 4 ) @group( 0 ) var nodeUniform17_sampler : sampler;
@binding( 5 ) @group( 0 ) var nodeUniform17 : texture_3d<f32>;
@binding( 7 ) @group( 0 ) var nodeUniform41_sampler : sampler;
@binding( 8 ) @group( 0 ) var nodeUniform41 : texture_2d<f32>;
@binding( 9 ) @group( 0 ) var nodeUniform44_sampler : sampler;
@binding( 10 ) @group( 0 ) var nodeUniform44 : texture_2d<f32>;
@binding( 11 ) @group( 0 ) var nodeUniform45_sampler : sampler;
@binding( 12 ) @group( 0 ) var nodeUniform45 : texture_2d<f32>;
@binding( 13 ) @group( 0 ) var nodeUniform61_sampler : sampler;
@binding( 14 ) @group( 0 ) var nodeUniform61 : texture_2d<f32>;
@binding( 15 ) @group( 0 ) var nodeUniform66_sampler : sampler;
@binding( 16 ) @group( 0 ) var nodeUniform66 : texture_2d<f32>;
@binding( 17 ) @group( 0 ) var nodeUniform73_sampler : sampler;
@binding( 18 ) @group( 0 ) var nodeUniform73 : texture_2d<f32>;
@binding( 19 ) @group( 0 ) var nodeUniform74_sampler : sampler;
@binding( 20 ) @group( 0 ) var nodeUniform74 : texture_2d<f32>;
@binding( 21 ) @group( 0 ) var nodeUniform77_sampler : sampler;
@binding( 22 ) @group( 0 ) var nodeUniform77 : texture_2d<f32>;
@binding( 23 ) @group( 0 ) var nodeUniform85_sampler : sampler;
@binding( 24 ) @group( 0 ) var nodeUniform85 : texture_2d<f32>;
@binding( 25 ) @group( 0 ) var nodeUniform89 : texture_storage_2d<rgba16float, write>;

struct cloudColumnTopReadStruct {
	value : array< vec4<f32> >
};
@binding( 6 ) @group( 0 )
var<storage, read> cloudColumnTopRead : cloudColumnTopReadStruct;

struct objectStruct {
	nodeUniform0 : vec2<f32>,
	nodeUniform1 : f32,
	nodeUniform2 : f32,
	nodeUniform3 : f32,
	nodeUniform4 : f32,
	nodeUniform5 : f32,
	nodeUniform6 : vec3<f32>,
	nodeUniform7 : f32,
	nodeUniform8 : f32,
	nodeUniform9 : f32,
	nodeUniform10 : vec2<f32>,
	nodeUniform11 : vec2<f32>,
	nodeUniform13 : mat3x3<f32>,
	nodeUniform15 : vec2<f32>,
	nodeUniform16 : f32,
	nodeUniform18 : vec4<f32>,
	nodeUniform19 : vec2<f32>,
	nodeUniform20 : vec4<f32>,
	nodeUniform21 : vec2<f32>,
	nodeUniform22 : vec4<f32>,
	nodeUniform23 : vec2<f32>,
	nodeUniform24 : vec4<f32>,
	nodeUniform25 : vec2<f32>,
	nodeUniform26 : vec4<f32>,
	nodeUniform27 : vec2<f32>,
	nodeUniform28 : vec4<f32>,
	nodeUniform29 : vec2<f32>,
	nodeUniform30 : f32,
	nodeUniform31 : f32,
	nodeUniform32 : vec3<f32>,
	nodeUniform33 : f32,
	nodeUniform35 : vec3<f32>,
	nodeUniform36 : f32,
	nodeUniform37 : f32,
	nodeUniform38 : f32,
	nodeUniform39 : f32,
	nodeUniform40 : f32,
	nodeUniform42 : f32,
	nodeUniform43 : f32,
	nodeUniform46 : vec3<f32>,
	nodeUniform47 : vec3<f32>,
	nodeUniform48 : f32,
	nodeUniform49 : f32,
	nodeUniform50 : f32,
	nodeUniform51 : f32,
	nodeUniform52 : vec3<f32>,
	nodeUniform53 : f32,
	nodeUniform54 : f32,
	nodeUniform55 : vec3<f32>,
	nodeUniform56 : f32,
	nodeUniform57 : f32,
	nodeUniform58 : f32,
	nodeUniform59 : vec2<f32>,
	nodeUniform60 : vec2<f32>,
	nodeUniform62 : vec2<f32>,
	nodeUniform63 : f32,
	nodeUniform64 : f32,
	nodeUniform65 : f32,
	nodeUniform67 : vec2<f32>,
	nodeUniform68 : f32,
	nodeUniform69 : f32,
	nodeUniform70 : f32,
	nodeUniform71 : f32,
	nodeUniform72 : f32,
	nodeUniform75 : f32,
	nodeUniform76 : f32,
	nodeUniform78 : vec3<f32>,
	nodeUniform79 : f32,
	nodeUniform80 : f32,
	nodeUniform81 : f32,
	nodeUniform82 : vec3<f32>,
	nodeUniform83 : f32,
	nodeUniform84 : f32,
	nodeUniform86 : f32,
	nodeUniform87 : f32,
	nodeUniform88 : vec3<f32>,
	nodeUniform90 : f32,
	nodeUniform91 : f32,
	nodeUniform92 : u32,
	engineHorizonCloud : f32
};
@binding( 0 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec3<f32>;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : vec3<f32>;
var<private> nodeVar4 : vec3<f32>;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : f32;
var<private> nodeVar9 : f32;
var<private> nodeVar10 : f32;
var<private> nodeVar11 : f32;
var<private> nodeVar12 : f32;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : f32;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : vec3<f32>;
var<private> nodeVar17 : f32;
var<private> nodeVar18 : f32;
var<private> nodeVar19 : f32;
var<private> nodeVar20 : f32;
var<private> nodeVar21 : f32;
var<private> nodeVar22 : f32;
var<private> nodeVar23 : f32;
var<private> nodeVar24 : f32;
var<private> nodeVar25 : i32;
var<private> nodeVar26 : i32;
var<private> nodeVar27 : f32;
var<private> nodeVar28 : f32;
var<private> nodeVar29 : f32;
var<private> nodeVar30 : f32;
var<private> nodeVar31 : f32;
var<private> nodeVar32 : f32;
var<private> nodeVar33 : f32;
var<private> nodeVar34 : i32;
var<private> nodeVar35 : f32;
var<private> nodeVar36 : f32;
var<private> nodeVar37 : vec2<f32>;
var<private> nodeVar38 : vec4<f32>;
var<private> nodeVar39 : vec2<f32>;
var<private> nodeVar40 : f32;
var<private> nodeVar41 : f32;
var<private> nodeVar42 : f32;
var<private> nodeVar43 : f32;
var<private> nodeVar44 : vec3<f32>;
var<private> nodeVar45 : f32;
var<private> nodeVar46 : vec2<f32>;
var<private> nodeVar47 : f32;
var<private> nodeVar48 : f32;
var<private> nodeVar49 : f32;
var<private> nodeVar50 : f32;
var<private> nodeVar51 : f32;
var<private> nodeVar52 : f32;
var<private> nodeVar53 : vec3<f32>;
var<private> nodeVar54 : vec4<f32>;
var<private> nodeVar55 : vec2<f32>;
var<private> nodeVar56 : f32;
var<private> nodeVar57 : vec4<f32>;
var<private> nodeVar58 : f32;
var<private> nodeVar59 : f32;
var<private> nodeVar60 : vec4<f32>;
var<private> nodeVar61 : f32;
var<private> nodeVar62 : f32;
var<private> nodeVar63 : f32;
var<private> nodeVar64 : f32;
var<private> nodeVar65 : f32;
var<private> nodeVar66 : f32;
var<private> nodeVar67 : f32;
var<private> nodeVar68 : bool;
var<private> nodeVar69 : i32;
var<private> nodeVar70 : f32;
var<private> nodeVar71 : f32;
var<private> nodeVar72 : f32;
var<private> nodeVar73 : f32;
var<private> nodeVar74 : f32;
var<private> nodeVar75 : f32;
var<private> nodeVar76 : f32;
var<private> nodeVar77 : vec3<f32>;
var<private> nodeVar78 : vec4<f32>;
var<private> nodeVar79 : vec2<f32>;
var<private> nodeVar80 : f32;
var<private> nodeVar81 : vec4<f32>;
var<private> nodeVar82 : f32;
var<private> nodeVar83 : f32;
var<private> nodeVar84 : f32;
var<private> nodeVar85 : vec4<f32>;
var<private> nodeVar86 : f32;
var<private> nodeVar87 : f32;
var<private> nodeVar88 : f32;
var<private> nodeVar89 : f32;
var<private> nodeVar90 : f32;
var<private> nodeVar91 : f32;
var<private> nodeVar92 : f32;
var<private> nodeVar93 : vec3<f32>;
var<private> nodeVar94 : vec4<f32>;
var<private> nodeVar95 : vec2<f32>;
var<private> nodeVar96 : f32;
var<private> nodeVar97 : vec4<f32>;
var<private> nodeVar98 : f32;
var<private> nodeVar99 : f32;
var<private> nodeVar100 : f32;
var<private> nodeVar101 : vec4<f32>;
var<private> nodeVar102 : f32;
var<private> nodeVar103 : f32;
var<private> nodeVar104 : f32;
var<private> nodeVar105 : f32;
var<private> nodeVar106 : f32;
var<private> nodeVar107 : f32;
var<private> nodeVar108 : f32;
var<private> nodeVar109 : vec3<f32>;
var<private> nodeVar110 : vec4<f32>;
var<private> nodeVar111 : vec2<f32>;
var<private> nodeVar112 : f32;
var<private> nodeVar113 : vec4<f32>;
var<private> nodeVar114 : f32;
var<private> nodeVar115 : f32;
var<private> nodeVar116 : f32;
var<private> nodeVar117 : vec4<f32>;
var<private> nodeVar118 : f32;
var<private> nodeVar119 : f32;
var<private> nodeVar120 : f32;
var<private> nodeVar121 : f32;
var<private> nodeVar122 : f32;
var<private> nodeVar123 : f32;
var<private> nodeVar124 : f32;
var<private> nodeVar125 : vec3<f32>;
var<private> nodeVar126 : vec4<f32>;
var<private> nodeVar127 : vec2<f32>;
var<private> nodeVar128 : f32;
var<private> nodeVar129 : vec4<f32>;
var<private> nodeVar130 : f32;
var<private> nodeVar131 : f32;
var<private> nodeVar132 : f32;
var<private> nodeVar133 : vec4<f32>;
var<private> nodeVar134 : f32;
var<private> nodeVar135 : f32;
var<private> nodeVar136 : f32;
var<private> nodeVar137 : f32;
var<private> nodeVar138 : f32;
var<private> nodeVar139 : f32;
var<private> nodeVar140 : f32;
var<private> nodeVar141 : vec3<f32>;
var<private> nodeVar142 : vec4<f32>;
var<private> nodeVar143 : vec2<f32>;
var<private> nodeVar144 : f32;
var<private> nodeVar145 : vec4<f32>;
var<private> nodeVar146 : f32;
var<private> nodeVar147 : f32;
var<private> nodeVar148 : f32;
var<private> nodeVar149 : vec4<f32>;
var<private> nodeVar150 : f32;
var<private> nodeVar151 : f32;
var<private> nodeVar152 : f32;
var<private> nodeVar153 : f32;
var<private> nodeVar154 : f32;
var<private> nodeVar155 : f32;
var<private> nodeVar156 : f32;
var<private> nodeVar157 : vec3<f32>;
var<private> nodeVar158 : vec4<f32>;
var<private> nodeVar159 : vec2<f32>;
var<private> nodeVar160 : f32;
var<private> nodeVar161 : vec4<f32>;
var<private> nodeVar162 : f32;
var<private> nodeVar163 : f32;
var<private> nodeVar164 : f32;
var<private> nodeVar165 : vec4<f32>;
var<private> nodeVar166 : f32;
var<private> nodeVar167 : f32;
var<private> nodeVar168 : f32;
var<private> nodeVar169 : f32;
var<private> nodeVar170 : f32;
var<private> nodeVar171 : f32;
var<private> nodeVar172 : f32;
var<private> nodeVar173 : f32;
var<private> nodeVar174 : vec3<f32>;
var<private> nodeVar175 : vec4<f32>;
var<private> nodeVar176 : vec2<f32>;
var<private> nodeVar177 : f32;
var<private> nodeVar178 : vec4<f32>;
var<private> nodeVar179 : f32;
var<private> nodeVar180 : f32;
var<private> nodeVar181 : f32;
var<private> nodeVar182 : f32;
var<private> nodeVar183 : f32;
var<private> nodeVar184 : f32;
var<private> nodeVar185 : vec3<f32>;
var<private> nodeVar186 : vec4<f32>;
var<private> nodeVar187 : vec2<f32>;
var<private> nodeVar188 : f32;
var<private> nodeVar189 : vec4<f32>;
var<private> nodeVar190 : i32;
var<private> nodeVar191 : f32;
var<private> nodeVar192 : f32;
var<private> nodeVar193 : f32;
var<private> nodeVar194 : f32;
var<private> nodeVar195 : f32;
var<private> nodeVar196 : f32;
var<private> nodeVar197 : f32;
var<private> nodeVar198 : f32;
var<private> nodeVar199 : f32;
var<private> nodeVar200 : vec3<f32>;
var<private> nodeVar201 : vec3<f32>;
var<private> nodeVar202 : f32;
var<private> nodeVar203 : f32;
var<private> nodeVar204 : f32;
var<private> nodeVar205 : vec3<f32>;
var<private> nodeVar206 : bool;
var<private> nodeVar207 : f32;
var<private> nodeVar208 : vec4<f32>;
var<private> nodeVar209 : f32;
var<private> nodeVar210 : vec3<f32>;
var<private> nodeVar211 : vec3<f32>;
var<private> nodeVar212 : vec3<f32>;
var<private> nodeVar213 : f32;
var<private> nodeVar214 : f32;
var<private> nodeVar215 : vec4<f32>;
var<private> nodeVar216 : vec4<f32>;
var<private> nodeVar217 : vec4<f32>;
var<private> nodeVar218 : vec2<f32>;
var<private> nodeVar219 : vec2<f32>;
var<private> nodeVar220 : vec2<f32>;
var<private> nodeVar221 : f32;
var<private> nodeVar222 : vec3<f32>;
var<private> nodeVar223 : vec3<f32>;
var<private> nodeVar224 : f32;
var<private> nodeVar225 : f32;
var<private> nodeVar226 : vec4<f32>;
var<private> nodeVar227 : vec4<f32>;
var<private> nodeVar228 : vec4<f32>;
var<private> nodeVar229 : vec2<f32>;
var<private> nodeVar230 : vec2<f32>;
var<private> nodeVar231 : vec2<f32>;
var<private> nodeVar232 : f32;
var<private> nodeVar233 : vec3<f32>;
var<private> nodeVar234 : vec3<f32>;
var<private> nodeVar235 : f32;
var<private> nodeVar236 : f32;
var<private> nodeVar237 : f32;
var<private> nodeVar238 : f32;
var<private> nodeVar239 : vec3<f32>;
var<private> nodeVar240 : vec3<f32>;
var<private> nodeVar241 : vec3<f32>;
var<private> nodeVar242 : f32;
var<private> nodeVar243 : f32;
var<private> nodeVar244 : vec4<f32>;
var<private> nodeVar245 : vec4<f32>;
var<private> nodeVar246 : vec4<f32>;
var<private> nodeVar247 : vec2<f32>;
var<private> nodeVar248 : vec2<f32>;
var<private> nodeVar249 : vec2<f32>;
var<private> nodeVar250 : f32;
var<private> nodeVar251 : vec3<f32>;
var<private> nodeVar252 : vec3<f32>;
var<private> nodeVar253 : f32;
var<private> nodeVar254 : f32;
var<private> nodeVar255 : vec4<f32>;
var<private> nodeVar256 : vec4<f32>;
var<private> nodeVar257 : vec4<f32>;
var<private> nodeVar258 : vec2<f32>;
var<private> nodeVar259 : vec2<f32>;
var<private> nodeVar260 : vec2<f32>;
var<private> nodeVar261 : f32;
var<private> nodeVar262 : vec3<f32>;
var<private> nodeVar263 : vec3<f32>;
var<private> nodeVar264 : vec3<f32>;
var<private> nodeVar265 : f32;
var<private> nodeVar266 : f32;
var<private> nodeVar267 : vec4<f32>;
var<private> nodeVar268 : vec4<f32>;
var<private> nodeVar269 : vec4<f32>;
var<private> nodeVar270 : vec2<f32>;
var<private> nodeVar271 : vec2<f32>;
var<private> nodeVar272 : vec2<f32>;
var<private> nodeVar273 : f32;
var<private> nodeVar274 : vec3<f32>;
var<private> nodeVar275 : vec3<f32>;
var<private> nodeVar276 : f32;
var<private> nodeVar277 : f32;
var<private> nodeVar278 : vec4<f32>;
var<private> nodeVar279 : vec4<f32>;
var<private> nodeVar280 : vec4<f32>;
var<private> nodeVar281 : vec2<f32>;
var<private> nodeVar282 : vec2<f32>;
var<private> nodeVar283 : vec2<f32>;
var<private> nodeVar284 : f32;
var<private> nodeVar285 : vec3<f32>;
var<private> nodeVar286 : f32;
var<private> nodeVar287 : f32;
var<private> nodeVar288 : vec2<f32>;
var<private> nodeVar289 : f32;
var<private> nodeVar290 : f32;
var<private> nodeVar291 : f32;
var<private> nodeVar292 : f32;
var<private> nodeVar293 : f32;
var<private> nodeVar294 : f32;
var<private> nodeVar295 : f32;
var<private> nodeVar296 : vec2<f32>;
var<private> nodeVar297 : vec2<f32>;
var<private> nodeVar298 : vec4<f32>;
var<private> nodeVar299 : f32;
var<private> nodeVar300 : f32;
var<private> nodeVar301 : f32;
var<private> nodeVar302 : vec2<f32>;
var<private> nodeVar303 : f32;
var<private> nodeVar304 : vec4<f32>;
var<private> nodeVar305 : vec4<f32>;
var<private> nodeVar306 : f32;
var<private> nodeVar307 : f32;
var<private> nodeVar308 : vec4<f32>;
var<private> nodeVar309 : f32;
var<private> nodeVar310 : f32;
var<private> nodeVar311 : vec4<f32>;
var<private> nodeVar312 : f32;
var<private> nodeVar313 : f32;
var<private> nodeVar314 : vec4<f32>;
var<private> nodeVar315 : f32;
var<private> nodeVar316 : f32;
var<private> nodeVar317 : f32;
var<private> nodeVar318 : vec4<f32>;
var<private> nodeVar319 : f32;
var<private> nodeVar320 : vec2<f32>;
var<private> nodeVar321 : f32;
var<private> nodeVar322 : vec2<f32>;
var<private> nodeVar323 : vec2<f32>;
var<private> nodeVar324 : vec2<f32>;
var<private> nodeVar325 : vec2<f32>;
var<private> nodeVar326 : vec2<f32>;
var<private> nodeVar327 : vec2<f32>;
var<private> nodeVar328 : vec2<f32>;
var<private> nodeVar329 : vec2<f32>;
var<private> nodeVar330 : f32;
var<private> nodeVar331 : vec2<f32>;
var<private> nodeVar332 : vec2<f32>;
var<private> nodeVar333 : vec2<f32>;
var<private> nodeVar334 : vec3<f32>;
var<private> nodeVar335 : vec2<f32>;
var<private> nodeVar336 : vec2<f32>;
var<private> nodeVar337 : vec2<f32>;
var<private> nodeVar338 : vec2<f32>;
var<private> nodeVar339 : vec2<f32>;
var<private> nodeVar340 : f32;
var<private> nodeVar341 : vec2<f32>;
var<private> nodeVar342 : vec2<f32>;
var<private> nodeVar343 : vec2<f32>;
var<private> nodeVar344 : vec3<f32>;
var<private> nodeVar345 : vec4<f32>;
var<private> nodeVar346 : f32;
var<private> nodeVar347 : f32;
var<private> nodeVar348 : f32;
var<private> nodeVar349 : vec3<f32>;
var<private> nodeVar350 : vec3<f32>;
var<private> nodeVar351 : vec3<f32>;
var<private> nodeVar352 : f32;
var<private> nodeVar353 : f32;
var<private> nodeVar354 : f32;
var<private> nodeVar355 : f32;
var<private> nodeVar356 : f32;
var<private> nodeVar357 : f32;
var<private> nodeVar358 : vec4<f32>;
var<private> nodeVar359 : vec4<f32>;
var<private> nodeVar360 : f32;
var<private> nodeVar361 : vec4<f32>;
var<private> nodeVar362 : vec4<f32>;
var<private> nodeVar363 : vec4<f32>;
var<private> nodeVar364 : vec4<f32>;
var<private> nodeVar365 : f32;
var<private> nodeVar366 : vec4<f32>;
var<private> nodeVar367 : vec4<f32>;
var<private> nodeVar368 : vec4<f32>;
var<private> nodeVar369 : vec4<f32>;
var<private> nodeVar370 : f32;
var<private> nodeVar371 : vec4<f32>;
var<private> nodeVar372 : vec4<f32>;
var<private> nodeVar373 : vec4<f32>;
var<private> nodeVar374 : vec4<f32>;
var<private> nodeVar375 : f32;
var<private> nodeVar376 : vec4<f32>;
var<private> nodeVar377 : vec4<f32>;
var<private> nodeVar378 : vec4<f32>;
var<private> nodeVar379 : vec4<f32>;
var<private> nodeVar380 : vec4<f32>;
var<private> nodeVar381 : vec3<f32>;
var<private> nodeVar382 : vec3<f32>;
var<private> nodeVar383 : vec3<f32>;
var<private> nodeVar384 : f32;
var<private> nodeVar385 : f32;
var<private> nodeVar386 : f32;
var<private> nodeVar387 : f32;
var<private> nodeVar388 : f32;
var<private> nodeVar389 : f32;
var<private> nodeVar390 : vec4<f32>;
var<private> nodeVar391 : vec4<f32>;
var<private> nodeVar392 : f32;
var<private> nodeVar393 : vec2<f32>;
var<private> nodeVar394 : vec2<f32>;
var<private> nodeVar395 : vec2<f32>;
var<private> nodeVar396 : vec2<f32>;
var<private> nodeVar397 : f32;
var<private> nodeVar398 : vec2<f32>;
var<private> nodeVar399 : vec2<f32>;
var<private> nodeVar400 : vec2<f32>;
var<private> nodeVar401 : vec2<f32>;
var<private> nodeVar402 : f32;
var<private> nodeVar403 : vec2<f32>;
var<private> nodeVar404 : vec2<f32>;
var<private> nodeVar405 : vec2<f32>;
var<private> nodeVar406 : vec2<f32>;
var<private> nodeVar407 : f32;
var<private> nodeVar408 : vec2<f32>;
var<private> nodeVar409 : vec2<f32>;
var<private> nodeVar410 : vec2<f32>;
var<private> nodeVar411 : vec2<f32>;
var<private> nodeVar412 : vec4<f32>;
var<private> nodeVar413 : vec3<f32>;
var<private> nodeVar414 : vec3<f32>;
var<private> nodeVar415 : vec3<f32>;
var<private> nodeVar416 : f32;
var<private> nodeVar417 : f32;
var<private> nodeVar418 : f32;
var<private> nodeVar419 : f32;
var<private> nodeVar420 : f32;
var<private> nodeVar421 : f32;
var<private> nodeVar422 : vec4<f32>;
var<private> nodeVar423 : vec4<f32>;
var<private> nodeVar424 : f32;
var<private> nodeVar425 : vec4<f32>;
var<private> nodeVar426 : vec4<f32>;
var<private> nodeVar427 : vec4<f32>;
var<private> nodeVar428 : vec4<f32>;
var<private> nodeVar429 : f32;
var<private> nodeVar430 : vec4<f32>;
var<private> nodeVar431 : vec4<f32>;
var<private> nodeVar432 : vec4<f32>;
var<private> nodeVar433 : vec4<f32>;
var<private> nodeVar434 : f32;
var<private> nodeVar435 : vec4<f32>;
var<private> nodeVar436 : vec4<f32>;
var<private> nodeVar437 : vec4<f32>;
var<private> nodeVar438 : vec4<f32>;
var<private> nodeVar439 : f32;
var<private> nodeVar440 : vec4<f32>;
var<private> nodeVar441 : vec4<f32>;
var<private> nodeVar442 : vec4<f32>;
var<private> nodeVar443 : vec4<f32>;
var<private> nodeVar444 : vec4<f32>;
var<private> nodeVar445 : vec3<f32>;
var<private> nodeVar446 : vec3<f32>;
var<private> nodeVar447 : vec3<f32>;
var<private> nodeVar448 : f32;
var<private> nodeVar449 : f32;
var<private> nodeVar450 : f32;
var<private> nodeVar451 : f32;
var<private> nodeVar452 : f32;
var<private> nodeVar453 : f32;
var<private> nodeVar454 : vec4<f32>;
var<private> nodeVar455 : vec4<f32>;
var<private> nodeVar456 : f32;
var<private> nodeVar457 : vec2<f32>;
var<private> nodeVar458 : vec2<f32>;
var<private> nodeVar459 : vec2<f32>;
var<private> nodeVar460 : vec2<f32>;
var<private> nodeVar461 : f32;
var<private> nodeVar462 : vec2<f32>;
var<private> nodeVar463 : vec2<f32>;
var<private> nodeVar464 : vec2<f32>;
var<private> nodeVar465 : vec2<f32>;
var<private> nodeVar466 : f32;
var<private> nodeVar467 : vec2<f32>;
var<private> nodeVar468 : vec2<f32>;
var<private> nodeVar469 : vec2<f32>;
var<private> nodeVar470 : vec2<f32>;
var<private> nodeVar471 : f32;
var<private> nodeVar472 : vec2<f32>;
var<private> nodeVar473 : vec2<f32>;
var<private> nodeVar474 : vec2<f32>;
var<private> nodeVar475 : vec2<f32>;
var<private> nodeVar476 : vec4<f32>;
var<private> nodeVar477 : f32;
var<private> nodeVar478 : f32;
var<private> nodeVar479 : f32;
var<private> nodeVar480 : f32;
var<private> nodeVar481 : f32;
var<private> nodeVar482 : f32;
var<private> nodeVar483 : f32;
var<private> nodeVar484 : vec3<f32>;
var<private> nodeVar485 : vec3<f32>;
var<private> nodeVar486 : vec4<f32>;
var<private> nodeVar487 : f32;
var<private> nodeVar488 : f32;

// codes
fn cloudDomeToDirection ( q : vec2<f32> ) -> vec3<f32> {

	var nodeVar0 : f32;
	var nodeVar1 : f32;

	nodeVar0 = ( ( q.y * q.y ) * 1.5707963267948966 );
	nodeVar1 = ( ( q.x - 0.5 ) * 6.283185307179586 );

	return vec3<f32>( ( cos( nodeVar0 ) * cos( nodeVar1 ) ), sin( nodeVar0 ), ( cos( nodeVar0 ) * sin( nodeVar1 ) ) );

}


fn cloudLayerDistance ( h : f32, mu : f32, a : f32 ) -> f32 {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : f32;
	var nodeVar4 : f32;

	nodeVar0 = ( h + 6360000.0 );
	nodeVar1 = ( nodeVar0 * mu );
	nodeVar2 = ( ( a - h ) * ( ( h + a ) + 12720000.0 ) );
	nodeVar3 = sqrt( max( ( ( nodeVar1 * nodeVar1 ) + nodeVar2 ), 0.0 ) );

	if ( ( nodeVar1 > 0.0 ) ) {

		nodeVar4 = ( nodeVar2 / ( nodeVar3 + nodeVar1 ) );

	} else {

		nodeVar4 = ( nodeVar3 - nodeVar1 );

	}


	return nodeVar4;

}


fn atmoMuTexel ( mu : f32, r : f32, n : f32 ) -> vec3<f32> {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : f32;
	var nodeVar4 : f32;

	nodeVar0 = ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( r * r ) ) ), 0.0 ) ) );
	nodeVar1 = ( n * 0.5 );
	let nodeConst0 = ( mu > nodeVar0 );

	if ( nodeConst0 ) {

		nodeVar2 = ( ( nodeVar1 + 0.5 ) + ( sqrt( ( max( ( mu - nodeVar0 ), 0.0 ) / ( 1.0 - nodeVar0 ) ) ) * ( nodeVar1 - 1.0 ) ) );

	} else {

		nodeVar2 = ( ( nodeVar1 - 0.5 ) - ( sqrt( ( max( ( nodeVar0 - mu ), 0.0 ) / ( nodeVar0 + 1.0 ) ) ) * ( nodeVar1 - 1.0 ) ) );

	}


	if ( nodeConst0 ) {

		nodeVar3 = ( nodeVar1 + 0.5 );

	} else {

		nodeVar3 = 0.5;

	}


	if ( nodeConst0 ) {

		nodeVar4 = ( n - 0.5 );

	} else {

		nodeVar4 = ( nodeVar1 - 0.5 );

	}


	return vec3<f32>( nodeVar2, nodeVar3, nodeVar4 );

}


fn atmoBsplineTaps ( c : f32 ) -> vec3<f32> {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : f32;

	nodeVar0 = ( c - 0.5 );
	nodeVar1 = floor( nodeVar0 );
	nodeVar2 = ( nodeVar0 - nodeVar1 );
	let nodeConst0 = ( nodeVar2 * nodeVar2 );
	let nodeConst1 = ( nodeConst0 * nodeVar2 );
	let nodeConst2 = ( ( ( ( nodeConst1 * 3.0 ) - ( nodeConst0 * 6.0 ) ) + 4.0 ) / 6.0 );
	nodeVar3 = ( ( ( ( ( ( - nodeConst1 ) + ( nodeConst0 * 3.0 ) ) - ( nodeVar2 * 3.0 ) ) + 1.0 ) / 6.0 ) + nodeConst2 );

	return vec3<f32>( ( ( nodeVar1 - 0.5 ) + ( nodeConst2 / nodeVar3 ) ), ( ( nodeVar1 + 1.5 ) + ( ( nodeConst1 / 6.0 ) / max( ( 1.0 - nodeVar3 ), 0.000001 ) ) ), nodeVar3 );

}


fn atmoSkyRayleighPhase ( nu : f32, k : f32 ) -> f32 {

	


	return ( ( ( ( nu * nu ) + 1.0 ) * 0.029841551829730376 ) + ( ( ( k * nu ) + 1.0 ) * 0.039788735772973836 ) );

}


fn atmoCornetteShanks ( nu : f32, g : f32 ) -> f32 {

	var nodeVar0 : f32;

	nodeVar0 = ( g * g );

	return ( ( ( ( 1.0 - nodeVar0 ) * ( ( nu * nu ) + 1.0 ) ) * 0.1193662073189215 ) / ( ( nodeVar0 + 2.0 ) * pow( max( ( ( nodeVar0 + 1.0 ) - ( ( g * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) ) );

}


fn atmoSkyShadow ( dir : vec3<f32>, light : vec3<f32>, depth : f32, softness : f32 ) -> f32 {

	var nodeVar0 : vec3<f32>;

	nodeVar0 = ( vec3<f32>( 0.0, 1.0, 0.0 ) - ( light * vec3<f32>( light.y ) ) );

	return ( 1.0 - ( ( depth * max( ( - dot( dir, light ) ), 0.0 ) ) * exp( ( - ( max( dot( dir, ( nodeVar0 / vec3<f32>( max( length( nodeVar0 ), 0.000001 ) ) ) ), 0.0 ) / softness ) ) ) ) );

}


fn atmoMuSUnit ( muS : f32 ) -> f32 {

	


	return clamp( ( ( 1.0 - exp( ( ( muS * -3.0 ) - 0.9270509831248421 ) ) ) / 0.980298312423489 ), 0.0, 1.0 );

}


fn atmoBsplineWeights ( f : f32 ) -> vec4<f32> {

	

	let nodeConst0 = ( f * f );
	let nodeConst1 = ( nodeConst0 * f );

	return vec4<f32>( ( ( ( ( ( - nodeConst1 ) + ( nodeConst0 * 3.0 ) ) - ( f * 3.0 ) ) + 1.0 ) / 6.0 ), ( ( ( ( nodeConst1 * 3.0 ) - ( nodeConst0 * 6.0 ) ) + 4.0 ) / 6.0 ), ( ( ( ( ( nodeConst1 * -3.0 ) + ( nodeConst0 * 3.0 ) ) + ( f * 3.0 ) ) + 1.0 ) / 6.0 ), ( nodeConst1 / 6.0 ) );

}


fn atmoTransmittanceUV ( r : f32, mu : f32 ) -> vec2<f32> {

	var nodeVar0 : f32;

	nodeVar0 = sqrt( max( ( ( r * r ) - 40449600.0 ), 0.0 ) );
	let nodeConst0 = ( 6460.0 - r );

	return vec2<f32>( ( ( ( ( max( ( ( - ( r * mu ) ) + sqrt( max( ( ( ( r * r ) * ( ( mu * mu ) - 1.0 ) ) + 41731600.0 ), 0.0 ) ) ), 0.0 ) - nodeConst0 ) / max( ( ( nodeVar0 + 1132.2543883774529 ) - nodeConst0 ), 0.000001 ) ) * 0.99609375 ) + 0.001953125 ), ( ( ( nodeVar0 / 1132.2543883774529 ) * 0.984375 ) + 0.0078125 ) );

}


fn atmoShadowChord ( h : f32, mu : f32, muL : f32, dL : f32, T : f32 ) -> f32 {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : f32;
	var nodeVar4 : f32;
	var nodeVar5 : f32;
	var nodeVar6 : f32;
	var nodeVar7 : f32;
	var nodeVar8 : f32;
	var nodeVar9 : f32;
	var nodeVar10 : f32;
	var nodeVar11 : f32;
	var nodeVar12 : f32;

	nodeVar0 = ( h + 6360.0 );
	nodeVar1 = max( ( 1.0 - ( dL * dL ) ), 0.000001 );
	nodeVar2 = ( nodeVar0 * ( mu - ( muL * dL ) ) );
	nodeVar3 = ( nodeVar0 * muL );
	nodeVar4 = ( ( h * ( nodeVar0 + 6360.0 ) ) - ( nodeVar3 * nodeVar3 ) );
	nodeVar5 = ( ( nodeVar2 * nodeVar2 ) - ( nodeVar1 * nodeVar4 ) );
	nodeVar6 = sqrt( max( nodeVar5, 0.0 ) );
	nodeVar7 = max( ( ( ( - nodeVar2 ) - nodeVar6 ) / nodeVar1 ), 0.0 );
	nodeVar8 = min( ( ( ( - nodeVar2 ) + nodeVar6 ) / nodeVar1 ), T );
	nodeVar9 = step( 0.0, dL );
	nodeVar10 = ( ( - nodeVar3 ) / mix( min( dL, -0.000001 ), max( dL, 0.000001 ), nodeVar9 ) );
	nodeVar11 = ( min( nodeVar8, nodeVar10 ) - nodeVar7 );
	nodeVar12 = ( nodeVar8 - max( nodeVar7, nodeVar10 ) );

	return ( max( mix( nodeVar12, nodeVar11, nodeVar9 ), 0.0 ) * step( 0.0, nodeVar5 ) );

}


fn atmoLitShare ( h : f32, dir : vec3<f32>, light : vec3<f32> ) -> f32 {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : f32;
	var nodeVar4 : f32;
	var nodeVar5 : f32;
	var nodeVar6 : f32;
	var nodeVar7 : f32;
	var nodeVar8 : f32;
	var nodeVar9 : vec3<f32>;
	var nodeVar10 : vec3<f32>;
	var nodeVar11 : f32;

	nodeVar0 = ( h + 6360.0 );
	nodeVar1 = dir.y;
	nodeVar2 = ( nodeVar0 * nodeVar1 );
	nodeVar3 = ( ( - nodeVar2 ) + sqrt( max( ( ( nodeVar2 * nodeVar2 ) + ( ( 6460.0 - nodeVar0 ) * ( nodeVar0 + 6460.0 ) ) ), 0.0 ) ) );
	nodeVar4 = ( h * ( nodeVar0 + 6360.0 ) );
	nodeVar5 = ( ( nodeVar2 * nodeVar2 ) - nodeVar4 );
	nodeVar6 = ( nodeVar4 / max( ( ( - nodeVar2 ) + sqrt( max( nodeVar5, 0.0 ) ) ), 1e-9 ) );
	nodeVar7 = ( step( 0.0, nodeVar5 ) * step( nodeVar2, 0.0 ) );
	nodeVar8 = max( mix( nodeVar3, min( nodeVar3, nodeVar6 ), nodeVar7 ), 0.000001 );
	nodeVar9 = ( vec3<f32>( 0.0, 1.0, 0.0 ) - ( light * vec3<f32>( light.y ) ) );
	nodeVar10 = ( ( nodeVar9 / vec3<f32>( max( length( nodeVar9 ), 0.000001 ) ) ) * vec3<f32>( 0.004675 ) );
	nodeVar11 = 0.0;
	let nodeConst0 = normalize( ( light + ( nodeVar10 * vec3<f32>( -0.705 ) ) ) );
	nodeVar11 = ( nodeVar11 + ( atmoShadowChord( h, nodeVar1, nodeConst0.y, dot( dir, nodeConst0 ), nodeVar8 ) * 0.1955 ) );
	let nodeConst1 = normalize( ( light + ( nodeVar10 * vec3<f32>( -0.244 ) ) ) );
	nodeVar11 = ( nodeVar11 + ( atmoShadowChord( h, nodeVar1, nodeConst1.y, dot( dir, nodeConst1 ), nodeVar8 ) * 0.3045 ) );
	let nodeConst2 = normalize( ( light + ( nodeVar10 * vec3<f32>( 0.244 ) ) ) );
	nodeVar11 = ( nodeVar11 + ( atmoShadowChord( h, nodeVar1, nodeConst2.y, dot( dir, nodeConst2 ), nodeVar8 ) * 0.3045 ) );
	let nodeConst3 = normalize( ( light + ( nodeVar10 * vec3<f32>( 0.705 ) ) ) );
	nodeVar11 = ( nodeVar11 + ( atmoShadowChord( h, nodeVar1, nodeConst3.y, dot( dir, nodeConst3 ), nodeVar8 ) * 0.1955 ) );

	return clamp( ( 1.0 - ( nodeVar11 / nodeVar8 ) ), 0.0, 1.0 );

}




@compute @workgroup_size( 64, 1, 1 )
fn main( @builtin( global_invocation_id ) globalId : vec3<u32>,
	@builtin( workgroup_id ) workgroupId : vec3<u32>,
	@builtin( local_invocation_id ) localId : vec3<u32>,
	@builtin( num_workgroups ) numWorkgroups : vec3<u32> ) {

	// local vars
	

	// system
	instanceIndex = globalId.x
		+ globalId.y * ( 64 * numWorkgroups.x )
		+ globalId.z * ( 64 * numWorkgroups.x ) * ( 1 * numWorkgroups.y );

	// flow
	// code


	// flow -> Clouds.Panorama
	if ( instanceIndex >= object.nodeUniform92 ) { return; }

	let nodeConst0 = ( ( ( instanceIndex % 256u ) * 4u ) + u32( object.nodeUniform0.x ) );
	let nodeConst1 = ( ( ( instanceIndex / 256u ) * 8u ) + u32( object.nodeUniform0.y ) );
	nodeVar0 = cloudDomeToDirection( vec2<f32>( ( ( f32( nodeConst0 ) + 0.5 ) / 1024.0 ), ( ( f32( nodeConst1 ) + 0.5 ) / 256.0 ) ) );
	nodeVar1 = cloudLayerDistance( object.nodeUniform1, nodeVar0.y, object.nodeUniform2 );
	// The legacy normalized authoring value now controls distance, not opacity.
	let cloudLimit = min(200000.0, mix(250000.0, 45000.0, clamp(object.nodeUniform4, 0.0, 1.0)));
	let cloudShellExit = cloudLayerDistance(object.nodeUniform1, nodeVar0.y, object.nodeUniform2 + object.nodeUniform3);
	nodeVar2 = min(cloudShellExit, cloudLimit);


	nodeVar3 = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar4 = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar5 = 0.0;
	nodeVar6 = 0.0;
	nodeVar7 = 0.0;
	nodeVar8 = 0.0;
	nodeVar9 = 0.0;
	nodeVar10 = 1.0;
	nodeVar11 = 0.0;

	if ( ( object.nodeUniform5 < 0.32 ) ) {

		nodeVar12 = ( object.nodeUniform5 * 1.53125 );

	} else {


		if ( ( object.nodeUniform5 < 0.8 ) ) {

			nodeVar13 = ( ( ( object.nodeUniform5 - 0.32 ) * 0.3541666666666667 ) + 0.49 );

		} else {

			nodeVar13 = ( ( ( object.nodeUniform5 - 0.8 ) * 1.7 ) + 0.66 );

		}

		nodeVar12 = nodeVar13;

	}

	nodeVar14 = nodeVar12;

	if ( ( ( ( nodeVar0.y > -0.001 ) && ( nodeVar2 > nodeVar1 ) ) && ( nodeVar14 > 0.0 ) ) ) {

		nodeVar15 = dot( nodeVar0, object.nodeUniform6 );
		nodeVar16 = ( ( vec3<f32>( ( 0.3599999999999999 / ( pow( max( ( 1.6400000000000001 - ( nodeVar15 * 1.6 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ), ( 0.84 / ( pow( max( ( 1.1600000000000001 - ( nodeVar15 * 0.8 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ), ( 0.96 / ( pow( max( ( 1.04 - ( nodeVar15 * 0.4 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ) ) * vec3<f32>( 0.8 ) ) + ( vec3<f32>( ( 0.96 / ( pow( max( ( 1.04 - ( nodeVar15 * -0.4 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ), ( 0.99 / ( pow( max( ( 1.01 - ( nodeVar15 * -0.2 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ), ( 0.9975 / ( pow( max( ( 1.0025 - ( nodeVar15 * -0.1 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ) ) * vec3<f32>( 0.2 ) ) );
		nodeVar17 = ( ( 1.0 - smoothstep( 0.2, 0.95, nodeVar15 ) ) * 0.7 );
		nodeVar18 = clamp( ( object.nodeUniform7 + ( ( 0.0 - 0.5 ) * object.nodeUniform8 ) ), 0.0, 1.0 );
		nodeVar19 = clamp( ( object.nodeUniform7 + ( ( 1.0 - 0.5 ) * object.nodeUniform8 ) ), 0.0, 1.0 );
		nodeVar20 = max( mix( 0.2, 0.095, nodeVar18 ), mix( 0.2, 0.095, nodeVar19 ) );
		nodeVar21 = min( mix( 0.0, 0.54, nodeVar18 ), mix( 0.0, 0.54, nodeVar19 ) );
		nodeVar22 = ( object.nodeUniform9 * 0.021111111111111112 );
		nodeVar23 = smoothstep( 0.4, 0.8, object.nodeUniform5 );
		let nodeConst2 = fract( ( sin( dot( vec2<f32>( f32( nodeConst0 ), f32( nodeConst1 ) ), vec2<f32>( 12.9898, 78.233 ) ) ) * 43758.5453 ) );
		nodeVar24 = ( nodeVar1 + ( nodeConst2 * 25.0 ) );
		nodeVar25 = 1;
		nodeVar26 = 0;
		nodeVar27 = 0.0;
		nodeVar28 = -1.0;
		nodeVar29 = -1.0;
		nodeVar30 = -1.0;
		nodeVar31 = 1.0;
		nodeVar32 = -250000.0;
		nodeVar33 = -1.0;
		nodeVar34 = -1;
		nodeVar35 = 0.0;
		nodeVar36 = 0.0;

		for ( var i : i32 = 0; i < 128; i ++ ) {


			if ( ( ( nodeVar24 >= nodeVar2 ) || ( nodeVar10 < 0.003 ) ) ) {

				break;
				

			}


			if ( ( nodeVar25 == 1 ) ) {


				if ( ( ( nodeVar24 >= nodeVar30 ) || ( nodeVar24 < nodeVar29 ) ) ) {

					nodeVar37 = ( ( ( ( ( nodeVar0.xz * vec2<f32>( nodeVar24 ) ) + object.nodeUniform10 ) + object.nodeUniform11 ) / vec2<f32>( 28672.0 ) ) * vec2<f32>( 64.0 ) );
					nodeVar38 = textureLoad( nodeUniform12, vec2<i32>( ( object.nodeUniform13 * vec3<f32>( vec2<f32>( ( ( ( vec2<i32>( floor( nodeVar37 ) ) % vec2<i32>( i32( 64.0 ) ) ) + vec2<i32>( i32( 64.0 ) ) ) % vec2<i32>( i32( 64.0 ) ) ) ), 1.0 ) ).xy ), u32( 0u ) );
					nodeVar31 = nodeVar38.x;
					nodeVar39 = fract( nodeVar37 );
					nodeVar29 = nodeVar24;

					if ( ( nodeVar0.x >= 0.0 ) ) {

						nodeVar40 = ( 1.0 - nodeVar39.x );

					} else {

						nodeVar40 = nodeVar39.x;

					}


					if ( ( nodeVar0.z >= 0.0 ) ) {

						nodeVar41 = ( 1.0 - nodeVar39.y );

					} else {

						nodeVar41 = nodeVar39.y;

					}

					let nodeConst3 = ( vec2<f32>( nodeVar40, nodeVar41 ) / max( ( abs( nodeVar0.xz ) * vec2<f32>( 0.002232142857142857 ) ), vec2<f32>( 1e-7, 1e-7 ) ) );
					nodeVar30 = min( nodeVar2, ( nodeVar24 + max( min( nodeConst3.x, nodeConst3.y ), 0.05 ) ) );
					

				}

				let nodeConst4 = ( nodeVar14 + ( smoothstep( 20000.0, 65000.0, nodeVar30 ) * 0.12 ) );
				nodeVar42 = ( ( ( nodeVar31 + nodeConst4 ) - 1.0 ) + ( nodeConst4 * 0.9246 ) );
				let nodeConst5 = clamp( ( ( ( - nodeVar0.y ) * 6360000.0 ) / max( dot( nodeVar0.xz, nodeVar0.xz ), 0.000001 ) ), nodeVar24, nodeVar30 );

				if ( ( ( max( mix( ( ( smoothstep( 0.0, 0.15, nodeVar42 ) * ( ( smoothstep( 0.45, 0.95, nodeVar42 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeVar42, nodeVar18 ), mix( ( ( smoothstep( 0.0, 0.15, nodeVar42 ) * ( ( smoothstep( 0.45, 0.95, nodeVar42 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeVar42, nodeVar19 ) ) < ( ( ( ( ( object.nodeUniform1 + ( nodeVar0.y * nodeConst5 ) ) + ( ( ( dot( nodeVar0.xz, nodeVar0.xz ) * nodeConst5 ) * nodeConst5 ) / 12720000.0 ) ) - object.nodeUniform2 ) / object.nodeUniform3 ) - nodeVar20 ) ) || ( nodeVar31 <= ( ( ( 1.0 - smoothstep( 0.0, 0.13, max( ( ( ( ( object.nodeUniform1 + ( nodeVar0.y * nodeVar24 ) ) + ( ( ( dot( nodeVar0.xz, nodeVar0.xz ) * nodeVar24 ) * nodeVar24 ) / 12720000.0 ) ) - object.nodeUniform2 ) / object.nodeUniform3 ), ( ( ( ( object.nodeUniform1 + ( nodeVar0.y * nodeVar30 ) ) + ( ( ( dot( nodeVar0.xz, nodeVar0.xz ) * nodeVar30 ) * nodeVar30 ) / 12720000.0 ) ) - object.nodeUniform2 ) / object.nodeUniform3 ) ) ) ) * nodeVar21 ) - 0.1 ) ) ) ) {

					nodeVar24 = ( nodeVar30 + ( ( max( 25.0, ( ( nodeVar30 * 0.006135923151542565 ) * 1.5 ) ) * nodeConst2 ) + 0.05 ) );
					continue;
					

				}

				

			}

			nodeVar43 = max( 25.0, ( ( nodeVar24 * 0.006135923151542565 ) * 1.5 ) );
			nodeVar44 = vec3<f32>( ( nodeVar0.x * nodeVar24 ), ( object.nodeUniform1 + ( nodeVar0.y * nodeVar24 ) ), ( nodeVar0.z * nodeVar24 ) );
			nodeVar45 = ( nodeVar14 + ( smoothstep( 20000.0, 65000.0, nodeVar24 ) * 0.12 ) );
			let nodeConst6 = ( nodeVar24 * 0.006135923151542565 );
			nodeVar46 = vec2<f32>( max( log2( max( ( nodeConst6 * 0.008928571428571428 ), 1.0 ) ), 0.0 ), max( log2( max( ( nodeConst6 * 0.07142857142857142 ), 1.0 ) ), 0.0 ) );
			nodeVar47 = ( ( ( nodeVar44.y + ( dot( nodeVar44.xz, nodeVar44.xz ) / 12720000.0 ) ) - object.nodeUniform2 ) / object.nodeUniform3 );
			nodeVar48 = 0.0;
			nodeVar49 = 0.0;
			nodeVar50 = 0.0;
			nodeVar51 = 0.0;
			nodeVar52 = 0.095;
			nodeVar53 = vec3<f32>( 0.0, 0.0, 0.0 );

			if ( ( ( ( nodeVar47 > -0.1 ) && ( nodeVar47 < 1.3 ) ) && ( nodeVar45 > 0.0 ) ) ) {

				nodeVar54 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( ( ( nodeVar44.xz + object.nodeUniform10 ) + object.nodeUniform11 ) / vec2<f32>( 28672.0 ) ), 0.0 );
				nodeVar55 = nodeVar54.xy;
				nodeVar51 = clamp( ( object.nodeUniform7 + ( ( nodeVar55.y - 0.5 ) * object.nodeUniform8 ) ), 0.0, 1.0 );
				nodeVar52 = mix( 0.2, 0.095, nodeVar51 );
				nodeVar56 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar47 ) ) * mix( 0.0, 0.54, nodeVar51 ) );
				nodeVar50 = smoothstep( ( nodeVar56 - 0.1 ), nodeVar56, nodeVar55.x );
				let nodeConst7 = ( ( ( nodeVar55.x + nodeVar45 ) - 1.0 ) + ( nodeVar45 * 0.9246 ) );

				if ( ( ( mix( ( ( smoothstep( 0.0, 0.15, nodeConst7 ) * ( ( smoothstep( 0.45, 0.95, nodeConst7 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst7, nodeVar51 ) >= ( nodeVar47 - nodeVar52 ) ) && ( nodeVar50 > 0.0 ) ) ) {

					let nodeConst8 = ( ( nodeVar44.xz + object.nodeUniform10 ) + object.nodeUniform11 );
					let nodeConst9 = ( object.nodeUniform15 * vec2<f32>( ( max( nodeVar47, 0.0 ) * 1750.0 ) ) );
					nodeVar53 = vec3<f32>( ( nodeConst8.x - nodeConst9.x ), ( ( nodeVar47 * object.nodeUniform3 ) - object.nodeUniform16 ), ( nodeConst8.y - nodeConst9.y ) );
					nodeVar57 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( nodeVar53 / vec3<f32>( 7168.0 ) ), nodeVar46.x );
					let nodeConst10 = ( ( ( nodeVar55.x + nodeVar45 ) - 1.0 ) + ( ( dot( nodeVar57.xyz, vec3<f32>( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar45 ) );
					nodeVar49 = mix( ( ( smoothstep( 0.0, 0.15, nodeConst10 ) * ( ( smoothstep( 0.45, 0.95, nodeConst10 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst10, nodeVar51 );
					nodeVar48 = ( ( smoothstep( ( - nodeVar52 ), nodeVar52, ( nodeVar49 - nodeVar47 ) ) * smoothstep( ( - nodeVar52 ), nodeVar52, nodeVar47 ) ) * nodeVar50 );
					

				}

				

			}

			nodeVar58 = 0.0;

			if ( ( nodeVar48 > 0.0 ) ) {

				nodeVar59 = mix( mix( 0.6, 0.24, nodeVar51 ), mix( 1.0, 2.15, nodeVar51 ), clamp( ( nodeVar47 / max( nodeVar49, 0.001 ) ), 0.0, 1.0 ) );
				nodeVar58 = nodeVar48;

				if ( ( min( ( nodeVar49 - nodeVar47 ), nodeVar47 ) < ( ( ( nodeVar59 * nodeVar45 ) * 0.173 ) + nodeVar52 ) ) ) {

					nodeVar60 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( nodeVar53 / vec3<f32>( 896.0 ) ), nodeVar46.y );
					nodeVar61 = ( ( dot( nodeVar60.xyz, vec3<f32>( 0.113, 0.04, 0.02 ) ) * nodeVar59 ) * nodeVar45 );
					nodeVar58 = ( ( smoothstep( ( - nodeVar52 ), nodeVar52, ( ( nodeVar49 - nodeVar61 ) - nodeVar47 ) ) * smoothstep( ( - nodeVar52 ), nodeVar52, ( nodeVar47 - nodeVar61 ) ) ) * nodeVar50 );
					

				}

				

			}

			nodeVar62 = nodeVar58;

			if ( ( nodeVar25 == 1 ) ) {


				if ( ( nodeVar62 > 0.0 ) ) {

					nodeVar28 = nodeVar24;
					nodeVar24 = min( ( max( nodeVar1, ( nodeVar24 - ( nodeVar43 * 4.0 ) ) ) + nodeVar43 ), nodeVar28 );
					nodeVar25 = 0;
					nodeVar26 = 0;
					

				} else {

					nodeVar24 = ( nodeVar24 + ( nodeVar43 * 4.0 ) );
					

				}

				continue;
				

			}


			if ( ( nodeVar62 <= 0.0 ) ) {

				nodeVar32 = -250000.0;
				nodeVar26 = ( nodeVar26 + 1 );

				if ( ( nodeVar24 < nodeVar28 ) ) {

					nodeVar24 = min( ( nodeVar24 + nodeVar43 ), nodeVar28 );
					

				} else {


					if ( ( nodeVar26 >= 4 ) ) {

						nodeVar25 = 1;
						

					}


					if ( ( nodeVar25 == 1 ) ) {

						nodeVar63 = ( nodeVar43 * 4.0 );

					} else {

						nodeVar63 = nodeVar43;

					}

					nodeVar24 = ( nodeVar24 + nodeVar63 );
					

				}

				continue;
				

			}

			nodeVar26 = 0;
			nodeVar28 = -1.0;
			nodeVar64 = ( ( nodeVar62 * nodeVar22 ) * ( exp2(-max(nodeVar24 - 25000.0, 0.0) / 10000.0) * (1.0 - smoothstep(cloudLimit - 20000.0, cloudLimit, nodeVar24)) ) );
			nodeVar65 = min( mix( clamp( ( 0.5 / max( nodeVar64, 0.000001 ) ), ( nodeVar43 * 0.15 ), nodeVar43 ), ( nodeVar43 * 3.0 ), smoothstep( 1.0, 3.0, nodeVar27 ) ), ( nodeVar2 - nodeVar24 ) );
			nodeVar66 = clamp( nodeVar47, 0.0, 1.0 );
			nodeVar67 = exp( ( - ( nodeVar64 * nodeVar65 ) ) );
			nodeVar68 = ( ( 1.0 - nodeVar10 ) >= 0.5 );

			if ( nodeVar68 ) {

				nodeVar69 = 1;

			} else {

				nodeVar69 = 0;

			}


			if ( ( ( ( abs( ( nodeVar24 - nodeVar32 ) ) >= min( ( nodeVar43 * 3.0 ), 26.88 ) ) || ( abs( ( nodeVar62 - nodeVar33 ) ) > 0.08 ) ) || ( nodeVar69 != nodeVar34 ) ) ) {

				nodeVar70 = 0.0;

				if ( ( nodeVar70 < 32.0 ) ) {

					let nodeConst11 = ( nodeVar44 + object.nodeUniform18.xyz );
					nodeVar71 = ( ( ( nodeConst11.y + ( dot( nodeConst11.xz, nodeConst11.xz ) / 12720000.0 ) ) - object.nodeUniform2 ) / object.nodeUniform3 );
					nodeVar72 = 0.0;
					nodeVar73 = 0.0;
					nodeVar74 = 0.0;
					nodeVar75 = 0.0;
					nodeVar76 = 0.095;
					nodeVar77 = vec3<f32>( 0.0, 0.0, 0.0 );

					if ( ( ( ( nodeVar71 > -0.1 ) && ( nodeVar71 < 1.3 ) ) && ( nodeVar45 > 0.0 ) ) ) {

						nodeVar78 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( ( ( nodeConst11.xz + object.nodeUniform10 ) + object.nodeUniform11 ) / vec2<f32>( 28672.0 ) ), 0.0 );
						nodeVar79 = nodeVar78.xy;
						nodeVar75 = clamp( ( object.nodeUniform7 + ( ( nodeVar79.y - 0.5 ) * object.nodeUniform8 ) ), 0.0, 1.0 );
						nodeVar76 = mix( 0.2, 0.095, nodeVar75 );
						nodeVar80 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar71 ) ) * mix( 0.0, 0.54, nodeVar75 ) );
						nodeVar74 = smoothstep( ( nodeVar80 - 0.1 ), nodeVar80, nodeVar79.x );
						let nodeConst12 = ( ( ( nodeVar79.x + nodeVar45 ) - 1.0 ) + ( nodeVar45 * 0.9246 ) );

						if ( ( ( mix( ( ( smoothstep( 0.0, 0.15, nodeConst12 ) * ( ( smoothstep( 0.45, 0.95, nodeConst12 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst12, nodeVar75 ) >= ( nodeVar71 - nodeVar76 ) ) && ( nodeVar74 > 0.0 ) ) ) {

							let nodeConst13 = ( ( nodeConst11.xz + object.nodeUniform10 ) + object.nodeUniform11 );
							let nodeConst14 = ( object.nodeUniform15 * vec2<f32>( ( max( nodeVar71, 0.0 ) * 1750.0 ) ) );
							nodeVar77 = vec3<f32>( ( nodeConst13.x - nodeConst14.x ), ( ( nodeVar71 * object.nodeUniform3 ) - object.nodeUniform16 ), ( nodeConst13.y - nodeConst14.y ) );
							let nodeConst15 = max( nodeVar46, object.nodeUniform19 );
							nodeVar81 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( nodeVar77 / vec3<f32>( 7168.0 ) ), nodeConst15.x );
							let nodeConst16 = ( ( ( nodeVar79.x + nodeVar45 ) - 1.0 ) + ( ( dot( nodeVar81.xyz, vec3<f32>( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar45 ) );
							nodeVar73 = mix( ( ( smoothstep( 0.0, 0.15, nodeConst16 ) * ( ( smoothstep( 0.45, 0.95, nodeConst16 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst16, nodeVar75 );
							nodeVar72 = ( ( smoothstep( ( - nodeVar76 ), nodeVar76, ( nodeVar73 - nodeVar71 ) ) * smoothstep( ( - nodeVar76 ), nodeVar76, nodeVar71 ) ) * nodeVar74 );
							

						}

						

					}

					nodeVar82 = nodeVar72;

					if ( ( ! nodeVar68 ) ) {

						nodeVar83 = 0.0;

						if ( ( nodeVar72 > 0.0 ) ) {

							nodeVar84 = mix( mix( 0.6, 0.24, nodeVar75 ), mix( 1.0, 2.15, nodeVar75 ), clamp( ( nodeVar71 / max( nodeVar73, 0.001 ) ), 0.0, 1.0 ) );
							nodeVar83 = nodeVar72;

							if ( ( min( ( nodeVar73 - nodeVar71 ), nodeVar71 ) < ( ( ( nodeVar84 * nodeVar45 ) * 0.173 ) + nodeVar76 ) ) ) {

								let nodeConst15 = max( nodeVar46, object.nodeUniform19 );
								nodeVar85 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( nodeVar77 / vec3<f32>( 896.0 ) ), nodeConst15.y );
								nodeVar86 = ( ( dot( nodeVar85.xyz, vec3<f32>( 0.113, 0.04, 0.02 ) ) * nodeVar84 ) * nodeVar45 );
								nodeVar83 = ( ( smoothstep( ( - nodeVar76 ), nodeVar76, ( ( nodeVar73 - nodeVar86 ) - nodeVar71 ) ) * smoothstep( ( - nodeVar76 ), nodeVar76, ( nodeVar71 - nodeVar86 ) ) ) * nodeVar74 );
								

							}

							

						}

						nodeVar82 = nodeVar83;
						

					}

					nodeVar70 = ( nodeVar70 + ( ( nodeVar82 * object.nodeUniform18.w ) * nodeVar22 ) );
					

				}


				if ( ( nodeVar70 < 32.0 ) ) {

					let nodeConst17 = ( nodeVar44 + object.nodeUniform20.xyz );
					nodeVar87 = ( ( ( nodeConst17.y + ( dot( nodeConst17.xz, nodeConst17.xz ) / 12720000.0 ) ) - object.nodeUniform2 ) / object.nodeUniform3 );
					nodeVar88 = 0.0;
					nodeVar89 = 0.0;
					nodeVar90 = 0.0;
					nodeVar91 = 0.0;
					nodeVar92 = 0.095;
					nodeVar93 = vec3<f32>( 0.0, 0.0, 0.0 );

					if ( ( ( ( nodeVar87 > -0.1 ) && ( nodeVar87 < 1.3 ) ) && ( nodeVar45 > 0.0 ) ) ) {

						nodeVar94 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( ( ( nodeConst17.xz + object.nodeUniform10 ) + object.nodeUniform11 ) / vec2<f32>( 28672.0 ) ), 0.0 );
						nodeVar95 = nodeVar94.xy;
						nodeVar91 = clamp( ( object.nodeUniform7 + ( ( nodeVar95.y - 0.5 ) * object.nodeUniform8 ) ), 0.0, 1.0 );
						nodeVar92 = mix( 0.2, 0.095, nodeVar91 );
						nodeVar96 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar87 ) ) * mix( 0.0, 0.54, nodeVar91 ) );
						nodeVar90 = smoothstep( ( nodeVar96 - 0.1 ), nodeVar96, nodeVar95.x );
						let nodeConst18 = ( ( ( nodeVar95.x + nodeVar45 ) - 1.0 ) + ( nodeVar45 * 0.9246 ) );

						if ( ( ( mix( ( ( smoothstep( 0.0, 0.15, nodeConst18 ) * ( ( smoothstep( 0.45, 0.95, nodeConst18 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst18, nodeVar91 ) >= ( nodeVar87 - nodeVar92 ) ) && ( nodeVar90 > 0.0 ) ) ) {

							let nodeConst19 = ( ( nodeConst17.xz + object.nodeUniform10 ) + object.nodeUniform11 );
							let nodeConst20 = ( object.nodeUniform15 * vec2<f32>( ( max( nodeVar87, 0.0 ) * 1750.0 ) ) );
							nodeVar93 = vec3<f32>( ( nodeConst19.x - nodeConst20.x ), ( ( nodeVar87 * object.nodeUniform3 ) - object.nodeUniform16 ), ( nodeConst19.y - nodeConst20.y ) );
							let nodeConst21 = max( nodeVar46, object.nodeUniform21 );
							nodeVar97 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( nodeVar93 / vec3<f32>( 7168.0 ) ), nodeConst21.x );
							let nodeConst22 = ( ( ( nodeVar95.x + nodeVar45 ) - 1.0 ) + ( ( dot( nodeVar97.xyz, vec3<f32>( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar45 ) );
							nodeVar89 = mix( ( ( smoothstep( 0.0, 0.15, nodeConst22 ) * ( ( smoothstep( 0.45, 0.95, nodeConst22 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst22, nodeVar91 );
							nodeVar88 = ( ( smoothstep( ( - nodeVar92 ), nodeVar92, ( nodeVar89 - nodeVar87 ) ) * smoothstep( ( - nodeVar92 ), nodeVar92, nodeVar87 ) ) * nodeVar90 );
							

						}

						

					}

					nodeVar98 = nodeVar88;

					if ( ( ! nodeVar68 ) ) {

						nodeVar99 = 0.0;

						if ( ( nodeVar88 > 0.0 ) ) {

							nodeVar100 = mix( mix( 0.6, 0.24, nodeVar91 ), mix( 1.0, 2.15, nodeVar91 ), clamp( ( nodeVar87 / max( nodeVar89, 0.001 ) ), 0.0, 1.0 ) );
							nodeVar99 = nodeVar88;

							if ( ( min( ( nodeVar89 - nodeVar87 ), nodeVar87 ) < ( ( ( nodeVar100 * nodeVar45 ) * 0.173 ) + nodeVar92 ) ) ) {

								let nodeConst21 = max( nodeVar46, object.nodeUniform21 );
								nodeVar101 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( nodeVar93 / vec3<f32>( 896.0 ) ), nodeConst21.y );
								nodeVar102 = ( ( dot( nodeVar101.xyz, vec3<f32>( 0.113, 0.04, 0.02 ) ) * nodeVar100 ) * nodeVar45 );
								nodeVar99 = ( ( smoothstep( ( - nodeVar92 ), nodeVar92, ( ( nodeVar89 - nodeVar102 ) - nodeVar87 ) ) * smoothstep( ( - nodeVar92 ), nodeVar92, ( nodeVar87 - nodeVar102 ) ) ) * nodeVar90 );
								

							}

							

						}

						nodeVar98 = nodeVar99;
						

					}

					nodeVar70 = ( nodeVar70 + ( ( nodeVar98 * object.nodeUniform20.w ) * nodeVar22 ) );
					

				}


				if ( ( nodeVar70 < 32.0 ) ) {

					let nodeConst23 = ( nodeVar44 + object.nodeUniform22.xyz );
					nodeVar103 = ( ( ( nodeConst23.y + ( dot( nodeConst23.xz, nodeConst23.xz ) / 12720000.0 ) ) - object.nodeUniform2 ) / object.nodeUniform3 );
					nodeVar104 = 0.0;
					nodeVar105 = 0.0;
					nodeVar106 = 0.0;
					nodeVar107 = 0.0;
					nodeVar108 = 0.095;
					nodeVar109 = vec3<f32>( 0.0, 0.0, 0.0 );

					if ( ( ( ( nodeVar103 > -0.1 ) && ( nodeVar103 < 1.3 ) ) && ( nodeVar45 > 0.0 ) ) ) {

						nodeVar110 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( ( ( nodeConst23.xz + object.nodeUniform10 ) + object.nodeUniform11 ) / vec2<f32>( 28672.0 ) ), 0.0 );
						nodeVar111 = nodeVar110.xy;
						nodeVar107 = clamp( ( object.nodeUniform7 + ( ( nodeVar111.y - 0.5 ) * object.nodeUniform8 ) ), 0.0, 1.0 );
						nodeVar108 = mix( 0.2, 0.095, nodeVar107 );
						nodeVar112 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar103 ) ) * mix( 0.0, 0.54, nodeVar107 ) );
						nodeVar106 = smoothstep( ( nodeVar112 - 0.1 ), nodeVar112, nodeVar111.x );
						let nodeConst24 = ( ( ( nodeVar111.x + nodeVar45 ) - 1.0 ) + ( nodeVar45 * 0.9246 ) );

						if ( ( ( mix( ( ( smoothstep( 0.0, 0.15, nodeConst24 ) * ( ( smoothstep( 0.45, 0.95, nodeConst24 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst24, nodeVar107 ) >= ( nodeVar103 - nodeVar108 ) ) && ( nodeVar106 > 0.0 ) ) ) {

							let nodeConst25 = ( ( nodeConst23.xz + object.nodeUniform10 ) + object.nodeUniform11 );
							let nodeConst26 = ( object.nodeUniform15 * vec2<f32>( ( max( nodeVar103, 0.0 ) * 1750.0 ) ) );
							nodeVar109 = vec3<f32>( ( nodeConst25.x - nodeConst26.x ), ( ( nodeVar103 * object.nodeUniform3 ) - object.nodeUniform16 ), ( nodeConst25.y - nodeConst26.y ) );
							let nodeConst27 = max( nodeVar46, object.nodeUniform23 );
							nodeVar113 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( nodeVar109 / vec3<f32>( 7168.0 ) ), nodeConst27.x );
							let nodeConst28 = ( ( ( nodeVar111.x + nodeVar45 ) - 1.0 ) + ( ( dot( nodeVar113.xyz, vec3<f32>( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar45 ) );
							nodeVar105 = mix( ( ( smoothstep( 0.0, 0.15, nodeConst28 ) * ( ( smoothstep( 0.45, 0.95, nodeConst28 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst28, nodeVar107 );
							nodeVar104 = ( ( smoothstep( ( - nodeVar108 ), nodeVar108, ( nodeVar105 - nodeVar103 ) ) * smoothstep( ( - nodeVar108 ), nodeVar108, nodeVar103 ) ) * nodeVar106 );
							

						}

						

					}

					nodeVar114 = nodeVar104;

					if ( ( ! nodeVar68 ) ) {

						nodeVar115 = 0.0;

						if ( ( nodeVar104 > 0.0 ) ) {

							nodeVar116 = mix( mix( 0.6, 0.24, nodeVar107 ), mix( 1.0, 2.15, nodeVar107 ), clamp( ( nodeVar103 / max( nodeVar105, 0.001 ) ), 0.0, 1.0 ) );
							nodeVar115 = nodeVar104;

							if ( ( min( ( nodeVar105 - nodeVar103 ), nodeVar103 ) < ( ( ( nodeVar116 * nodeVar45 ) * 0.173 ) + nodeVar108 ) ) ) {

								let nodeConst27 = max( nodeVar46, object.nodeUniform23 );
								nodeVar117 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( nodeVar109 / vec3<f32>( 896.0 ) ), nodeConst27.y );
								nodeVar118 = ( ( dot( nodeVar117.xyz, vec3<f32>( 0.113, 0.04, 0.02 ) ) * nodeVar116 ) * nodeVar45 );
								nodeVar115 = ( ( smoothstep( ( - nodeVar108 ), nodeVar108, ( ( nodeVar105 - nodeVar118 ) - nodeVar103 ) ) * smoothstep( ( - nodeVar108 ), nodeVar108, ( nodeVar103 - nodeVar118 ) ) ) * nodeVar106 );
								

							}

							

						}

						nodeVar114 = nodeVar115;
						

					}

					nodeVar70 = ( nodeVar70 + ( ( nodeVar114 * object.nodeUniform22.w ) * nodeVar22 ) );
					

				}


				if ( ( nodeVar70 < 32.0 ) ) {

					let nodeConst29 = ( nodeVar44 + object.nodeUniform24.xyz );
					nodeVar119 = ( ( ( nodeConst29.y + ( dot( nodeConst29.xz, nodeConst29.xz ) / 12720000.0 ) ) - object.nodeUniform2 ) / object.nodeUniform3 );
					nodeVar120 = 0.0;
					nodeVar121 = 0.0;
					nodeVar122 = 0.0;
					nodeVar123 = 0.0;
					nodeVar124 = 0.095;
					nodeVar125 = vec3<f32>( 0.0, 0.0, 0.0 );

					if ( ( ( ( nodeVar119 > -0.1 ) && ( nodeVar119 < 1.3 ) ) && ( nodeVar45 > 0.0 ) ) ) {

						nodeVar126 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( ( ( nodeConst29.xz + object.nodeUniform10 ) + object.nodeUniform11 ) / vec2<f32>( 28672.0 ) ), 0.0 );
						nodeVar127 = nodeVar126.xy;
						nodeVar123 = clamp( ( object.nodeUniform7 + ( ( nodeVar127.y - 0.5 ) * object.nodeUniform8 ) ), 0.0, 1.0 );
						nodeVar124 = mix( 0.2, 0.095, nodeVar123 );
						nodeVar128 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar119 ) ) * mix( 0.0, 0.54, nodeVar123 ) );
						nodeVar122 = smoothstep( ( nodeVar128 - 0.1 ), nodeVar128, nodeVar127.x );
						let nodeConst30 = ( ( ( nodeVar127.x + nodeVar45 ) - 1.0 ) + ( nodeVar45 * 0.9246 ) );

						if ( ( ( mix( ( ( smoothstep( 0.0, 0.15, nodeConst30 ) * ( ( smoothstep( 0.45, 0.95, nodeConst30 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst30, nodeVar123 ) >= ( nodeVar119 - nodeVar124 ) ) && ( nodeVar122 > 0.0 ) ) ) {

							let nodeConst31 = ( ( nodeConst29.xz + object.nodeUniform10 ) + object.nodeUniform11 );
							let nodeConst32 = ( object.nodeUniform15 * vec2<f32>( ( max( nodeVar119, 0.0 ) * 1750.0 ) ) );
							nodeVar125 = vec3<f32>( ( nodeConst31.x - nodeConst32.x ), ( ( nodeVar119 * object.nodeUniform3 ) - object.nodeUniform16 ), ( nodeConst31.y - nodeConst32.y ) );
							let nodeConst33 = max( nodeVar46, object.nodeUniform25 );
							nodeVar129 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( nodeVar125 / vec3<f32>( 7168.0 ) ), nodeConst33.x );
							let nodeConst34 = ( ( ( nodeVar127.x + nodeVar45 ) - 1.0 ) + ( ( dot( nodeVar129.xyz, vec3<f32>( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar45 ) );
							nodeVar121 = mix( ( ( smoothstep( 0.0, 0.15, nodeConst34 ) * ( ( smoothstep( 0.45, 0.95, nodeConst34 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst34, nodeVar123 );
							nodeVar120 = ( ( smoothstep( ( - nodeVar124 ), nodeVar124, ( nodeVar121 - nodeVar119 ) ) * smoothstep( ( - nodeVar124 ), nodeVar124, nodeVar119 ) ) * nodeVar122 );
							

						}

						

					}

					nodeVar130 = nodeVar120;

					if ( ( ! nodeVar68 ) ) {

						nodeVar131 = 0.0;

						if ( ( nodeVar120 > 0.0 ) ) {

							nodeVar132 = mix( mix( 0.6, 0.24, nodeVar123 ), mix( 1.0, 2.15, nodeVar123 ), clamp( ( nodeVar119 / max( nodeVar121, 0.001 ) ), 0.0, 1.0 ) );
							nodeVar131 = nodeVar120;

							if ( ( min( ( nodeVar121 - nodeVar119 ), nodeVar119 ) < ( ( ( nodeVar132 * nodeVar45 ) * 0.173 ) + nodeVar124 ) ) ) {

								let nodeConst33 = max( nodeVar46, object.nodeUniform25 );
								nodeVar133 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( nodeVar125 / vec3<f32>( 896.0 ) ), nodeConst33.y );
								nodeVar134 = ( ( dot( nodeVar133.xyz, vec3<f32>( 0.113, 0.04, 0.02 ) ) * nodeVar132 ) * nodeVar45 );
								nodeVar131 = ( ( smoothstep( ( - nodeVar124 ), nodeVar124, ( ( nodeVar121 - nodeVar134 ) - nodeVar119 ) ) * smoothstep( ( - nodeVar124 ), nodeVar124, ( nodeVar119 - nodeVar134 ) ) ) * nodeVar122 );
								

							}

							

						}

						nodeVar130 = nodeVar131;
						

					}

					nodeVar70 = ( nodeVar70 + ( ( nodeVar130 * object.nodeUniform24.w ) * nodeVar22 ) );
					

				}


				if ( ( nodeVar70 < 32.0 ) ) {

					let nodeConst35 = ( nodeVar44 + object.nodeUniform26.xyz );
					nodeVar135 = ( ( ( nodeConst35.y + ( dot( nodeConst35.xz, nodeConst35.xz ) / 12720000.0 ) ) - object.nodeUniform2 ) / object.nodeUniform3 );
					nodeVar136 = 0.0;
					nodeVar137 = 0.0;
					nodeVar138 = 0.0;
					nodeVar139 = 0.0;
					nodeVar140 = 0.095;
					nodeVar141 = vec3<f32>( 0.0, 0.0, 0.0 );

					if ( ( ( ( nodeVar135 > -0.1 ) && ( nodeVar135 < 1.3 ) ) && ( nodeVar45 > 0.0 ) ) ) {

						nodeVar142 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( ( ( nodeConst35.xz + object.nodeUniform10 ) + object.nodeUniform11 ) / vec2<f32>( 28672.0 ) ), 0.0 );
						nodeVar143 = nodeVar142.xy;
						nodeVar139 = clamp( ( object.nodeUniform7 + ( ( nodeVar143.y - 0.5 ) * object.nodeUniform8 ) ), 0.0, 1.0 );
						nodeVar140 = mix( 0.2, 0.095, nodeVar139 );
						nodeVar144 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar135 ) ) * mix( 0.0, 0.54, nodeVar139 ) );
						nodeVar138 = smoothstep( ( nodeVar144 - 0.1 ), nodeVar144, nodeVar143.x );
						let nodeConst36 = ( ( ( nodeVar143.x + nodeVar45 ) - 1.0 ) + ( nodeVar45 * 0.9246 ) );

						if ( ( ( mix( ( ( smoothstep( 0.0, 0.15, nodeConst36 ) * ( ( smoothstep( 0.45, 0.95, nodeConst36 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst36, nodeVar139 ) >= ( nodeVar135 - nodeVar140 ) ) && ( nodeVar138 > 0.0 ) ) ) {

							let nodeConst37 = ( ( nodeConst35.xz + object.nodeUniform10 ) + object.nodeUniform11 );
							let nodeConst38 = ( object.nodeUniform15 * vec2<f32>( ( max( nodeVar135, 0.0 ) * 1750.0 ) ) );
							nodeVar141 = vec3<f32>( ( nodeConst37.x - nodeConst38.x ), ( ( nodeVar135 * object.nodeUniform3 ) - object.nodeUniform16 ), ( nodeConst37.y - nodeConst38.y ) );
							let nodeConst39 = max( nodeVar46, object.nodeUniform27 );
							nodeVar145 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( nodeVar141 / vec3<f32>( 7168.0 ) ), nodeConst39.x );
							let nodeConst40 = ( ( ( nodeVar143.x + nodeVar45 ) - 1.0 ) + ( ( dot( nodeVar145.xyz, vec3<f32>( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar45 ) );
							nodeVar137 = mix( ( ( smoothstep( 0.0, 0.15, nodeConst40 ) * ( ( smoothstep( 0.45, 0.95, nodeConst40 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst40, nodeVar139 );
							nodeVar136 = ( ( smoothstep( ( - nodeVar140 ), nodeVar140, ( nodeVar137 - nodeVar135 ) ) * smoothstep( ( - nodeVar140 ), nodeVar140, nodeVar135 ) ) * nodeVar138 );
							

						}

						

					}

					nodeVar146 = nodeVar136;

					if ( ( ! nodeVar68 ) ) {

						nodeVar147 = 0.0;

						if ( ( nodeVar136 > 0.0 ) ) {

							nodeVar148 = mix( mix( 0.6, 0.24, nodeVar139 ), mix( 1.0, 2.15, nodeVar139 ), clamp( ( nodeVar135 / max( nodeVar137, 0.001 ) ), 0.0, 1.0 ) );
							nodeVar147 = nodeVar136;

							if ( ( min( ( nodeVar137 - nodeVar135 ), nodeVar135 ) < ( ( ( nodeVar148 * nodeVar45 ) * 0.173 ) + nodeVar140 ) ) ) {

								let nodeConst39 = max( nodeVar46, object.nodeUniform27 );
								nodeVar149 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( nodeVar141 / vec3<f32>( 896.0 ) ), nodeConst39.y );
								nodeVar150 = ( ( dot( nodeVar149.xyz, vec3<f32>( 0.113, 0.04, 0.02 ) ) * nodeVar148 ) * nodeVar45 );
								nodeVar147 = ( ( smoothstep( ( - nodeVar140 ), nodeVar140, ( ( nodeVar137 - nodeVar150 ) - nodeVar135 ) ) * smoothstep( ( - nodeVar140 ), nodeVar140, ( nodeVar135 - nodeVar150 ) ) ) * nodeVar138 );
								

							}

							

						}

						nodeVar146 = nodeVar147;
						

					}

					nodeVar70 = ( nodeVar70 + ( ( nodeVar146 * object.nodeUniform26.w ) * nodeVar22 ) );
					

				}


				if ( ( nodeVar70 < 32.0 ) ) {

					let nodeConst41 = ( nodeVar44 + object.nodeUniform28.xyz );
					nodeVar151 = ( ( ( nodeConst41.y + ( dot( nodeConst41.xz, nodeConst41.xz ) / 12720000.0 ) ) - object.nodeUniform2 ) / object.nodeUniform3 );
					nodeVar152 = 0.0;
					nodeVar153 = 0.0;
					nodeVar154 = 0.0;
					nodeVar155 = 0.0;
					nodeVar156 = 0.095;
					nodeVar157 = vec3<f32>( 0.0, 0.0, 0.0 );

					if ( ( ( ( nodeVar151 > -0.1 ) && ( nodeVar151 < 1.3 ) ) && ( nodeVar45 > 0.0 ) ) ) {

						nodeVar158 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( ( ( nodeConst41.xz + object.nodeUniform10 ) + object.nodeUniform11 ) / vec2<f32>( 28672.0 ) ), 0.0 );
						nodeVar159 = nodeVar158.xy;
						nodeVar155 = clamp( ( object.nodeUniform7 + ( ( nodeVar159.y - 0.5 ) * object.nodeUniform8 ) ), 0.0, 1.0 );
						nodeVar156 = mix( 0.2, 0.095, nodeVar155 );
						nodeVar160 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar151 ) ) * mix( 0.0, 0.54, nodeVar155 ) );
						nodeVar154 = smoothstep( ( nodeVar160 - 0.1 ), nodeVar160, nodeVar159.x );
						let nodeConst42 = ( ( ( nodeVar159.x + nodeVar45 ) - 1.0 ) + ( nodeVar45 * 0.9246 ) );

						if ( ( ( mix( ( ( smoothstep( 0.0, 0.15, nodeConst42 ) * ( ( smoothstep( 0.45, 0.95, nodeConst42 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst42, nodeVar155 ) >= ( nodeVar151 - nodeVar156 ) ) && ( nodeVar154 > 0.0 ) ) ) {

							let nodeConst43 = ( ( nodeConst41.xz + object.nodeUniform10 ) + object.nodeUniform11 );
							let nodeConst44 = ( object.nodeUniform15 * vec2<f32>( ( max( nodeVar151, 0.0 ) * 1750.0 ) ) );
							nodeVar157 = vec3<f32>( ( nodeConst43.x - nodeConst44.x ), ( ( nodeVar151 * object.nodeUniform3 ) - object.nodeUniform16 ), ( nodeConst43.y - nodeConst44.y ) );
							let nodeConst45 = max( nodeVar46, object.nodeUniform29 );
							nodeVar161 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( nodeVar157 / vec3<f32>( 7168.0 ) ), nodeConst45.x );
							let nodeConst46 = ( ( ( nodeVar159.x + nodeVar45 ) - 1.0 ) + ( ( dot( nodeVar161.xyz, vec3<f32>( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar45 ) );
							nodeVar153 = mix( ( ( smoothstep( 0.0, 0.15, nodeConst46 ) * ( ( smoothstep( 0.45, 0.95, nodeConst46 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst46, nodeVar155 );
							nodeVar152 = ( ( smoothstep( ( - nodeVar156 ), nodeVar156, ( nodeVar153 - nodeVar151 ) ) * smoothstep( ( - nodeVar156 ), nodeVar156, nodeVar151 ) ) * nodeVar154 );
							

						}

						

					}

					nodeVar162 = nodeVar152;

					if ( ( ! nodeVar68 ) ) {

						nodeVar163 = 0.0;

						if ( ( nodeVar152 > 0.0 ) ) {

							nodeVar164 = mix( mix( 0.6, 0.24, nodeVar155 ), mix( 1.0, 2.15, nodeVar155 ), clamp( ( nodeVar151 / max( nodeVar153, 0.001 ) ), 0.0, 1.0 ) );
							nodeVar163 = nodeVar152;

							if ( ( min( ( nodeVar153 - nodeVar151 ), nodeVar151 ) < ( ( ( nodeVar164 * nodeVar45 ) * 0.173 ) + nodeVar156 ) ) ) {

								let nodeConst45 = max( nodeVar46, object.nodeUniform29 );
								nodeVar165 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( nodeVar157 / vec3<f32>( 896.0 ) ), nodeConst45.y );
								nodeVar166 = ( ( dot( nodeVar165.xyz, vec3<f32>( 0.113, 0.04, 0.02 ) ) * nodeVar164 ) * nodeVar45 );
								nodeVar163 = ( ( smoothstep( ( - nodeVar156 ), nodeVar156, ( ( nodeVar153 - nodeVar166 ) - nodeVar151 ) ) * smoothstep( ( - nodeVar156 ), nodeVar156, ( nodeVar151 - nodeVar166 ) ) ) * nodeVar154 );
								

							}

							

						}

						nodeVar162 = nodeVar163;
						

					}

					nodeVar70 = ( nodeVar70 + ( ( nodeVar162 * object.nodeUniform28.w ) * nodeVar22 ) );
					

				}

				nodeVar35 = nodeVar70;
				nodeVar167 = 0.0;
				let nodeConst47 = ( nodeVar44 + vec3<f32>( 0.0, 125.0, 0.0 ) );
				nodeVar168 = ( ( ( nodeConst47.y + ( dot( nodeConst47.xz, nodeConst47.xz ) / 12720000.0 ) ) - object.nodeUniform2 ) / object.nodeUniform3 );
				nodeVar169 = 0.0;
				nodeVar170 = 0.0;
				nodeVar171 = 0.0;
				nodeVar172 = 0.0;
				nodeVar173 = 0.095;
				nodeVar174 = vec3<f32>( 0.0, 0.0, 0.0 );

				if ( ( ( ( nodeVar168 > -0.1 ) && ( nodeVar168 < 1.3 ) ) && ( nodeVar45 > 0.0 ) ) ) {

					nodeVar175 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( ( ( nodeConst47.xz + object.nodeUniform10 ) + object.nodeUniform11 ) / vec2<f32>( 28672.0 ) ), 0.0 );
					nodeVar176 = nodeVar175.xy;
					nodeVar172 = clamp( ( object.nodeUniform7 + ( ( nodeVar176.y - 0.5 ) * object.nodeUniform8 ) ), 0.0, 1.0 );
					nodeVar173 = mix( 0.2, 0.095, nodeVar172 );
					nodeVar177 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar168 ) ) * mix( 0.0, 0.54, nodeVar172 ) );
					nodeVar171 = smoothstep( ( nodeVar177 - 0.1 ), nodeVar177, nodeVar176.x );
					let nodeConst48 = ( ( ( nodeVar176.x + nodeVar45 ) - 1.0 ) + ( nodeVar45 * 0.9246 ) );

					if ( ( ( mix( ( ( smoothstep( 0.0, 0.15, nodeConst48 ) * ( ( smoothstep( 0.45, 0.95, nodeConst48 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst48, nodeVar172 ) >= ( nodeVar168 - nodeVar173 ) ) && ( nodeVar171 > 0.0 ) ) ) {

						let nodeConst49 = ( ( nodeConst47.xz + object.nodeUniform10 ) + object.nodeUniform11 );
						let nodeConst50 = ( object.nodeUniform15 * vec2<f32>( ( max( nodeVar168, 0.0 ) * 1750.0 ) ) );
						nodeVar174 = vec3<f32>( ( nodeConst49.x - nodeConst50.x ), ( ( nodeVar168 * object.nodeUniform3 ) - object.nodeUniform16 ), ( nodeConst49.y - nodeConst50.y ) );
						nodeVar178 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( nodeVar174 / vec3<f32>( 7168.0 ) ), ( nodeVar46 + vec2<f32>( 1.0 ) ).x );
						let nodeConst51 = ( ( ( nodeVar176.x + nodeVar45 ) - 1.0 ) + ( ( dot( nodeVar178.xyz, vec3<f32>( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar45 ) );
						nodeVar170 = mix( ( ( smoothstep( 0.0, 0.15, nodeConst51 ) * ( ( smoothstep( 0.45, 0.95, nodeConst51 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst51, nodeVar172 );
						nodeVar169 = ( ( smoothstep( ( - nodeVar173 ), nodeVar173, ( nodeVar170 - nodeVar168 ) ) * smoothstep( ( - nodeVar173 ), nodeVar173, nodeVar168 ) ) * nodeVar171 );
						

					}

					

				}

				nodeVar167 = ( nodeVar167 + ( nodeVar169 * 250.0 ) );
				let nodeConst52 = ( nodeVar44 + vec3<f32>( 0.0, 600.0, 0.0 ) );
				nodeVar179 = ( ( ( nodeConst52.y + ( dot( nodeConst52.xz, nodeConst52.xz ) / 12720000.0 ) ) - object.nodeUniform2 ) / object.nodeUniform3 );
				nodeVar180 = 0.0;
				nodeVar181 = 0.0;
				nodeVar182 = 0.0;
				nodeVar183 = 0.0;
				nodeVar184 = 0.095;
				nodeVar185 = vec3<f32>( 0.0, 0.0, 0.0 );

				if ( ( ( ( nodeVar179 > -0.1 ) && ( nodeVar179 < 1.3 ) ) && ( nodeVar45 > 0.0 ) ) ) {

					nodeVar186 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( ( ( nodeConst52.xz + object.nodeUniform10 ) + object.nodeUniform11 ) / vec2<f32>( 28672.0 ) ), 0.0 );
					nodeVar187 = nodeVar186.xy;
					nodeVar183 = clamp( ( object.nodeUniform7 + ( ( nodeVar187.y - 0.5 ) * object.nodeUniform8 ) ), 0.0, 1.0 );
					nodeVar184 = mix( 0.2, 0.095, nodeVar183 );
					nodeVar188 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar179 ) ) * mix( 0.0, 0.54, nodeVar183 ) );
					nodeVar182 = smoothstep( ( nodeVar188 - 0.1 ), nodeVar188, nodeVar187.x );
					let nodeConst53 = ( ( ( nodeVar187.x + nodeVar45 ) - 1.0 ) + ( nodeVar45 * 0.9246 ) );

					if ( ( ( mix( ( ( smoothstep( 0.0, 0.15, nodeConst53 ) * ( ( smoothstep( 0.45, 0.95, nodeConst53 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst53, nodeVar183 ) >= ( nodeVar179 - nodeVar184 ) ) && ( nodeVar182 > 0.0 ) ) ) {

						let nodeConst54 = ( ( nodeConst52.xz + object.nodeUniform10 ) + object.nodeUniform11 );
						let nodeConst55 = ( object.nodeUniform15 * vec2<f32>( ( max( nodeVar179, 0.0 ) * 1750.0 ) ) );
						nodeVar185 = vec3<f32>( ( nodeConst54.x - nodeConst55.x ), ( ( nodeVar179 * object.nodeUniform3 ) - object.nodeUniform16 ), ( nodeConst54.y - nodeConst55.y ) );
						nodeVar189 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( nodeVar185 / vec3<f32>( 7168.0 ) ), ( nodeVar46 + vec2<f32>( 1.0 ) ).x );
						let nodeConst56 = ( ( ( nodeVar187.x + nodeVar45 ) - 1.0 ) + ( ( dot( nodeVar189.xyz, vec3<f32>( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar45 ) );
						nodeVar181 = mix( ( ( smoothstep( 0.0, 0.15, nodeConst56 ) * ( ( smoothstep( 0.45, 0.95, nodeConst56 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst56, nodeVar183 );
						nodeVar180 = ( ( smoothstep( ( - nodeVar184 ), nodeVar184, ( nodeVar181 - nodeVar179 ) ) * smoothstep( ( - nodeVar184 ), nodeVar184, nodeVar179 ) ) * nodeVar182 );
						

					}

					

				}

				nodeVar167 = ( nodeVar167 + ( nodeVar180 * 700.0 ) );
				nodeVar36 = ( nodeVar167 * nodeVar22 );
				nodeVar32 = nodeVar24;
				nodeVar33 = nodeVar62;

				if ( nodeVar68 ) {

					nodeVar190 = 1;

				} else {

					nodeVar190 = 0;

				}

				nodeVar34 = nodeVar190;
				

			}

			let nodeConst57 = ( nodeVar64 * 25.0 );
			nodeVar191 = exp( ( ( nodeVar35 + nodeConst57 ) * -0.25 ) );
			nodeVar192 = ( nodeVar191 * nodeVar191 );
			nodeVar193 = ( nodeVar10 * ( 1.0 - nodeVar67 ) );
			nodeVar5 = ( nodeVar5 + ( ( ( nodeVar193 * dot( vec3<f32>( ( nodeVar192 * nodeVar192 ), ( nodeVar192 * 0.5 ), ( nodeVar191 * 0.25 ) ), nodeVar16 ) ) * mix( 1.0, ( 1.0 - exp( ( nodeVar62 * -2.0 ) ) ), nodeVar17 ) ) * mix( 1.0, mix( 0.15, 1.0, smoothstep( 0.0, 0.13, nodeVar66 ) ), 0.88 ) ) );
			nodeVar194 = ( ( ( 0.8 / ( ( ( nodeVar36 + nodeConst57 ) * 0.35 ) + 1.0 ) ) + 0.2 ) * nodeVar193 );
			nodeVar195 = sqrt( nodeVar66 );
			nodeVar6 = ( nodeVar6 + ( nodeVar194 * ( ( nodeVar195 * 0.55 ) + 0.44999999999999996 ) ) );
			nodeVar7 = ( nodeVar7 + ( nodeVar194 * ( ( 1.0 - nodeVar195 ) * 0.55 ) ) );
			nodeVar8 = ( nodeVar8 + ( nodeVar193 * ( 1.0 - nodeVar66 ) ) );
			nodeVar9 = ( nodeVar9 + ( ( ( ( nodeVar193 * ( 1.0 - nodeVar191 ) ) * ( 1.0 / ( ( ( ( max( ( ( min( nodeVar49, 1.0 ) - ( ( nodeVar45 * mix( 1.0, 2.15, nodeVar51 ) ) * 0.08287866586423415 ) ) - nodeVar47 ), 0.0 ) * object.nodeUniform3 ) * nodeVar22 ) * 0.14999999999999997 ) + 1.0 ) ) ) * mix( ( mix( 1.0, 0.3, nodeVar51 ) * mix( 1.0, object.nodeUniform30, nodeVar51 ) ), 1.0, nodeVar23 ) ) * object.nodeUniform31 ) );
			nodeVar11 = ( nodeVar11 + ( nodeVar193 * nodeVar24 ) );
			nodeVar10 = ( nodeVar10 * nodeVar67 );
			nodeVar27 = ( nodeVar27 + ( nodeVar64 * nodeVar65 ) );
			nodeVar24 = ( nodeVar24 + nodeVar65 );

		}

		

	}

	nodeVar196 = ( 1.0 - nodeVar10 );

	if ( ( nodeVar196 > 0.0 ) ) {

		nodeVar197 = ( ( max( nodeVar0.y, 0.0 ) * 0.8571428571428571 ) + 0.42857142857142855 );
		nodeVar3 = ( ( ( object.nodeUniform32 * vec3<f32>( ( nodeVar5 * object.nodeUniform33 ) ) ) + ( ( ( ( ( cloudColumnTopRead.value[ 1u ].xyz + object.nodeUniform35 ) * vec3<f32>( nodeVar6 ) ) + ( ( cloudColumnTopRead.value[ 3u ].xyz + object.nodeUniform35 ) * vec3<f32>( nodeVar7 ) ) ) + ( ( ( cloudColumnTopRead.value[ 0u ].xyz + cloudColumnTopRead.value[ 1u ].xyz ) * vec3<f32>( 0.0091, 0.0152, 0.0185 ) ) * vec3<f32>( nodeVar8 ) ) ) * vec3<f32>( ( object.nodeUniform36 * 1.393 ) ) ) ) + ( cloudColumnTopRead.value[ 0u ].xyz * vec3<f32>( ( nodeVar9 * ( nodeVar197 + ( ( 1.0 - nodeVar197 ) * object.nodeUniform37 ) ) ) ) ) );
		

	}


	if ( ( nodeVar196 > 0.0001 ) ) {

		nodeVar198 = ( nodeVar11 / max( nodeVar196, 0.0001 ) );

	} else {

		nodeVar198 = ( nodeVar1 + 4000.0 );

	}

	nodeVar199 = nodeVar198;
	nodeVar200 = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar201 = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar202 = 1.0;
	nodeVar203 = min( cloudLayerDistance( object.nodeUniform1, nodeVar0.y, object.nodeUniform2 ), 42000.0 );

	if ( ( ( ( nodeVar203 > 1400.0 ) && ( nodeVar0.y > 0.0 ) ) && ( max( object.nodeUniform38, max( object.nodeUniform39, ( ( object.nodeUniform5 - 0.5 ) * object.nodeUniform40 ) ) ) > 0.0 ) ) ) {

		nodeVar204 = dot( nodeVar0, object.nodeUniform6 );
		nodeVar205 = ( object.nodeUniform32 * vec3<f32>( object.nodeUniform33 ) );
		nodeVar206 = ( ( object.nodeUniform6.y > 0.01 ) && ( max( nodeVar205.x, max( nodeVar205.y, nodeVar205.z ) ) > 0.00001 ) );
		nodeVar207 = ( acos( clamp( ( - nodeVar204 ), -1.0, 1.0 ) ) * 0.8952465548919113 );
		nodeVar208 = textureSampleLevel( nodeUniform41, nodeUniform41_sampler, vec2<f32>( min( nodeVar207, 1.0 ), 0.5 ), 0.0 );

		if ( ( nodeVar207 < 1.0 ) ) {

			nodeVar209 = object.nodeUniform42;

		} else {

			nodeVar209 = 0.0;

		}

		nodeVar210 = ( ( ( ( ( nodeVar208.xyz * vec3<f32>( ( ( smoothstep( 0.71875, 0.75, nodeVar207 ) * 0.8 ) + 1.0 ) ) ) * vec3<f32>( nodeVar209 ) ) * vec3<f32>( 1.0 ) ) + vec3<f32>( ( ( min( ( ( 0.4375 / ( pow( max( ( 1.5625 - ( nodeVar204 * 1.5 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ) * 12.566370614359172 ), 8.0 ) * 0.85 ) + 0.15 ) ) ) * vec3<f32>( 0.07957747154594767 ) );
		nodeVar211 = atmoMuTexel( vec3<f32>( 0.0, 1.0, 0.0 ).y, object.nodeUniform43, 512.0 );
		nodeVar212 = atmoBsplineTaps( nodeVar211.x );
		nodeVar213 = ( clamp( nodeVar212.x, nodeVar211.y, nodeVar211.z ) / 512.0 );
		nodeVar214 = ( clamp( nodeVar212.y, nodeVar211.y, nodeVar211.z ) / 512.0 );
		let nodeConst58 = vec2<f32>( nodeVar214, 0.25 );
		nodeVar215 = textureSampleLevel( nodeUniform44, nodeUniform44_sampler, nodeConst58, 0.0 );
		let nodeConst59 = vec2<f32>( nodeVar213, 0.25 );
		nodeVar216 = textureSampleLevel( nodeUniform44, nodeUniform44_sampler, nodeConst59, 0.0 );
		nodeVar217 = mix( nodeVar215, nodeVar216, nodeVar212.z );
		let nodeConst60 = vec2<f32>( nodeVar214, 0.25 );
		nodeVar218 = textureSampleLevel( nodeUniform45, nodeUniform45_sampler, nodeConst60, 0.0 ).xy;
		let nodeConst61 = vec2<f32>( nodeVar213, 0.25 );
		nodeVar219 = textureSampleLevel( nodeUniform45, nodeUniform45_sampler, nodeConst61, 0.0 ).xy;
		nodeVar220 = mix( nodeVar218, nodeVar219, nodeVar212.z );
		nodeVar221 = dot( vec3<f32>( 0.0, 1.0, 0.0 ), object.nodeUniform46 );
		nodeVar222 = atmoMuTexel( vec3<f32>( 0.0, 1.0, 0.0 ).y, object.nodeUniform43, 512.0 );
		nodeVar223 = atmoBsplineTaps( nodeVar222.x );
		nodeVar224 = ( clamp( nodeVar223.x, nodeVar222.y, nodeVar222.z ) / 512.0 );
		nodeVar225 = ( clamp( nodeVar223.y, nodeVar222.y, nodeVar222.z ) / 512.0 );
		let nodeConst62 = vec2<f32>( nodeVar225, 0.75 );
		nodeVar226 = textureSampleLevel( nodeUniform44, nodeUniform44_sampler, nodeConst62, 0.0 );
		let nodeConst63 = vec2<f32>( nodeVar224, 0.75 );
		nodeVar227 = textureSampleLevel( nodeUniform44, nodeUniform44_sampler, nodeConst63, 0.0 );
		nodeVar228 = mix( nodeVar226, nodeVar227, nodeVar223.z );
		let nodeConst64 = vec2<f32>( nodeVar225, 0.75 );
		nodeVar229 = textureSampleLevel( nodeUniform45, nodeUniform45_sampler, nodeConst64, 0.0 ).xy;
		let nodeConst65 = vec2<f32>( nodeVar224, 0.75 );
		nodeVar230 = textureSampleLevel( nodeUniform45, nodeUniform45_sampler, nodeConst65, 0.0 ).xy;
		nodeVar231 = mix( nodeVar229, nodeVar230, nodeVar223.z );
		nodeVar232 = dot( vec3<f32>( 0.0, 1.0, 0.0 ), object.nodeUniform47 );
		nodeVar233 = ( ( ( ( ( ( nodeVar217.xyz * vec3<f32>( atmoSkyRayleighPhase( nodeVar221, object.nodeUniform48 ) ) ) + ( vec3<f32>( nodeVar217.w, nodeVar220.x, nodeVar220.y ) * vec3<f32>( atmoCornetteShanks( nodeVar221, object.nodeUniform49 ) ) ) ) * vec3<f32>( atmoSkyShadow( vec3<f32>( 0.0, 1.0, 0.0 ), object.nodeUniform46, object.nodeUniform50, ( object.nodeUniform51 * 0.017453292519943295 ) ) ) ) * object.nodeUniform52 ) + ( ( ( ( ( nodeVar228.xyz * vec3<f32>( object.nodeUniform53 ) ) * vec3<f32>( atmoSkyRayleighPhase( nodeVar232, object.nodeUniform48 ) ) ) + ( ( vec3<f32>( nodeVar228.w, nodeVar231.x, nodeVar231.y ) * vec3<f32>( object.nodeUniform54 ) ) * vec3<f32>( atmoCornetteShanks( nodeVar232, object.nodeUniform49 ) ) ) ) * vec3<f32>( atmoSkyShadow( vec3<f32>( 0.0, 1.0, 0.0 ), object.nodeUniform47, object.nodeUniform50, ( object.nodeUniform51 * 0.017453292519943295 ) ) ) ) * object.nodeUniform55 ) ) + object.nodeUniform35 );
		nodeVar234 = ( cloudColumnTopRead.value[ 3u ].xyz + object.nodeUniform35 );

		if ( ( object.nodeUniform5 < 0.32 ) ) {

			nodeVar235 = ( object.nodeUniform5 * 1.53125 );

		} else {


			if ( ( object.nodeUniform5 < 0.8 ) ) {

				nodeVar236 = ( ( ( object.nodeUniform5 - 0.32 ) * 0.3541666666666667 ) + 0.49 );

			} else {

				nodeVar236 = ( ( ( object.nodeUniform5 - 0.8 ) * 1.7 ) + 0.66 );

			}

			nodeVar235 = nodeVar236;

		}

		nodeVar237 = smoothstep( 0.7, 0.95, nodeVar235 );
		nodeVar238 = mix( 1.0, 0.3, nodeVar237 );
		nodeVar239 = ( ( mix( nodeVar233, nodeVar234, 0.55 ) * vec3<f32>( 0.34825 ) ) * vec3<f32>( nodeVar238 ) );
		let nodeConst66 = normalize( vec3<f32>( ( nodeVar0.x + 0.00001 ), 0.03, nodeVar0.z ) );
		nodeVar240 = atmoMuTexel( nodeConst66.y, object.nodeUniform43, 512.0 );
		nodeVar241 = atmoBsplineTaps( nodeVar240.x );
		nodeVar242 = ( clamp( nodeVar241.x, nodeVar240.y, nodeVar240.z ) / 512.0 );
		nodeVar243 = ( clamp( nodeVar241.y, nodeVar240.y, nodeVar240.z ) / 512.0 );
		let nodeConst67 = vec2<f32>( nodeVar243, 0.25 );
		nodeVar244 = textureSampleLevel( nodeUniform44, nodeUniform44_sampler, nodeConst67, 0.0 );
		let nodeConst68 = vec2<f32>( nodeVar242, 0.25 );
		nodeVar245 = textureSampleLevel( nodeUniform44, nodeUniform44_sampler, nodeConst68, 0.0 );
		nodeVar246 = mix( nodeVar244, nodeVar245, nodeVar241.z );
		let nodeConst69 = vec2<f32>( nodeVar243, 0.25 );
		nodeVar247 = textureSampleLevel( nodeUniform45, nodeUniform45_sampler, nodeConst69, 0.0 ).xy;
		let nodeConst70 = vec2<f32>( nodeVar242, 0.25 );
		nodeVar248 = textureSampleLevel( nodeUniform45, nodeUniform45_sampler, nodeConst70, 0.0 ).xy;
		nodeVar249 = mix( nodeVar247, nodeVar248, nodeVar241.z );
		nodeVar250 = dot( nodeConst66, object.nodeUniform46 );
		nodeVar251 = atmoMuTexel( nodeConst66.y, object.nodeUniform43, 512.0 );
		nodeVar252 = atmoBsplineTaps( nodeVar251.x );
		nodeVar253 = ( clamp( nodeVar252.x, nodeVar251.y, nodeVar251.z ) / 512.0 );
		nodeVar254 = ( clamp( nodeVar252.y, nodeVar251.y, nodeVar251.z ) / 512.0 );
		let nodeConst71 = vec2<f32>( nodeVar254, 0.75 );
		nodeVar255 = textureSampleLevel( nodeUniform44, nodeUniform44_sampler, nodeConst71, 0.0 );
		let nodeConst72 = vec2<f32>( nodeVar253, 0.75 );
		nodeVar256 = textureSampleLevel( nodeUniform44, nodeUniform44_sampler, nodeConst72, 0.0 );
		nodeVar257 = mix( nodeVar255, nodeVar256, nodeVar252.z );
		let nodeConst73 = vec2<f32>( nodeVar254, 0.75 );
		nodeVar258 = textureSampleLevel( nodeUniform45, nodeUniform45_sampler, nodeConst73, 0.0 ).xy;
		let nodeConst74 = vec2<f32>( nodeVar253, 0.75 );
		nodeVar259 = textureSampleLevel( nodeUniform45, nodeUniform45_sampler, nodeConst74, 0.0 ).xy;
		nodeVar260 = mix( nodeVar258, nodeVar259, nodeVar252.z );
		nodeVar261 = dot( nodeConst66, object.nodeUniform47 );
		nodeVar262 = ( ( ( ( ( ( ( nodeVar246.xyz * vec3<f32>( atmoSkyRayleighPhase( nodeVar250, object.nodeUniform48 ) ) ) + ( vec3<f32>( nodeVar246.w, nodeVar249.x, nodeVar249.y ) * vec3<f32>( atmoCornetteShanks( nodeVar250, object.nodeUniform49 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst66, object.nodeUniform46, object.nodeUniform50, ( object.nodeUniform51 * 0.017453292519943295 ) ) ) ) * object.nodeUniform52 ) + ( ( ( ( ( nodeVar257.xyz * vec3<f32>( object.nodeUniform53 ) ) * vec3<f32>( atmoSkyRayleighPhase( nodeVar261, object.nodeUniform48 ) ) ) + ( ( vec3<f32>( nodeVar257.w, nodeVar260.x, nodeVar260.y ) * vec3<f32>( object.nodeUniform54 ) ) * vec3<f32>( atmoCornetteShanks( nodeVar261, object.nodeUniform49 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst66, object.nodeUniform47, object.nodeUniform50, ( object.nodeUniform51 * 0.017453292519943295 ) ) ) ) * object.nodeUniform55 ) ) + object.nodeUniform35 ) * vec3<f32>( nodeVar238 ) );
		nodeVar263 = atmoMuTexel( nodeVar0.y, object.nodeUniform43, 512.0 );
		nodeVar264 = atmoBsplineTaps( nodeVar263.x );
		nodeVar265 = ( clamp( nodeVar264.x, nodeVar263.y, nodeVar263.z ) / 512.0 );
		nodeVar266 = ( clamp( nodeVar264.y, nodeVar263.y, nodeVar263.z ) / 512.0 );
		let nodeConst75 = vec2<f32>( nodeVar266, 0.25 );
		nodeVar267 = textureSampleLevel( nodeUniform44, nodeUniform44_sampler, nodeConst75, 0.0 );
		let nodeConst76 = vec2<f32>( nodeVar265, 0.25 );
		nodeVar268 = textureSampleLevel( nodeUniform44, nodeUniform44_sampler, nodeConst76, 0.0 );
		nodeVar269 = mix( nodeVar267, nodeVar268, nodeVar264.z );
		let nodeConst77 = vec2<f32>( nodeVar266, 0.25 );
		nodeVar270 = textureSampleLevel( nodeUniform45, nodeUniform45_sampler, nodeConst77, 0.0 ).xy;
		let nodeConst78 = vec2<f32>( nodeVar265, 0.25 );
		nodeVar271 = textureSampleLevel( nodeUniform45, nodeUniform45_sampler, nodeConst78, 0.0 ).xy;
		nodeVar272 = mix( nodeVar270, nodeVar271, nodeVar264.z );
		nodeVar273 = dot( nodeVar0, object.nodeUniform46 );
		nodeVar274 = atmoMuTexel( nodeVar0.y, object.nodeUniform43, 512.0 );
		nodeVar275 = atmoBsplineTaps( nodeVar274.x );
		nodeVar276 = ( clamp( nodeVar275.x, nodeVar274.y, nodeVar274.z ) / 512.0 );
		nodeVar277 = ( clamp( nodeVar275.y, nodeVar274.y, nodeVar274.z ) / 512.0 );
		let nodeConst79 = vec2<f32>( nodeVar277, 0.75 );
		nodeVar278 = textureSampleLevel( nodeUniform44, nodeUniform44_sampler, nodeConst79, 0.0 );
		let nodeConst80 = vec2<f32>( nodeVar276, 0.75 );
		nodeVar279 = textureSampleLevel( nodeUniform44, nodeUniform44_sampler, nodeConst80, 0.0 );
		nodeVar280 = mix( nodeVar278, nodeVar279, nodeVar275.z );
		let nodeConst81 = vec2<f32>( nodeVar277, 0.75 );
		nodeVar281 = textureSampleLevel( nodeUniform45, nodeUniform45_sampler, nodeConst81, 0.0 ).xy;
		let nodeConst82 = vec2<f32>( nodeVar276, 0.75 );
		nodeVar282 = textureSampleLevel( nodeUniform45, nodeUniform45_sampler, nodeConst82, 0.0 ).xy;
		nodeVar283 = mix( nodeVar281, nodeVar282, nodeVar275.z );
		nodeVar284 = dot( nodeVar0, object.nodeUniform47 );
		nodeVar285 = mix( ( ( ( ( ( ( nodeVar269.xyz * vec3<f32>( atmoSkyRayleighPhase( nodeVar273, object.nodeUniform48 ) ) ) + ( vec3<f32>( nodeVar269.w, nodeVar272.x, nodeVar272.y ) * vec3<f32>( atmoCornetteShanks( nodeVar273, object.nodeUniform49 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeVar0, object.nodeUniform46, object.nodeUniform50, ( object.nodeUniform51 * 0.017453292519943295 ) ) ) ) * object.nodeUniform52 ) + ( ( ( ( ( nodeVar280.xyz * vec3<f32>( object.nodeUniform53 ) ) * vec3<f32>( atmoSkyRayleighPhase( nodeVar284, object.nodeUniform48 ) ) ) + ( ( vec3<f32>( nodeVar280.w, nodeVar283.x, nodeVar283.y ) * vec3<f32>( object.nodeUniform54 ) ) * vec3<f32>( atmoCornetteShanks( nodeVar284, object.nodeUniform49 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeVar0, object.nodeUniform47, object.nodeUniform50, ( object.nodeUniform51 * 0.017453292519943295 ) ) ) ) * object.nodeUniform55 ) ) + object.nodeUniform35 ), nodeVar239, nodeVar237 );
		nodeVar286 = ( -0.000033333333333333335 / ( ( nodeVar237 * 5.0 ) + 1.0 ) );
		nodeVar287 = ( nodeVar203 - 700.0 );
		nodeVar288 = ( object.nodeUniform15 * vec2<f32>( object.nodeUniform56 ) );
		nodeVar289 = ( object.nodeUniform16 * 3.2 );
		nodeVar290 = max( object.nodeUniform6.y, 0.03 );

		for ( var i : i32 = 0; i < 16; i ++ ) {


			if ( ( nodeVar202 < 0.01 ) ) {

				break;
				

			}

			nodeVar291 = ( ( pow( ( f32( i ) / 16.0 ), 1.8 ) * nodeVar287 ) + 700.0 );
			nodeVar292 = ( ( ( pow( ( ( f32( i ) + 1.0 ) / 16.0 ), 1.8 ) * nodeVar287 ) + 700.0 ) - nodeVar291 );
			let nodeConst2 = fract( ( sin( dot( vec2<f32>( f32( nodeConst0 ), f32( nodeConst1 ) ), vec2<f32>( 12.9898, 78.233 ) ) ) * 43758.5453 ) );
			nodeVar293 = ( nodeVar291 + ( nodeVar292 * nodeConst2 ) );
			nodeVar294 = ( ( object.nodeUniform1 + ( nodeVar0.y * nodeVar293 ) ) + ( ( ( dot( nodeVar0.xz, nodeVar0.xz ) * nodeVar293 ) * nodeVar293 ) / 12720000.0 ) );
			nodeVar295 = max( ( object.nodeUniform2 - nodeVar294 ), 0.0 );
			nodeVar296 = ( nodeVar0.xz * vec2<f32>( nodeVar293 ) );
			nodeVar297 = ( nodeVar296 - ( nodeVar288 * vec2<f32>( nodeVar295 ) ) );
			nodeVar298 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( ( ( nodeVar297 + object.nodeUniform10 ) + object.nodeUniform11 ) / vec2<f32>( 28672.0 ) ), 0.0 );
			let nodeConst83 = smoothstep( 0.25, 0.45, nodeVar298.x );
			let nodeConst84 = mix( 0.2, 0.095, object.nodeUniform7 );

			if ( ( object.nodeUniform5 < 0.32 ) ) {

				nodeVar299 = ( object.nodeUniform5 * 1.53125 );

			} else {


				if ( ( object.nodeUniform5 < 0.8 ) ) {

					nodeVar300 = ( ( ( object.nodeUniform5 - 0.32 ) * 0.3541666666666667 ) + 0.49 );

				} else {

					nodeVar300 = ( ( ( object.nodeUniform5 - 0.8 ) * 1.7 ) + 0.66 );

				}

				nodeVar299 = nodeVar300;

			}

			let nodeConst85 = ( ( ( nodeVar298.x + nodeVar299 ) - 1.0 ) + ( nodeVar299 * 0.45 ) );
			let nodeConst86 = mix( ( ( smoothstep( 0.0, 0.15, nodeConst85 ) * ( ( smoothstep( 0.45, 0.95, nodeConst85 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst85, object.nodeUniform7 );
			let nodeConst87 = ( ( 1.0 - smoothstep( 0.0f, 0.13f, 0.13f ) ) * mix( 0.0, 0.54, object.nodeUniform7 ) );
			let nodeConst88 = ( smoothstep( ( - nodeConst84 ), nodeConst84, ( nodeConst86 - 0.13 ) ) * smoothstep( ( nodeConst87 - 0.1 ), nodeConst87, nodeVar298.x ) );
			nodeVar301 = max( ( ( object.nodeUniform38 * ( ( ( nodeConst83 * nodeConst83 ) * 0.75 ) + 0.25 ) ) * nodeConst88 ), max( ( ( ( ( smoothstep( 0.2, 0.35, nodeConst86 ) * nodeConst88 ) * ( smoothstep( 0.55, 0.62, nodeVar299 ) * ( 1.0 - smoothstep( 0.7, 0.85, nodeVar299 ) ) ) ) * object.nodeUniform40 ) * 0.4 ), ( ( ( max( ( object.nodeUniform39 - object.nodeUniform38 ), 0.0 ) * smoothstep( 0.12, 0.3, nodeConst86 ) ) * nodeConst88 ) * 0.5 ) ) );

			if ( ( nodeVar301 > 0.003 ) ) {

				nodeVar302 = ( ( nodeVar297 + object.nodeUniform10 ) + object.nodeUniform11 );
				nodeVar303 = ( ( nodeVar294 + nodeVar289 ) / 3822.933333333334 );
				let nodeConst89 = ( nodeVar293 * 0.006135923151542565 );
				nodeVar304 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, vec3<f32>( ( nodeVar302.x / 2048.0 ), ( nodeVar303 / 6.0 ), ( nodeVar302.y / 2048.0 ) ), max( log2( max( ( nodeConst89 * 0.03125 ), 1.0 ) ), 0.0 ) );
				nodeVar305 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, vec3<f32>( ( nodeVar302.x / 512.0 ), nodeVar303, ( nodeVar302.y / 512.0 ) ), max( log2( max( ( nodeConst89 * 0.125 ), 1.0 ) ), 0.0 ) );
				let nodeConst90 = ( ( ( 1.0 - clamp( ( nodeVar301 * 2.5 ), 0.0, 1.0 ) ) * 2600.0 ) - 1500.0 );
				nodeVar306 = ( ( ( nodeVar301 * ( clamp( ( ( nodeVar304.x * 3.0 ) - 1.2 ), 0.0, 1.0 ) * ( ( ( nodeVar305.y * nodeVar305.y ) * 2.6 ) + 0.15 ) ) ) * ( ( smoothstep( nodeConst90, ( nodeConst90 + 1500.0 ), nodeVar294 ) * smoothstep( 0.0, 300.0, nodeVar295 ) ) * smoothstep( 700.0, 1750.0, nodeVar293 ) ) ) * 0.0004 );
				nodeVar307 = 0.0;

				if ( nodeVar206 ) {

					let nodeConst91 = mix( 0.2, 0.095, object.nodeUniform7 );
					nodeVar308 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( ( ( ( nodeVar296 + ( object.nodeUniform6.xz * vec2<f32>( ( ( nodeVar295 + ( object.nodeUniform3 * 0.02 ) ) / nodeVar290 ) ) ) ) + object.nodeUniform10 ) + object.nodeUniform11 ) / vec2<f32>( 28672.0 ) ), 0.0 );

					if ( ( object.nodeUniform5 < 0.32 ) ) {

						nodeVar309 = ( object.nodeUniform5 * 1.53125 );

					} else {


						if ( ( object.nodeUniform5 < 0.8 ) ) {

							nodeVar310 = ( ( ( object.nodeUniform5 - 0.32 ) * 0.3541666666666667 ) + 0.49 );

						} else {

							nodeVar310 = ( ( ( object.nodeUniform5 - 0.8 ) * 1.7 ) + 0.66 );

						}

						nodeVar309 = nodeVar310;

					}

					let nodeConst92 = ( ( ( nodeVar308.x + nodeVar309 ) - 1.0 ) + ( nodeVar309 * 0.45 ) );
					let nodeConst93 = ( ( 1.0 - smoothstep( 0.0f, 0.13f, 0.02f ) ) * mix( 0.0, 0.54, object.nodeUniform7 ) );
					let nodeConst94 = mix( 0.2, 0.095, object.nodeUniform7 );
					nodeVar311 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( ( ( ( nodeVar296 + ( object.nodeUniform6.xz * vec2<f32>( ( ( nodeVar295 + ( object.nodeUniform3 * 0.18 ) ) / nodeVar290 ) ) ) ) + object.nodeUniform10 ) + object.nodeUniform11 ) / vec2<f32>( 28672.0 ) ), 0.0 );

					if ( ( object.nodeUniform5 < 0.32 ) ) {

						nodeVar312 = ( object.nodeUniform5 * 1.53125 );

					} else {


						if ( ( object.nodeUniform5 < 0.8 ) ) {

							nodeVar313 = ( ( ( object.nodeUniform5 - 0.32 ) * 0.3541666666666667 ) + 0.49 );

						} else {

							nodeVar313 = ( ( ( object.nodeUniform5 - 0.8 ) * 1.7 ) + 0.66 );

						}

						nodeVar312 = nodeVar313;

					}

					let nodeConst95 = ( ( ( nodeVar311.x + nodeVar312 ) - 1.0 ) + ( nodeVar312 * 0.45 ) );
					let nodeConst96 = ( ( 1.0 - smoothstep( 0.0f, 0.13f, 0.18f ) ) * mix( 0.0, 0.54, object.nodeUniform7 ) );
					let nodeConst97 = mix( 0.2, 0.095, object.nodeUniform7 );
					nodeVar314 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( ( ( ( nodeVar296 + ( object.nodeUniform6.xz * vec2<f32>( ( ( nodeVar295 + ( object.nodeUniform3 * 0.4 ) ) / nodeVar290 ) ) ) ) + object.nodeUniform10 ) + object.nodeUniform11 ) / vec2<f32>( 28672.0 ) ), 0.0 );

					if ( ( object.nodeUniform5 < 0.32 ) ) {

						nodeVar315 = ( object.nodeUniform5 * 1.53125 );

					} else {


						if ( ( object.nodeUniform5 < 0.8 ) ) {

							nodeVar316 = ( ( ( object.nodeUniform5 - 0.32 ) * 0.3541666666666667 ) + 0.49 );

						} else {

							nodeVar316 = ( ( ( object.nodeUniform5 - 0.8 ) * 1.7 ) + 0.66 );

						}

						nodeVar315 = nodeVar316;

					}

					let nodeConst98 = ( ( ( nodeVar314.x + nodeVar315 ) - 1.0 ) + ( nodeVar315 * 0.45 ) );
					let nodeConst99 = ( ( 1.0 - smoothstep( 0.0f, 0.13f, 0.4f ) ) * mix( 0.0, 0.54, object.nodeUniform7 ) );
					nodeVar307 = exp( ( - ( ( ( ( smoothstep( ( - nodeConst91 ), nodeConst91, ( mix( ( ( smoothstep( 0.0, 0.15, nodeConst92 ) * ( ( smoothstep( 0.45, 0.95, nodeConst92 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst92, object.nodeUniform7 ) - 0.02 ) ) * smoothstep( ( nodeConst93 - 0.1 ), nodeConst93, nodeVar308.x ) ) + ( smoothstep( ( - nodeConst94 ), nodeConst94, ( mix( ( ( smoothstep( 0.0, 0.15, nodeConst95 ) * ( ( smoothstep( 0.45, 0.95, nodeConst95 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst95, object.nodeUniform7 ) - 0.18 ) ) * smoothstep( ( nodeConst96 - 0.1 ), nodeConst96, nodeVar311.x ) ) ) + ( smoothstep( ( - nodeConst97 ), nodeConst97, ( mix( ( ( smoothstep( 0.0, 0.15, nodeConst98 ) * ( ( smoothstep( 0.45, 0.95, nodeConst98 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst98, object.nodeUniform7 ) - 0.4 ) ) * smoothstep( ( nodeConst99 - 0.1 ), nodeConst99, nodeVar314.x ) ) ) * 3.0 ) ) );
					

				}

				nodeVar317 = ( 1.0 - exp( ( - ( nodeVar306 * nodeVar292 ) ) ) );
				nodeVar200 = ( nodeVar200 + ( ( mix( nodeVar285, ( ( ( nodeVar205 * nodeVar210 ) * vec3<f32>( nodeVar307 ) ) + ( ( ( ( nodeVar239 * vec3<f32>( 0.4 ) ) + ( nodeVar262 * vec3<f32>( 0.2 ) ) ) * vec3<f32>( object.nodeUniform36 ) ) + ( object.nodeUniform35 * vec3<f32>( 0.3 ) ) ) ), exp( ( nodeVar293 * nodeVar286 ) ) ) * vec3<f32>( nodeVar202 ) ) * vec3<f32>( nodeVar317 ) ) );
				nodeVar202 = ( nodeVar202 * ( 1.0 - nodeVar317 ) );
				

			}


		}

		

	}

	nodeVar318 = vec4<f32>( 0.0, 0.0, 0.0, 1.0 );

	if ( ( ( object.nodeUniform57 > 0.01 ) && ( nodeVar0.y > 0.0 ) ) ) {

		nodeVar319 = cloudLayerDistance( object.nodeUniform1, nodeVar0.y, object.nodeUniform58 );
		nodeVar320 = ( nodeVar0.xz * vec2<f32>( nodeVar319 ) );
		nodeVar321 = max( ( nodeVar0.y + ( dot( nodeVar0.xz, nodeVar320 ) / 6360000.0 ) ), 0.02 );
		nodeVar322 = normalize( ( nodeVar0.xz + vec2<f32>( 0.000001, 0.0 ) ) );
		nodeVar323 = vec2<f32>( ( ( object.nodeUniform59.x * 0.9781476007338057 ) - ( object.nodeUniform59.y * 0.20791169081775931 ) ), ( ( object.nodeUniform59.y * 0.9781476007338057 ) + ( object.nodeUniform59.x * 0.20791169081775931 ) ) );
		let nodeConst100 = ( nodeVar320 + object.nodeUniform10 );
		nodeVar324 = vec2<f32>( dot( nodeConst100, nodeVar323 ), dot( nodeConst100, vec2<f32>( ( - nodeVar323.y ), nodeVar323.x ) ) );
		let nodeConst101 = ( nodeVar324 + object.nodeUniform60 );
		nodeVar325 = ( vec2<f32>( ( ( nodeConst101.x * 1.0 ) + ( nodeConst101.y * 0.0 ) ), ( ( nodeConst101.y * 1.0 ) - ( nodeConst101.x * 0.0 ) ) ) / vec2<f32>( 40000.0 ) );
		let nodeConst102 = ( vec2<f32>( ( - nodeVar322.y ), nodeVar322.x ) * vec2<f32>( ( nodeVar319 * 0.006135923151542565 ) ) );
		let nodeConst103 = vec2<f32>( dot( nodeConst102, nodeVar323 ), dot( nodeConst102, vec2<f32>( ( - nodeVar323.y ), nodeVar323.x ) ) );
		nodeVar326 = ( vec2<f32>( ( ( nodeConst103.x * 1.0 ) + ( nodeConst103.y * 0.0 ) ), ( ( nodeConst103.y * 1.0 ) - ( nodeConst103.x * 0.0 ) ) ) / vec2<f32>( 40000.0 ) );
		let nodeConst104 = ( nodeVar322 * vec2<f32>( ( ( nodeVar319 * 0.006135923151542565 ) / nodeVar321 ) ) );
		let nodeConst105 = vec2<f32>( dot( nodeConst104, nodeVar323 ), dot( nodeConst104, vec2<f32>( ( - nodeVar323.y ), nodeVar323.x ) ) );
		nodeVar327 = ( vec2<f32>( ( ( nodeConst105.x * 1.0 ) + ( nodeConst105.y * 0.0 ) ), ( ( nodeConst105.y * 1.0 ) - ( nodeConst105.x * 0.0 ) ) ) / vec2<f32>( 40000.0 ) );
		let nodeConst106 = ( length( nodeVar326 ) * 1024.0 );
		let nodeConst107 = ( length( nodeVar327 ) * 1024.0 );

		if ( ( nodeConst106 > nodeConst107 ) ) {

			nodeVar328 = nodeVar326;

		} else {

			nodeVar328 = nodeVar327;

		}

		nodeVar329 = nodeVar328;
		nodeVar330 = max( log2( max( min( nodeConst106, nodeConst107 ), ( max( nodeConst106, nodeConst107 ) / 3.0 ) ) ), 0.0 );
		nodeVar331 = textureSampleLevel( nodeUniform61, nodeUniform61_sampler, ( nodeVar325 + ( nodeVar329 * vec2<f32>( -0.33333333333333337 ) ) ), nodeVar330 ).xy;
		nodeVar332 = textureSampleLevel( nodeUniform61, nodeUniform61_sampler, ( nodeVar325 + ( nodeVar329 * vec2<f32>( 0.0 ) ) ), nodeVar330 ).xy;
		nodeVar333 = textureSampleLevel( nodeUniform61, nodeUniform61_sampler, ( nodeVar325 + ( nodeVar329 * vec2<f32>( 0.33333333333333337 ) ) ), nodeVar330 ).xy;
		nodeVar334 = vec3<f32>( ( ( ( ( vec2<f32>( 0.0, 0.0 ) + nodeVar331 ) + nodeVar332 ) + nodeVar333 ) / vec2<f32>( 3.0 ) ), nodeVar330 );
		let nodeConst108 = ( nodeVar324 + object.nodeUniform62 );
		nodeVar335 = ( vec2<f32>( ( ( nodeConst108.x * 0.8775825618903728 ) + ( nodeConst108.y * 0.479425538604203 ) ), ( ( nodeConst108.y * 0.8775825618903728 ) - ( nodeConst108.x * 0.479425538604203 ) ) ) / vec2<f32>( 92000.0 ) );
		let nodeConst109 = vec2<f32>( dot( nodeConst102, nodeVar323 ), dot( nodeConst102, vec2<f32>( ( - nodeVar323.y ), nodeVar323.x ) ) );
		nodeVar336 = ( vec2<f32>( ( ( nodeConst109.x * 0.8775825618903728 ) + ( nodeConst109.y * 0.479425538604203 ) ), ( ( nodeConst109.y * 0.8775825618903728 ) - ( nodeConst109.x * 0.479425538604203 ) ) ) / vec2<f32>( 92000.0 ) );
		let nodeConst110 = vec2<f32>( dot( nodeConst104, nodeVar323 ), dot( nodeConst104, vec2<f32>( ( - nodeVar323.y ), nodeVar323.x ) ) );
		nodeVar337 = ( vec2<f32>( ( ( nodeConst110.x * 0.8775825618903728 ) + ( nodeConst110.y * 0.479425538604203 ) ), ( ( nodeConst110.y * 0.8775825618903728 ) - ( nodeConst110.x * 0.479425538604203 ) ) ) / vec2<f32>( 92000.0 ) );
		let nodeConst111 = ( length( nodeVar336 ) * 1024.0 );
		let nodeConst112 = ( length( nodeVar337 ) * 1024.0 );

		if ( ( nodeConst111 > nodeConst112 ) ) {

			nodeVar338 = nodeVar336;

		} else {

			nodeVar338 = nodeVar337;

		}

		nodeVar339 = nodeVar338;
		nodeVar340 = max( log2( max( min( nodeConst111, nodeConst112 ), ( max( nodeConst111, nodeConst112 ) / 3.0 ) ) ), 0.0 );
		nodeVar341 = textureSampleLevel( nodeUniform61, nodeUniform61_sampler, ( nodeVar335 + ( nodeVar339 * vec2<f32>( -0.33333333333333337 ) ) ), nodeVar340 ).xy;
		nodeVar342 = textureSampleLevel( nodeUniform61, nodeUniform61_sampler, ( nodeVar335 + ( nodeVar339 * vec2<f32>( 0.0 ) ) ), nodeVar340 ).xy;
		nodeVar343 = textureSampleLevel( nodeUniform61, nodeUniform61_sampler, ( nodeVar335 + ( nodeVar339 * vec2<f32>( 0.33333333333333337 ) ) ), nodeVar340 ).xy;
		nodeVar344 = vec3<f32>( ( ( ( ( vec2<f32>( 0.0, 0.0 ) + nodeVar341 ) + nodeVar342 ) + nodeVar343 ) / vec2<f32>( 3.0 ) ), nodeVar340 );
		nodeVar345 = textureSampleLevel( nodeUniform66, nodeUniform66_sampler, ( ( nodeVar324 + object.nodeUniform67 ) / vec2<f32>( 409600.0 ) ), 0.0 );
		let nodeConst113 = ( ( nodeVar334.x * 0.6 ) + ( nodeVar344.x * 0.4 ) );
		nodeVar346 = ( ( ( ( ( object.nodeUniform57 * object.nodeUniform63 ) * clamp( ( ( smoothstep( object.nodeUniform64, object.nodeUniform65, nodeVar345.x ) - ( ( 1.0 - nodeConst113 ) * object.nodeUniform68 ) ) / ( 1.0 - object.nodeUniform68 ) ), 0.0, 1.0 ) ) * ( ( ( ( nodeVar334.y * 0.6 ) + ( nodeVar344.y * 0.4 ) ) * object.nodeUniform69 ) + ( nodeConst113 * ( 1.0 - object.nodeUniform69 ) ) ) ) * mix( 1.0, object.nodeUniform70, smoothstep( 1.0, 4.0, nodeVar334.z ) ) ) * ( object.nodeUniform71 / max( ( ( nodeVar319 * 0.006135923151542565 ) / nodeVar321 ), object.nodeUniform71 ) ) );
		nodeVar347 = exp( ( ( - nodeVar346 ) / max( nodeVar321, object.nodeUniform72 ) ) );
		nodeVar348 = ( object.nodeUniform58 / 1000.0 );
		nodeVar349 = atmoBsplineTaps( ( ( atmoMuSUnit( object.nodeUniform46.y ) * 88.0 ) + 0.5 ) );
		let nodeConst114 = ( 6360.0 + nodeVar348 );
		nodeVar350 = atmoMuTexel( nodeVar0.y, nodeConst114, 96.0 );
		nodeVar351 = atmoBsplineTaps( nodeVar350.x );
		nodeVar352 = clamp( nodeVar349.x, 0.5, 88.5 );
		nodeVar353 = clamp( nodeVar349.y, 0.5, 88.5 );
		nodeVar354 = ( clamp( nodeVar351.x, nodeVar350.y, nodeVar350.z ) / 96.0 );
		nodeVar355 = ( clamp( nodeVar351.y, nodeVar350.y, nodeVar350.z ) / 96.0 );
		nodeVar356 = ( sqrt( clamp( ( ( nodeConst114 - 6360.0 ) / 100.0 ), 0.0, 1.0 ) ) * 20.0 );
		nodeVar357 = floor( nodeVar356 );
		nodeVar358 = atmoBsplineWeights( ( nodeVar356 - nodeVar357 ) );
		nodeVar359 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
		nodeVar360 = ( clamp( ( nodeVar357 + -1.0 ), 0.0, 20.0 ) * 89.0 );
		let nodeConst115 = vec2<f32>( ( ( nodeVar360 + nodeVar353 ) / 1869.0 ), nodeVar355 );
		nodeVar361 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst115, 0.0 );
		let nodeConst116 = vec2<f32>( ( ( nodeVar360 + nodeVar352 ) / 1869.0 ), nodeVar355 );
		nodeVar362 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst116, 0.0 );
		let nodeConst117 = vec2<f32>( ( ( nodeVar360 + nodeVar353 ) / 1869.0 ), nodeVar354 );
		nodeVar363 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst117, 0.0 );
		let nodeConst118 = vec2<f32>( ( ( nodeVar360 + nodeVar352 ) / 1869.0 ), nodeVar354 );
		nodeVar364 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst118, 0.0 );
		nodeVar359 = ( nodeVar359 + ( mix( mix( nodeVar361, nodeVar362, nodeVar349.z ), mix( nodeVar363, nodeVar364, nodeVar349.z ), nodeVar351.z ) * vec4<f32>( nodeVar358.x ) ) );
		nodeVar365 = ( clamp( ( nodeVar357 + 0.0 ), 0.0, 20.0 ) * 89.0 );
		let nodeConst119 = vec2<f32>( ( ( nodeVar365 + nodeVar353 ) / 1869.0 ), nodeVar355 );
		nodeVar366 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst119, 0.0 );
		let nodeConst120 = vec2<f32>( ( ( nodeVar365 + nodeVar352 ) / 1869.0 ), nodeVar355 );
		nodeVar367 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst120, 0.0 );
		let nodeConst121 = vec2<f32>( ( ( nodeVar365 + nodeVar353 ) / 1869.0 ), nodeVar354 );
		nodeVar368 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst121, 0.0 );
		let nodeConst122 = vec2<f32>( ( ( nodeVar365 + nodeVar352 ) / 1869.0 ), nodeVar354 );
		nodeVar369 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst122, 0.0 );
		nodeVar359 = ( nodeVar359 + ( mix( mix( nodeVar366, nodeVar367, nodeVar349.z ), mix( nodeVar368, nodeVar369, nodeVar349.z ), nodeVar351.z ) * vec4<f32>( nodeVar358.y ) ) );
		nodeVar370 = ( clamp( ( nodeVar357 + 1.0 ), 0.0, 20.0 ) * 89.0 );
		let nodeConst123 = vec2<f32>( ( ( nodeVar370 + nodeVar353 ) / 1869.0 ), nodeVar355 );
		nodeVar371 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst123, 0.0 );
		let nodeConst124 = vec2<f32>( ( ( nodeVar370 + nodeVar352 ) / 1869.0 ), nodeVar355 );
		nodeVar372 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst124, 0.0 );
		let nodeConst125 = vec2<f32>( ( ( nodeVar370 + nodeVar353 ) / 1869.0 ), nodeVar354 );
		nodeVar373 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst125, 0.0 );
		let nodeConst126 = vec2<f32>( ( ( nodeVar370 + nodeVar352 ) / 1869.0 ), nodeVar354 );
		nodeVar374 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst126, 0.0 );
		nodeVar359 = ( nodeVar359 + ( mix( mix( nodeVar371, nodeVar372, nodeVar349.z ), mix( nodeVar373, nodeVar374, nodeVar349.z ), nodeVar351.z ) * vec4<f32>( nodeVar358.z ) ) );
		nodeVar375 = ( clamp( ( nodeVar357 + 2.0 ), 0.0, 20.0 ) * 89.0 );
		let nodeConst127 = vec2<f32>( ( ( nodeVar375 + nodeVar353 ) / 1869.0 ), nodeVar355 );
		nodeVar376 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst127, 0.0 );
		let nodeConst128 = vec2<f32>( ( ( nodeVar375 + nodeVar352 ) / 1869.0 ), nodeVar355 );
		nodeVar377 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst128, 0.0 );
		let nodeConst129 = vec2<f32>( ( ( nodeVar375 + nodeVar353 ) / 1869.0 ), nodeVar354 );
		nodeVar378 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst129, 0.0 );
		let nodeConst130 = vec2<f32>( ( ( nodeVar375 + nodeVar352 ) / 1869.0 ), nodeVar354 );
		nodeVar379 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst130, 0.0 );
		nodeVar359 = ( nodeVar359 + ( mix( mix( nodeVar376, nodeVar377, nodeVar349.z ), mix( nodeVar378, nodeVar379, nodeVar349.z ), nodeVar351.z ) * vec4<f32>( nodeVar358.w ) ) );
		nodeVar380 = nodeVar359;
		nodeVar381 = atmoBsplineTaps( ( ( atmoMuSUnit( object.nodeUniform46.y ) * 88.0 ) + 0.5 ) );
		nodeVar382 = atmoMuTexel( nodeVar0.y, nodeConst114, 96.0 );
		nodeVar383 = atmoBsplineTaps( nodeVar382.x );
		nodeVar384 = clamp( nodeVar381.x, 0.5, 88.5 );
		nodeVar385 = clamp( nodeVar381.y, 0.5, 88.5 );
		nodeVar386 = ( clamp( nodeVar383.x, nodeVar382.y, nodeVar382.z ) / 96.0 );
		nodeVar387 = ( clamp( nodeVar383.y, nodeVar382.y, nodeVar382.z ) / 96.0 );
		nodeVar388 = ( sqrt( clamp( ( ( nodeConst114 - 6360.0 ) / 100.0 ), 0.0, 1.0 ) ) * 20.0 );
		nodeVar389 = floor( nodeVar388 );
		nodeVar390 = atmoBsplineWeights( ( nodeVar388 - nodeVar389 ) );
		nodeVar391 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
		nodeVar392 = ( clamp( ( nodeVar389 + -1.0 ), 0.0, 20.0 ) * 89.0 );
		let nodeConst131 = vec2<f32>( ( ( nodeVar392 + nodeVar385 ) / 1869.0 ), nodeVar387 );
		nodeVar393 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst131, 0.0 ).xy;
		let nodeConst132 = vec2<f32>( ( ( nodeVar392 + nodeVar384 ) / 1869.0 ), nodeVar387 );
		nodeVar394 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst132, 0.0 ).xy;
		let nodeConst133 = vec2<f32>( ( ( nodeVar392 + nodeVar385 ) / 1869.0 ), nodeVar386 );
		nodeVar395 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst133, 0.0 ).xy;
		let nodeConst134 = vec2<f32>( ( ( nodeVar392 + nodeVar384 ) / 1869.0 ), nodeVar386 );
		nodeVar396 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst134, 0.0 ).xy;
		nodeVar391 = ( nodeVar391 + vec4<f32>( vec3<f32>( ( mix( mix( nodeVar393, nodeVar394, nodeVar381.z ), mix( nodeVar395, nodeVar396, nodeVar381.z ), nodeVar383.z ) * vec2<f32>( nodeVar390.x ) ), 0.0 ), 1.0 ) );
		nodeVar397 = ( clamp( ( nodeVar389 + 0.0 ), 0.0, 20.0 ) * 89.0 );
		let nodeConst135 = vec2<f32>( ( ( nodeVar397 + nodeVar385 ) / 1869.0 ), nodeVar387 );
		nodeVar398 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst135, 0.0 ).xy;
		let nodeConst136 = vec2<f32>( ( ( nodeVar397 + nodeVar384 ) / 1869.0 ), nodeVar387 );
		nodeVar399 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst136, 0.0 ).xy;
		let nodeConst137 = vec2<f32>( ( ( nodeVar397 + nodeVar385 ) / 1869.0 ), nodeVar386 );
		nodeVar400 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst137, 0.0 ).xy;
		let nodeConst138 = vec2<f32>( ( ( nodeVar397 + nodeVar384 ) / 1869.0 ), nodeVar386 );
		nodeVar401 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst138, 0.0 ).xy;
		nodeVar391 = ( nodeVar391 + vec4<f32>( vec3<f32>( ( mix( mix( nodeVar398, nodeVar399, nodeVar381.z ), mix( nodeVar400, nodeVar401, nodeVar381.z ), nodeVar383.z ) * vec2<f32>( nodeVar390.y ) ), 0.0 ), 1.0 ) );
		nodeVar402 = ( clamp( ( nodeVar389 + 1.0 ), 0.0, 20.0 ) * 89.0 );
		let nodeConst139 = vec2<f32>( ( ( nodeVar402 + nodeVar385 ) / 1869.0 ), nodeVar387 );
		nodeVar403 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst139, 0.0 ).xy;
		let nodeConst140 = vec2<f32>( ( ( nodeVar402 + nodeVar384 ) / 1869.0 ), nodeVar387 );
		nodeVar404 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst140, 0.0 ).xy;
		let nodeConst141 = vec2<f32>( ( ( nodeVar402 + nodeVar385 ) / 1869.0 ), nodeVar386 );
		nodeVar405 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst141, 0.0 ).xy;
		let nodeConst142 = vec2<f32>( ( ( nodeVar402 + nodeVar384 ) / 1869.0 ), nodeVar386 );
		nodeVar406 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst142, 0.0 ).xy;
		nodeVar391 = ( nodeVar391 + vec4<f32>( vec3<f32>( ( mix( mix( nodeVar403, nodeVar404, nodeVar381.z ), mix( nodeVar405, nodeVar406, nodeVar381.z ), nodeVar383.z ) * vec2<f32>( nodeVar390.z ) ), 0.0 ), 1.0 ) );
		nodeVar407 = ( clamp( ( nodeVar389 + 2.0 ), 0.0, 20.0 ) * 89.0 );
		let nodeConst143 = vec2<f32>( ( ( nodeVar407 + nodeVar385 ) / 1869.0 ), nodeVar387 );
		nodeVar408 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst143, 0.0 ).xy;
		let nodeConst144 = vec2<f32>( ( ( nodeVar407 + nodeVar384 ) / 1869.0 ), nodeVar387 );
		nodeVar409 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst144, 0.0 ).xy;
		let nodeConst145 = vec2<f32>( ( ( nodeVar407 + nodeVar385 ) / 1869.0 ), nodeVar386 );
		nodeVar410 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst145, 0.0 ).xy;
		let nodeConst146 = vec2<f32>( ( ( nodeVar407 + nodeVar384 ) / 1869.0 ), nodeVar386 );
		nodeVar411 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst146, 0.0 ).xy;
		nodeVar391 = ( nodeVar391 + vec4<f32>( vec3<f32>( ( mix( mix( nodeVar408, nodeVar409, nodeVar381.z ), mix( nodeVar410, nodeVar411, nodeVar381.z ), nodeVar383.z ) * vec2<f32>( nodeVar390.w ) ), 0.0 ), 1.0 ) );
		nodeVar412 = nodeVar391;
		nodeVar413 = atmoBsplineTaps( ( ( atmoMuSUnit( object.nodeUniform47.y ) * 88.0 ) + 0.5 ) );
		let nodeConst147 = ( 6360.0 + nodeVar348 );
		nodeVar414 = atmoMuTexel( nodeVar0.y, nodeConst147, 96.0 );
		nodeVar415 = atmoBsplineTaps( nodeVar414.x );
		nodeVar416 = clamp( nodeVar413.x, 0.5, 88.5 );
		nodeVar417 = clamp( nodeVar413.y, 0.5, 88.5 );
		nodeVar418 = ( clamp( nodeVar415.x, nodeVar414.y, nodeVar414.z ) / 96.0 );
		nodeVar419 = ( clamp( nodeVar415.y, nodeVar414.y, nodeVar414.z ) / 96.0 );
		nodeVar420 = ( sqrt( clamp( ( ( nodeConst147 - 6360.0 ) / 100.0 ), 0.0, 1.0 ) ) * 20.0 );
		nodeVar421 = floor( nodeVar420 );
		nodeVar422 = atmoBsplineWeights( ( nodeVar420 - nodeVar421 ) );
		nodeVar423 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
		nodeVar424 = ( clamp( ( nodeVar421 + -1.0 ), 0.0, 20.0 ) * 89.0 );
		let nodeConst148 = vec2<f32>( ( ( nodeVar424 + nodeVar417 ) / 1869.0 ), nodeVar419 );
		nodeVar425 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst148, 0.0 );
		let nodeConst149 = vec2<f32>( ( ( nodeVar424 + nodeVar416 ) / 1869.0 ), nodeVar419 );
		nodeVar426 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst149, 0.0 );
		let nodeConst150 = vec2<f32>( ( ( nodeVar424 + nodeVar417 ) / 1869.0 ), nodeVar418 );
		nodeVar427 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst150, 0.0 );
		let nodeConst151 = vec2<f32>( ( ( nodeVar424 + nodeVar416 ) / 1869.0 ), nodeVar418 );
		nodeVar428 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst151, 0.0 );
		nodeVar423 = ( nodeVar423 + ( mix( mix( nodeVar425, nodeVar426, nodeVar413.z ), mix( nodeVar427, nodeVar428, nodeVar413.z ), nodeVar415.z ) * vec4<f32>( nodeVar422.x ) ) );
		nodeVar429 = ( clamp( ( nodeVar421 + 0.0 ), 0.0, 20.0 ) * 89.0 );
		let nodeConst152 = vec2<f32>( ( ( nodeVar429 + nodeVar417 ) / 1869.0 ), nodeVar419 );
		nodeVar430 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst152, 0.0 );
		let nodeConst153 = vec2<f32>( ( ( nodeVar429 + nodeVar416 ) / 1869.0 ), nodeVar419 );
		nodeVar431 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst153, 0.0 );
		let nodeConst154 = vec2<f32>( ( ( nodeVar429 + nodeVar417 ) / 1869.0 ), nodeVar418 );
		nodeVar432 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst154, 0.0 );
		let nodeConst155 = vec2<f32>( ( ( nodeVar429 + nodeVar416 ) / 1869.0 ), nodeVar418 );
		nodeVar433 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst155, 0.0 );
		nodeVar423 = ( nodeVar423 + ( mix( mix( nodeVar430, nodeVar431, nodeVar413.z ), mix( nodeVar432, nodeVar433, nodeVar413.z ), nodeVar415.z ) * vec4<f32>( nodeVar422.y ) ) );
		nodeVar434 = ( clamp( ( nodeVar421 + 1.0 ), 0.0, 20.0 ) * 89.0 );
		let nodeConst156 = vec2<f32>( ( ( nodeVar434 + nodeVar417 ) / 1869.0 ), nodeVar419 );
		nodeVar435 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst156, 0.0 );
		let nodeConst157 = vec2<f32>( ( ( nodeVar434 + nodeVar416 ) / 1869.0 ), nodeVar419 );
		nodeVar436 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst157, 0.0 );
		let nodeConst158 = vec2<f32>( ( ( nodeVar434 + nodeVar417 ) / 1869.0 ), nodeVar418 );
		nodeVar437 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst158, 0.0 );
		let nodeConst159 = vec2<f32>( ( ( nodeVar434 + nodeVar416 ) / 1869.0 ), nodeVar418 );
		nodeVar438 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst159, 0.0 );
		nodeVar423 = ( nodeVar423 + ( mix( mix( nodeVar435, nodeVar436, nodeVar413.z ), mix( nodeVar437, nodeVar438, nodeVar413.z ), nodeVar415.z ) * vec4<f32>( nodeVar422.z ) ) );
		nodeVar439 = ( clamp( ( nodeVar421 + 2.0 ), 0.0, 20.0 ) * 89.0 );
		let nodeConst160 = vec2<f32>( ( ( nodeVar439 + nodeVar417 ) / 1869.0 ), nodeVar419 );
		nodeVar440 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst160, 0.0 );
		let nodeConst161 = vec2<f32>( ( ( nodeVar439 + nodeVar416 ) / 1869.0 ), nodeVar419 );
		nodeVar441 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst161, 0.0 );
		let nodeConst162 = vec2<f32>( ( ( nodeVar439 + nodeVar417 ) / 1869.0 ), nodeVar418 );
		nodeVar442 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst162, 0.0 );
		let nodeConst163 = vec2<f32>( ( ( nodeVar439 + nodeVar416 ) / 1869.0 ), nodeVar418 );
		nodeVar443 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst163, 0.0 );
		nodeVar423 = ( nodeVar423 + ( mix( mix( nodeVar440, nodeVar441, nodeVar413.z ), mix( nodeVar442, nodeVar443, nodeVar413.z ), nodeVar415.z ) * vec4<f32>( nodeVar422.w ) ) );
		nodeVar444 = nodeVar423;
		nodeVar445 = atmoBsplineTaps( ( ( atmoMuSUnit( object.nodeUniform47.y ) * 88.0 ) + 0.5 ) );
		nodeVar446 = atmoMuTexel( nodeVar0.y, nodeConst147, 96.0 );
		nodeVar447 = atmoBsplineTaps( nodeVar446.x );
		nodeVar448 = clamp( nodeVar445.x, 0.5, 88.5 );
		nodeVar449 = clamp( nodeVar445.y, 0.5, 88.5 );
		nodeVar450 = ( clamp( nodeVar447.x, nodeVar446.y, nodeVar446.z ) / 96.0 );
		nodeVar451 = ( clamp( nodeVar447.y, nodeVar446.y, nodeVar446.z ) / 96.0 );
		nodeVar452 = ( sqrt( clamp( ( ( nodeConst147 - 6360.0 ) / 100.0 ), 0.0, 1.0 ) ) * 20.0 );
		nodeVar453 = floor( nodeVar452 );
		nodeVar454 = atmoBsplineWeights( ( nodeVar452 - nodeVar453 ) );
		nodeVar455 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
		nodeVar456 = ( clamp( ( nodeVar453 + -1.0 ), 0.0, 20.0 ) * 89.0 );
		let nodeConst164 = vec2<f32>( ( ( nodeVar456 + nodeVar449 ) / 1869.0 ), nodeVar451 );
		nodeVar457 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst164, 0.0 ).xy;
		let nodeConst165 = vec2<f32>( ( ( nodeVar456 + nodeVar448 ) / 1869.0 ), nodeVar451 );
		nodeVar458 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst165, 0.0 ).xy;
		let nodeConst166 = vec2<f32>( ( ( nodeVar456 + nodeVar449 ) / 1869.0 ), nodeVar450 );
		nodeVar459 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst166, 0.0 ).xy;
		let nodeConst167 = vec2<f32>( ( ( nodeVar456 + nodeVar448 ) / 1869.0 ), nodeVar450 );
		nodeVar460 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst167, 0.0 ).xy;
		nodeVar455 = ( nodeVar455 + vec4<f32>( vec3<f32>( ( mix( mix( nodeVar457, nodeVar458, nodeVar445.z ), mix( nodeVar459, nodeVar460, nodeVar445.z ), nodeVar447.z ) * vec2<f32>( nodeVar454.x ) ), 0.0 ), 1.0 ) );
		nodeVar461 = ( clamp( ( nodeVar453 + 0.0 ), 0.0, 20.0 ) * 89.0 );
		let nodeConst168 = vec2<f32>( ( ( nodeVar461 + nodeVar449 ) / 1869.0 ), nodeVar451 );
		nodeVar462 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst168, 0.0 ).xy;
		let nodeConst169 = vec2<f32>( ( ( nodeVar461 + nodeVar448 ) / 1869.0 ), nodeVar451 );
		nodeVar463 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst169, 0.0 ).xy;
		let nodeConst170 = vec2<f32>( ( ( nodeVar461 + nodeVar449 ) / 1869.0 ), nodeVar450 );
		nodeVar464 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst170, 0.0 ).xy;
		let nodeConst171 = vec2<f32>( ( ( nodeVar461 + nodeVar448 ) / 1869.0 ), nodeVar450 );
		nodeVar465 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst171, 0.0 ).xy;
		nodeVar455 = ( nodeVar455 + vec4<f32>( vec3<f32>( ( mix( mix( nodeVar462, nodeVar463, nodeVar445.z ), mix( nodeVar464, nodeVar465, nodeVar445.z ), nodeVar447.z ) * vec2<f32>( nodeVar454.y ) ), 0.0 ), 1.0 ) );
		nodeVar466 = ( clamp( ( nodeVar453 + 1.0 ), 0.0, 20.0 ) * 89.0 );
		let nodeConst172 = vec2<f32>( ( ( nodeVar466 + nodeVar449 ) / 1869.0 ), nodeVar451 );
		nodeVar467 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst172, 0.0 ).xy;
		let nodeConst173 = vec2<f32>( ( ( nodeVar466 + nodeVar448 ) / 1869.0 ), nodeVar451 );
		nodeVar468 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst173, 0.0 ).xy;
		let nodeConst174 = vec2<f32>( ( ( nodeVar466 + nodeVar449 ) / 1869.0 ), nodeVar450 );
		nodeVar469 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst174, 0.0 ).xy;
		let nodeConst175 = vec2<f32>( ( ( nodeVar466 + nodeVar448 ) / 1869.0 ), nodeVar450 );
		nodeVar470 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst175, 0.0 ).xy;
		nodeVar455 = ( nodeVar455 + vec4<f32>( vec3<f32>( ( mix( mix( nodeVar467, nodeVar468, nodeVar445.z ), mix( nodeVar469, nodeVar470, nodeVar445.z ), nodeVar447.z ) * vec2<f32>( nodeVar454.z ) ), 0.0 ), 1.0 ) );
		nodeVar471 = ( clamp( ( nodeVar453 + 2.0 ), 0.0, 20.0 ) * 89.0 );
		let nodeConst176 = vec2<f32>( ( ( nodeVar471 + nodeVar449 ) / 1869.0 ), nodeVar451 );
		nodeVar472 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst176, 0.0 ).xy;
		let nodeConst177 = vec2<f32>( ( ( nodeVar471 + nodeVar448 ) / 1869.0 ), nodeVar451 );
		nodeVar473 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst177, 0.0 ).xy;
		let nodeConst178 = vec2<f32>( ( ( nodeVar471 + nodeVar449 ) / 1869.0 ), nodeVar450 );
		nodeVar474 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst178, 0.0 ).xy;
		let nodeConst179 = vec2<f32>( ( ( nodeVar471 + nodeVar448 ) / 1869.0 ), nodeVar450 );
		nodeVar475 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst179, 0.0 ).xy;
		nodeVar455 = ( nodeVar455 + vec4<f32>( vec3<f32>( ( mix( mix( nodeVar472, nodeVar473, nodeVar445.z ), mix( nodeVar474, nodeVar475, nodeVar445.z ), nodeVar447.z ) * vec2<f32>( nodeVar454.w ) ), 0.0 ), 1.0 ) );
		nodeVar476 = nodeVar455;
		nodeVar477 = ( 0.2775000000000001 / ( pow( max( ( 1.7225 - ( object.nodeUniform75 * 1.7 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) );
		nodeVar478 = ( asin( clamp( object.nodeUniform46.y, -1.0, 1.0 ) ) + ( dot( nodeVar320, ( object.nodeUniform46.xz / vec2<f32>( max( length( object.nodeUniform46.xz ), 0.0001 ) ) ) ) / object.nodeUniform76 ) );
		nodeVar479 = ( 6360.0 + nodeVar348 );
		nodeVar480 = exp( ( ( ( - nodeVar346 ) / max( object.nodeUniform46.y, 0.1 ) ) * 0.5 ) );
		nodeVar481 = dot( nodeVar0, object.nodeUniform46 );
		nodeVar482 = exp( ( ( ( - nodeVar346 ) / max( object.nodeUniform47.y, 0.1 ) ) * 0.5 ) );
		nodeVar483 = dot( nodeVar0, object.nodeUniform47 );
		let nodeConst180 = max( nodeVar348, 0.0 );
		nodeVar484 = atmoMuTexel( nodeVar0.y, ( nodeConst180 + 6360.0 ), 256.0 );
		let nodeConst181 = max( nodeVar348, 0.0 );
		nodeVar485 = atmoMuTexel( nodeVar0.y, ( nodeConst181 + 6360.0 ), 256.0 );
		let nodeConst182 = atmoTransmittanceUV( nodeVar479, max( sin( clamp( nodeVar478, -1.5707963267948966, 1.5707963267948966 ) ), ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar479 * nodeVar479 ) ) ), 0.0 ) ) ) + 0.0001 ) ) );
		nodeVar486 = textureSampleLevel( nodeUniform77, nodeUniform77_sampler, nodeConst182, 0.0 );
		let nodeConst183 = ( ( nodeVar486.xyz * object.nodeUniform78 ) * vec3<f32>( smoothstep( 0.0, ( object.nodeUniform79 * 0.017453292519943295 ), ( ( nodeVar478 + acos( ( 6360000.0 / ( object.nodeUniform58 + 6360000.0 ) ) ) ) + 0.00935 ) ) ) );
		let nodeConst184 = ( vec3<f32>( nodeVar444.w, nodeVar476.x, nodeVar476.y ) * vec3<f32>( object.nodeUniform54 ) );
		let nodeConst185 = mix( nodeConst184, vec3<f32>( dot( nodeConst184, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform80 );
		let nodeConst186 = ( nodeVar380.xyz * vec3<f32>( atmoSkyRayleighPhase( dot( nodeVar0, object.nodeUniform46 ), object.nodeUniform48 ) ) );
		let nodeConst187 = vec2<f32>( ( clamp( nodeVar484.x, nodeVar484.y, nodeVar484.z ) / 256.0 ), ( ( clamp( ( ( sqrt( sqrt( clamp( ( ( nodeConst180 - 0.002 ) / ( object.nodeUniform86 - 0.002 ) ), 0.0, 1.0 ) ) ) * 31.0 ) + 0.5 ), 0.5, 31.5 ) + 0.0 ) / 64.0 ) );
		nodeVar487 = textureSampleLevel( nodeUniform85, nodeUniform85_sampler, nodeConst187, 0.0 ).x;
		let nodeConst188 = ( ( nodeVar444.xyz * vec3<f32>( object.nodeUniform53 ) ) * vec3<f32>( atmoSkyRayleighPhase( dot( nodeVar0, object.nodeUniform47 ), object.nodeUniform48 ) ) );
		let nodeConst189 = vec2<f32>( ( clamp( nodeVar485.x, nodeVar485.y, nodeVar485.z ) / 256.0 ), ( ( clamp( ( ( sqrt( sqrt( clamp( ( ( nodeConst181 - 0.002 ) / ( object.nodeUniform86 - 0.002 ) ), 0.0, 1.0 ) ) ) * 31.0 ) + 0.5 ), 0.5, 31.5 ) + 32.0 ) / 64.0 ) );
		nodeVar488 = textureSampleLevel( nodeUniform85, nodeUniform85_sampler, nodeConst189, 0.0 ).x;
		nodeVar318 = vec4<f32>( ( ( ( ( ( mix( nodeConst183, vec3<f32>( dot( nodeConst183, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform80 ) * vec3<f32>( ( mix( ( ( 0.9775 / ( pow( max( ( 1.0225 - ( nodeVar481 * -0.3 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ) * 2.16 ), min( ( 0.2775000000000001 / ( pow( max( ( 1.7225 - ( nodeVar481 * 1.7 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ), nodeVar477 ), smoothstep( 0.0, 1.0, ( nodeVar480 * nodeVar347 ) ) ) * nodeVar480 ) ) ) + ( ( nodeConst185 / vec3<f32>( max( dot( nodeConst185, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), 1e-20 ) ) ) * vec3<f32>( ( object.nodeUniform81 * ( mix( ( ( 0.9775 / ( pow( max( ( 1.0225 - ( nodeVar483 * -0.3 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ) * 2.16 ), min( ( 0.2775000000000001 / ( pow( max( ( 1.7225 - ( nodeVar483 * 1.7 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ), nodeVar477 ), smoothstep( 0.0, 1.0, ( nodeVar482 * nodeVar347 ) ) ) * nodeVar482 ) ) ) ) ) * object.nodeUniform82 ) + ( ( ( ( ( ( mix( nodeConst186, vec3<f32>( dot( nodeConst186, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform83 ) * vec3<f32>( ( ( atmoLitShare( nodeConst180, nodeVar0, object.nodeUniform46 ) + object.nodeUniform84 ) / max( ( nodeVar487 + object.nodeUniform84 ), 0.000001 ) ) ) ) * object.nodeUniform52 ) + ( ( mix( nodeConst188, vec3<f32>( dot( nodeConst188, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform83 ) * vec3<f32>( ( ( atmoLitShare( nodeConst181, nodeVar0, object.nodeUniform47 ) + object.nodeUniform84 ) / max( ( nodeVar488 + object.nodeUniform84 ), 0.000001 ) ) ) ) * object.nodeUniform55 ) ) + object.nodeUniform35 ) * vec3<f32>( ( object.nodeUniform87 * object.nodeUniform36 ) ) ) * object.nodeUniform88 ) ) * vec3<f32>( ( 1.0 - nodeVar347 ) ) ), nodeVar347 );
		

	}

	// Far-field artistic aerial fade: preserve nearby clouds, but do not let
	// long grazing rays turn the periodic weather field into a dense carpet.
	// Scale premultiplied radiance and opacity together to preserve compositing.
	let distantVisibility = exp2(-max(nodeVar1 - 35000.0, 0.0) / 20000.0);
	nodeVar3 = nodeVar3 * distantVisibility;
	nodeVar10 = 1.0 - (1.0 - nodeVar10) * distantVisibility;
	// Cheap continuation of the cloud layer beyond the useful detailed march.
	// Optical depth, rather than linear coverage, makes the veil visible even
	// for fair-weather presets. Begin the transition before the hard limit.
	let veilStart = min(cloudLimit - 20000.0, 45000.0);
	let veilEnd = min(cloudLimit, 100000.0);
	let veilLength = max(cloudShellExit - max(nodeVar1, veilStart), 0.0);
	let veilOpticalDepth = clamp(object.nodeUniform5, 0.0, 1.0) * veilLength / 10000.0;
	let horizonStrength = clamp(object.engineHorizonCloud, 0.0, 1.0)
	    * (1.0 - exp(-veilOpticalDepth))
	    * smoothstep(veilStart, veilEnd, nodeVar1)
	    * smoothstep(-0.003, 0.0, nodeVar0.y);
	let horizonColor = max((cloudColumnTopRead.value[1u].xyz + object.nodeUniform35) * object.nodeUniform36 * 1.393, vec3<f32>(0.0));
	// Add radiance behind the detailed clouds without inventing opacity or depth.
	// The sky, including sun/moon glow, retains its existing transmittance.
	let horizonWeight = nodeVar10 * horizonStrength;
	nodeVar3 = nodeVar3 + horizonColor * horizonWeight;
	let nodeConst190 = vec4<f32>( nodeVar200, nodeVar202 );
	let nodeConst191 = vec4<f32>( nodeVar3, clamp( ( ( nodeVar10 - 0.003 ) / 0.997 ), 0.0, 1.0 ) );
	let nodeConst192 = vec4<f32>( ( nodeConst191.xyz + ( nodeVar318.xyz * vec3<f32>( nodeConst191.w ) ) ), ( nodeConst191.w * nodeVar318.w ) );
	let nodeConst193 = vec4<f32>( ( nodeConst190.xyz + ( nodeConst192.xyz * vec3<f32>( nodeConst190.w ) ) ), ( nodeConst190.w * nodeConst192.w ) );
	textureStore( nodeUniform89, vec2<u32>( vec2<i32>( i32( nodeConst0 ), i32( nodeConst1 ) ) ), vec4<f32>( min( ( ( nodeConst193.xyz * vec3<f32>( object.nodeUniform90 ) ) * vec3<f32>( object.nodeUniform91 ) ), vec3<f32>( 32768.0, 32768.0, 32768.0 ) ), nodeConst193.w ) );

	

}
