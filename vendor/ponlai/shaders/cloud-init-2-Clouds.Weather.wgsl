// Three.js r187 - Node System

// directives


// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms
@binding( 0 ) @group( 0 ) var nodeUniform0 : texture_storage_2d<rgba8unorm, write>;

struct objectStruct {
	nodeUniform1 : u32
};
@binding( 1 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec2<f32>;
var<private> nodeVar1 : vec3<f32>;
var<private> nodeVar2 : vec3<f32>;
var<private> nodeVar3 : vec3<f32>;
var<private> nodeVar4 : u32;
var<private> nodeVar5 : u32;
var<private> nodeVar6 : u32;
var<private> nodeVar7 : u32;
var<private> nodeVar8 : u32;
var<private> nodeVar9 : u32;
var<private> nodeVar10 : u32;
var<private> nodeVar11 : u32;
var<private> nodeVar12 : u32;
var<private> nodeVar13 : u32;
var<private> nodeVar14 : u32;
var<private> nodeVar15 : u32;
var<private> nodeVar16 : u32;
var<private> nodeVar17 : u32;
var<private> nodeVar18 : u32;
var<private> nodeVar19 : u32;
var<private> nodeVar20 : u32;
var<private> nodeVar21 : u32;
var<private> nodeVar22 : u32;
var<private> nodeVar23 : u32;
var<private> nodeVar24 : u32;
var<private> nodeVar25 : u32;
var<private> nodeVar26 : u32;
var<private> nodeVar27 : u32;
var<private> nodeVar28 : u32;
var<private> nodeVar29 : u32;
var<private> nodeVar30 : u32;
var<private> nodeVar31 : u32;
var<private> nodeVar32 : u32;
var<private> nodeVar33 : u32;
var<private> nodeVar34 : u32;
var<private> nodeVar35 : u32;
var<private> nodeVar36 : vec3<f32>;
var<private> nodeVar37 : vec3<f32>;
var<private> nodeVar38 : vec3<f32>;
var<private> nodeVar39 : u32;
var<private> nodeVar40 : u32;
var<private> nodeVar41 : u32;
var<private> nodeVar42 : u32;
var<private> nodeVar43 : u32;
var<private> nodeVar44 : u32;
var<private> nodeVar45 : u32;
var<private> nodeVar46 : u32;
var<private> nodeVar47 : u32;
var<private> nodeVar48 : u32;
var<private> nodeVar49 : u32;
var<private> nodeVar50 : u32;
var<private> nodeVar51 : u32;
var<private> nodeVar52 : u32;
var<private> nodeVar53 : u32;
var<private> nodeVar54 : u32;
var<private> nodeVar55 : u32;
var<private> nodeVar56 : u32;
var<private> nodeVar57 : u32;
var<private> nodeVar58 : u32;
var<private> nodeVar59 : u32;
var<private> nodeVar60 : u32;
var<private> nodeVar61 : u32;
var<private> nodeVar62 : u32;
var<private> nodeVar63 : u32;
var<private> nodeVar64 : u32;
var<private> nodeVar65 : u32;
var<private> nodeVar66 : u32;
var<private> nodeVar67 : u32;
var<private> nodeVar68 : u32;
var<private> nodeVar69 : u32;
var<private> nodeVar70 : u32;
var<private> nodeVar71 : vec3<f32>;
var<private> nodeVar72 : vec3<f32>;
var<private> nodeVar73 : vec3<f32>;
var<private> nodeVar74 : u32;
var<private> nodeVar75 : u32;
var<private> nodeVar76 : u32;
var<private> nodeVar77 : u32;
var<private> nodeVar78 : u32;
var<private> nodeVar79 : u32;
var<private> nodeVar80 : u32;
var<private> nodeVar81 : u32;
var<private> nodeVar82 : u32;
var<private> nodeVar83 : u32;
var<private> nodeVar84 : u32;
var<private> nodeVar85 : u32;
var<private> nodeVar86 : u32;
var<private> nodeVar87 : u32;
var<private> nodeVar88 : u32;
var<private> nodeVar89 : u32;
var<private> nodeVar90 : u32;
var<private> nodeVar91 : u32;
var<private> nodeVar92 : u32;
var<private> nodeVar93 : u32;
var<private> nodeVar94 : u32;
var<private> nodeVar95 : u32;
var<private> nodeVar96 : u32;
var<private> nodeVar97 : u32;
var<private> nodeVar98 : u32;
var<private> nodeVar99 : u32;
var<private> nodeVar100 : u32;
var<private> nodeVar101 : u32;
var<private> nodeVar102 : u32;
var<private> nodeVar103 : u32;
var<private> nodeVar104 : u32;
var<private> nodeVar105 : u32;
var<private> nodeVar106 : vec3<f32>;
var<private> nodeVar107 : vec3<f32>;
var<private> nodeVar108 : vec3<f32>;
var<private> nodeVar109 : u32;
var<private> nodeVar110 : u32;
var<private> nodeVar111 : u32;
var<private> nodeVar112 : u32;
var<private> nodeVar113 : u32;
var<private> nodeVar114 : u32;
var<private> nodeVar115 : u32;
var<private> nodeVar116 : u32;
var<private> nodeVar117 : u32;
var<private> nodeVar118 : u32;
var<private> nodeVar119 : u32;
var<private> nodeVar120 : u32;
var<private> nodeVar121 : u32;
var<private> nodeVar122 : u32;
var<private> nodeVar123 : u32;
var<private> nodeVar124 : u32;
var<private> nodeVar125 : u32;
var<private> nodeVar126 : u32;
var<private> nodeVar127 : u32;
var<private> nodeVar128 : u32;
var<private> nodeVar129 : u32;
var<private> nodeVar130 : u32;
var<private> nodeVar131 : u32;
var<private> nodeVar132 : u32;
var<private> nodeVar133 : u32;
var<private> nodeVar134 : u32;
var<private> nodeVar135 : u32;
var<private> nodeVar136 : u32;
var<private> nodeVar137 : u32;
var<private> nodeVar138 : u32;
var<private> nodeVar139 : u32;
var<private> nodeVar140 : u32;
var<private> nodeVar141 : vec3<f32>;
var<private> nodeVar142 : vec3<f32>;
var<private> nodeVar143 : vec3<f32>;
var<private> nodeVar144 : u32;
var<private> nodeVar145 : u32;
var<private> nodeVar146 : u32;
var<private> nodeVar147 : u32;
var<private> nodeVar148 : u32;
var<private> nodeVar149 : u32;
var<private> nodeVar150 : u32;
var<private> nodeVar151 : u32;
var<private> nodeVar152 : u32;
var<private> nodeVar153 : u32;
var<private> nodeVar154 : u32;
var<private> nodeVar155 : u32;
var<private> nodeVar156 : u32;
var<private> nodeVar157 : u32;
var<private> nodeVar158 : u32;
var<private> nodeVar159 : u32;
var<private> nodeVar160 : u32;
var<private> nodeVar161 : u32;
var<private> nodeVar162 : u32;
var<private> nodeVar163 : u32;
var<private> nodeVar164 : u32;
var<private> nodeVar165 : u32;
var<private> nodeVar166 : u32;
var<private> nodeVar167 : u32;
var<private> nodeVar168 : u32;
var<private> nodeVar169 : u32;
var<private> nodeVar170 : u32;
var<private> nodeVar171 : u32;
var<private> nodeVar172 : u32;
var<private> nodeVar173 : u32;
var<private> nodeVar174 : u32;
var<private> nodeVar175 : u32;
var<private> nodeVar176 : vec3<f32>;
var<private> nodeVar177 : vec3<f32>;
var<private> nodeVar178 : vec3<f32>;
var<private> nodeVar179 : u32;
var<private> nodeVar180 : u32;
var<private> nodeVar181 : u32;
var<private> nodeVar182 : u32;
var<private> nodeVar183 : u32;
var<private> nodeVar184 : u32;
var<private> nodeVar185 : u32;
var<private> nodeVar186 : u32;
var<private> nodeVar187 : u32;
var<private> nodeVar188 : u32;
var<private> nodeVar189 : u32;
var<private> nodeVar190 : u32;
var<private> nodeVar191 : u32;
var<private> nodeVar192 : u32;
var<private> nodeVar193 : u32;
var<private> nodeVar194 : u32;
var<private> nodeVar195 : u32;
var<private> nodeVar196 : u32;
var<private> nodeVar197 : u32;
var<private> nodeVar198 : u32;
var<private> nodeVar199 : u32;
var<private> nodeVar200 : u32;
var<private> nodeVar201 : u32;
var<private> nodeVar202 : u32;
var<private> nodeVar203 : u32;
var<private> nodeVar204 : u32;
var<private> nodeVar205 : u32;
var<private> nodeVar206 : u32;
var<private> nodeVar207 : u32;
var<private> nodeVar208 : u32;
var<private> nodeVar209 : u32;
var<private> nodeVar210 : u32;
var<private> nodeVar211 : vec3<f32>;
var<private> nodeVar212 : vec3<f32>;
var<private> nodeVar213 : vec3<f32>;
var<private> nodeVar214 : u32;
var<private> nodeVar215 : u32;
var<private> nodeVar216 : u32;
var<private> nodeVar217 : u32;
var<private> nodeVar218 : u32;
var<private> nodeVar219 : u32;
var<private> nodeVar220 : u32;
var<private> nodeVar221 : u32;
var<private> nodeVar222 : u32;
var<private> nodeVar223 : u32;
var<private> nodeVar224 : u32;
var<private> nodeVar225 : u32;
var<private> nodeVar226 : u32;
var<private> nodeVar227 : u32;
var<private> nodeVar228 : u32;
var<private> nodeVar229 : u32;
var<private> nodeVar230 : u32;
var<private> nodeVar231 : u32;
var<private> nodeVar232 : u32;
var<private> nodeVar233 : u32;
var<private> nodeVar234 : u32;
var<private> nodeVar235 : u32;
var<private> nodeVar236 : u32;
var<private> nodeVar237 : u32;
var<private> nodeVar238 : u32;
var<private> nodeVar239 : u32;
var<private> nodeVar240 : u32;
var<private> nodeVar241 : u32;
var<private> nodeVar242 : u32;
var<private> nodeVar243 : u32;
var<private> nodeVar244 : u32;
var<private> nodeVar245 : u32;
var<private> nodeVar246 : vec3<f32>;
var<private> nodeVar247 : vec3<f32>;
var<private> nodeVar248 : vec3<f32>;
var<private> nodeVar249 : u32;
var<private> nodeVar250 : u32;
var<private> nodeVar251 : u32;
var<private> nodeVar252 : u32;
var<private> nodeVar253 : u32;
var<private> nodeVar254 : u32;
var<private> nodeVar255 : u32;
var<private> nodeVar256 : u32;
var<private> nodeVar257 : u32;
var<private> nodeVar258 : u32;
var<private> nodeVar259 : u32;
var<private> nodeVar260 : u32;
var<private> nodeVar261 : u32;
var<private> nodeVar262 : u32;
var<private> nodeVar263 : u32;
var<private> nodeVar264 : u32;
var<private> nodeVar265 : u32;
var<private> nodeVar266 : u32;
var<private> nodeVar267 : u32;
var<private> nodeVar268 : u32;
var<private> nodeVar269 : u32;
var<private> nodeVar270 : u32;
var<private> nodeVar271 : u32;
var<private> nodeVar272 : u32;
var<private> nodeVar273 : u32;
var<private> nodeVar274 : u32;
var<private> nodeVar275 : u32;
var<private> nodeVar276 : u32;
var<private> nodeVar277 : u32;
var<private> nodeVar278 : u32;
var<private> nodeVar279 : u32;
var<private> nodeVar280 : u32;
var<private> nodeVar281 : vec3<f32>;
var<private> nodeVar282 : vec3<f32>;
var<private> nodeVar283 : vec3<f32>;
var<private> nodeVar284 : u32;
var<private> nodeVar285 : u32;
var<private> nodeVar286 : u32;
var<private> nodeVar287 : u32;
var<private> nodeVar288 : u32;
var<private> nodeVar289 : u32;
var<private> nodeVar290 : u32;
var<private> nodeVar291 : u32;
var<private> nodeVar292 : u32;
var<private> nodeVar293 : u32;
var<private> nodeVar294 : u32;
var<private> nodeVar295 : u32;
var<private> nodeVar296 : u32;
var<private> nodeVar297 : u32;
var<private> nodeVar298 : u32;
var<private> nodeVar299 : u32;
var<private> nodeVar300 : u32;
var<private> nodeVar301 : u32;
var<private> nodeVar302 : u32;
var<private> nodeVar303 : u32;
var<private> nodeVar304 : u32;
var<private> nodeVar305 : u32;
var<private> nodeVar306 : u32;
var<private> nodeVar307 : u32;
var<private> nodeVar308 : u32;
var<private> nodeVar309 : u32;
var<private> nodeVar310 : u32;
var<private> nodeVar311 : u32;
var<private> nodeVar312 : u32;
var<private> nodeVar313 : u32;
var<private> nodeVar314 : u32;
var<private> nodeVar315 : u32;
var<private> nodeVar316 : vec3<f32>;
var<private> nodeVar317 : vec3<f32>;
var<private> nodeVar318 : vec3<f32>;
var<private> nodeVar319 : u32;
var<private> nodeVar320 : u32;
var<private> nodeVar321 : u32;
var<private> nodeVar322 : u32;
var<private> nodeVar323 : u32;
var<private> nodeVar324 : u32;
var<private> nodeVar325 : u32;
var<private> nodeVar326 : u32;
var<private> nodeVar327 : u32;
var<private> nodeVar328 : u32;
var<private> nodeVar329 : u32;
var<private> nodeVar330 : u32;
var<private> nodeVar331 : u32;
var<private> nodeVar332 : u32;
var<private> nodeVar333 : u32;
var<private> nodeVar334 : u32;
var<private> nodeVar335 : u32;
var<private> nodeVar336 : u32;
var<private> nodeVar337 : u32;
var<private> nodeVar338 : u32;
var<private> nodeVar339 : u32;
var<private> nodeVar340 : u32;
var<private> nodeVar341 : u32;
var<private> nodeVar342 : u32;
var<private> nodeVar343 : u32;
var<private> nodeVar344 : u32;
var<private> nodeVar345 : u32;
var<private> nodeVar346 : u32;
var<private> nodeVar347 : u32;
var<private> nodeVar348 : u32;
var<private> nodeVar349 : u32;
var<private> nodeVar350 : u32;
var<private> nodeVar351 : vec3<f32>;
var<private> nodeVar352 : vec3<f32>;
var<private> nodeVar353 : vec3<f32>;
var<private> nodeVar354 : u32;
var<private> nodeVar355 : u32;
var<private> nodeVar356 : u32;
var<private> nodeVar357 : u32;
var<private> nodeVar358 : u32;
var<private> nodeVar359 : u32;
var<private> nodeVar360 : u32;
var<private> nodeVar361 : u32;
var<private> nodeVar362 : u32;
var<private> nodeVar363 : u32;
var<private> nodeVar364 : u32;
var<private> nodeVar365 : u32;
var<private> nodeVar366 : u32;
var<private> nodeVar367 : u32;
var<private> nodeVar368 : u32;
var<private> nodeVar369 : u32;
var<private> nodeVar370 : u32;
var<private> nodeVar371 : u32;
var<private> nodeVar372 : u32;
var<private> nodeVar373 : u32;
var<private> nodeVar374 : u32;
var<private> nodeVar375 : u32;
var<private> nodeVar376 : u32;
var<private> nodeVar377 : u32;
var<private> nodeVar378 : u32;
var<private> nodeVar379 : u32;
var<private> nodeVar380 : u32;
var<private> nodeVar381 : u32;
var<private> nodeVar382 : u32;
var<private> nodeVar383 : u32;
var<private> nodeVar384 : u32;
var<private> nodeVar385 : u32;
var<private> nodeVar386 : vec3<f32>;
var<private> nodeVar387 : vec3<f32>;
var<private> nodeVar388 : vec3<f32>;
var<private> nodeVar389 : u32;
var<private> nodeVar390 : u32;
var<private> nodeVar391 : u32;
var<private> nodeVar392 : u32;
var<private> nodeVar393 : u32;
var<private> nodeVar394 : u32;
var<private> nodeVar395 : u32;
var<private> nodeVar396 : u32;
var<private> nodeVar397 : u32;
var<private> nodeVar398 : u32;
var<private> nodeVar399 : u32;
var<private> nodeVar400 : u32;
var<private> nodeVar401 : u32;
var<private> nodeVar402 : u32;
var<private> nodeVar403 : u32;
var<private> nodeVar404 : u32;
var<private> nodeVar405 : u32;
var<private> nodeVar406 : u32;
var<private> nodeVar407 : u32;
var<private> nodeVar408 : u32;
var<private> nodeVar409 : u32;
var<private> nodeVar410 : u32;
var<private> nodeVar411 : u32;
var<private> nodeVar412 : u32;
var<private> nodeVar413 : u32;
var<private> nodeVar414 : u32;
var<private> nodeVar415 : u32;
var<private> nodeVar416 : u32;
var<private> nodeVar417 : u32;
var<private> nodeVar418 : u32;
var<private> nodeVar419 : u32;
var<private> nodeVar420 : u32;
var<private> nodeVar421 : f32;
var<private> nodeVar422 : f32;
var<private> nodeVar423 : f32;
var<private> nodeVar424 : f32;
var<private> nodeVar425 : f32;
var<private> nodeVar426 : f32;
var<private> nodeVar427 : f32;
var<private> nodeVar428 : f32;
var<private> nodeVar429 : f32;
var<private> nodeVar430 : f32;
var<private> nodeVar431 : f32;
var<private> nodeVar432 : f32;
var<private> nodeVar433 : f32;
var<private> nodeVar434 : f32;
var<private> nodeVar435 : f32;
var<private> nodeVar436 : f32;
var<private> nodeVar437 : f32;
var<private> nodeVar438 : f32;
var<private> nodeVar439 : f32;
var<private> nodeVar440 : f32;
var<private> nodeVar441 : f32;
var<private> nodeVar442 : f32;
var<private> nodeVar443 : f32;
var<private> nodeVar444 : f32;
var<private> nodeVar445 : f32;
var<private> nodeVar446 : f32;
var<private> nodeVar447 : f32;
var<private> nodeVar448 : f32;
var<private> nodeVar449 : f32;
var<private> nodeVar450 : f32;
var<private> nodeVar451 : f32;
var<private> nodeVar452 : f32;
var<private> nodeVar453 : f32;
var<private> nodeVar454 : f32;
var<private> nodeVar455 : f32;
var<private> nodeVar456 : f32;
var<private> nodeVar457 : f32;
var<private> nodeVar458 : f32;
var<private> nodeVar459 : f32;
var<private> nodeVar460 : f32;
var<private> nodeVar461 : f32;
var<private> nodeVar462 : f32;
var<private> nodeVar463 : f32;
var<private> nodeVar464 : f32;
var<private> nodeVar465 : f32;
var<private> nodeVar466 : f32;
var<private> nodeVar467 : f32;
var<private> nodeVar468 : f32;
var<private> nodeVar469 : f32;
var<private> nodeVar470 : f32;
var<private> nodeVar471 : f32;
var<private> nodeVar472 : f32;
var<private> nodeVar473 : f32;
var<private> nodeVar474 : f32;
var<private> nodeVar475 : f32;
var<private> nodeVar476 : f32;
var<private> nodeVar477 : f32;
var<private> nodeVar478 : f32;
var<private> nodeVar479 : f32;
var<private> nodeVar480 : f32;
var<private> nodeVar481 : f32;
var<private> nodeVar482 : f32;
var<private> nodeVar483 : f32;
var<private> nodeVar484 : f32;
var<private> nodeVar485 : f32;
var<private> nodeVar486 : f32;
var<private> nodeVar487 : f32;
var<private> nodeVar488 : f32;
var<private> nodeVar489 : f32;
var<private> nodeVar490 : f32;
var<private> nodeVar491 : f32;
var<private> nodeVar492 : f32;
var<private> nodeVar493 : f32;
var<private> nodeVar494 : f32;
var<private> nodeVar495 : f32;
var<private> nodeVar496 : f32;
var<private> nodeVar497 : f32;
var<private> nodeVar498 : f32;
var<private> nodeVar499 : f32;
var<private> nodeVar500 : f32;
var<private> nodeVar501 : f32;
var<private> nodeVar502 : f32;
var<private> nodeVar503 : f32;
var<private> nodeVar504 : f32;
var<private> nodeVar505 : f32;
var<private> nodeVar506 : f32;
var<private> nodeVar507 : f32;
var<private> nodeVar508 : f32;
var<private> nodeVar509 : f32;
var<private> nodeVar510 : f32;
var<private> nodeVar511 : f32;
var<private> nodeVar512 : f32;
var<private> nodeVar513 : f32;
var<private> nodeVar514 : f32;
var<private> nodeVar515 : f32;
var<private> nodeVar516 : f32;
var<private> nodeVar517 : f32;
var<private> nodeVar518 : f32;
var<private> nodeVar519 : f32;
var<private> nodeVar520 : f32;
var<private> nodeVar521 : f32;
var<private> nodeVar522 : f32;
var<private> nodeVar523 : f32;
var<private> nodeVar524 : f32;
var<private> nodeVar525 : f32;
var<private> nodeVar526 : f32;
var<private> nodeVar527 : f32;
var<private> nodeVar528 : f32;
var<private> nodeVar529 : f32;
var<private> nodeVar530 : f32;
var<private> nodeVar531 : f32;
var<private> nodeVar532 : f32;
var<private> nodeVar533 : f32;
var<private> nodeVar534 : f32;
var<private> nodeVar535 : f32;
var<private> nodeVar536 : f32;
var<private> nodeVar537 : f32;
var<private> nodeVar538 : f32;
var<private> nodeVar539 : f32;
var<private> nodeVar540 : f32;
var<private> nodeVar541 : f32;
var<private> nodeVar542 : f32;
var<private> nodeVar543 : f32;
var<private> nodeVar544 : f32;
var<private> nodeVar545 : f32;
var<private> nodeVar546 : f32;
var<private> nodeVar547 : f32;
var<private> nodeVar548 : f32;
var<private> nodeVar549 : f32;
var<private> nodeVar550 : f32;
var<private> nodeVar551 : f32;
var<private> nodeVar552 : f32;
var<private> nodeVar553 : f32;
var<private> nodeVar554 : f32;
var<private> nodeVar555 : f32;
var<private> nodeVar556 : f32;
var<private> nodeVar557 : f32;
var<private> nodeVar558 : f32;
var<private> nodeVar559 : f32;
var<private> nodeVar560 : f32;
var<private> nodeVar561 : f32;
var<private> nodeVar562 : f32;
var<private> nodeVar563 : f32;
var<private> nodeVar564 : f32;
var<private> nodeVar565 : f32;
var<private> nodeVar566 : f32;
var<private> nodeVar567 : f32;
var<private> nodeVar568 : f32;
var<private> nodeVar569 : f32;
var<private> nodeVar570 : f32;
var<private> nodeVar571 : f32;
var<private> nodeVar572 : f32;
var<private> nodeVar573 : f32;
var<private> nodeVar574 : f32;
var<private> nodeVar575 : f32;
var<private> nodeVar576 : f32;
var<private> nodeVar577 : f32;
var<private> nodeVar578 : f32;
var<private> nodeVar579 : f32;
var<private> nodeVar580 : f32;
var<private> nodeVar581 : f32;
var<private> nodeVar582 : f32;
var<private> nodeVar583 : f32;
var<private> nodeVar584 : f32;
var<private> nodeVar585 : f32;
var<private> nodeVar586 : f32;
var<private> nodeVar587 : f32;
var<private> nodeVar588 : f32;
var<private> nodeVar589 : f32;
var<private> nodeVar590 : f32;
var<private> nodeVar591 : f32;
var<private> nodeVar592 : f32;
var<private> nodeVar593 : f32;
var<private> nodeVar594 : f32;
var<private> nodeVar595 : f32;
var<private> nodeVar596 : f32;
var<private> nodeVar597 : f32;
var<private> nodeVar598 : f32;
var<private> nodeVar599 : f32;
var<private> nodeVar600 : f32;
var<private> nodeVar601 : f32;
var<private> nodeVar602 : f32;
var<private> nodeVar603 : f32;
var<private> nodeVar604 : f32;
var<private> nodeVar605 : f32;
var<private> nodeVar606 : f32;
var<private> nodeVar607 : f32;
var<private> nodeVar608 : f32;
var<private> nodeVar609 : f32;
var<private> nodeVar610 : f32;
var<private> nodeVar611 : f32;
var<private> nodeVar612 : f32;
var<private> nodeVar613 : f32;
var<private> nodeVar614 : f32;
var<private> nodeVar615 : f32;
var<private> nodeVar616 : f32;
var<private> nodeVar617 : f32;
var<private> nodeVar618 : f32;
var<private> nodeVar619 : f32;
var<private> nodeVar620 : f32;
var<private> nodeVar621 : f32;
var<private> nodeVar622 : f32;
var<private> nodeVar623 : f32;
var<private> nodeVar624 : f32;
var<private> nodeVar625 : f32;
var<private> nodeVar626 : f32;
var<private> nodeVar627 : f32;
var<private> nodeVar628 : f32;
var<private> nodeVar629 : f32;
var<private> nodeVar630 : f32;
var<private> nodeVar631 : f32;
var<private> nodeVar632 : f32;
var<private> nodeVar633 : f32;
var<private> nodeVar634 : f32;
var<private> nodeVar635 : f32;
var<private> nodeVar636 : f32;
var<private> nodeVar637 : f32;
var<private> nodeVar638 : f32;
var<private> nodeVar639 : f32;
var<private> nodeVar640 : f32;
var<private> nodeVar641 : f32;
var<private> nodeVar642 : f32;
var<private> nodeVar643 : f32;
var<private> nodeVar644 : f32;
var<private> nodeVar645 : f32;
var<private> nodeVar646 : f32;
var<private> nodeVar647 : f32;
var<private> nodeVar648 : f32;
var<private> nodeVar649 : f32;
var<private> nodeVar650 : f32;
var<private> nodeVar651 : f32;
var<private> nodeVar652 : f32;
var<private> nodeVar653 : f32;
var<private> nodeVar654 : f32;
var<private> nodeVar655 : f32;
var<private> nodeVar656 : f32;
var<private> nodeVar657 : f32;
var<private> nodeVar658 : f32;
var<private> nodeVar659 : f32;
var<private> nodeVar660 : f32;
var<private> nodeVar661 : f32;
var<private> nodeVar662 : f32;
var<private> nodeVar663 : f32;
var<private> nodeVar664 : f32;
var<private> nodeVar665 : f32;
var<private> nodeVar666 : f32;
var<private> nodeVar667 : f32;
var<private> nodeVar668 : f32;
var<private> nodeVar669 : f32;
var<private> nodeVar670 : f32;
var<private> nodeVar671 : f32;
var<private> nodeVar672 : f32;
var<private> nodeVar673 : f32;
var<private> nodeVar674 : f32;
var<private> nodeVar675 : f32;
var<private> nodeVar676 : f32;
var<private> nodeVar677 : f32;
var<private> nodeVar678 : f32;
var<private> nodeVar679 : f32;
var<private> nodeVar680 : f32;
var<private> nodeVar681 : f32;
var<private> nodeVar682 : f32;
var<private> nodeVar683 : f32;
var<private> nodeVar684 : f32;
var<private> nodeVar685 : f32;
var<private> nodeVar686 : f32;
var<private> nodeVar687 : f32;
var<private> nodeVar688 : f32;
var<private> nodeVar689 : f32;
var<private> nodeVar690 : f32;
var<private> nodeVar691 : f32;
var<private> nodeVar692 : f32;
var<private> nodeVar693 : f32;
var<private> nodeVar694 : f32;
var<private> nodeVar695 : f32;
var<private> nodeVar696 : f32;
var<private> nodeVar697 : f32;
var<private> nodeVar698 : f32;
var<private> nodeVar699 : f32;
var<private> nodeVar700 : f32;
var<private> nodeVar701 : f32;
var<private> nodeVar702 : f32;
var<private> nodeVar703 : f32;
var<private> nodeVar704 : f32;
var<private> nodeVar705 : f32;
var<private> nodeVar706 : f32;
var<private> nodeVar707 : f32;
var<private> nodeVar708 : f32;
var<private> nodeVar709 : f32;
var<private> nodeVar710 : f32;
var<private> nodeVar711 : f32;
var<private> nodeVar712 : f32;
var<private> nodeVar713 : f32;
var<private> nodeVar714 : f32;
var<private> nodeVar715 : f32;
var<private> nodeVar716 : f32;
var<private> nodeVar717 : f32;
var<private> nodeVar718 : f32;
var<private> nodeVar719 : f32;
var<private> nodeVar720 : f32;
var<private> nodeVar721 : f32;
var<private> nodeVar722 : f32;
var<private> nodeVar723 : f32;
var<private> nodeVar724 : f32;
var<private> nodeVar725 : f32;
var<private> nodeVar726 : f32;
var<private> nodeVar727 : f32;
var<private> nodeVar728 : f32;
var<private> nodeVar729 : f32;
var<private> nodeVar730 : f32;
var<private> nodeVar731 : f32;
var<private> nodeVar732 : f32;
var<private> nodeVar733 : f32;
var<private> nodeVar734 : f32;
var<private> nodeVar735 : f32;
var<private> nodeVar736 : f32;
var<private> nodeVar737 : f32;
var<private> nodeVar738 : f32;
var<private> nodeVar739 : f32;
var<private> nodeVar740 : f32;
var<private> nodeVar741 : f32;
var<private> nodeVar742 : f32;
var<private> nodeVar743 : f32;
var<private> nodeVar744 : f32;
var<private> nodeVar745 : f32;
var<private> nodeVar746 : f32;
var<private> nodeVar747 : f32;
var<private> nodeVar748 : f32;
var<private> nodeVar749 : f32;
var<private> nodeVar750 : f32;
var<private> nodeVar751 : f32;
var<private> nodeVar752 : f32;
var<private> nodeVar753 : f32;
var<private> nodeVar754 : f32;
var<private> nodeVar755 : f32;
var<private> nodeVar756 : f32;
var<private> nodeVar757 : f32;
var<private> nodeVar758 : f32;
var<private> nodeVar759 : f32;
var<private> nodeVar760 : f32;
var<private> nodeVar761 : f32;
var<private> nodeVar762 : f32;
var<private> nodeVar763 : f32;
var<private> nodeVar764 : f32;
var<private> nodeVar765 : f32;
var<private> nodeVar766 : f32;
var<private> nodeVar767 : f32;
var<private> nodeVar768 : f32;
var<private> nodeVar769 : f32;
var<private> nodeVar770 : f32;
var<private> nodeVar771 : f32;
var<private> nodeVar772 : f32;
var<private> nodeVar773 : f32;
var<private> nodeVar774 : f32;
var<private> nodeVar775 : f32;
var<private> nodeVar776 : f32;
var<private> nodeVar777 : f32;
var<private> nodeVar778 : f32;
var<private> nodeVar779 : f32;
var<private> nodeVar780 : f32;
var<private> nodeVar781 : f32;
var<private> nodeVar782 : f32;
var<private> nodeVar783 : f32;
var<private> nodeVar784 : f32;
var<private> nodeVar785 : f32;
var<private> nodeVar786 : f32;
var<private> nodeVar787 : f32;
var<private> nodeVar788 : f32;
var<private> nodeVar789 : f32;
var<private> nodeVar790 : f32;
var<private> nodeVar791 : f32;
var<private> nodeVar792 : f32;
var<private> nodeVar793 : f32;
var<private> nodeVar794 : f32;
var<private> nodeVar795 : f32;
var<private> nodeVar796 : f32;
var<private> nodeVar797 : f32;
var<private> nodeVar798 : f32;
var<private> nodeVar799 : f32;
var<private> nodeVar800 : f32;
var<private> nodeVar801 : f32;
var<private> nodeVar802 : f32;
var<private> nodeVar803 : f32;
var<private> nodeVar804 : f32;
var<private> nodeVar805 : f32;
var<private> nodeVar806 : f32;
var<private> nodeVar807 : f32;
var<private> nodeVar808 : f32;
var<private> nodeVar809 : f32;
var<private> nodeVar810 : f32;
var<private> nodeVar811 : f32;
var<private> nodeVar812 : f32;
var<private> nodeVar813 : f32;
var<private> nodeVar814 : f32;
var<private> nodeVar815 : f32;
var<private> nodeVar816 : f32;
var<private> nodeVar817 : f32;
var<private> nodeVar818 : f32;
var<private> nodeVar819 : f32;
var<private> nodeVar820 : f32;
var<private> nodeVar821 : f32;
var<private> nodeVar822 : f32;
var<private> nodeVar823 : f32;
var<private> nodeVar824 : f32;
var<private> nodeVar825 : f32;
var<private> nodeVar826 : f32;
var<private> nodeVar827 : f32;
var<private> nodeVar828 : f32;
var<private> nodeVar829 : f32;
var<private> nodeVar830 : f32;
var<private> nodeVar831 : f32;
var<private> nodeVar832 : f32;
var<private> nodeVar833 : f32;
var<private> nodeVar834 : f32;
var<private> nodeVar835 : f32;
var<private> nodeVar836 : f32;
var<private> nodeVar837 : f32;
var<private> nodeVar838 : f32;
var<private> nodeVar839 : f32;
var<private> nodeVar840 : f32;
var<private> nodeVar841 : f32;
var<private> nodeVar842 : f32;
var<private> nodeVar843 : f32;
var<private> nodeVar844 : f32;
var<private> nodeVar845 : f32;
var<private> nodeVar846 : f32;
var<private> nodeVar847 : f32;
var<private> nodeVar848 : f32;
var<private> nodeVar849 : f32;
var<private> nodeVar850 : f32;
var<private> nodeVar851 : f32;
var<private> nodeVar852 : f32;
var<private> nodeVar853 : f32;
var<private> nodeVar854 : f32;
var<private> nodeVar855 : f32;
var<private> nodeVar856 : f32;
var<private> nodeVar857 : f32;
var<private> nodeVar858 : f32;
var<private> nodeVar859 : f32;
var<private> nodeVar860 : f32;
var<private> nodeVar861 : f32;
var<private> nodeVar862 : f32;
var<private> nodeVar863 : f32;
var<private> nodeVar864 : f32;
var<private> nodeVar865 : f32;
var<private> nodeVar866 : f32;
var<private> nodeVar867 : f32;
var<private> nodeVar868 : f32;
var<private> nodeVar869 : f32;
var<private> nodeVar870 : f32;
var<private> nodeVar871 : f32;
var<private> nodeVar872 : f32;
var<private> nodeVar873 : f32;
var<private> nodeVar874 : f32;
var<private> nodeVar875 : f32;
var<private> nodeVar876 : f32;
var<private> nodeVar877 : f32;
var<private> nodeVar878 : f32;
var<private> nodeVar879 : f32;
var<private> nodeVar880 : f32;
var<private> nodeVar881 : f32;
var<private> nodeVar882 : f32;
var<private> nodeVar883 : f32;
var<private> nodeVar884 : f32;
var<private> nodeVar885 : f32;
var<private> nodeVar886 : f32;
var<private> nodeVar887 : f32;
var<private> nodeVar888 : f32;
var<private> nodeVar889 : f32;
var<private> nodeVar890 : f32;
var<private> nodeVar891 : f32;
var<private> nodeVar892 : f32;
var<private> nodeVar893 : f32;
var<private> nodeVar894 : f32;
var<private> nodeVar895 : f32;
var<private> nodeVar896 : f32;
var<private> nodeVar897 : f32;
var<private> nodeVar898 : f32;
var<private> nodeVar899 : f32;
var<private> nodeVar900 : f32;
var<private> nodeVar901 : f32;
var<private> nodeVar902 : f32;
var<private> nodeVar903 : f32;
var<private> nodeVar904 : f32;
var<private> nodeVar905 : f32;
var<private> nodeVar906 : f32;
var<private> nodeVar907 : f32;
var<private> nodeVar908 : f32;
var<private> nodeVar909 : f32;
var<private> nodeVar910 : f32;
var<private> nodeVar911 : f32;
var<private> nodeVar912 : f32;
var<private> nodeVar913 : f32;
var<private> nodeVar914 : f32;
var<private> nodeVar915 : f32;
var<private> nodeVar916 : f32;
var<private> nodeVar917 : f32;
var<private> nodeVar918 : f32;
var<private> nodeVar919 : f32;
var<private> nodeVar920 : f32;
var<private> nodeVar921 : f32;
var<private> nodeVar922 : f32;
var<private> nodeVar923 : f32;
var<private> nodeVar924 : f32;
var<private> nodeVar925 : f32;
var<private> nodeVar926 : f32;
var<private> nodeVar927 : f32;
var<private> nodeVar928 : f32;
var<private> nodeVar929 : f32;
var<private> nodeVar930 : f32;
var<private> nodeVar931 : f32;
var<private> nodeVar932 : f32;
var<private> nodeVar933 : f32;
var<private> nodeVar934 : f32;
var<private> nodeVar935 : f32;
var<private> nodeVar936 : f32;
var<private> nodeVar937 : f32;
var<private> nodeVar938 : f32;
var<private> nodeVar939 : f32;
var<private> nodeVar940 : f32;
var<private> nodeVar941 : f32;
var<private> nodeVar942 : f32;
var<private> nodeVar943 : f32;
var<private> nodeVar944 : f32;
var<private> nodeVar945 : f32;
var<private> nodeVar946 : f32;
var<private> nodeVar947 : f32;
var<private> nodeVar948 : f32;
var<private> nodeVar949 : f32;
var<private> nodeVar950 : f32;
var<private> nodeVar951 : f32;
var<private> nodeVar952 : f32;
var<private> nodeVar953 : f32;
var<private> nodeVar954 : f32;
var<private> nodeVar955 : f32;
var<private> nodeVar956 : f32;
var<private> nodeVar957 : f32;
var<private> nodeVar958 : f32;
var<private> nodeVar959 : f32;
var<private> nodeVar960 : f32;
var<private> nodeVar961 : f32;
var<private> nodeVar962 : f32;
var<private> nodeVar963 : f32;
var<private> nodeVar964 : f32;
var<private> nodeVar965 : f32;
var<private> nodeVar966 : f32;
var<private> nodeVar967 : f32;
var<private> nodeVar968 : f32;
var<private> nodeVar969 : f32;
var<private> nodeVar970 : f32;
var<private> nodeVar971 : f32;
var<private> nodeVar972 : f32;
var<private> nodeVar973 : f32;
var<private> nodeVar974 : f32;
var<private> nodeVar975 : f32;
var<private> nodeVar976 : f32;
var<private> nodeVar977 : f32;
var<private> nodeVar978 : f32;
var<private> nodeVar979 : f32;
var<private> nodeVar980 : f32;
var<private> nodeVar981 : f32;
var<private> nodeVar982 : f32;
var<private> nodeVar983 : f32;
var<private> nodeVar984 : f32;
var<private> nodeVar985 : f32;
var<private> nodeVar986 : f32;
var<private> nodeVar987 : f32;
var<private> nodeVar988 : f32;
var<private> nodeVar989 : f32;
var<private> nodeVar990 : f32;
var<private> nodeVar991 : f32;
var<private> nodeVar992 : f32;
var<private> nodeVar993 : f32;
var<private> nodeVar994 : f32;
var<private> nodeVar995 : f32;
var<private> nodeVar996 : f32;
var<private> nodeVar997 : f32;
var<private> nodeVar998 : f32;
var<private> nodeVar999 : f32;
var<private> nodeVar1000 : f32;
var<private> nodeVar1001 : f32;
var<private> nodeVar1002 : f32;
var<private> nodeVar1003 : f32;
var<private> nodeVar1004 : f32;
var<private> nodeVar1005 : f32;
var<private> nodeVar1006 : f32;
var<private> nodeVar1007 : f32;
var<private> nodeVar1008 : f32;
var<private> nodeVar1009 : f32;
var<private> nodeVar1010 : f32;
var<private> nodeVar1011 : f32;
var<private> nodeVar1012 : f32;
var<private> nodeVar1013 : f32;
var<private> nodeVar1014 : f32;
var<private> nodeVar1015 : f32;
var<private> nodeVar1016 : f32;
var<private> nodeVar1017 : f32;
var<private> nodeVar1018 : f32;
var<private> nodeVar1019 : f32;
var<private> nodeVar1020 : f32;
var<private> nodeVar1021 : f32;
var<private> nodeVar1022 : f32;
var<private> nodeVar1023 : f32;
var<private> nodeVar1024 : f32;
var<private> nodeVar1025 : f32;
var<private> nodeVar1026 : f32;
var<private> nodeVar1027 : f32;
var<private> nodeVar1028 : f32;
var<private> nodeVar1029 : f32;
var<private> nodeVar1030 : f32;
var<private> nodeVar1031 : f32;
var<private> nodeVar1032 : f32;
var<private> nodeVar1033 : f32;
var<private> nodeVar1034 : f32;
var<private> nodeVar1035 : f32;
var<private> nodeVar1036 : f32;
var<private> nodeVar1037 : f32;
var<private> nodeVar1038 : f32;
var<private> nodeVar1039 : f32;
var<private> nodeVar1040 : f32;
var<private> nodeVar1041 : f32;
var<private> nodeVar1042 : f32;
var<private> nodeVar1043 : f32;
var<private> nodeVar1044 : f32;
var<private> nodeVar1045 : f32;
var<private> nodeVar1046 : f32;
var<private> nodeVar1047 : f32;
var<private> nodeVar1048 : f32;
var<private> nodeVar1049 : f32;
var<private> nodeVar1050 : f32;
var<private> nodeVar1051 : f32;
var<private> nodeVar1052 : f32;
var<private> nodeVar1053 : f32;
var<private> nodeVar1054 : f32;
var<private> nodeVar1055 : f32;
var<private> nodeVar1056 : f32;
var<private> nodeVar1057 : f32;
var<private> nodeVar1058 : f32;
var<private> nodeVar1059 : f32;
var<private> nodeVar1060 : f32;
var<private> nodeVar1061 : f32;
var<private> nodeVar1062 : f32;
var<private> nodeVar1063 : f32;
var<private> nodeVar1064 : f32;
var<private> nodeVar1065 : f32;
var<private> nodeVar1066 : f32;
var<private> nodeVar1067 : f32;
var<private> nodeVar1068 : f32;
var<private> nodeVar1069 : f32;
var<private> nodeVar1070 : f32;
var<private> nodeVar1071 : f32;
var<private> nodeVar1072 : f32;
var<private> nodeVar1073 : f32;
var<private> nodeVar1074 : f32;
var<private> nodeVar1075 : f32;
var<private> nodeVar1076 : f32;
var<private> nodeVar1077 : f32;
var<private> nodeVar1078 : f32;
var<private> nodeVar1079 : f32;
var<private> nodeVar1080 : f32;
var<private> nodeVar1081 : f32;
var<private> nodeVar1082 : f32;
var<private> nodeVar1083 : f32;
var<private> nodeVar1084 : f32;
var<private> nodeVar1085 : f32;
var<private> nodeVar1086 : f32;
var<private> nodeVar1087 : f32;
var<private> nodeVar1088 : f32;
var<private> nodeVar1089 : f32;
var<private> nodeVar1090 : f32;
var<private> nodeVar1091 : f32;
var<private> nodeVar1092 : f32;
var<private> nodeVar1093 : f32;
var<private> nodeVar1094 : f32;
var<private> nodeVar1095 : f32;
var<private> nodeVar1096 : f32;
var<private> nodeVar1097 : f32;
var<private> nodeVar1098 : f32;
var<private> nodeVar1099 : f32;
var<private> nodeVar1100 : f32;
var<private> nodeVar1101 : f32;
var<private> nodeVar1102 : f32;
var<private> nodeVar1103 : f32;
var<private> nodeVar1104 : f32;
var<private> nodeVar1105 : f32;
var<private> nodeVar1106 : f32;
var<private> nodeVar1107 : f32;
var<private> nodeVar1108 : f32;
var<private> nodeVar1109 : f32;
var<private> nodeVar1110 : f32;
var<private> nodeVar1111 : f32;
var<private> nodeVar1112 : f32;
var<private> nodeVar1113 : f32;
var<private> nodeVar1114 : f32;
var<private> nodeVar1115 : f32;
var<private> nodeVar1116 : f32;
var<private> nodeVar1117 : f32;
var<private> nodeVar1118 : f32;
var<private> nodeVar1119 : f32;
var<private> nodeVar1120 : f32;
var<private> nodeVar1121 : f32;
var<private> nodeVar1122 : f32;
var<private> nodeVar1123 : f32;
var<private> nodeVar1124 : f32;
var<private> nodeVar1125 : f32;
var<private> nodeVar1126 : f32;
var<private> nodeVar1127 : f32;
var<private> nodeVar1128 : f32;
var<private> nodeVar1129 : f32;
var<private> nodeVar1130 : f32;
var<private> nodeVar1131 : f32;
var<private> nodeVar1132 : f32;
var<private> nodeVar1133 : f32;
var<private> nodeVar1134 : f32;
var<private> nodeVar1135 : f32;
var<private> nodeVar1136 : f32;
var<private> nodeVar1137 : f32;
var<private> nodeVar1138 : f32;
var<private> nodeVar1139 : f32;
var<private> nodeVar1140 : f32;
var<private> nodeVar1141 : f32;
var<private> nodeVar1142 : f32;
var<private> nodeVar1143 : f32;
var<private> nodeVar1144 : f32;
var<private> nodeVar1145 : f32;
var<private> nodeVar1146 : f32;
var<private> nodeVar1147 : f32;
var<private> nodeVar1148 : f32;
var<private> nodeVar1149 : f32;
var<private> nodeVar1150 : f32;
var<private> nodeVar1151 : f32;
var<private> nodeVar1152 : f32;
var<private> nodeVar1153 : f32;
var<private> nodeVar1154 : f32;
var<private> nodeVar1155 : f32;
var<private> nodeVar1156 : f32;
var<private> nodeVar1157 : f32;
var<private> nodeVar1158 : f32;
var<private> nodeVar1159 : f32;
var<private> nodeVar1160 : f32;
var<private> nodeVar1161 : f32;
var<private> nodeVar1162 : f32;
var<private> nodeVar1163 : f32;
var<private> nodeVar1164 : f32;
var<private> nodeVar1165 : f32;
var<private> nodeVar1166 : f32;
var<private> nodeVar1167 : f32;
var<private> nodeVar1168 : f32;
var<private> nodeVar1169 : f32;
var<private> nodeVar1170 : f32;
var<private> nodeVar1171 : f32;
var<private> nodeVar1172 : f32;
var<private> nodeVar1173 : f32;
var<private> nodeVar1174 : f32;
var<private> nodeVar1175 : f32;
var<private> nodeVar1176 : f32;
var<private> nodeVar1177 : f32;
var<private> nodeVar1178 : f32;
var<private> nodeVar1179 : f32;
var<private> nodeVar1180 : f32;
var<private> nodeVar1181 : f32;
var<private> nodeVar1182 : f32;
var<private> nodeVar1183 : f32;
var<private> nodeVar1184 : f32;
var<private> nodeVar1185 : f32;
var<private> nodeVar1186 : f32;
var<private> nodeVar1187 : f32;
var<private> nodeVar1188 : f32;

// codes
fn tsl_mod_vec3( x : vec3f, y : vec3f ) -> vec3f { return x - y * floor( x / y ); }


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


	// flow -> Clouds.Weather
	if ( instanceIndex >= object.nodeUniform1 ) { return; }

	let nodeConst0 = vec2<i32>( i32( ( instanceIndex % 1024u ) ), i32( ( instanceIndex / 1024u ) ) );
	nodeVar0 = ( vec2<f32>( nodeConst0 ) / vec2<f32>( 1024.0 ) );
	let nodeConst1 = ( vec3<f32>( nodeVar0, 0.5 ) * vec3<f32>( 4.0 ) );
	nodeVar1 = floor( nodeConst1 );
	nodeVar2 = fract( nodeConst1 );
	nodeVar3 = ( ( ( nodeVar2 * nodeVar2 ) * nodeVar2 ) * ( ( nodeVar2 * ( ( nodeVar2 * vec3<f32>( 6.0 ) ) - vec3<f32>( 15.0 ) ) ) + vec3<f32>( 10.0 ) ) );
	let nodeConst2 = vec3<u32>( tsl_mod_vec3( ( nodeVar1 + vec3<f32>( 0.0, 0.0, 0.0 ) ), vec3<f32>( 4.0 ) ) );
	nodeVar4 = ( ( nodeConst2.x * 1664525u ) + 1013904223u );
	nodeVar5 = ( ( nodeConst2.y * 1664525u ) + 1013904223u );
	nodeVar6 = ( ( nodeConst2.z * 1664525u ) + 1013904223u );
	nodeVar4 = ( nodeVar4 + ( nodeVar5 * nodeVar6 ) );
	nodeVar5 = ( nodeVar5 + ( nodeVar6 * nodeVar4 ) );
	nodeVar6 = ( nodeVar6 + ( nodeVar4 * nodeVar5 ) );
	nodeVar4 = ( nodeVar4 ^ ( nodeVar4 >> 16u ) );
	nodeVar5 = ( nodeVar5 ^ ( nodeVar5 >> 16u ) );
	nodeVar6 = ( nodeVar6 ^ ( nodeVar6 >> 16u ) );
	nodeVar4 = ( nodeVar4 + ( nodeVar5 * nodeVar6 ) );
	nodeVar5 = ( nodeVar5 + ( nodeVar6 * nodeVar4 ) );
	nodeVar6 = ( nodeVar6 + ( nodeVar4 * nodeVar5 ) );
	nodeVar7 = ( ( nodeVar4 >> 24u ) & 15u );
	let nodeConst3 = vec3<u32>( tsl_mod_vec3( ( nodeVar1 + vec3<f32>( 1.0, 0.0, 0.0 ) ), vec3<f32>( 4.0 ) ) );
	nodeVar8 = ( ( nodeConst3.x * 1664525u ) + 1013904223u );
	nodeVar9 = ( ( nodeConst3.y * 1664525u ) + 1013904223u );
	nodeVar10 = ( ( nodeConst3.z * 1664525u ) + 1013904223u );
	nodeVar8 = ( nodeVar8 + ( nodeVar9 * nodeVar10 ) );
	nodeVar9 = ( nodeVar9 + ( nodeVar10 * nodeVar8 ) );
	nodeVar10 = ( nodeVar10 + ( nodeVar8 * nodeVar9 ) );
	nodeVar8 = ( nodeVar8 ^ ( nodeVar8 >> 16u ) );
	nodeVar9 = ( nodeVar9 ^ ( nodeVar9 >> 16u ) );
	nodeVar10 = ( nodeVar10 ^ ( nodeVar10 >> 16u ) );
	nodeVar8 = ( nodeVar8 + ( nodeVar9 * nodeVar10 ) );
	nodeVar9 = ( nodeVar9 + ( nodeVar10 * nodeVar8 ) );
	nodeVar10 = ( nodeVar10 + ( nodeVar8 * nodeVar9 ) );
	nodeVar11 = ( ( nodeVar8 >> 24u ) & 15u );
	let nodeConst4 = vec3<u32>( tsl_mod_vec3( ( nodeVar1 + vec3<f32>( 0.0, 1.0, 0.0 ) ), vec3<f32>( 4.0 ) ) );
	nodeVar12 = ( ( nodeConst4.x * 1664525u ) + 1013904223u );
	nodeVar13 = ( ( nodeConst4.y * 1664525u ) + 1013904223u );
	nodeVar14 = ( ( nodeConst4.z * 1664525u ) + 1013904223u );
	nodeVar12 = ( nodeVar12 + ( nodeVar13 * nodeVar14 ) );
	nodeVar13 = ( nodeVar13 + ( nodeVar14 * nodeVar12 ) );
	nodeVar14 = ( nodeVar14 + ( nodeVar12 * nodeVar13 ) );
	nodeVar12 = ( nodeVar12 ^ ( nodeVar12 >> 16u ) );
	nodeVar13 = ( nodeVar13 ^ ( nodeVar13 >> 16u ) );
	nodeVar14 = ( nodeVar14 ^ ( nodeVar14 >> 16u ) );
	nodeVar12 = ( nodeVar12 + ( nodeVar13 * nodeVar14 ) );
	nodeVar13 = ( nodeVar13 + ( nodeVar14 * nodeVar12 ) );
	nodeVar14 = ( nodeVar14 + ( nodeVar12 * nodeVar13 ) );
	nodeVar15 = ( ( nodeVar12 >> 24u ) & 15u );
	let nodeConst5 = vec3<u32>( tsl_mod_vec3( ( nodeVar1 + vec3<f32>( 1.0, 1.0, 0.0 ) ), vec3<f32>( 4.0 ) ) );
	nodeVar16 = ( ( nodeConst5.x * 1664525u ) + 1013904223u );
	nodeVar17 = ( ( nodeConst5.y * 1664525u ) + 1013904223u );
	nodeVar18 = ( ( nodeConst5.z * 1664525u ) + 1013904223u );
	nodeVar16 = ( nodeVar16 + ( nodeVar17 * nodeVar18 ) );
	nodeVar17 = ( nodeVar17 + ( nodeVar18 * nodeVar16 ) );
	nodeVar18 = ( nodeVar18 + ( nodeVar16 * nodeVar17 ) );
	nodeVar16 = ( nodeVar16 ^ ( nodeVar16 >> 16u ) );
	nodeVar17 = ( nodeVar17 ^ ( nodeVar17 >> 16u ) );
	nodeVar18 = ( nodeVar18 ^ ( nodeVar18 >> 16u ) );
	nodeVar16 = ( nodeVar16 + ( nodeVar17 * nodeVar18 ) );
	nodeVar17 = ( nodeVar17 + ( nodeVar18 * nodeVar16 ) );
	nodeVar18 = ( nodeVar18 + ( nodeVar16 * nodeVar17 ) );
	nodeVar19 = ( ( nodeVar16 >> 24u ) & 15u );
	let nodeConst6 = vec3<u32>( tsl_mod_vec3( ( nodeVar1 + vec3<f32>( 0.0, 0.0, 1.0 ) ), vec3<f32>( 4.0 ) ) );
	nodeVar20 = ( ( nodeConst6.x * 1664525u ) + 1013904223u );
	nodeVar21 = ( ( nodeConst6.y * 1664525u ) + 1013904223u );
	nodeVar22 = ( ( nodeConst6.z * 1664525u ) + 1013904223u );
	nodeVar20 = ( nodeVar20 + ( nodeVar21 * nodeVar22 ) );
	nodeVar21 = ( nodeVar21 + ( nodeVar22 * nodeVar20 ) );
	nodeVar22 = ( nodeVar22 + ( nodeVar20 * nodeVar21 ) );
	nodeVar20 = ( nodeVar20 ^ ( nodeVar20 >> 16u ) );
	nodeVar21 = ( nodeVar21 ^ ( nodeVar21 >> 16u ) );
	nodeVar22 = ( nodeVar22 ^ ( nodeVar22 >> 16u ) );
	nodeVar20 = ( nodeVar20 + ( nodeVar21 * nodeVar22 ) );
	nodeVar21 = ( nodeVar21 + ( nodeVar22 * nodeVar20 ) );
	nodeVar22 = ( nodeVar22 + ( nodeVar20 * nodeVar21 ) );
	nodeVar23 = ( ( nodeVar20 >> 24u ) & 15u );
	let nodeConst7 = vec3<u32>( tsl_mod_vec3( ( nodeVar1 + vec3<f32>( 1.0, 0.0, 1.0 ) ), vec3<f32>( 4.0 ) ) );
	nodeVar24 = ( ( nodeConst7.x * 1664525u ) + 1013904223u );
	nodeVar25 = ( ( nodeConst7.y * 1664525u ) + 1013904223u );
	nodeVar26 = ( ( nodeConst7.z * 1664525u ) + 1013904223u );
	nodeVar24 = ( nodeVar24 + ( nodeVar25 * nodeVar26 ) );
	nodeVar25 = ( nodeVar25 + ( nodeVar26 * nodeVar24 ) );
	nodeVar26 = ( nodeVar26 + ( nodeVar24 * nodeVar25 ) );
	nodeVar24 = ( nodeVar24 ^ ( nodeVar24 >> 16u ) );
	nodeVar25 = ( nodeVar25 ^ ( nodeVar25 >> 16u ) );
	nodeVar26 = ( nodeVar26 ^ ( nodeVar26 >> 16u ) );
	nodeVar24 = ( nodeVar24 + ( nodeVar25 * nodeVar26 ) );
	nodeVar25 = ( nodeVar25 + ( nodeVar26 * nodeVar24 ) );
	nodeVar26 = ( nodeVar26 + ( nodeVar24 * nodeVar25 ) );
	nodeVar27 = ( ( nodeVar24 >> 24u ) & 15u );
	let nodeConst8 = vec3<u32>( tsl_mod_vec3( ( nodeVar1 + vec3<f32>( 0.0, 1.0, 1.0 ) ), vec3<f32>( 4.0 ) ) );
	nodeVar28 = ( ( nodeConst8.x * 1664525u ) + 1013904223u );
	nodeVar29 = ( ( nodeConst8.y * 1664525u ) + 1013904223u );
	nodeVar30 = ( ( nodeConst8.z * 1664525u ) + 1013904223u );
	nodeVar28 = ( nodeVar28 + ( nodeVar29 * nodeVar30 ) );
	nodeVar29 = ( nodeVar29 + ( nodeVar30 * nodeVar28 ) );
	nodeVar30 = ( nodeVar30 + ( nodeVar28 * nodeVar29 ) );
	nodeVar28 = ( nodeVar28 ^ ( nodeVar28 >> 16u ) );
	nodeVar29 = ( nodeVar29 ^ ( nodeVar29 >> 16u ) );
	nodeVar30 = ( nodeVar30 ^ ( nodeVar30 >> 16u ) );
	nodeVar28 = ( nodeVar28 + ( nodeVar29 * nodeVar30 ) );
	nodeVar29 = ( nodeVar29 + ( nodeVar30 * nodeVar28 ) );
	nodeVar30 = ( nodeVar30 + ( nodeVar28 * nodeVar29 ) );
	nodeVar31 = ( ( nodeVar28 >> 24u ) & 15u );
	let nodeConst9 = vec3<u32>( tsl_mod_vec3( ( nodeVar1 + vec3<f32>( 1.0, 1.0, 1.0 ) ), vec3<f32>( 4.0 ) ) );
	nodeVar32 = ( ( nodeConst9.x * 1664525u ) + 1013904223u );
	nodeVar33 = ( ( nodeConst9.y * 1664525u ) + 1013904223u );
	nodeVar34 = ( ( nodeConst9.z * 1664525u ) + 1013904223u );
	nodeVar32 = ( nodeVar32 + ( nodeVar33 * nodeVar34 ) );
	nodeVar33 = ( nodeVar33 + ( nodeVar34 * nodeVar32 ) );
	nodeVar34 = ( nodeVar34 + ( nodeVar32 * nodeVar33 ) );
	nodeVar32 = ( nodeVar32 ^ ( nodeVar32 >> 16u ) );
	nodeVar33 = ( nodeVar33 ^ ( nodeVar33 >> 16u ) );
	nodeVar34 = ( nodeVar34 ^ ( nodeVar34 >> 16u ) );
	nodeVar32 = ( nodeVar32 + ( nodeVar33 * nodeVar34 ) );
	nodeVar33 = ( nodeVar33 + ( nodeVar34 * nodeVar32 ) );
	nodeVar34 = ( nodeVar34 + ( nodeVar32 * nodeVar33 ) );
	nodeVar35 = ( ( nodeVar32 >> 24u ) & 15u );
	let nodeConst10 = ( vec3<f32>( nodeVar0, 0.5 ) * vec3<f32>( 8.0 ) );
	nodeVar36 = floor( nodeConst10 );
	nodeVar37 = fract( nodeConst10 );
	nodeVar38 = ( ( ( nodeVar37 * nodeVar37 ) * nodeVar37 ) * ( ( nodeVar37 * ( ( nodeVar37 * vec3<f32>( 6.0 ) ) - vec3<f32>( 15.0 ) ) ) + vec3<f32>( 10.0 ) ) );
	let nodeConst11 = vec3<u32>( tsl_mod_vec3( ( nodeVar36 + vec3<f32>( 0.0, 0.0, 0.0 ) ), vec3<f32>( 8.0 ) ) );
	nodeVar39 = ( ( nodeConst11.x * 1664525u ) + 1013904223u );
	nodeVar40 = ( ( nodeConst11.y * 1664525u ) + 1013904223u );
	nodeVar41 = ( ( nodeConst11.z * 1664525u ) + 1013904223u );
	nodeVar39 = ( nodeVar39 + ( nodeVar40 * nodeVar41 ) );
	nodeVar40 = ( nodeVar40 + ( nodeVar41 * nodeVar39 ) );
	nodeVar41 = ( nodeVar41 + ( nodeVar39 * nodeVar40 ) );
	nodeVar39 = ( nodeVar39 ^ ( nodeVar39 >> 16u ) );
	nodeVar40 = ( nodeVar40 ^ ( nodeVar40 >> 16u ) );
	nodeVar41 = ( nodeVar41 ^ ( nodeVar41 >> 16u ) );
	nodeVar39 = ( nodeVar39 + ( nodeVar40 * nodeVar41 ) );
	nodeVar40 = ( nodeVar40 + ( nodeVar41 * nodeVar39 ) );
	nodeVar41 = ( nodeVar41 + ( nodeVar39 * nodeVar40 ) );
	nodeVar42 = ( ( nodeVar39 >> 24u ) & 15u );
	let nodeConst12 = vec3<u32>( tsl_mod_vec3( ( nodeVar36 + vec3<f32>( 1.0, 0.0, 0.0 ) ), vec3<f32>( 8.0 ) ) );
	nodeVar43 = ( ( nodeConst12.x * 1664525u ) + 1013904223u );
	nodeVar44 = ( ( nodeConst12.y * 1664525u ) + 1013904223u );
	nodeVar45 = ( ( nodeConst12.z * 1664525u ) + 1013904223u );
	nodeVar43 = ( nodeVar43 + ( nodeVar44 * nodeVar45 ) );
	nodeVar44 = ( nodeVar44 + ( nodeVar45 * nodeVar43 ) );
	nodeVar45 = ( nodeVar45 + ( nodeVar43 * nodeVar44 ) );
	nodeVar43 = ( nodeVar43 ^ ( nodeVar43 >> 16u ) );
	nodeVar44 = ( nodeVar44 ^ ( nodeVar44 >> 16u ) );
	nodeVar45 = ( nodeVar45 ^ ( nodeVar45 >> 16u ) );
	nodeVar43 = ( nodeVar43 + ( nodeVar44 * nodeVar45 ) );
	nodeVar44 = ( nodeVar44 + ( nodeVar45 * nodeVar43 ) );
	nodeVar45 = ( nodeVar45 + ( nodeVar43 * nodeVar44 ) );
	nodeVar46 = ( ( nodeVar43 >> 24u ) & 15u );
	let nodeConst13 = vec3<u32>( tsl_mod_vec3( ( nodeVar36 + vec3<f32>( 0.0, 1.0, 0.0 ) ), vec3<f32>( 8.0 ) ) );
	nodeVar47 = ( ( nodeConst13.x * 1664525u ) + 1013904223u );
	nodeVar48 = ( ( nodeConst13.y * 1664525u ) + 1013904223u );
	nodeVar49 = ( ( nodeConst13.z * 1664525u ) + 1013904223u );
	nodeVar47 = ( nodeVar47 + ( nodeVar48 * nodeVar49 ) );
	nodeVar48 = ( nodeVar48 + ( nodeVar49 * nodeVar47 ) );
	nodeVar49 = ( nodeVar49 + ( nodeVar47 * nodeVar48 ) );
	nodeVar47 = ( nodeVar47 ^ ( nodeVar47 >> 16u ) );
	nodeVar48 = ( nodeVar48 ^ ( nodeVar48 >> 16u ) );
	nodeVar49 = ( nodeVar49 ^ ( nodeVar49 >> 16u ) );
	nodeVar47 = ( nodeVar47 + ( nodeVar48 * nodeVar49 ) );
	nodeVar48 = ( nodeVar48 + ( nodeVar49 * nodeVar47 ) );
	nodeVar49 = ( nodeVar49 + ( nodeVar47 * nodeVar48 ) );
	nodeVar50 = ( ( nodeVar47 >> 24u ) & 15u );
	let nodeConst14 = vec3<u32>( tsl_mod_vec3( ( nodeVar36 + vec3<f32>( 1.0, 1.0, 0.0 ) ), vec3<f32>( 8.0 ) ) );
	nodeVar51 = ( ( nodeConst14.x * 1664525u ) + 1013904223u );
	nodeVar52 = ( ( nodeConst14.y * 1664525u ) + 1013904223u );
	nodeVar53 = ( ( nodeConst14.z * 1664525u ) + 1013904223u );
	nodeVar51 = ( nodeVar51 + ( nodeVar52 * nodeVar53 ) );
	nodeVar52 = ( nodeVar52 + ( nodeVar53 * nodeVar51 ) );
	nodeVar53 = ( nodeVar53 + ( nodeVar51 * nodeVar52 ) );
	nodeVar51 = ( nodeVar51 ^ ( nodeVar51 >> 16u ) );
	nodeVar52 = ( nodeVar52 ^ ( nodeVar52 >> 16u ) );
	nodeVar53 = ( nodeVar53 ^ ( nodeVar53 >> 16u ) );
	nodeVar51 = ( nodeVar51 + ( nodeVar52 * nodeVar53 ) );
	nodeVar52 = ( nodeVar52 + ( nodeVar53 * nodeVar51 ) );
	nodeVar53 = ( nodeVar53 + ( nodeVar51 * nodeVar52 ) );
	nodeVar54 = ( ( nodeVar51 >> 24u ) & 15u );
	let nodeConst15 = vec3<u32>( tsl_mod_vec3( ( nodeVar36 + vec3<f32>( 0.0, 0.0, 1.0 ) ), vec3<f32>( 8.0 ) ) );
	nodeVar55 = ( ( nodeConst15.x * 1664525u ) + 1013904223u );
	nodeVar56 = ( ( nodeConst15.y * 1664525u ) + 1013904223u );
	nodeVar57 = ( ( nodeConst15.z * 1664525u ) + 1013904223u );
	nodeVar55 = ( nodeVar55 + ( nodeVar56 * nodeVar57 ) );
	nodeVar56 = ( nodeVar56 + ( nodeVar57 * nodeVar55 ) );
	nodeVar57 = ( nodeVar57 + ( nodeVar55 * nodeVar56 ) );
	nodeVar55 = ( nodeVar55 ^ ( nodeVar55 >> 16u ) );
	nodeVar56 = ( nodeVar56 ^ ( nodeVar56 >> 16u ) );
	nodeVar57 = ( nodeVar57 ^ ( nodeVar57 >> 16u ) );
	nodeVar55 = ( nodeVar55 + ( nodeVar56 * nodeVar57 ) );
	nodeVar56 = ( nodeVar56 + ( nodeVar57 * nodeVar55 ) );
	nodeVar57 = ( nodeVar57 + ( nodeVar55 * nodeVar56 ) );
	nodeVar58 = ( ( nodeVar55 >> 24u ) & 15u );
	let nodeConst16 = vec3<u32>( tsl_mod_vec3( ( nodeVar36 + vec3<f32>( 1.0, 0.0, 1.0 ) ), vec3<f32>( 8.0 ) ) );
	nodeVar59 = ( ( nodeConst16.x * 1664525u ) + 1013904223u );
	nodeVar60 = ( ( nodeConst16.y * 1664525u ) + 1013904223u );
	nodeVar61 = ( ( nodeConst16.z * 1664525u ) + 1013904223u );
	nodeVar59 = ( nodeVar59 + ( nodeVar60 * nodeVar61 ) );
	nodeVar60 = ( nodeVar60 + ( nodeVar61 * nodeVar59 ) );
	nodeVar61 = ( nodeVar61 + ( nodeVar59 * nodeVar60 ) );
	nodeVar59 = ( nodeVar59 ^ ( nodeVar59 >> 16u ) );
	nodeVar60 = ( nodeVar60 ^ ( nodeVar60 >> 16u ) );
	nodeVar61 = ( nodeVar61 ^ ( nodeVar61 >> 16u ) );
	nodeVar59 = ( nodeVar59 + ( nodeVar60 * nodeVar61 ) );
	nodeVar60 = ( nodeVar60 + ( nodeVar61 * nodeVar59 ) );
	nodeVar61 = ( nodeVar61 + ( nodeVar59 * nodeVar60 ) );
	nodeVar62 = ( ( nodeVar59 >> 24u ) & 15u );
	let nodeConst17 = vec3<u32>( tsl_mod_vec3( ( nodeVar36 + vec3<f32>( 0.0, 1.0, 1.0 ) ), vec3<f32>( 8.0 ) ) );
	nodeVar63 = ( ( nodeConst17.x * 1664525u ) + 1013904223u );
	nodeVar64 = ( ( nodeConst17.y * 1664525u ) + 1013904223u );
	nodeVar65 = ( ( nodeConst17.z * 1664525u ) + 1013904223u );
	nodeVar63 = ( nodeVar63 + ( nodeVar64 * nodeVar65 ) );
	nodeVar64 = ( nodeVar64 + ( nodeVar65 * nodeVar63 ) );
	nodeVar65 = ( nodeVar65 + ( nodeVar63 * nodeVar64 ) );
	nodeVar63 = ( nodeVar63 ^ ( nodeVar63 >> 16u ) );
	nodeVar64 = ( nodeVar64 ^ ( nodeVar64 >> 16u ) );
	nodeVar65 = ( nodeVar65 ^ ( nodeVar65 >> 16u ) );
	nodeVar63 = ( nodeVar63 + ( nodeVar64 * nodeVar65 ) );
	nodeVar64 = ( nodeVar64 + ( nodeVar65 * nodeVar63 ) );
	nodeVar65 = ( nodeVar65 + ( nodeVar63 * nodeVar64 ) );
	nodeVar66 = ( ( nodeVar63 >> 24u ) & 15u );
	let nodeConst18 = vec3<u32>( tsl_mod_vec3( ( nodeVar36 + vec3<f32>( 1.0, 1.0, 1.0 ) ), vec3<f32>( 8.0 ) ) );
	nodeVar67 = ( ( nodeConst18.x * 1664525u ) + 1013904223u );
	nodeVar68 = ( ( nodeConst18.y * 1664525u ) + 1013904223u );
	nodeVar69 = ( ( nodeConst18.z * 1664525u ) + 1013904223u );
	nodeVar67 = ( nodeVar67 + ( nodeVar68 * nodeVar69 ) );
	nodeVar68 = ( nodeVar68 + ( nodeVar69 * nodeVar67 ) );
	nodeVar69 = ( nodeVar69 + ( nodeVar67 * nodeVar68 ) );
	nodeVar67 = ( nodeVar67 ^ ( nodeVar67 >> 16u ) );
	nodeVar68 = ( nodeVar68 ^ ( nodeVar68 >> 16u ) );
	nodeVar69 = ( nodeVar69 ^ ( nodeVar69 >> 16u ) );
	nodeVar67 = ( nodeVar67 + ( nodeVar68 * nodeVar69 ) );
	nodeVar68 = ( nodeVar68 + ( nodeVar69 * nodeVar67 ) );
	nodeVar69 = ( nodeVar69 + ( nodeVar67 * nodeVar68 ) );
	nodeVar70 = ( ( nodeVar67 >> 24u ) & 15u );
	let nodeConst19 = ( vec3<f32>( nodeVar0, 0.5 ) * vec3<f32>( 16.0 ) );
	nodeVar71 = floor( nodeConst19 );
	nodeVar72 = fract( nodeConst19 );
	nodeVar73 = ( ( ( nodeVar72 * nodeVar72 ) * nodeVar72 ) * ( ( nodeVar72 * ( ( nodeVar72 * vec3<f32>( 6.0 ) ) - vec3<f32>( 15.0 ) ) ) + vec3<f32>( 10.0 ) ) );
	let nodeConst20 = vec3<u32>( tsl_mod_vec3( ( nodeVar71 + vec3<f32>( 0.0, 0.0, 0.0 ) ), vec3<f32>( 16.0 ) ) );
	nodeVar74 = ( ( nodeConst20.x * 1664525u ) + 1013904223u );
	nodeVar75 = ( ( nodeConst20.y * 1664525u ) + 1013904223u );
	nodeVar76 = ( ( nodeConst20.z * 1664525u ) + 1013904223u );
	nodeVar74 = ( nodeVar74 + ( nodeVar75 * nodeVar76 ) );
	nodeVar75 = ( nodeVar75 + ( nodeVar76 * nodeVar74 ) );
	nodeVar76 = ( nodeVar76 + ( nodeVar74 * nodeVar75 ) );
	nodeVar74 = ( nodeVar74 ^ ( nodeVar74 >> 16u ) );
	nodeVar75 = ( nodeVar75 ^ ( nodeVar75 >> 16u ) );
	nodeVar76 = ( nodeVar76 ^ ( nodeVar76 >> 16u ) );
	nodeVar74 = ( nodeVar74 + ( nodeVar75 * nodeVar76 ) );
	nodeVar75 = ( nodeVar75 + ( nodeVar76 * nodeVar74 ) );
	nodeVar76 = ( nodeVar76 + ( nodeVar74 * nodeVar75 ) );
	nodeVar77 = ( ( nodeVar74 >> 24u ) & 15u );
	let nodeConst21 = vec3<u32>( tsl_mod_vec3( ( nodeVar71 + vec3<f32>( 1.0, 0.0, 0.0 ) ), vec3<f32>( 16.0 ) ) );
	nodeVar78 = ( ( nodeConst21.x * 1664525u ) + 1013904223u );
	nodeVar79 = ( ( nodeConst21.y * 1664525u ) + 1013904223u );
	nodeVar80 = ( ( nodeConst21.z * 1664525u ) + 1013904223u );
	nodeVar78 = ( nodeVar78 + ( nodeVar79 * nodeVar80 ) );
	nodeVar79 = ( nodeVar79 + ( nodeVar80 * nodeVar78 ) );
	nodeVar80 = ( nodeVar80 + ( nodeVar78 * nodeVar79 ) );
	nodeVar78 = ( nodeVar78 ^ ( nodeVar78 >> 16u ) );
	nodeVar79 = ( nodeVar79 ^ ( nodeVar79 >> 16u ) );
	nodeVar80 = ( nodeVar80 ^ ( nodeVar80 >> 16u ) );
	nodeVar78 = ( nodeVar78 + ( nodeVar79 * nodeVar80 ) );
	nodeVar79 = ( nodeVar79 + ( nodeVar80 * nodeVar78 ) );
	nodeVar80 = ( nodeVar80 + ( nodeVar78 * nodeVar79 ) );
	nodeVar81 = ( ( nodeVar78 >> 24u ) & 15u );
	let nodeConst22 = vec3<u32>( tsl_mod_vec3( ( nodeVar71 + vec3<f32>( 0.0, 1.0, 0.0 ) ), vec3<f32>( 16.0 ) ) );
	nodeVar82 = ( ( nodeConst22.x * 1664525u ) + 1013904223u );
	nodeVar83 = ( ( nodeConst22.y * 1664525u ) + 1013904223u );
	nodeVar84 = ( ( nodeConst22.z * 1664525u ) + 1013904223u );
	nodeVar82 = ( nodeVar82 + ( nodeVar83 * nodeVar84 ) );
	nodeVar83 = ( nodeVar83 + ( nodeVar84 * nodeVar82 ) );
	nodeVar84 = ( nodeVar84 + ( nodeVar82 * nodeVar83 ) );
	nodeVar82 = ( nodeVar82 ^ ( nodeVar82 >> 16u ) );
	nodeVar83 = ( nodeVar83 ^ ( nodeVar83 >> 16u ) );
	nodeVar84 = ( nodeVar84 ^ ( nodeVar84 >> 16u ) );
	nodeVar82 = ( nodeVar82 + ( nodeVar83 * nodeVar84 ) );
	nodeVar83 = ( nodeVar83 + ( nodeVar84 * nodeVar82 ) );
	nodeVar84 = ( nodeVar84 + ( nodeVar82 * nodeVar83 ) );
	nodeVar85 = ( ( nodeVar82 >> 24u ) & 15u );
	let nodeConst23 = vec3<u32>( tsl_mod_vec3( ( nodeVar71 + vec3<f32>( 1.0, 1.0, 0.0 ) ), vec3<f32>( 16.0 ) ) );
	nodeVar86 = ( ( nodeConst23.x * 1664525u ) + 1013904223u );
	nodeVar87 = ( ( nodeConst23.y * 1664525u ) + 1013904223u );
	nodeVar88 = ( ( nodeConst23.z * 1664525u ) + 1013904223u );
	nodeVar86 = ( nodeVar86 + ( nodeVar87 * nodeVar88 ) );
	nodeVar87 = ( nodeVar87 + ( nodeVar88 * nodeVar86 ) );
	nodeVar88 = ( nodeVar88 + ( nodeVar86 * nodeVar87 ) );
	nodeVar86 = ( nodeVar86 ^ ( nodeVar86 >> 16u ) );
	nodeVar87 = ( nodeVar87 ^ ( nodeVar87 >> 16u ) );
	nodeVar88 = ( nodeVar88 ^ ( nodeVar88 >> 16u ) );
	nodeVar86 = ( nodeVar86 + ( nodeVar87 * nodeVar88 ) );
	nodeVar87 = ( nodeVar87 + ( nodeVar88 * nodeVar86 ) );
	nodeVar88 = ( nodeVar88 + ( nodeVar86 * nodeVar87 ) );
	nodeVar89 = ( ( nodeVar86 >> 24u ) & 15u );
	let nodeConst24 = vec3<u32>( tsl_mod_vec3( ( nodeVar71 + vec3<f32>( 0.0, 0.0, 1.0 ) ), vec3<f32>( 16.0 ) ) );
	nodeVar90 = ( ( nodeConst24.x * 1664525u ) + 1013904223u );
	nodeVar91 = ( ( nodeConst24.y * 1664525u ) + 1013904223u );
	nodeVar92 = ( ( nodeConst24.z * 1664525u ) + 1013904223u );
	nodeVar90 = ( nodeVar90 + ( nodeVar91 * nodeVar92 ) );
	nodeVar91 = ( nodeVar91 + ( nodeVar92 * nodeVar90 ) );
	nodeVar92 = ( nodeVar92 + ( nodeVar90 * nodeVar91 ) );
	nodeVar90 = ( nodeVar90 ^ ( nodeVar90 >> 16u ) );
	nodeVar91 = ( nodeVar91 ^ ( nodeVar91 >> 16u ) );
	nodeVar92 = ( nodeVar92 ^ ( nodeVar92 >> 16u ) );
	nodeVar90 = ( nodeVar90 + ( nodeVar91 * nodeVar92 ) );
	nodeVar91 = ( nodeVar91 + ( nodeVar92 * nodeVar90 ) );
	nodeVar92 = ( nodeVar92 + ( nodeVar90 * nodeVar91 ) );
	nodeVar93 = ( ( nodeVar90 >> 24u ) & 15u );
	let nodeConst25 = vec3<u32>( tsl_mod_vec3( ( nodeVar71 + vec3<f32>( 1.0, 0.0, 1.0 ) ), vec3<f32>( 16.0 ) ) );
	nodeVar94 = ( ( nodeConst25.x * 1664525u ) + 1013904223u );
	nodeVar95 = ( ( nodeConst25.y * 1664525u ) + 1013904223u );
	nodeVar96 = ( ( nodeConst25.z * 1664525u ) + 1013904223u );
	nodeVar94 = ( nodeVar94 + ( nodeVar95 * nodeVar96 ) );
	nodeVar95 = ( nodeVar95 + ( nodeVar96 * nodeVar94 ) );
	nodeVar96 = ( nodeVar96 + ( nodeVar94 * nodeVar95 ) );
	nodeVar94 = ( nodeVar94 ^ ( nodeVar94 >> 16u ) );
	nodeVar95 = ( nodeVar95 ^ ( nodeVar95 >> 16u ) );
	nodeVar96 = ( nodeVar96 ^ ( nodeVar96 >> 16u ) );
	nodeVar94 = ( nodeVar94 + ( nodeVar95 * nodeVar96 ) );
	nodeVar95 = ( nodeVar95 + ( nodeVar96 * nodeVar94 ) );
	nodeVar96 = ( nodeVar96 + ( nodeVar94 * nodeVar95 ) );
	nodeVar97 = ( ( nodeVar94 >> 24u ) & 15u );
	let nodeConst26 = vec3<u32>( tsl_mod_vec3( ( nodeVar71 + vec3<f32>( 0.0, 1.0, 1.0 ) ), vec3<f32>( 16.0 ) ) );
	nodeVar98 = ( ( nodeConst26.x * 1664525u ) + 1013904223u );
	nodeVar99 = ( ( nodeConst26.y * 1664525u ) + 1013904223u );
	nodeVar100 = ( ( nodeConst26.z * 1664525u ) + 1013904223u );
	nodeVar98 = ( nodeVar98 + ( nodeVar99 * nodeVar100 ) );
	nodeVar99 = ( nodeVar99 + ( nodeVar100 * nodeVar98 ) );
	nodeVar100 = ( nodeVar100 + ( nodeVar98 * nodeVar99 ) );
	nodeVar98 = ( nodeVar98 ^ ( nodeVar98 >> 16u ) );
	nodeVar99 = ( nodeVar99 ^ ( nodeVar99 >> 16u ) );
	nodeVar100 = ( nodeVar100 ^ ( nodeVar100 >> 16u ) );
	nodeVar98 = ( nodeVar98 + ( nodeVar99 * nodeVar100 ) );
	nodeVar99 = ( nodeVar99 + ( nodeVar100 * nodeVar98 ) );
	nodeVar100 = ( nodeVar100 + ( nodeVar98 * nodeVar99 ) );
	nodeVar101 = ( ( nodeVar98 >> 24u ) & 15u );
	let nodeConst27 = vec3<u32>( tsl_mod_vec3( ( nodeVar71 + vec3<f32>( 1.0, 1.0, 1.0 ) ), vec3<f32>( 16.0 ) ) );
	nodeVar102 = ( ( nodeConst27.x * 1664525u ) + 1013904223u );
	nodeVar103 = ( ( nodeConst27.y * 1664525u ) + 1013904223u );
	nodeVar104 = ( ( nodeConst27.z * 1664525u ) + 1013904223u );
	nodeVar102 = ( nodeVar102 + ( nodeVar103 * nodeVar104 ) );
	nodeVar103 = ( nodeVar103 + ( nodeVar104 * nodeVar102 ) );
	nodeVar104 = ( nodeVar104 + ( nodeVar102 * nodeVar103 ) );
	nodeVar102 = ( nodeVar102 ^ ( nodeVar102 >> 16u ) );
	nodeVar103 = ( nodeVar103 ^ ( nodeVar103 >> 16u ) );
	nodeVar104 = ( nodeVar104 ^ ( nodeVar104 >> 16u ) );
	nodeVar102 = ( nodeVar102 + ( nodeVar103 * nodeVar104 ) );
	nodeVar103 = ( nodeVar103 + ( nodeVar104 * nodeVar102 ) );
	nodeVar104 = ( nodeVar104 + ( nodeVar102 * nodeVar103 ) );
	nodeVar105 = ( ( nodeVar102 >> 24u ) & 15u );
	let nodeConst28 = ( vec3<f32>( nodeVar0, 0.5 ) * vec3<f32>( 32.0 ) );
	nodeVar106 = floor( nodeConst28 );
	nodeVar107 = fract( nodeConst28 );
	nodeVar108 = ( ( ( nodeVar107 * nodeVar107 ) * nodeVar107 ) * ( ( nodeVar107 * ( ( nodeVar107 * vec3<f32>( 6.0 ) ) - vec3<f32>( 15.0 ) ) ) + vec3<f32>( 10.0 ) ) );
	let nodeConst29 = vec3<u32>( tsl_mod_vec3( ( nodeVar106 + vec3<f32>( 0.0, 0.0, 0.0 ) ), vec3<f32>( 32.0 ) ) );
	nodeVar109 = ( ( nodeConst29.x * 1664525u ) + 1013904223u );
	nodeVar110 = ( ( nodeConst29.y * 1664525u ) + 1013904223u );
	nodeVar111 = ( ( nodeConst29.z * 1664525u ) + 1013904223u );
	nodeVar109 = ( nodeVar109 + ( nodeVar110 * nodeVar111 ) );
	nodeVar110 = ( nodeVar110 + ( nodeVar111 * nodeVar109 ) );
	nodeVar111 = ( nodeVar111 + ( nodeVar109 * nodeVar110 ) );
	nodeVar109 = ( nodeVar109 ^ ( nodeVar109 >> 16u ) );
	nodeVar110 = ( nodeVar110 ^ ( nodeVar110 >> 16u ) );
	nodeVar111 = ( nodeVar111 ^ ( nodeVar111 >> 16u ) );
	nodeVar109 = ( nodeVar109 + ( nodeVar110 * nodeVar111 ) );
	nodeVar110 = ( nodeVar110 + ( nodeVar111 * nodeVar109 ) );
	nodeVar111 = ( nodeVar111 + ( nodeVar109 * nodeVar110 ) );
	nodeVar112 = ( ( nodeVar109 >> 24u ) & 15u );
	let nodeConst30 = vec3<u32>( tsl_mod_vec3( ( nodeVar106 + vec3<f32>( 1.0, 0.0, 0.0 ) ), vec3<f32>( 32.0 ) ) );
	nodeVar113 = ( ( nodeConst30.x * 1664525u ) + 1013904223u );
	nodeVar114 = ( ( nodeConst30.y * 1664525u ) + 1013904223u );
	nodeVar115 = ( ( nodeConst30.z * 1664525u ) + 1013904223u );
	nodeVar113 = ( nodeVar113 + ( nodeVar114 * nodeVar115 ) );
	nodeVar114 = ( nodeVar114 + ( nodeVar115 * nodeVar113 ) );
	nodeVar115 = ( nodeVar115 + ( nodeVar113 * nodeVar114 ) );
	nodeVar113 = ( nodeVar113 ^ ( nodeVar113 >> 16u ) );
	nodeVar114 = ( nodeVar114 ^ ( nodeVar114 >> 16u ) );
	nodeVar115 = ( nodeVar115 ^ ( nodeVar115 >> 16u ) );
	nodeVar113 = ( nodeVar113 + ( nodeVar114 * nodeVar115 ) );
	nodeVar114 = ( nodeVar114 + ( nodeVar115 * nodeVar113 ) );
	nodeVar115 = ( nodeVar115 + ( nodeVar113 * nodeVar114 ) );
	nodeVar116 = ( ( nodeVar113 >> 24u ) & 15u );
	let nodeConst31 = vec3<u32>( tsl_mod_vec3( ( nodeVar106 + vec3<f32>( 0.0, 1.0, 0.0 ) ), vec3<f32>( 32.0 ) ) );
	nodeVar117 = ( ( nodeConst31.x * 1664525u ) + 1013904223u );
	nodeVar118 = ( ( nodeConst31.y * 1664525u ) + 1013904223u );
	nodeVar119 = ( ( nodeConst31.z * 1664525u ) + 1013904223u );
	nodeVar117 = ( nodeVar117 + ( nodeVar118 * nodeVar119 ) );
	nodeVar118 = ( nodeVar118 + ( nodeVar119 * nodeVar117 ) );
	nodeVar119 = ( nodeVar119 + ( nodeVar117 * nodeVar118 ) );
	nodeVar117 = ( nodeVar117 ^ ( nodeVar117 >> 16u ) );
	nodeVar118 = ( nodeVar118 ^ ( nodeVar118 >> 16u ) );
	nodeVar119 = ( nodeVar119 ^ ( nodeVar119 >> 16u ) );
	nodeVar117 = ( nodeVar117 + ( nodeVar118 * nodeVar119 ) );
	nodeVar118 = ( nodeVar118 + ( nodeVar119 * nodeVar117 ) );
	nodeVar119 = ( nodeVar119 + ( nodeVar117 * nodeVar118 ) );
	nodeVar120 = ( ( nodeVar117 >> 24u ) & 15u );
	let nodeConst32 = vec3<u32>( tsl_mod_vec3( ( nodeVar106 + vec3<f32>( 1.0, 1.0, 0.0 ) ), vec3<f32>( 32.0 ) ) );
	nodeVar121 = ( ( nodeConst32.x * 1664525u ) + 1013904223u );
	nodeVar122 = ( ( nodeConst32.y * 1664525u ) + 1013904223u );
	nodeVar123 = ( ( nodeConst32.z * 1664525u ) + 1013904223u );
	nodeVar121 = ( nodeVar121 + ( nodeVar122 * nodeVar123 ) );
	nodeVar122 = ( nodeVar122 + ( nodeVar123 * nodeVar121 ) );
	nodeVar123 = ( nodeVar123 + ( nodeVar121 * nodeVar122 ) );
	nodeVar121 = ( nodeVar121 ^ ( nodeVar121 >> 16u ) );
	nodeVar122 = ( nodeVar122 ^ ( nodeVar122 >> 16u ) );
	nodeVar123 = ( nodeVar123 ^ ( nodeVar123 >> 16u ) );
	nodeVar121 = ( nodeVar121 + ( nodeVar122 * nodeVar123 ) );
	nodeVar122 = ( nodeVar122 + ( nodeVar123 * nodeVar121 ) );
	nodeVar123 = ( nodeVar123 + ( nodeVar121 * nodeVar122 ) );
	nodeVar124 = ( ( nodeVar121 >> 24u ) & 15u );
	let nodeConst33 = vec3<u32>( tsl_mod_vec3( ( nodeVar106 + vec3<f32>( 0.0, 0.0, 1.0 ) ), vec3<f32>( 32.0 ) ) );
	nodeVar125 = ( ( nodeConst33.x * 1664525u ) + 1013904223u );
	nodeVar126 = ( ( nodeConst33.y * 1664525u ) + 1013904223u );
	nodeVar127 = ( ( nodeConst33.z * 1664525u ) + 1013904223u );
	nodeVar125 = ( nodeVar125 + ( nodeVar126 * nodeVar127 ) );
	nodeVar126 = ( nodeVar126 + ( nodeVar127 * nodeVar125 ) );
	nodeVar127 = ( nodeVar127 + ( nodeVar125 * nodeVar126 ) );
	nodeVar125 = ( nodeVar125 ^ ( nodeVar125 >> 16u ) );
	nodeVar126 = ( nodeVar126 ^ ( nodeVar126 >> 16u ) );
	nodeVar127 = ( nodeVar127 ^ ( nodeVar127 >> 16u ) );
	nodeVar125 = ( nodeVar125 + ( nodeVar126 * nodeVar127 ) );
	nodeVar126 = ( nodeVar126 + ( nodeVar127 * nodeVar125 ) );
	nodeVar127 = ( nodeVar127 + ( nodeVar125 * nodeVar126 ) );
	nodeVar128 = ( ( nodeVar125 >> 24u ) & 15u );
	let nodeConst34 = vec3<u32>( tsl_mod_vec3( ( nodeVar106 + vec3<f32>( 1.0, 0.0, 1.0 ) ), vec3<f32>( 32.0 ) ) );
	nodeVar129 = ( ( nodeConst34.x * 1664525u ) + 1013904223u );
	nodeVar130 = ( ( nodeConst34.y * 1664525u ) + 1013904223u );
	nodeVar131 = ( ( nodeConst34.z * 1664525u ) + 1013904223u );
	nodeVar129 = ( nodeVar129 + ( nodeVar130 * nodeVar131 ) );
	nodeVar130 = ( nodeVar130 + ( nodeVar131 * nodeVar129 ) );
	nodeVar131 = ( nodeVar131 + ( nodeVar129 * nodeVar130 ) );
	nodeVar129 = ( nodeVar129 ^ ( nodeVar129 >> 16u ) );
	nodeVar130 = ( nodeVar130 ^ ( nodeVar130 >> 16u ) );
	nodeVar131 = ( nodeVar131 ^ ( nodeVar131 >> 16u ) );
	nodeVar129 = ( nodeVar129 + ( nodeVar130 * nodeVar131 ) );
	nodeVar130 = ( nodeVar130 + ( nodeVar131 * nodeVar129 ) );
	nodeVar131 = ( nodeVar131 + ( nodeVar129 * nodeVar130 ) );
	nodeVar132 = ( ( nodeVar129 >> 24u ) & 15u );
	let nodeConst35 = vec3<u32>( tsl_mod_vec3( ( nodeVar106 + vec3<f32>( 0.0, 1.0, 1.0 ) ), vec3<f32>( 32.0 ) ) );
	nodeVar133 = ( ( nodeConst35.x * 1664525u ) + 1013904223u );
	nodeVar134 = ( ( nodeConst35.y * 1664525u ) + 1013904223u );
	nodeVar135 = ( ( nodeConst35.z * 1664525u ) + 1013904223u );
	nodeVar133 = ( nodeVar133 + ( nodeVar134 * nodeVar135 ) );
	nodeVar134 = ( nodeVar134 + ( nodeVar135 * nodeVar133 ) );
	nodeVar135 = ( nodeVar135 + ( nodeVar133 * nodeVar134 ) );
	nodeVar133 = ( nodeVar133 ^ ( nodeVar133 >> 16u ) );
	nodeVar134 = ( nodeVar134 ^ ( nodeVar134 >> 16u ) );
	nodeVar135 = ( nodeVar135 ^ ( nodeVar135 >> 16u ) );
	nodeVar133 = ( nodeVar133 + ( nodeVar134 * nodeVar135 ) );
	nodeVar134 = ( nodeVar134 + ( nodeVar135 * nodeVar133 ) );
	nodeVar135 = ( nodeVar135 + ( nodeVar133 * nodeVar134 ) );
	nodeVar136 = ( ( nodeVar133 >> 24u ) & 15u );
	let nodeConst36 = vec3<u32>( tsl_mod_vec3( ( nodeVar106 + vec3<f32>( 1.0, 1.0, 1.0 ) ), vec3<f32>( 32.0 ) ) );
	nodeVar137 = ( ( nodeConst36.x * 1664525u ) + 1013904223u );
	nodeVar138 = ( ( nodeConst36.y * 1664525u ) + 1013904223u );
	nodeVar139 = ( ( nodeConst36.z * 1664525u ) + 1013904223u );
	nodeVar137 = ( nodeVar137 + ( nodeVar138 * nodeVar139 ) );
	nodeVar138 = ( nodeVar138 + ( nodeVar139 * nodeVar137 ) );
	nodeVar139 = ( nodeVar139 + ( nodeVar137 * nodeVar138 ) );
	nodeVar137 = ( nodeVar137 ^ ( nodeVar137 >> 16u ) );
	nodeVar138 = ( nodeVar138 ^ ( nodeVar138 >> 16u ) );
	nodeVar139 = ( nodeVar139 ^ ( nodeVar139 >> 16u ) );
	nodeVar137 = ( nodeVar137 + ( nodeVar138 * nodeVar139 ) );
	nodeVar138 = ( nodeVar138 + ( nodeVar139 * nodeVar137 ) );
	nodeVar139 = ( nodeVar139 + ( nodeVar137 * nodeVar138 ) );
	nodeVar140 = ( ( nodeVar137 >> 24u ) & 15u );
	let nodeConst37 = ( vec3<f32>( nodeVar0, 0.5 ) * vec3<f32>( 64.0 ) );
	nodeVar141 = floor( nodeConst37 );
	nodeVar142 = fract( nodeConst37 );
	nodeVar143 = ( ( ( nodeVar142 * nodeVar142 ) * nodeVar142 ) * ( ( nodeVar142 * ( ( nodeVar142 * vec3<f32>( 6.0 ) ) - vec3<f32>( 15.0 ) ) ) + vec3<f32>( 10.0 ) ) );
	let nodeConst38 = vec3<u32>( tsl_mod_vec3( ( nodeVar141 + vec3<f32>( 0.0, 0.0, 0.0 ) ), vec3<f32>( 64.0 ) ) );
	nodeVar144 = ( ( nodeConst38.x * 1664525u ) + 1013904223u );
	nodeVar145 = ( ( nodeConst38.y * 1664525u ) + 1013904223u );
	nodeVar146 = ( ( nodeConst38.z * 1664525u ) + 1013904223u );
	nodeVar144 = ( nodeVar144 + ( nodeVar145 * nodeVar146 ) );
	nodeVar145 = ( nodeVar145 + ( nodeVar146 * nodeVar144 ) );
	nodeVar146 = ( nodeVar146 + ( nodeVar144 * nodeVar145 ) );
	nodeVar144 = ( nodeVar144 ^ ( nodeVar144 >> 16u ) );
	nodeVar145 = ( nodeVar145 ^ ( nodeVar145 >> 16u ) );
	nodeVar146 = ( nodeVar146 ^ ( nodeVar146 >> 16u ) );
	nodeVar144 = ( nodeVar144 + ( nodeVar145 * nodeVar146 ) );
	nodeVar145 = ( nodeVar145 + ( nodeVar146 * nodeVar144 ) );
	nodeVar146 = ( nodeVar146 + ( nodeVar144 * nodeVar145 ) );
	nodeVar147 = ( ( nodeVar144 >> 24u ) & 15u );
	let nodeConst39 = vec3<u32>( tsl_mod_vec3( ( nodeVar141 + vec3<f32>( 1.0, 0.0, 0.0 ) ), vec3<f32>( 64.0 ) ) );
	nodeVar148 = ( ( nodeConst39.x * 1664525u ) + 1013904223u );
	nodeVar149 = ( ( nodeConst39.y * 1664525u ) + 1013904223u );
	nodeVar150 = ( ( nodeConst39.z * 1664525u ) + 1013904223u );
	nodeVar148 = ( nodeVar148 + ( nodeVar149 * nodeVar150 ) );
	nodeVar149 = ( nodeVar149 + ( nodeVar150 * nodeVar148 ) );
	nodeVar150 = ( nodeVar150 + ( nodeVar148 * nodeVar149 ) );
	nodeVar148 = ( nodeVar148 ^ ( nodeVar148 >> 16u ) );
	nodeVar149 = ( nodeVar149 ^ ( nodeVar149 >> 16u ) );
	nodeVar150 = ( nodeVar150 ^ ( nodeVar150 >> 16u ) );
	nodeVar148 = ( nodeVar148 + ( nodeVar149 * nodeVar150 ) );
	nodeVar149 = ( nodeVar149 + ( nodeVar150 * nodeVar148 ) );
	nodeVar150 = ( nodeVar150 + ( nodeVar148 * nodeVar149 ) );
	nodeVar151 = ( ( nodeVar148 >> 24u ) & 15u );
	let nodeConst40 = vec3<u32>( tsl_mod_vec3( ( nodeVar141 + vec3<f32>( 0.0, 1.0, 0.0 ) ), vec3<f32>( 64.0 ) ) );
	nodeVar152 = ( ( nodeConst40.x * 1664525u ) + 1013904223u );
	nodeVar153 = ( ( nodeConst40.y * 1664525u ) + 1013904223u );
	nodeVar154 = ( ( nodeConst40.z * 1664525u ) + 1013904223u );
	nodeVar152 = ( nodeVar152 + ( nodeVar153 * nodeVar154 ) );
	nodeVar153 = ( nodeVar153 + ( nodeVar154 * nodeVar152 ) );
	nodeVar154 = ( nodeVar154 + ( nodeVar152 * nodeVar153 ) );
	nodeVar152 = ( nodeVar152 ^ ( nodeVar152 >> 16u ) );
	nodeVar153 = ( nodeVar153 ^ ( nodeVar153 >> 16u ) );
	nodeVar154 = ( nodeVar154 ^ ( nodeVar154 >> 16u ) );
	nodeVar152 = ( nodeVar152 + ( nodeVar153 * nodeVar154 ) );
	nodeVar153 = ( nodeVar153 + ( nodeVar154 * nodeVar152 ) );
	nodeVar154 = ( nodeVar154 + ( nodeVar152 * nodeVar153 ) );
	nodeVar155 = ( ( nodeVar152 >> 24u ) & 15u );
	let nodeConst41 = vec3<u32>( tsl_mod_vec3( ( nodeVar141 + vec3<f32>( 1.0, 1.0, 0.0 ) ), vec3<f32>( 64.0 ) ) );
	nodeVar156 = ( ( nodeConst41.x * 1664525u ) + 1013904223u );
	nodeVar157 = ( ( nodeConst41.y * 1664525u ) + 1013904223u );
	nodeVar158 = ( ( nodeConst41.z * 1664525u ) + 1013904223u );
	nodeVar156 = ( nodeVar156 + ( nodeVar157 * nodeVar158 ) );
	nodeVar157 = ( nodeVar157 + ( nodeVar158 * nodeVar156 ) );
	nodeVar158 = ( nodeVar158 + ( nodeVar156 * nodeVar157 ) );
	nodeVar156 = ( nodeVar156 ^ ( nodeVar156 >> 16u ) );
	nodeVar157 = ( nodeVar157 ^ ( nodeVar157 >> 16u ) );
	nodeVar158 = ( nodeVar158 ^ ( nodeVar158 >> 16u ) );
	nodeVar156 = ( nodeVar156 + ( nodeVar157 * nodeVar158 ) );
	nodeVar157 = ( nodeVar157 + ( nodeVar158 * nodeVar156 ) );
	nodeVar158 = ( nodeVar158 + ( nodeVar156 * nodeVar157 ) );
	nodeVar159 = ( ( nodeVar156 >> 24u ) & 15u );
	let nodeConst42 = vec3<u32>( tsl_mod_vec3( ( nodeVar141 + vec3<f32>( 0.0, 0.0, 1.0 ) ), vec3<f32>( 64.0 ) ) );
	nodeVar160 = ( ( nodeConst42.x * 1664525u ) + 1013904223u );
	nodeVar161 = ( ( nodeConst42.y * 1664525u ) + 1013904223u );
	nodeVar162 = ( ( nodeConst42.z * 1664525u ) + 1013904223u );
	nodeVar160 = ( nodeVar160 + ( nodeVar161 * nodeVar162 ) );
	nodeVar161 = ( nodeVar161 + ( nodeVar162 * nodeVar160 ) );
	nodeVar162 = ( nodeVar162 + ( nodeVar160 * nodeVar161 ) );
	nodeVar160 = ( nodeVar160 ^ ( nodeVar160 >> 16u ) );
	nodeVar161 = ( nodeVar161 ^ ( nodeVar161 >> 16u ) );
	nodeVar162 = ( nodeVar162 ^ ( nodeVar162 >> 16u ) );
	nodeVar160 = ( nodeVar160 + ( nodeVar161 * nodeVar162 ) );
	nodeVar161 = ( nodeVar161 + ( nodeVar162 * nodeVar160 ) );
	nodeVar162 = ( nodeVar162 + ( nodeVar160 * nodeVar161 ) );
	nodeVar163 = ( ( nodeVar160 >> 24u ) & 15u );
	let nodeConst43 = vec3<u32>( tsl_mod_vec3( ( nodeVar141 + vec3<f32>( 1.0, 0.0, 1.0 ) ), vec3<f32>( 64.0 ) ) );
	nodeVar164 = ( ( nodeConst43.x * 1664525u ) + 1013904223u );
	nodeVar165 = ( ( nodeConst43.y * 1664525u ) + 1013904223u );
	nodeVar166 = ( ( nodeConst43.z * 1664525u ) + 1013904223u );
	nodeVar164 = ( nodeVar164 + ( nodeVar165 * nodeVar166 ) );
	nodeVar165 = ( nodeVar165 + ( nodeVar166 * nodeVar164 ) );
	nodeVar166 = ( nodeVar166 + ( nodeVar164 * nodeVar165 ) );
	nodeVar164 = ( nodeVar164 ^ ( nodeVar164 >> 16u ) );
	nodeVar165 = ( nodeVar165 ^ ( nodeVar165 >> 16u ) );
	nodeVar166 = ( nodeVar166 ^ ( nodeVar166 >> 16u ) );
	nodeVar164 = ( nodeVar164 + ( nodeVar165 * nodeVar166 ) );
	nodeVar165 = ( nodeVar165 + ( nodeVar166 * nodeVar164 ) );
	nodeVar166 = ( nodeVar166 + ( nodeVar164 * nodeVar165 ) );
	nodeVar167 = ( ( nodeVar164 >> 24u ) & 15u );
	let nodeConst44 = vec3<u32>( tsl_mod_vec3( ( nodeVar141 + vec3<f32>( 0.0, 1.0, 1.0 ) ), vec3<f32>( 64.0 ) ) );
	nodeVar168 = ( ( nodeConst44.x * 1664525u ) + 1013904223u );
	nodeVar169 = ( ( nodeConst44.y * 1664525u ) + 1013904223u );
	nodeVar170 = ( ( nodeConst44.z * 1664525u ) + 1013904223u );
	nodeVar168 = ( nodeVar168 + ( nodeVar169 * nodeVar170 ) );
	nodeVar169 = ( nodeVar169 + ( nodeVar170 * nodeVar168 ) );
	nodeVar170 = ( nodeVar170 + ( nodeVar168 * nodeVar169 ) );
	nodeVar168 = ( nodeVar168 ^ ( nodeVar168 >> 16u ) );
	nodeVar169 = ( nodeVar169 ^ ( nodeVar169 >> 16u ) );
	nodeVar170 = ( nodeVar170 ^ ( nodeVar170 >> 16u ) );
	nodeVar168 = ( nodeVar168 + ( nodeVar169 * nodeVar170 ) );
	nodeVar169 = ( nodeVar169 + ( nodeVar170 * nodeVar168 ) );
	nodeVar170 = ( nodeVar170 + ( nodeVar168 * nodeVar169 ) );
	nodeVar171 = ( ( nodeVar168 >> 24u ) & 15u );
	let nodeConst45 = vec3<u32>( tsl_mod_vec3( ( nodeVar141 + vec3<f32>( 1.0, 1.0, 1.0 ) ), vec3<f32>( 64.0 ) ) );
	nodeVar172 = ( ( nodeConst45.x * 1664525u ) + 1013904223u );
	nodeVar173 = ( ( nodeConst45.y * 1664525u ) + 1013904223u );
	nodeVar174 = ( ( nodeConst45.z * 1664525u ) + 1013904223u );
	nodeVar172 = ( nodeVar172 + ( nodeVar173 * nodeVar174 ) );
	nodeVar173 = ( nodeVar173 + ( nodeVar174 * nodeVar172 ) );
	nodeVar174 = ( nodeVar174 + ( nodeVar172 * nodeVar173 ) );
	nodeVar172 = ( nodeVar172 ^ ( nodeVar172 >> 16u ) );
	nodeVar173 = ( nodeVar173 ^ ( nodeVar173 >> 16u ) );
	nodeVar174 = ( nodeVar174 ^ ( nodeVar174 >> 16u ) );
	nodeVar172 = ( nodeVar172 + ( nodeVar173 * nodeVar174 ) );
	nodeVar173 = ( nodeVar173 + ( nodeVar174 * nodeVar172 ) );
	nodeVar174 = ( nodeVar174 + ( nodeVar172 * nodeVar173 ) );
	nodeVar175 = ( ( nodeVar172 >> 24u ) & 15u );
	let nodeConst46 = ( vec3<f32>( nodeVar0, 13.87 ) * vec3<f32>( 6.0 ) );
	nodeVar176 = floor( nodeConst46 );
	nodeVar177 = fract( nodeConst46 );
	nodeVar178 = ( ( ( nodeVar177 * nodeVar177 ) * nodeVar177 ) * ( ( nodeVar177 * ( ( nodeVar177 * vec3<f32>( 6.0 ) ) - vec3<f32>( 15.0 ) ) ) + vec3<f32>( 10.0 ) ) );
	let nodeConst47 = vec3<u32>( tsl_mod_vec3( ( nodeVar176 + vec3<f32>( 0.0, 0.0, 0.0 ) ), vec3<f32>( 6.0 ) ) );
	nodeVar179 = ( ( nodeConst47.x * 1664525u ) + 1013904223u );
	nodeVar180 = ( ( nodeConst47.y * 1664525u ) + 1013904223u );
	nodeVar181 = ( ( nodeConst47.z * 1664525u ) + 1013904223u );
	nodeVar179 = ( nodeVar179 + ( nodeVar180 * nodeVar181 ) );
	nodeVar180 = ( nodeVar180 + ( nodeVar181 * nodeVar179 ) );
	nodeVar181 = ( nodeVar181 + ( nodeVar179 * nodeVar180 ) );
	nodeVar179 = ( nodeVar179 ^ ( nodeVar179 >> 16u ) );
	nodeVar180 = ( nodeVar180 ^ ( nodeVar180 >> 16u ) );
	nodeVar181 = ( nodeVar181 ^ ( nodeVar181 >> 16u ) );
	nodeVar179 = ( nodeVar179 + ( nodeVar180 * nodeVar181 ) );
	nodeVar180 = ( nodeVar180 + ( nodeVar181 * nodeVar179 ) );
	nodeVar181 = ( nodeVar181 + ( nodeVar179 * nodeVar180 ) );
	nodeVar182 = ( ( nodeVar179 >> 24u ) & 15u );
	let nodeConst48 = vec3<u32>( tsl_mod_vec3( ( nodeVar176 + vec3<f32>( 1.0, 0.0, 0.0 ) ), vec3<f32>( 6.0 ) ) );
	nodeVar183 = ( ( nodeConst48.x * 1664525u ) + 1013904223u );
	nodeVar184 = ( ( nodeConst48.y * 1664525u ) + 1013904223u );
	nodeVar185 = ( ( nodeConst48.z * 1664525u ) + 1013904223u );
	nodeVar183 = ( nodeVar183 + ( nodeVar184 * nodeVar185 ) );
	nodeVar184 = ( nodeVar184 + ( nodeVar185 * nodeVar183 ) );
	nodeVar185 = ( nodeVar185 + ( nodeVar183 * nodeVar184 ) );
	nodeVar183 = ( nodeVar183 ^ ( nodeVar183 >> 16u ) );
	nodeVar184 = ( nodeVar184 ^ ( nodeVar184 >> 16u ) );
	nodeVar185 = ( nodeVar185 ^ ( nodeVar185 >> 16u ) );
	nodeVar183 = ( nodeVar183 + ( nodeVar184 * nodeVar185 ) );
	nodeVar184 = ( nodeVar184 + ( nodeVar185 * nodeVar183 ) );
	nodeVar185 = ( nodeVar185 + ( nodeVar183 * nodeVar184 ) );
	nodeVar186 = ( ( nodeVar183 >> 24u ) & 15u );
	let nodeConst49 = vec3<u32>( tsl_mod_vec3( ( nodeVar176 + vec3<f32>( 0.0, 1.0, 0.0 ) ), vec3<f32>( 6.0 ) ) );
	nodeVar187 = ( ( nodeConst49.x * 1664525u ) + 1013904223u );
	nodeVar188 = ( ( nodeConst49.y * 1664525u ) + 1013904223u );
	nodeVar189 = ( ( nodeConst49.z * 1664525u ) + 1013904223u );
	nodeVar187 = ( nodeVar187 + ( nodeVar188 * nodeVar189 ) );
	nodeVar188 = ( nodeVar188 + ( nodeVar189 * nodeVar187 ) );
	nodeVar189 = ( nodeVar189 + ( nodeVar187 * nodeVar188 ) );
	nodeVar187 = ( nodeVar187 ^ ( nodeVar187 >> 16u ) );
	nodeVar188 = ( nodeVar188 ^ ( nodeVar188 >> 16u ) );
	nodeVar189 = ( nodeVar189 ^ ( nodeVar189 >> 16u ) );
	nodeVar187 = ( nodeVar187 + ( nodeVar188 * nodeVar189 ) );
	nodeVar188 = ( nodeVar188 + ( nodeVar189 * nodeVar187 ) );
	nodeVar189 = ( nodeVar189 + ( nodeVar187 * nodeVar188 ) );
	nodeVar190 = ( ( nodeVar187 >> 24u ) & 15u );
	let nodeConst50 = vec3<u32>( tsl_mod_vec3( ( nodeVar176 + vec3<f32>( 1.0, 1.0, 0.0 ) ), vec3<f32>( 6.0 ) ) );
	nodeVar191 = ( ( nodeConst50.x * 1664525u ) + 1013904223u );
	nodeVar192 = ( ( nodeConst50.y * 1664525u ) + 1013904223u );
	nodeVar193 = ( ( nodeConst50.z * 1664525u ) + 1013904223u );
	nodeVar191 = ( nodeVar191 + ( nodeVar192 * nodeVar193 ) );
	nodeVar192 = ( nodeVar192 + ( nodeVar193 * nodeVar191 ) );
	nodeVar193 = ( nodeVar193 + ( nodeVar191 * nodeVar192 ) );
	nodeVar191 = ( nodeVar191 ^ ( nodeVar191 >> 16u ) );
	nodeVar192 = ( nodeVar192 ^ ( nodeVar192 >> 16u ) );
	nodeVar193 = ( nodeVar193 ^ ( nodeVar193 >> 16u ) );
	nodeVar191 = ( nodeVar191 + ( nodeVar192 * nodeVar193 ) );
	nodeVar192 = ( nodeVar192 + ( nodeVar193 * nodeVar191 ) );
	nodeVar193 = ( nodeVar193 + ( nodeVar191 * nodeVar192 ) );
	nodeVar194 = ( ( nodeVar191 >> 24u ) & 15u );
	let nodeConst51 = vec3<u32>( tsl_mod_vec3( ( nodeVar176 + vec3<f32>( 0.0, 0.0, 1.0 ) ), vec3<f32>( 6.0 ) ) );
	nodeVar195 = ( ( nodeConst51.x * 1664525u ) + 1013904223u );
	nodeVar196 = ( ( nodeConst51.y * 1664525u ) + 1013904223u );
	nodeVar197 = ( ( nodeConst51.z * 1664525u ) + 1013904223u );
	nodeVar195 = ( nodeVar195 + ( nodeVar196 * nodeVar197 ) );
	nodeVar196 = ( nodeVar196 + ( nodeVar197 * nodeVar195 ) );
	nodeVar197 = ( nodeVar197 + ( nodeVar195 * nodeVar196 ) );
	nodeVar195 = ( nodeVar195 ^ ( nodeVar195 >> 16u ) );
	nodeVar196 = ( nodeVar196 ^ ( nodeVar196 >> 16u ) );
	nodeVar197 = ( nodeVar197 ^ ( nodeVar197 >> 16u ) );
	nodeVar195 = ( nodeVar195 + ( nodeVar196 * nodeVar197 ) );
	nodeVar196 = ( nodeVar196 + ( nodeVar197 * nodeVar195 ) );
	nodeVar197 = ( nodeVar197 + ( nodeVar195 * nodeVar196 ) );
	nodeVar198 = ( ( nodeVar195 >> 24u ) & 15u );
	let nodeConst52 = vec3<u32>( tsl_mod_vec3( ( nodeVar176 + vec3<f32>( 1.0, 0.0, 1.0 ) ), vec3<f32>( 6.0 ) ) );
	nodeVar199 = ( ( nodeConst52.x * 1664525u ) + 1013904223u );
	nodeVar200 = ( ( nodeConst52.y * 1664525u ) + 1013904223u );
	nodeVar201 = ( ( nodeConst52.z * 1664525u ) + 1013904223u );
	nodeVar199 = ( nodeVar199 + ( nodeVar200 * nodeVar201 ) );
	nodeVar200 = ( nodeVar200 + ( nodeVar201 * nodeVar199 ) );
	nodeVar201 = ( nodeVar201 + ( nodeVar199 * nodeVar200 ) );
	nodeVar199 = ( nodeVar199 ^ ( nodeVar199 >> 16u ) );
	nodeVar200 = ( nodeVar200 ^ ( nodeVar200 >> 16u ) );
	nodeVar201 = ( nodeVar201 ^ ( nodeVar201 >> 16u ) );
	nodeVar199 = ( nodeVar199 + ( nodeVar200 * nodeVar201 ) );
	nodeVar200 = ( nodeVar200 + ( nodeVar201 * nodeVar199 ) );
	nodeVar201 = ( nodeVar201 + ( nodeVar199 * nodeVar200 ) );
	nodeVar202 = ( ( nodeVar199 >> 24u ) & 15u );
	let nodeConst53 = vec3<u32>( tsl_mod_vec3( ( nodeVar176 + vec3<f32>( 0.0, 1.0, 1.0 ) ), vec3<f32>( 6.0 ) ) );
	nodeVar203 = ( ( nodeConst53.x * 1664525u ) + 1013904223u );
	nodeVar204 = ( ( nodeConst53.y * 1664525u ) + 1013904223u );
	nodeVar205 = ( ( nodeConst53.z * 1664525u ) + 1013904223u );
	nodeVar203 = ( nodeVar203 + ( nodeVar204 * nodeVar205 ) );
	nodeVar204 = ( nodeVar204 + ( nodeVar205 * nodeVar203 ) );
	nodeVar205 = ( nodeVar205 + ( nodeVar203 * nodeVar204 ) );
	nodeVar203 = ( nodeVar203 ^ ( nodeVar203 >> 16u ) );
	nodeVar204 = ( nodeVar204 ^ ( nodeVar204 >> 16u ) );
	nodeVar205 = ( nodeVar205 ^ ( nodeVar205 >> 16u ) );
	nodeVar203 = ( nodeVar203 + ( nodeVar204 * nodeVar205 ) );
	nodeVar204 = ( nodeVar204 + ( nodeVar205 * nodeVar203 ) );
	nodeVar205 = ( nodeVar205 + ( nodeVar203 * nodeVar204 ) );
	nodeVar206 = ( ( nodeVar203 >> 24u ) & 15u );
	let nodeConst54 = vec3<u32>( tsl_mod_vec3( ( nodeVar176 + vec3<f32>( 1.0, 1.0, 1.0 ) ), vec3<f32>( 6.0 ) ) );
	nodeVar207 = ( ( nodeConst54.x * 1664525u ) + 1013904223u );
	nodeVar208 = ( ( nodeConst54.y * 1664525u ) + 1013904223u );
	nodeVar209 = ( ( nodeConst54.z * 1664525u ) + 1013904223u );
	nodeVar207 = ( nodeVar207 + ( nodeVar208 * nodeVar209 ) );
	nodeVar208 = ( nodeVar208 + ( nodeVar209 * nodeVar207 ) );
	nodeVar209 = ( nodeVar209 + ( nodeVar207 * nodeVar208 ) );
	nodeVar207 = ( nodeVar207 ^ ( nodeVar207 >> 16u ) );
	nodeVar208 = ( nodeVar208 ^ ( nodeVar208 >> 16u ) );
	nodeVar209 = ( nodeVar209 ^ ( nodeVar209 >> 16u ) );
	nodeVar207 = ( nodeVar207 + ( nodeVar208 * nodeVar209 ) );
	nodeVar208 = ( nodeVar208 + ( nodeVar209 * nodeVar207 ) );
	nodeVar209 = ( nodeVar209 + ( nodeVar207 * nodeVar208 ) );
	nodeVar210 = ( ( nodeVar207 >> 24u ) & 15u );
	let nodeConst55 = ( vec3<f32>( nodeVar0, 13.87 ) * vec3<f32>( 12.0 ) );
	nodeVar211 = floor( nodeConst55 );
	nodeVar212 = fract( nodeConst55 );
	nodeVar213 = ( ( ( nodeVar212 * nodeVar212 ) * nodeVar212 ) * ( ( nodeVar212 * ( ( nodeVar212 * vec3<f32>( 6.0 ) ) - vec3<f32>( 15.0 ) ) ) + vec3<f32>( 10.0 ) ) );
	let nodeConst56 = vec3<u32>( tsl_mod_vec3( ( nodeVar211 + vec3<f32>( 0.0, 0.0, 0.0 ) ), vec3<f32>( 12.0 ) ) );
	nodeVar214 = ( ( nodeConst56.x * 1664525u ) + 1013904223u );
	nodeVar215 = ( ( nodeConst56.y * 1664525u ) + 1013904223u );
	nodeVar216 = ( ( nodeConst56.z * 1664525u ) + 1013904223u );
	nodeVar214 = ( nodeVar214 + ( nodeVar215 * nodeVar216 ) );
	nodeVar215 = ( nodeVar215 + ( nodeVar216 * nodeVar214 ) );
	nodeVar216 = ( nodeVar216 + ( nodeVar214 * nodeVar215 ) );
	nodeVar214 = ( nodeVar214 ^ ( nodeVar214 >> 16u ) );
	nodeVar215 = ( nodeVar215 ^ ( nodeVar215 >> 16u ) );
	nodeVar216 = ( nodeVar216 ^ ( nodeVar216 >> 16u ) );
	nodeVar214 = ( nodeVar214 + ( nodeVar215 * nodeVar216 ) );
	nodeVar215 = ( nodeVar215 + ( nodeVar216 * nodeVar214 ) );
	nodeVar216 = ( nodeVar216 + ( nodeVar214 * nodeVar215 ) );
	nodeVar217 = ( ( nodeVar214 >> 24u ) & 15u );
	let nodeConst57 = vec3<u32>( tsl_mod_vec3( ( nodeVar211 + vec3<f32>( 1.0, 0.0, 0.0 ) ), vec3<f32>( 12.0 ) ) );
	nodeVar218 = ( ( nodeConst57.x * 1664525u ) + 1013904223u );
	nodeVar219 = ( ( nodeConst57.y * 1664525u ) + 1013904223u );
	nodeVar220 = ( ( nodeConst57.z * 1664525u ) + 1013904223u );
	nodeVar218 = ( nodeVar218 + ( nodeVar219 * nodeVar220 ) );
	nodeVar219 = ( nodeVar219 + ( nodeVar220 * nodeVar218 ) );
	nodeVar220 = ( nodeVar220 + ( nodeVar218 * nodeVar219 ) );
	nodeVar218 = ( nodeVar218 ^ ( nodeVar218 >> 16u ) );
	nodeVar219 = ( nodeVar219 ^ ( nodeVar219 >> 16u ) );
	nodeVar220 = ( nodeVar220 ^ ( nodeVar220 >> 16u ) );
	nodeVar218 = ( nodeVar218 + ( nodeVar219 * nodeVar220 ) );
	nodeVar219 = ( nodeVar219 + ( nodeVar220 * nodeVar218 ) );
	nodeVar220 = ( nodeVar220 + ( nodeVar218 * nodeVar219 ) );
	nodeVar221 = ( ( nodeVar218 >> 24u ) & 15u );
	let nodeConst58 = vec3<u32>( tsl_mod_vec3( ( nodeVar211 + vec3<f32>( 0.0, 1.0, 0.0 ) ), vec3<f32>( 12.0 ) ) );
	nodeVar222 = ( ( nodeConst58.x * 1664525u ) + 1013904223u );
	nodeVar223 = ( ( nodeConst58.y * 1664525u ) + 1013904223u );
	nodeVar224 = ( ( nodeConst58.z * 1664525u ) + 1013904223u );
	nodeVar222 = ( nodeVar222 + ( nodeVar223 * nodeVar224 ) );
	nodeVar223 = ( nodeVar223 + ( nodeVar224 * nodeVar222 ) );
	nodeVar224 = ( nodeVar224 + ( nodeVar222 * nodeVar223 ) );
	nodeVar222 = ( nodeVar222 ^ ( nodeVar222 >> 16u ) );
	nodeVar223 = ( nodeVar223 ^ ( nodeVar223 >> 16u ) );
	nodeVar224 = ( nodeVar224 ^ ( nodeVar224 >> 16u ) );
	nodeVar222 = ( nodeVar222 + ( nodeVar223 * nodeVar224 ) );
	nodeVar223 = ( nodeVar223 + ( nodeVar224 * nodeVar222 ) );
	nodeVar224 = ( nodeVar224 + ( nodeVar222 * nodeVar223 ) );
	nodeVar225 = ( ( nodeVar222 >> 24u ) & 15u );
	let nodeConst59 = vec3<u32>( tsl_mod_vec3( ( nodeVar211 + vec3<f32>( 1.0, 1.0, 0.0 ) ), vec3<f32>( 12.0 ) ) );
	nodeVar226 = ( ( nodeConst59.x * 1664525u ) + 1013904223u );
	nodeVar227 = ( ( nodeConst59.y * 1664525u ) + 1013904223u );
	nodeVar228 = ( ( nodeConst59.z * 1664525u ) + 1013904223u );
	nodeVar226 = ( nodeVar226 + ( nodeVar227 * nodeVar228 ) );
	nodeVar227 = ( nodeVar227 + ( nodeVar228 * nodeVar226 ) );
	nodeVar228 = ( nodeVar228 + ( nodeVar226 * nodeVar227 ) );
	nodeVar226 = ( nodeVar226 ^ ( nodeVar226 >> 16u ) );
	nodeVar227 = ( nodeVar227 ^ ( nodeVar227 >> 16u ) );
	nodeVar228 = ( nodeVar228 ^ ( nodeVar228 >> 16u ) );
	nodeVar226 = ( nodeVar226 + ( nodeVar227 * nodeVar228 ) );
	nodeVar227 = ( nodeVar227 + ( nodeVar228 * nodeVar226 ) );
	nodeVar228 = ( nodeVar228 + ( nodeVar226 * nodeVar227 ) );
	nodeVar229 = ( ( nodeVar226 >> 24u ) & 15u );
	let nodeConst60 = vec3<u32>( tsl_mod_vec3( ( nodeVar211 + vec3<f32>( 0.0, 0.0, 1.0 ) ), vec3<f32>( 12.0 ) ) );
	nodeVar230 = ( ( nodeConst60.x * 1664525u ) + 1013904223u );
	nodeVar231 = ( ( nodeConst60.y * 1664525u ) + 1013904223u );
	nodeVar232 = ( ( nodeConst60.z * 1664525u ) + 1013904223u );
	nodeVar230 = ( nodeVar230 + ( nodeVar231 * nodeVar232 ) );
	nodeVar231 = ( nodeVar231 + ( nodeVar232 * nodeVar230 ) );
	nodeVar232 = ( nodeVar232 + ( nodeVar230 * nodeVar231 ) );
	nodeVar230 = ( nodeVar230 ^ ( nodeVar230 >> 16u ) );
	nodeVar231 = ( nodeVar231 ^ ( nodeVar231 >> 16u ) );
	nodeVar232 = ( nodeVar232 ^ ( nodeVar232 >> 16u ) );
	nodeVar230 = ( nodeVar230 + ( nodeVar231 * nodeVar232 ) );
	nodeVar231 = ( nodeVar231 + ( nodeVar232 * nodeVar230 ) );
	nodeVar232 = ( nodeVar232 + ( nodeVar230 * nodeVar231 ) );
	nodeVar233 = ( ( nodeVar230 >> 24u ) & 15u );
	let nodeConst61 = vec3<u32>( tsl_mod_vec3( ( nodeVar211 + vec3<f32>( 1.0, 0.0, 1.0 ) ), vec3<f32>( 12.0 ) ) );
	nodeVar234 = ( ( nodeConst61.x * 1664525u ) + 1013904223u );
	nodeVar235 = ( ( nodeConst61.y * 1664525u ) + 1013904223u );
	nodeVar236 = ( ( nodeConst61.z * 1664525u ) + 1013904223u );
	nodeVar234 = ( nodeVar234 + ( nodeVar235 * nodeVar236 ) );
	nodeVar235 = ( nodeVar235 + ( nodeVar236 * nodeVar234 ) );
	nodeVar236 = ( nodeVar236 + ( nodeVar234 * nodeVar235 ) );
	nodeVar234 = ( nodeVar234 ^ ( nodeVar234 >> 16u ) );
	nodeVar235 = ( nodeVar235 ^ ( nodeVar235 >> 16u ) );
	nodeVar236 = ( nodeVar236 ^ ( nodeVar236 >> 16u ) );
	nodeVar234 = ( nodeVar234 + ( nodeVar235 * nodeVar236 ) );
	nodeVar235 = ( nodeVar235 + ( nodeVar236 * nodeVar234 ) );
	nodeVar236 = ( nodeVar236 + ( nodeVar234 * nodeVar235 ) );
	nodeVar237 = ( ( nodeVar234 >> 24u ) & 15u );
	let nodeConst62 = vec3<u32>( tsl_mod_vec3( ( nodeVar211 + vec3<f32>( 0.0, 1.0, 1.0 ) ), vec3<f32>( 12.0 ) ) );
	nodeVar238 = ( ( nodeConst62.x * 1664525u ) + 1013904223u );
	nodeVar239 = ( ( nodeConst62.y * 1664525u ) + 1013904223u );
	nodeVar240 = ( ( nodeConst62.z * 1664525u ) + 1013904223u );
	nodeVar238 = ( nodeVar238 + ( nodeVar239 * nodeVar240 ) );
	nodeVar239 = ( nodeVar239 + ( nodeVar240 * nodeVar238 ) );
	nodeVar240 = ( nodeVar240 + ( nodeVar238 * nodeVar239 ) );
	nodeVar238 = ( nodeVar238 ^ ( nodeVar238 >> 16u ) );
	nodeVar239 = ( nodeVar239 ^ ( nodeVar239 >> 16u ) );
	nodeVar240 = ( nodeVar240 ^ ( nodeVar240 >> 16u ) );
	nodeVar238 = ( nodeVar238 + ( nodeVar239 * nodeVar240 ) );
	nodeVar239 = ( nodeVar239 + ( nodeVar240 * nodeVar238 ) );
	nodeVar240 = ( nodeVar240 + ( nodeVar238 * nodeVar239 ) );
	nodeVar241 = ( ( nodeVar238 >> 24u ) & 15u );
	let nodeConst63 = vec3<u32>( tsl_mod_vec3( ( nodeVar211 + vec3<f32>( 1.0, 1.0, 1.0 ) ), vec3<f32>( 12.0 ) ) );
	nodeVar242 = ( ( nodeConst63.x * 1664525u ) + 1013904223u );
	nodeVar243 = ( ( nodeConst63.y * 1664525u ) + 1013904223u );
	nodeVar244 = ( ( nodeConst63.z * 1664525u ) + 1013904223u );
	nodeVar242 = ( nodeVar242 + ( nodeVar243 * nodeVar244 ) );
	nodeVar243 = ( nodeVar243 + ( nodeVar244 * nodeVar242 ) );
	nodeVar244 = ( nodeVar244 + ( nodeVar242 * nodeVar243 ) );
	nodeVar242 = ( nodeVar242 ^ ( nodeVar242 >> 16u ) );
	nodeVar243 = ( nodeVar243 ^ ( nodeVar243 >> 16u ) );
	nodeVar244 = ( nodeVar244 ^ ( nodeVar244 >> 16u ) );
	nodeVar242 = ( nodeVar242 + ( nodeVar243 * nodeVar244 ) );
	nodeVar243 = ( nodeVar243 + ( nodeVar244 * nodeVar242 ) );
	nodeVar244 = ( nodeVar244 + ( nodeVar242 * nodeVar243 ) );
	nodeVar245 = ( ( nodeVar242 >> 24u ) & 15u );
	let nodeConst64 = ( vec3<f32>( nodeVar0, 13.87 ) * vec3<f32>( 24.0 ) );
	nodeVar246 = floor( nodeConst64 );
	nodeVar247 = fract( nodeConst64 );
	nodeVar248 = ( ( ( nodeVar247 * nodeVar247 ) * nodeVar247 ) * ( ( nodeVar247 * ( ( nodeVar247 * vec3<f32>( 6.0 ) ) - vec3<f32>( 15.0 ) ) ) + vec3<f32>( 10.0 ) ) );
	let nodeConst65 = vec3<u32>( tsl_mod_vec3( ( nodeVar246 + vec3<f32>( 0.0, 0.0, 0.0 ) ), vec3<f32>( 24.0 ) ) );
	nodeVar249 = ( ( nodeConst65.x * 1664525u ) + 1013904223u );
	nodeVar250 = ( ( nodeConst65.y * 1664525u ) + 1013904223u );
	nodeVar251 = ( ( nodeConst65.z * 1664525u ) + 1013904223u );
	nodeVar249 = ( nodeVar249 + ( nodeVar250 * nodeVar251 ) );
	nodeVar250 = ( nodeVar250 + ( nodeVar251 * nodeVar249 ) );
	nodeVar251 = ( nodeVar251 + ( nodeVar249 * nodeVar250 ) );
	nodeVar249 = ( nodeVar249 ^ ( nodeVar249 >> 16u ) );
	nodeVar250 = ( nodeVar250 ^ ( nodeVar250 >> 16u ) );
	nodeVar251 = ( nodeVar251 ^ ( nodeVar251 >> 16u ) );
	nodeVar249 = ( nodeVar249 + ( nodeVar250 * nodeVar251 ) );
	nodeVar250 = ( nodeVar250 + ( nodeVar251 * nodeVar249 ) );
	nodeVar251 = ( nodeVar251 + ( nodeVar249 * nodeVar250 ) );
	nodeVar252 = ( ( nodeVar249 >> 24u ) & 15u );
	let nodeConst66 = vec3<u32>( tsl_mod_vec3( ( nodeVar246 + vec3<f32>( 1.0, 0.0, 0.0 ) ), vec3<f32>( 24.0 ) ) );
	nodeVar253 = ( ( nodeConst66.x * 1664525u ) + 1013904223u );
	nodeVar254 = ( ( nodeConst66.y * 1664525u ) + 1013904223u );
	nodeVar255 = ( ( nodeConst66.z * 1664525u ) + 1013904223u );
	nodeVar253 = ( nodeVar253 + ( nodeVar254 * nodeVar255 ) );
	nodeVar254 = ( nodeVar254 + ( nodeVar255 * nodeVar253 ) );
	nodeVar255 = ( nodeVar255 + ( nodeVar253 * nodeVar254 ) );
	nodeVar253 = ( nodeVar253 ^ ( nodeVar253 >> 16u ) );
	nodeVar254 = ( nodeVar254 ^ ( nodeVar254 >> 16u ) );
	nodeVar255 = ( nodeVar255 ^ ( nodeVar255 >> 16u ) );
	nodeVar253 = ( nodeVar253 + ( nodeVar254 * nodeVar255 ) );
	nodeVar254 = ( nodeVar254 + ( nodeVar255 * nodeVar253 ) );
	nodeVar255 = ( nodeVar255 + ( nodeVar253 * nodeVar254 ) );
	nodeVar256 = ( ( nodeVar253 >> 24u ) & 15u );
	let nodeConst67 = vec3<u32>( tsl_mod_vec3( ( nodeVar246 + vec3<f32>( 0.0, 1.0, 0.0 ) ), vec3<f32>( 24.0 ) ) );
	nodeVar257 = ( ( nodeConst67.x * 1664525u ) + 1013904223u );
	nodeVar258 = ( ( nodeConst67.y * 1664525u ) + 1013904223u );
	nodeVar259 = ( ( nodeConst67.z * 1664525u ) + 1013904223u );
	nodeVar257 = ( nodeVar257 + ( nodeVar258 * nodeVar259 ) );
	nodeVar258 = ( nodeVar258 + ( nodeVar259 * nodeVar257 ) );
	nodeVar259 = ( nodeVar259 + ( nodeVar257 * nodeVar258 ) );
	nodeVar257 = ( nodeVar257 ^ ( nodeVar257 >> 16u ) );
	nodeVar258 = ( nodeVar258 ^ ( nodeVar258 >> 16u ) );
	nodeVar259 = ( nodeVar259 ^ ( nodeVar259 >> 16u ) );
	nodeVar257 = ( nodeVar257 + ( nodeVar258 * nodeVar259 ) );
	nodeVar258 = ( nodeVar258 + ( nodeVar259 * nodeVar257 ) );
	nodeVar259 = ( nodeVar259 + ( nodeVar257 * nodeVar258 ) );
	nodeVar260 = ( ( nodeVar257 >> 24u ) & 15u );
	let nodeConst68 = vec3<u32>( tsl_mod_vec3( ( nodeVar246 + vec3<f32>( 1.0, 1.0, 0.0 ) ), vec3<f32>( 24.0 ) ) );
	nodeVar261 = ( ( nodeConst68.x * 1664525u ) + 1013904223u );
	nodeVar262 = ( ( nodeConst68.y * 1664525u ) + 1013904223u );
	nodeVar263 = ( ( nodeConst68.z * 1664525u ) + 1013904223u );
	nodeVar261 = ( nodeVar261 + ( nodeVar262 * nodeVar263 ) );
	nodeVar262 = ( nodeVar262 + ( nodeVar263 * nodeVar261 ) );
	nodeVar263 = ( nodeVar263 + ( nodeVar261 * nodeVar262 ) );
	nodeVar261 = ( nodeVar261 ^ ( nodeVar261 >> 16u ) );
	nodeVar262 = ( nodeVar262 ^ ( nodeVar262 >> 16u ) );
	nodeVar263 = ( nodeVar263 ^ ( nodeVar263 >> 16u ) );
	nodeVar261 = ( nodeVar261 + ( nodeVar262 * nodeVar263 ) );
	nodeVar262 = ( nodeVar262 + ( nodeVar263 * nodeVar261 ) );
	nodeVar263 = ( nodeVar263 + ( nodeVar261 * nodeVar262 ) );
	nodeVar264 = ( ( nodeVar261 >> 24u ) & 15u );
	let nodeConst69 = vec3<u32>( tsl_mod_vec3( ( nodeVar246 + vec3<f32>( 0.0, 0.0, 1.0 ) ), vec3<f32>( 24.0 ) ) );
	nodeVar265 = ( ( nodeConst69.x * 1664525u ) + 1013904223u );
	nodeVar266 = ( ( nodeConst69.y * 1664525u ) + 1013904223u );
	nodeVar267 = ( ( nodeConst69.z * 1664525u ) + 1013904223u );
	nodeVar265 = ( nodeVar265 + ( nodeVar266 * nodeVar267 ) );
	nodeVar266 = ( nodeVar266 + ( nodeVar267 * nodeVar265 ) );
	nodeVar267 = ( nodeVar267 + ( nodeVar265 * nodeVar266 ) );
	nodeVar265 = ( nodeVar265 ^ ( nodeVar265 >> 16u ) );
	nodeVar266 = ( nodeVar266 ^ ( nodeVar266 >> 16u ) );
	nodeVar267 = ( nodeVar267 ^ ( nodeVar267 >> 16u ) );
	nodeVar265 = ( nodeVar265 + ( nodeVar266 * nodeVar267 ) );
	nodeVar266 = ( nodeVar266 + ( nodeVar267 * nodeVar265 ) );
	nodeVar267 = ( nodeVar267 + ( nodeVar265 * nodeVar266 ) );
	nodeVar268 = ( ( nodeVar265 >> 24u ) & 15u );
	let nodeConst70 = vec3<u32>( tsl_mod_vec3( ( nodeVar246 + vec3<f32>( 1.0, 0.0, 1.0 ) ), vec3<f32>( 24.0 ) ) );
	nodeVar269 = ( ( nodeConst70.x * 1664525u ) + 1013904223u );
	nodeVar270 = ( ( nodeConst70.y * 1664525u ) + 1013904223u );
	nodeVar271 = ( ( nodeConst70.z * 1664525u ) + 1013904223u );
	nodeVar269 = ( nodeVar269 + ( nodeVar270 * nodeVar271 ) );
	nodeVar270 = ( nodeVar270 + ( nodeVar271 * nodeVar269 ) );
	nodeVar271 = ( nodeVar271 + ( nodeVar269 * nodeVar270 ) );
	nodeVar269 = ( nodeVar269 ^ ( nodeVar269 >> 16u ) );
	nodeVar270 = ( nodeVar270 ^ ( nodeVar270 >> 16u ) );
	nodeVar271 = ( nodeVar271 ^ ( nodeVar271 >> 16u ) );
	nodeVar269 = ( nodeVar269 + ( nodeVar270 * nodeVar271 ) );
	nodeVar270 = ( nodeVar270 + ( nodeVar271 * nodeVar269 ) );
	nodeVar271 = ( nodeVar271 + ( nodeVar269 * nodeVar270 ) );
	nodeVar272 = ( ( nodeVar269 >> 24u ) & 15u );
	let nodeConst71 = vec3<u32>( tsl_mod_vec3( ( nodeVar246 + vec3<f32>( 0.0, 1.0, 1.0 ) ), vec3<f32>( 24.0 ) ) );
	nodeVar273 = ( ( nodeConst71.x * 1664525u ) + 1013904223u );
	nodeVar274 = ( ( nodeConst71.y * 1664525u ) + 1013904223u );
	nodeVar275 = ( ( nodeConst71.z * 1664525u ) + 1013904223u );
	nodeVar273 = ( nodeVar273 + ( nodeVar274 * nodeVar275 ) );
	nodeVar274 = ( nodeVar274 + ( nodeVar275 * nodeVar273 ) );
	nodeVar275 = ( nodeVar275 + ( nodeVar273 * nodeVar274 ) );
	nodeVar273 = ( nodeVar273 ^ ( nodeVar273 >> 16u ) );
	nodeVar274 = ( nodeVar274 ^ ( nodeVar274 >> 16u ) );
	nodeVar275 = ( nodeVar275 ^ ( nodeVar275 >> 16u ) );
	nodeVar273 = ( nodeVar273 + ( nodeVar274 * nodeVar275 ) );
	nodeVar274 = ( nodeVar274 + ( nodeVar275 * nodeVar273 ) );
	nodeVar275 = ( nodeVar275 + ( nodeVar273 * nodeVar274 ) );
	nodeVar276 = ( ( nodeVar273 >> 24u ) & 15u );
	let nodeConst72 = vec3<u32>( tsl_mod_vec3( ( nodeVar246 + vec3<f32>( 1.0, 1.0, 1.0 ) ), vec3<f32>( 24.0 ) ) );
	nodeVar277 = ( ( nodeConst72.x * 1664525u ) + 1013904223u );
	nodeVar278 = ( ( nodeConst72.y * 1664525u ) + 1013904223u );
	nodeVar279 = ( ( nodeConst72.z * 1664525u ) + 1013904223u );
	nodeVar277 = ( nodeVar277 + ( nodeVar278 * nodeVar279 ) );
	nodeVar278 = ( nodeVar278 + ( nodeVar279 * nodeVar277 ) );
	nodeVar279 = ( nodeVar279 + ( nodeVar277 * nodeVar278 ) );
	nodeVar277 = ( nodeVar277 ^ ( nodeVar277 >> 16u ) );
	nodeVar278 = ( nodeVar278 ^ ( nodeVar278 >> 16u ) );
	nodeVar279 = ( nodeVar279 ^ ( nodeVar279 >> 16u ) );
	nodeVar277 = ( nodeVar277 + ( nodeVar278 * nodeVar279 ) );
	nodeVar278 = ( nodeVar278 + ( nodeVar279 * nodeVar277 ) );
	nodeVar279 = ( nodeVar279 + ( nodeVar277 * nodeVar278 ) );
	nodeVar280 = ( ( nodeVar277 >> 24u ) & 15u );
	let nodeConst73 = ( vec3<f32>( nodeVar0, 13.87 ) * vec3<f32>( 48.0 ) );
	nodeVar281 = floor( nodeConst73 );
	nodeVar282 = fract( nodeConst73 );
	nodeVar283 = ( ( ( nodeVar282 * nodeVar282 ) * nodeVar282 ) * ( ( nodeVar282 * ( ( nodeVar282 * vec3<f32>( 6.0 ) ) - vec3<f32>( 15.0 ) ) ) + vec3<f32>( 10.0 ) ) );
	let nodeConst74 = vec3<u32>( tsl_mod_vec3( ( nodeVar281 + vec3<f32>( 0.0, 0.0, 0.0 ) ), vec3<f32>( 48.0 ) ) );
	nodeVar284 = ( ( nodeConst74.x * 1664525u ) + 1013904223u );
	nodeVar285 = ( ( nodeConst74.y * 1664525u ) + 1013904223u );
	nodeVar286 = ( ( nodeConst74.z * 1664525u ) + 1013904223u );
	nodeVar284 = ( nodeVar284 + ( nodeVar285 * nodeVar286 ) );
	nodeVar285 = ( nodeVar285 + ( nodeVar286 * nodeVar284 ) );
	nodeVar286 = ( nodeVar286 + ( nodeVar284 * nodeVar285 ) );
	nodeVar284 = ( nodeVar284 ^ ( nodeVar284 >> 16u ) );
	nodeVar285 = ( nodeVar285 ^ ( nodeVar285 >> 16u ) );
	nodeVar286 = ( nodeVar286 ^ ( nodeVar286 >> 16u ) );
	nodeVar284 = ( nodeVar284 + ( nodeVar285 * nodeVar286 ) );
	nodeVar285 = ( nodeVar285 + ( nodeVar286 * nodeVar284 ) );
	nodeVar286 = ( nodeVar286 + ( nodeVar284 * nodeVar285 ) );
	nodeVar287 = ( ( nodeVar284 >> 24u ) & 15u );
	let nodeConst75 = vec3<u32>( tsl_mod_vec3( ( nodeVar281 + vec3<f32>( 1.0, 0.0, 0.0 ) ), vec3<f32>( 48.0 ) ) );
	nodeVar288 = ( ( nodeConst75.x * 1664525u ) + 1013904223u );
	nodeVar289 = ( ( nodeConst75.y * 1664525u ) + 1013904223u );
	nodeVar290 = ( ( nodeConst75.z * 1664525u ) + 1013904223u );
	nodeVar288 = ( nodeVar288 + ( nodeVar289 * nodeVar290 ) );
	nodeVar289 = ( nodeVar289 + ( nodeVar290 * nodeVar288 ) );
	nodeVar290 = ( nodeVar290 + ( nodeVar288 * nodeVar289 ) );
	nodeVar288 = ( nodeVar288 ^ ( nodeVar288 >> 16u ) );
	nodeVar289 = ( nodeVar289 ^ ( nodeVar289 >> 16u ) );
	nodeVar290 = ( nodeVar290 ^ ( nodeVar290 >> 16u ) );
	nodeVar288 = ( nodeVar288 + ( nodeVar289 * nodeVar290 ) );
	nodeVar289 = ( nodeVar289 + ( nodeVar290 * nodeVar288 ) );
	nodeVar290 = ( nodeVar290 + ( nodeVar288 * nodeVar289 ) );
	nodeVar291 = ( ( nodeVar288 >> 24u ) & 15u );
	let nodeConst76 = vec3<u32>( tsl_mod_vec3( ( nodeVar281 + vec3<f32>( 0.0, 1.0, 0.0 ) ), vec3<f32>( 48.0 ) ) );
	nodeVar292 = ( ( nodeConst76.x * 1664525u ) + 1013904223u );
	nodeVar293 = ( ( nodeConst76.y * 1664525u ) + 1013904223u );
	nodeVar294 = ( ( nodeConst76.z * 1664525u ) + 1013904223u );
	nodeVar292 = ( nodeVar292 + ( nodeVar293 * nodeVar294 ) );
	nodeVar293 = ( nodeVar293 + ( nodeVar294 * nodeVar292 ) );
	nodeVar294 = ( nodeVar294 + ( nodeVar292 * nodeVar293 ) );
	nodeVar292 = ( nodeVar292 ^ ( nodeVar292 >> 16u ) );
	nodeVar293 = ( nodeVar293 ^ ( nodeVar293 >> 16u ) );
	nodeVar294 = ( nodeVar294 ^ ( nodeVar294 >> 16u ) );
	nodeVar292 = ( nodeVar292 + ( nodeVar293 * nodeVar294 ) );
	nodeVar293 = ( nodeVar293 + ( nodeVar294 * nodeVar292 ) );
	nodeVar294 = ( nodeVar294 + ( nodeVar292 * nodeVar293 ) );
	nodeVar295 = ( ( nodeVar292 >> 24u ) & 15u );
	let nodeConst77 = vec3<u32>( tsl_mod_vec3( ( nodeVar281 + vec3<f32>( 1.0, 1.0, 0.0 ) ), vec3<f32>( 48.0 ) ) );
	nodeVar296 = ( ( nodeConst77.x * 1664525u ) + 1013904223u );
	nodeVar297 = ( ( nodeConst77.y * 1664525u ) + 1013904223u );
	nodeVar298 = ( ( nodeConst77.z * 1664525u ) + 1013904223u );
	nodeVar296 = ( nodeVar296 + ( nodeVar297 * nodeVar298 ) );
	nodeVar297 = ( nodeVar297 + ( nodeVar298 * nodeVar296 ) );
	nodeVar298 = ( nodeVar298 + ( nodeVar296 * nodeVar297 ) );
	nodeVar296 = ( nodeVar296 ^ ( nodeVar296 >> 16u ) );
	nodeVar297 = ( nodeVar297 ^ ( nodeVar297 >> 16u ) );
	nodeVar298 = ( nodeVar298 ^ ( nodeVar298 >> 16u ) );
	nodeVar296 = ( nodeVar296 + ( nodeVar297 * nodeVar298 ) );
	nodeVar297 = ( nodeVar297 + ( nodeVar298 * nodeVar296 ) );
	nodeVar298 = ( nodeVar298 + ( nodeVar296 * nodeVar297 ) );
	nodeVar299 = ( ( nodeVar296 >> 24u ) & 15u );
	let nodeConst78 = vec3<u32>( tsl_mod_vec3( ( nodeVar281 + vec3<f32>( 0.0, 0.0, 1.0 ) ), vec3<f32>( 48.0 ) ) );
	nodeVar300 = ( ( nodeConst78.x * 1664525u ) + 1013904223u );
	nodeVar301 = ( ( nodeConst78.y * 1664525u ) + 1013904223u );
	nodeVar302 = ( ( nodeConst78.z * 1664525u ) + 1013904223u );
	nodeVar300 = ( nodeVar300 + ( nodeVar301 * nodeVar302 ) );
	nodeVar301 = ( nodeVar301 + ( nodeVar302 * nodeVar300 ) );
	nodeVar302 = ( nodeVar302 + ( nodeVar300 * nodeVar301 ) );
	nodeVar300 = ( nodeVar300 ^ ( nodeVar300 >> 16u ) );
	nodeVar301 = ( nodeVar301 ^ ( nodeVar301 >> 16u ) );
	nodeVar302 = ( nodeVar302 ^ ( nodeVar302 >> 16u ) );
	nodeVar300 = ( nodeVar300 + ( nodeVar301 * nodeVar302 ) );
	nodeVar301 = ( nodeVar301 + ( nodeVar302 * nodeVar300 ) );
	nodeVar302 = ( nodeVar302 + ( nodeVar300 * nodeVar301 ) );
	nodeVar303 = ( ( nodeVar300 >> 24u ) & 15u );
	let nodeConst79 = vec3<u32>( tsl_mod_vec3( ( nodeVar281 + vec3<f32>( 1.0, 0.0, 1.0 ) ), vec3<f32>( 48.0 ) ) );
	nodeVar304 = ( ( nodeConst79.x * 1664525u ) + 1013904223u );
	nodeVar305 = ( ( nodeConst79.y * 1664525u ) + 1013904223u );
	nodeVar306 = ( ( nodeConst79.z * 1664525u ) + 1013904223u );
	nodeVar304 = ( nodeVar304 + ( nodeVar305 * nodeVar306 ) );
	nodeVar305 = ( nodeVar305 + ( nodeVar306 * nodeVar304 ) );
	nodeVar306 = ( nodeVar306 + ( nodeVar304 * nodeVar305 ) );
	nodeVar304 = ( nodeVar304 ^ ( nodeVar304 >> 16u ) );
	nodeVar305 = ( nodeVar305 ^ ( nodeVar305 >> 16u ) );
	nodeVar306 = ( nodeVar306 ^ ( nodeVar306 >> 16u ) );
	nodeVar304 = ( nodeVar304 + ( nodeVar305 * nodeVar306 ) );
	nodeVar305 = ( nodeVar305 + ( nodeVar306 * nodeVar304 ) );
	nodeVar306 = ( nodeVar306 + ( nodeVar304 * nodeVar305 ) );
	nodeVar307 = ( ( nodeVar304 >> 24u ) & 15u );
	let nodeConst80 = vec3<u32>( tsl_mod_vec3( ( nodeVar281 + vec3<f32>( 0.0, 1.0, 1.0 ) ), vec3<f32>( 48.0 ) ) );
	nodeVar308 = ( ( nodeConst80.x * 1664525u ) + 1013904223u );
	nodeVar309 = ( ( nodeConst80.y * 1664525u ) + 1013904223u );
	nodeVar310 = ( ( nodeConst80.z * 1664525u ) + 1013904223u );
	nodeVar308 = ( nodeVar308 + ( nodeVar309 * nodeVar310 ) );
	nodeVar309 = ( nodeVar309 + ( nodeVar310 * nodeVar308 ) );
	nodeVar310 = ( nodeVar310 + ( nodeVar308 * nodeVar309 ) );
	nodeVar308 = ( nodeVar308 ^ ( nodeVar308 >> 16u ) );
	nodeVar309 = ( nodeVar309 ^ ( nodeVar309 >> 16u ) );
	nodeVar310 = ( nodeVar310 ^ ( nodeVar310 >> 16u ) );
	nodeVar308 = ( nodeVar308 + ( nodeVar309 * nodeVar310 ) );
	nodeVar309 = ( nodeVar309 + ( nodeVar310 * nodeVar308 ) );
	nodeVar310 = ( nodeVar310 + ( nodeVar308 * nodeVar309 ) );
	nodeVar311 = ( ( nodeVar308 >> 24u ) & 15u );
	let nodeConst81 = vec3<u32>( tsl_mod_vec3( ( nodeVar281 + vec3<f32>( 1.0, 1.0, 1.0 ) ), vec3<f32>( 48.0 ) ) );
	nodeVar312 = ( ( nodeConst81.x * 1664525u ) + 1013904223u );
	nodeVar313 = ( ( nodeConst81.y * 1664525u ) + 1013904223u );
	nodeVar314 = ( ( nodeConst81.z * 1664525u ) + 1013904223u );
	nodeVar312 = ( nodeVar312 + ( nodeVar313 * nodeVar314 ) );
	nodeVar313 = ( nodeVar313 + ( nodeVar314 * nodeVar312 ) );
	nodeVar314 = ( nodeVar314 + ( nodeVar312 * nodeVar313 ) );
	nodeVar312 = ( nodeVar312 ^ ( nodeVar312 >> 16u ) );
	nodeVar313 = ( nodeVar313 ^ ( nodeVar313 >> 16u ) );
	nodeVar314 = ( nodeVar314 ^ ( nodeVar314 >> 16u ) );
	nodeVar312 = ( nodeVar312 + ( nodeVar313 * nodeVar314 ) );
	nodeVar313 = ( nodeVar313 + ( nodeVar314 * nodeVar312 ) );
	nodeVar314 = ( nodeVar314 + ( nodeVar312 * nodeVar313 ) );
	nodeVar315 = ( ( nodeVar312 >> 24u ) & 15u );
	let nodeConst82 = ( vec3<f32>( nodeVar0, 13.87 ) * vec3<f32>( 96.0 ) );
	nodeVar316 = floor( nodeConst82 );
	nodeVar317 = fract( nodeConst82 );
	nodeVar318 = ( ( ( nodeVar317 * nodeVar317 ) * nodeVar317 ) * ( ( nodeVar317 * ( ( nodeVar317 * vec3<f32>( 6.0 ) ) - vec3<f32>( 15.0 ) ) ) + vec3<f32>( 10.0 ) ) );
	let nodeConst83 = vec3<u32>( tsl_mod_vec3( ( nodeVar316 + vec3<f32>( 0.0, 0.0, 0.0 ) ), vec3<f32>( 96.0 ) ) );
	nodeVar319 = ( ( nodeConst83.x * 1664525u ) + 1013904223u );
	nodeVar320 = ( ( nodeConst83.y * 1664525u ) + 1013904223u );
	nodeVar321 = ( ( nodeConst83.z * 1664525u ) + 1013904223u );
	nodeVar319 = ( nodeVar319 + ( nodeVar320 * nodeVar321 ) );
	nodeVar320 = ( nodeVar320 + ( nodeVar321 * nodeVar319 ) );
	nodeVar321 = ( nodeVar321 + ( nodeVar319 * nodeVar320 ) );
	nodeVar319 = ( nodeVar319 ^ ( nodeVar319 >> 16u ) );
	nodeVar320 = ( nodeVar320 ^ ( nodeVar320 >> 16u ) );
	nodeVar321 = ( nodeVar321 ^ ( nodeVar321 >> 16u ) );
	nodeVar319 = ( nodeVar319 + ( nodeVar320 * nodeVar321 ) );
	nodeVar320 = ( nodeVar320 + ( nodeVar321 * nodeVar319 ) );
	nodeVar321 = ( nodeVar321 + ( nodeVar319 * nodeVar320 ) );
	nodeVar322 = ( ( nodeVar319 >> 24u ) & 15u );
	let nodeConst84 = vec3<u32>( tsl_mod_vec3( ( nodeVar316 + vec3<f32>( 1.0, 0.0, 0.0 ) ), vec3<f32>( 96.0 ) ) );
	nodeVar323 = ( ( nodeConst84.x * 1664525u ) + 1013904223u );
	nodeVar324 = ( ( nodeConst84.y * 1664525u ) + 1013904223u );
	nodeVar325 = ( ( nodeConst84.z * 1664525u ) + 1013904223u );
	nodeVar323 = ( nodeVar323 + ( nodeVar324 * nodeVar325 ) );
	nodeVar324 = ( nodeVar324 + ( nodeVar325 * nodeVar323 ) );
	nodeVar325 = ( nodeVar325 + ( nodeVar323 * nodeVar324 ) );
	nodeVar323 = ( nodeVar323 ^ ( nodeVar323 >> 16u ) );
	nodeVar324 = ( nodeVar324 ^ ( nodeVar324 >> 16u ) );
	nodeVar325 = ( nodeVar325 ^ ( nodeVar325 >> 16u ) );
	nodeVar323 = ( nodeVar323 + ( nodeVar324 * nodeVar325 ) );
	nodeVar324 = ( nodeVar324 + ( nodeVar325 * nodeVar323 ) );
	nodeVar325 = ( nodeVar325 + ( nodeVar323 * nodeVar324 ) );
	nodeVar326 = ( ( nodeVar323 >> 24u ) & 15u );
	let nodeConst85 = vec3<u32>( tsl_mod_vec3( ( nodeVar316 + vec3<f32>( 0.0, 1.0, 0.0 ) ), vec3<f32>( 96.0 ) ) );
	nodeVar327 = ( ( nodeConst85.x * 1664525u ) + 1013904223u );
	nodeVar328 = ( ( nodeConst85.y * 1664525u ) + 1013904223u );
	nodeVar329 = ( ( nodeConst85.z * 1664525u ) + 1013904223u );
	nodeVar327 = ( nodeVar327 + ( nodeVar328 * nodeVar329 ) );
	nodeVar328 = ( nodeVar328 + ( nodeVar329 * nodeVar327 ) );
	nodeVar329 = ( nodeVar329 + ( nodeVar327 * nodeVar328 ) );
	nodeVar327 = ( nodeVar327 ^ ( nodeVar327 >> 16u ) );
	nodeVar328 = ( nodeVar328 ^ ( nodeVar328 >> 16u ) );
	nodeVar329 = ( nodeVar329 ^ ( nodeVar329 >> 16u ) );
	nodeVar327 = ( nodeVar327 + ( nodeVar328 * nodeVar329 ) );
	nodeVar328 = ( nodeVar328 + ( nodeVar329 * nodeVar327 ) );
	nodeVar329 = ( nodeVar329 + ( nodeVar327 * nodeVar328 ) );
	nodeVar330 = ( ( nodeVar327 >> 24u ) & 15u );
	let nodeConst86 = vec3<u32>( tsl_mod_vec3( ( nodeVar316 + vec3<f32>( 1.0, 1.0, 0.0 ) ), vec3<f32>( 96.0 ) ) );
	nodeVar331 = ( ( nodeConst86.x * 1664525u ) + 1013904223u );
	nodeVar332 = ( ( nodeConst86.y * 1664525u ) + 1013904223u );
	nodeVar333 = ( ( nodeConst86.z * 1664525u ) + 1013904223u );
	nodeVar331 = ( nodeVar331 + ( nodeVar332 * nodeVar333 ) );
	nodeVar332 = ( nodeVar332 + ( nodeVar333 * nodeVar331 ) );
	nodeVar333 = ( nodeVar333 + ( nodeVar331 * nodeVar332 ) );
	nodeVar331 = ( nodeVar331 ^ ( nodeVar331 >> 16u ) );
	nodeVar332 = ( nodeVar332 ^ ( nodeVar332 >> 16u ) );
	nodeVar333 = ( nodeVar333 ^ ( nodeVar333 >> 16u ) );
	nodeVar331 = ( nodeVar331 + ( nodeVar332 * nodeVar333 ) );
	nodeVar332 = ( nodeVar332 + ( nodeVar333 * nodeVar331 ) );
	nodeVar333 = ( nodeVar333 + ( nodeVar331 * nodeVar332 ) );
	nodeVar334 = ( ( nodeVar331 >> 24u ) & 15u );
	let nodeConst87 = vec3<u32>( tsl_mod_vec3( ( nodeVar316 + vec3<f32>( 0.0, 0.0, 1.0 ) ), vec3<f32>( 96.0 ) ) );
	nodeVar335 = ( ( nodeConst87.x * 1664525u ) + 1013904223u );
	nodeVar336 = ( ( nodeConst87.y * 1664525u ) + 1013904223u );
	nodeVar337 = ( ( nodeConst87.z * 1664525u ) + 1013904223u );
	nodeVar335 = ( nodeVar335 + ( nodeVar336 * nodeVar337 ) );
	nodeVar336 = ( nodeVar336 + ( nodeVar337 * nodeVar335 ) );
	nodeVar337 = ( nodeVar337 + ( nodeVar335 * nodeVar336 ) );
	nodeVar335 = ( nodeVar335 ^ ( nodeVar335 >> 16u ) );
	nodeVar336 = ( nodeVar336 ^ ( nodeVar336 >> 16u ) );
	nodeVar337 = ( nodeVar337 ^ ( nodeVar337 >> 16u ) );
	nodeVar335 = ( nodeVar335 + ( nodeVar336 * nodeVar337 ) );
	nodeVar336 = ( nodeVar336 + ( nodeVar337 * nodeVar335 ) );
	nodeVar337 = ( nodeVar337 + ( nodeVar335 * nodeVar336 ) );
	nodeVar338 = ( ( nodeVar335 >> 24u ) & 15u );
	let nodeConst88 = vec3<u32>( tsl_mod_vec3( ( nodeVar316 + vec3<f32>( 1.0, 0.0, 1.0 ) ), vec3<f32>( 96.0 ) ) );
	nodeVar339 = ( ( nodeConst88.x * 1664525u ) + 1013904223u );
	nodeVar340 = ( ( nodeConst88.y * 1664525u ) + 1013904223u );
	nodeVar341 = ( ( nodeConst88.z * 1664525u ) + 1013904223u );
	nodeVar339 = ( nodeVar339 + ( nodeVar340 * nodeVar341 ) );
	nodeVar340 = ( nodeVar340 + ( nodeVar341 * nodeVar339 ) );
	nodeVar341 = ( nodeVar341 + ( nodeVar339 * nodeVar340 ) );
	nodeVar339 = ( nodeVar339 ^ ( nodeVar339 >> 16u ) );
	nodeVar340 = ( nodeVar340 ^ ( nodeVar340 >> 16u ) );
	nodeVar341 = ( nodeVar341 ^ ( nodeVar341 >> 16u ) );
	nodeVar339 = ( nodeVar339 + ( nodeVar340 * nodeVar341 ) );
	nodeVar340 = ( nodeVar340 + ( nodeVar341 * nodeVar339 ) );
	nodeVar341 = ( nodeVar341 + ( nodeVar339 * nodeVar340 ) );
	nodeVar342 = ( ( nodeVar339 >> 24u ) & 15u );
	let nodeConst89 = vec3<u32>( tsl_mod_vec3( ( nodeVar316 + vec3<f32>( 0.0, 1.0, 1.0 ) ), vec3<f32>( 96.0 ) ) );
	nodeVar343 = ( ( nodeConst89.x * 1664525u ) + 1013904223u );
	nodeVar344 = ( ( nodeConst89.y * 1664525u ) + 1013904223u );
	nodeVar345 = ( ( nodeConst89.z * 1664525u ) + 1013904223u );
	nodeVar343 = ( nodeVar343 + ( nodeVar344 * nodeVar345 ) );
	nodeVar344 = ( nodeVar344 + ( nodeVar345 * nodeVar343 ) );
	nodeVar345 = ( nodeVar345 + ( nodeVar343 * nodeVar344 ) );
	nodeVar343 = ( nodeVar343 ^ ( nodeVar343 >> 16u ) );
	nodeVar344 = ( nodeVar344 ^ ( nodeVar344 >> 16u ) );
	nodeVar345 = ( nodeVar345 ^ ( nodeVar345 >> 16u ) );
	nodeVar343 = ( nodeVar343 + ( nodeVar344 * nodeVar345 ) );
	nodeVar344 = ( nodeVar344 + ( nodeVar345 * nodeVar343 ) );
	nodeVar345 = ( nodeVar345 + ( nodeVar343 * nodeVar344 ) );
	nodeVar346 = ( ( nodeVar343 >> 24u ) & 15u );
	let nodeConst90 = vec3<u32>( tsl_mod_vec3( ( nodeVar316 + vec3<f32>( 1.0, 1.0, 1.0 ) ), vec3<f32>( 96.0 ) ) );
	nodeVar347 = ( ( nodeConst90.x * 1664525u ) + 1013904223u );
	nodeVar348 = ( ( nodeConst90.y * 1664525u ) + 1013904223u );
	nodeVar349 = ( ( nodeConst90.z * 1664525u ) + 1013904223u );
	nodeVar347 = ( nodeVar347 + ( nodeVar348 * nodeVar349 ) );
	nodeVar348 = ( nodeVar348 + ( nodeVar349 * nodeVar347 ) );
	nodeVar349 = ( nodeVar349 + ( nodeVar347 * nodeVar348 ) );
	nodeVar347 = ( nodeVar347 ^ ( nodeVar347 >> 16u ) );
	nodeVar348 = ( nodeVar348 ^ ( nodeVar348 >> 16u ) );
	nodeVar349 = ( nodeVar349 ^ ( nodeVar349 >> 16u ) );
	nodeVar347 = ( nodeVar347 + ( nodeVar348 * nodeVar349 ) );
	nodeVar348 = ( nodeVar348 + ( nodeVar349 * nodeVar347 ) );
	nodeVar349 = ( nodeVar349 + ( nodeVar347 * nodeVar348 ) );
	nodeVar350 = ( ( nodeVar347 >> 24u ) & 15u );
	let nodeConst91 = ( vec3<f32>( nodeVar0, 13.87 ) * vec3<f32>( 192.0 ) );
	nodeVar351 = floor( nodeConst91 );
	nodeVar352 = fract( nodeConst91 );
	nodeVar353 = ( ( ( nodeVar352 * nodeVar352 ) * nodeVar352 ) * ( ( nodeVar352 * ( ( nodeVar352 * vec3<f32>( 6.0 ) ) - vec3<f32>( 15.0 ) ) ) + vec3<f32>( 10.0 ) ) );
	let nodeConst92 = vec3<u32>( tsl_mod_vec3( ( nodeVar351 + vec3<f32>( 0.0, 0.0, 0.0 ) ), vec3<f32>( 192.0 ) ) );
	nodeVar354 = ( ( nodeConst92.x * 1664525u ) + 1013904223u );
	nodeVar355 = ( ( nodeConst92.y * 1664525u ) + 1013904223u );
	nodeVar356 = ( ( nodeConst92.z * 1664525u ) + 1013904223u );
	nodeVar354 = ( nodeVar354 + ( nodeVar355 * nodeVar356 ) );
	nodeVar355 = ( nodeVar355 + ( nodeVar356 * nodeVar354 ) );
	nodeVar356 = ( nodeVar356 + ( nodeVar354 * nodeVar355 ) );
	nodeVar354 = ( nodeVar354 ^ ( nodeVar354 >> 16u ) );
	nodeVar355 = ( nodeVar355 ^ ( nodeVar355 >> 16u ) );
	nodeVar356 = ( nodeVar356 ^ ( nodeVar356 >> 16u ) );
	nodeVar354 = ( nodeVar354 + ( nodeVar355 * nodeVar356 ) );
	nodeVar355 = ( nodeVar355 + ( nodeVar356 * nodeVar354 ) );
	nodeVar356 = ( nodeVar356 + ( nodeVar354 * nodeVar355 ) );
	nodeVar357 = ( ( nodeVar354 >> 24u ) & 15u );
	let nodeConst93 = vec3<u32>( tsl_mod_vec3( ( nodeVar351 + vec3<f32>( 1.0, 0.0, 0.0 ) ), vec3<f32>( 192.0 ) ) );
	nodeVar358 = ( ( nodeConst93.x * 1664525u ) + 1013904223u );
	nodeVar359 = ( ( nodeConst93.y * 1664525u ) + 1013904223u );
	nodeVar360 = ( ( nodeConst93.z * 1664525u ) + 1013904223u );
	nodeVar358 = ( nodeVar358 + ( nodeVar359 * nodeVar360 ) );
	nodeVar359 = ( nodeVar359 + ( nodeVar360 * nodeVar358 ) );
	nodeVar360 = ( nodeVar360 + ( nodeVar358 * nodeVar359 ) );
	nodeVar358 = ( nodeVar358 ^ ( nodeVar358 >> 16u ) );
	nodeVar359 = ( nodeVar359 ^ ( nodeVar359 >> 16u ) );
	nodeVar360 = ( nodeVar360 ^ ( nodeVar360 >> 16u ) );
	nodeVar358 = ( nodeVar358 + ( nodeVar359 * nodeVar360 ) );
	nodeVar359 = ( nodeVar359 + ( nodeVar360 * nodeVar358 ) );
	nodeVar360 = ( nodeVar360 + ( nodeVar358 * nodeVar359 ) );
	nodeVar361 = ( ( nodeVar358 >> 24u ) & 15u );
	let nodeConst94 = vec3<u32>( tsl_mod_vec3( ( nodeVar351 + vec3<f32>( 0.0, 1.0, 0.0 ) ), vec3<f32>( 192.0 ) ) );
	nodeVar362 = ( ( nodeConst94.x * 1664525u ) + 1013904223u );
	nodeVar363 = ( ( nodeConst94.y * 1664525u ) + 1013904223u );
	nodeVar364 = ( ( nodeConst94.z * 1664525u ) + 1013904223u );
	nodeVar362 = ( nodeVar362 + ( nodeVar363 * nodeVar364 ) );
	nodeVar363 = ( nodeVar363 + ( nodeVar364 * nodeVar362 ) );
	nodeVar364 = ( nodeVar364 + ( nodeVar362 * nodeVar363 ) );
	nodeVar362 = ( nodeVar362 ^ ( nodeVar362 >> 16u ) );
	nodeVar363 = ( nodeVar363 ^ ( nodeVar363 >> 16u ) );
	nodeVar364 = ( nodeVar364 ^ ( nodeVar364 >> 16u ) );
	nodeVar362 = ( nodeVar362 + ( nodeVar363 * nodeVar364 ) );
	nodeVar363 = ( nodeVar363 + ( nodeVar364 * nodeVar362 ) );
	nodeVar364 = ( nodeVar364 + ( nodeVar362 * nodeVar363 ) );
	nodeVar365 = ( ( nodeVar362 >> 24u ) & 15u );
	let nodeConst95 = vec3<u32>( tsl_mod_vec3( ( nodeVar351 + vec3<f32>( 1.0, 1.0, 0.0 ) ), vec3<f32>( 192.0 ) ) );
	nodeVar366 = ( ( nodeConst95.x * 1664525u ) + 1013904223u );
	nodeVar367 = ( ( nodeConst95.y * 1664525u ) + 1013904223u );
	nodeVar368 = ( ( nodeConst95.z * 1664525u ) + 1013904223u );
	nodeVar366 = ( nodeVar366 + ( nodeVar367 * nodeVar368 ) );
	nodeVar367 = ( nodeVar367 + ( nodeVar368 * nodeVar366 ) );
	nodeVar368 = ( nodeVar368 + ( nodeVar366 * nodeVar367 ) );
	nodeVar366 = ( nodeVar366 ^ ( nodeVar366 >> 16u ) );
	nodeVar367 = ( nodeVar367 ^ ( nodeVar367 >> 16u ) );
	nodeVar368 = ( nodeVar368 ^ ( nodeVar368 >> 16u ) );
	nodeVar366 = ( nodeVar366 + ( nodeVar367 * nodeVar368 ) );
	nodeVar367 = ( nodeVar367 + ( nodeVar368 * nodeVar366 ) );
	nodeVar368 = ( nodeVar368 + ( nodeVar366 * nodeVar367 ) );
	nodeVar369 = ( ( nodeVar366 >> 24u ) & 15u );
	let nodeConst96 = vec3<u32>( tsl_mod_vec3( ( nodeVar351 + vec3<f32>( 0.0, 0.0, 1.0 ) ), vec3<f32>( 192.0 ) ) );
	nodeVar370 = ( ( nodeConst96.x * 1664525u ) + 1013904223u );
	nodeVar371 = ( ( nodeConst96.y * 1664525u ) + 1013904223u );
	nodeVar372 = ( ( nodeConst96.z * 1664525u ) + 1013904223u );
	nodeVar370 = ( nodeVar370 + ( nodeVar371 * nodeVar372 ) );
	nodeVar371 = ( nodeVar371 + ( nodeVar372 * nodeVar370 ) );
	nodeVar372 = ( nodeVar372 + ( nodeVar370 * nodeVar371 ) );
	nodeVar370 = ( nodeVar370 ^ ( nodeVar370 >> 16u ) );
	nodeVar371 = ( nodeVar371 ^ ( nodeVar371 >> 16u ) );
	nodeVar372 = ( nodeVar372 ^ ( nodeVar372 >> 16u ) );
	nodeVar370 = ( nodeVar370 + ( nodeVar371 * nodeVar372 ) );
	nodeVar371 = ( nodeVar371 + ( nodeVar372 * nodeVar370 ) );
	nodeVar372 = ( nodeVar372 + ( nodeVar370 * nodeVar371 ) );
	nodeVar373 = ( ( nodeVar370 >> 24u ) & 15u );
	let nodeConst97 = vec3<u32>( tsl_mod_vec3( ( nodeVar351 + vec3<f32>( 1.0, 0.0, 1.0 ) ), vec3<f32>( 192.0 ) ) );
	nodeVar374 = ( ( nodeConst97.x * 1664525u ) + 1013904223u );
	nodeVar375 = ( ( nodeConst97.y * 1664525u ) + 1013904223u );
	nodeVar376 = ( ( nodeConst97.z * 1664525u ) + 1013904223u );
	nodeVar374 = ( nodeVar374 + ( nodeVar375 * nodeVar376 ) );
	nodeVar375 = ( nodeVar375 + ( nodeVar376 * nodeVar374 ) );
	nodeVar376 = ( nodeVar376 + ( nodeVar374 * nodeVar375 ) );
	nodeVar374 = ( nodeVar374 ^ ( nodeVar374 >> 16u ) );
	nodeVar375 = ( nodeVar375 ^ ( nodeVar375 >> 16u ) );
	nodeVar376 = ( nodeVar376 ^ ( nodeVar376 >> 16u ) );
	nodeVar374 = ( nodeVar374 + ( nodeVar375 * nodeVar376 ) );
	nodeVar375 = ( nodeVar375 + ( nodeVar376 * nodeVar374 ) );
	nodeVar376 = ( nodeVar376 + ( nodeVar374 * nodeVar375 ) );
	nodeVar377 = ( ( nodeVar374 >> 24u ) & 15u );
	let nodeConst98 = vec3<u32>( tsl_mod_vec3( ( nodeVar351 + vec3<f32>( 0.0, 1.0, 1.0 ) ), vec3<f32>( 192.0 ) ) );
	nodeVar378 = ( ( nodeConst98.x * 1664525u ) + 1013904223u );
	nodeVar379 = ( ( nodeConst98.y * 1664525u ) + 1013904223u );
	nodeVar380 = ( ( nodeConst98.z * 1664525u ) + 1013904223u );
	nodeVar378 = ( nodeVar378 + ( nodeVar379 * nodeVar380 ) );
	nodeVar379 = ( nodeVar379 + ( nodeVar380 * nodeVar378 ) );
	nodeVar380 = ( nodeVar380 + ( nodeVar378 * nodeVar379 ) );
	nodeVar378 = ( nodeVar378 ^ ( nodeVar378 >> 16u ) );
	nodeVar379 = ( nodeVar379 ^ ( nodeVar379 >> 16u ) );
	nodeVar380 = ( nodeVar380 ^ ( nodeVar380 >> 16u ) );
	nodeVar378 = ( nodeVar378 + ( nodeVar379 * nodeVar380 ) );
	nodeVar379 = ( nodeVar379 + ( nodeVar380 * nodeVar378 ) );
	nodeVar380 = ( nodeVar380 + ( nodeVar378 * nodeVar379 ) );
	nodeVar381 = ( ( nodeVar378 >> 24u ) & 15u );
	let nodeConst99 = vec3<u32>( tsl_mod_vec3( ( nodeVar351 + vec3<f32>( 1.0, 1.0, 1.0 ) ), vec3<f32>( 192.0 ) ) );
	nodeVar382 = ( ( nodeConst99.x * 1664525u ) + 1013904223u );
	nodeVar383 = ( ( nodeConst99.y * 1664525u ) + 1013904223u );
	nodeVar384 = ( ( nodeConst99.z * 1664525u ) + 1013904223u );
	nodeVar382 = ( nodeVar382 + ( nodeVar383 * nodeVar384 ) );
	nodeVar383 = ( nodeVar383 + ( nodeVar384 * nodeVar382 ) );
	nodeVar384 = ( nodeVar384 + ( nodeVar382 * nodeVar383 ) );
	nodeVar382 = ( nodeVar382 ^ ( nodeVar382 >> 16u ) );
	nodeVar383 = ( nodeVar383 ^ ( nodeVar383 >> 16u ) );
	nodeVar384 = ( nodeVar384 ^ ( nodeVar384 >> 16u ) );
	nodeVar382 = ( nodeVar382 + ( nodeVar383 * nodeVar384 ) );
	nodeVar383 = ( nodeVar383 + ( nodeVar384 * nodeVar382 ) );
	nodeVar384 = ( nodeVar384 + ( nodeVar382 * nodeVar383 ) );
	nodeVar385 = ( ( nodeVar382 >> 24u ) & 15u );
	let nodeConst100 = ( vec3<f32>( nodeVar0, 27.24 ) * vec3<f32>( 2.0 ) );
	nodeVar386 = floor( nodeConst100 );
	nodeVar387 = fract( nodeConst100 );
	nodeVar388 = ( ( ( nodeVar387 * nodeVar387 ) * nodeVar387 ) * ( ( nodeVar387 * ( ( nodeVar387 * vec3<f32>( 6.0 ) ) - vec3<f32>( 15.0 ) ) ) + vec3<f32>( 10.0 ) ) );
	let nodeConst101 = vec3<u32>( tsl_mod_vec3( ( nodeVar386 + vec3<f32>( 0.0, 0.0, 0.0 ) ), vec3<f32>( 2.0 ) ) );
	nodeVar389 = ( ( nodeConst101.x * 1664525u ) + 1013904223u );
	nodeVar390 = ( ( nodeConst101.y * 1664525u ) + 1013904223u );
	nodeVar391 = ( ( nodeConst101.z * 1664525u ) + 1013904223u );
	nodeVar389 = ( nodeVar389 + ( nodeVar390 * nodeVar391 ) );
	nodeVar390 = ( nodeVar390 + ( nodeVar391 * nodeVar389 ) );
	nodeVar391 = ( nodeVar391 + ( nodeVar389 * nodeVar390 ) );
	nodeVar389 = ( nodeVar389 ^ ( nodeVar389 >> 16u ) );
	nodeVar390 = ( nodeVar390 ^ ( nodeVar390 >> 16u ) );
	nodeVar391 = ( nodeVar391 ^ ( nodeVar391 >> 16u ) );
	nodeVar389 = ( nodeVar389 + ( nodeVar390 * nodeVar391 ) );
	nodeVar390 = ( nodeVar390 + ( nodeVar391 * nodeVar389 ) );
	nodeVar391 = ( nodeVar391 + ( nodeVar389 * nodeVar390 ) );
	nodeVar392 = ( ( nodeVar389 >> 24u ) & 15u );
	let nodeConst102 = vec3<u32>( tsl_mod_vec3( ( nodeVar386 + vec3<f32>( 1.0, 0.0, 0.0 ) ), vec3<f32>( 2.0 ) ) );
	nodeVar393 = ( ( nodeConst102.x * 1664525u ) + 1013904223u );
	nodeVar394 = ( ( nodeConst102.y * 1664525u ) + 1013904223u );
	nodeVar395 = ( ( nodeConst102.z * 1664525u ) + 1013904223u );
	nodeVar393 = ( nodeVar393 + ( nodeVar394 * nodeVar395 ) );
	nodeVar394 = ( nodeVar394 + ( nodeVar395 * nodeVar393 ) );
	nodeVar395 = ( nodeVar395 + ( nodeVar393 * nodeVar394 ) );
	nodeVar393 = ( nodeVar393 ^ ( nodeVar393 >> 16u ) );
	nodeVar394 = ( nodeVar394 ^ ( nodeVar394 >> 16u ) );
	nodeVar395 = ( nodeVar395 ^ ( nodeVar395 >> 16u ) );
	nodeVar393 = ( nodeVar393 + ( nodeVar394 * nodeVar395 ) );
	nodeVar394 = ( nodeVar394 + ( nodeVar395 * nodeVar393 ) );
	nodeVar395 = ( nodeVar395 + ( nodeVar393 * nodeVar394 ) );
	nodeVar396 = ( ( nodeVar393 >> 24u ) & 15u );
	let nodeConst103 = vec3<u32>( tsl_mod_vec3( ( nodeVar386 + vec3<f32>( 0.0, 1.0, 0.0 ) ), vec3<f32>( 2.0 ) ) );
	nodeVar397 = ( ( nodeConst103.x * 1664525u ) + 1013904223u );
	nodeVar398 = ( ( nodeConst103.y * 1664525u ) + 1013904223u );
	nodeVar399 = ( ( nodeConst103.z * 1664525u ) + 1013904223u );
	nodeVar397 = ( nodeVar397 + ( nodeVar398 * nodeVar399 ) );
	nodeVar398 = ( nodeVar398 + ( nodeVar399 * nodeVar397 ) );
	nodeVar399 = ( nodeVar399 + ( nodeVar397 * nodeVar398 ) );
	nodeVar397 = ( nodeVar397 ^ ( nodeVar397 >> 16u ) );
	nodeVar398 = ( nodeVar398 ^ ( nodeVar398 >> 16u ) );
	nodeVar399 = ( nodeVar399 ^ ( nodeVar399 >> 16u ) );
	nodeVar397 = ( nodeVar397 + ( nodeVar398 * nodeVar399 ) );
	nodeVar398 = ( nodeVar398 + ( nodeVar399 * nodeVar397 ) );
	nodeVar399 = ( nodeVar399 + ( nodeVar397 * nodeVar398 ) );
	nodeVar400 = ( ( nodeVar397 >> 24u ) & 15u );
	let nodeConst104 = vec3<u32>( tsl_mod_vec3( ( nodeVar386 + vec3<f32>( 1.0, 1.0, 0.0 ) ), vec3<f32>( 2.0 ) ) );
	nodeVar401 = ( ( nodeConst104.x * 1664525u ) + 1013904223u );
	nodeVar402 = ( ( nodeConst104.y * 1664525u ) + 1013904223u );
	nodeVar403 = ( ( nodeConst104.z * 1664525u ) + 1013904223u );
	nodeVar401 = ( nodeVar401 + ( nodeVar402 * nodeVar403 ) );
	nodeVar402 = ( nodeVar402 + ( nodeVar403 * nodeVar401 ) );
	nodeVar403 = ( nodeVar403 + ( nodeVar401 * nodeVar402 ) );
	nodeVar401 = ( nodeVar401 ^ ( nodeVar401 >> 16u ) );
	nodeVar402 = ( nodeVar402 ^ ( nodeVar402 >> 16u ) );
	nodeVar403 = ( nodeVar403 ^ ( nodeVar403 >> 16u ) );
	nodeVar401 = ( nodeVar401 + ( nodeVar402 * nodeVar403 ) );
	nodeVar402 = ( nodeVar402 + ( nodeVar403 * nodeVar401 ) );
	nodeVar403 = ( nodeVar403 + ( nodeVar401 * nodeVar402 ) );
	nodeVar404 = ( ( nodeVar401 >> 24u ) & 15u );
	let nodeConst105 = vec3<u32>( tsl_mod_vec3( ( nodeVar386 + vec3<f32>( 0.0, 0.0, 1.0 ) ), vec3<f32>( 2.0 ) ) );
	nodeVar405 = ( ( nodeConst105.x * 1664525u ) + 1013904223u );
	nodeVar406 = ( ( nodeConst105.y * 1664525u ) + 1013904223u );
	nodeVar407 = ( ( nodeConst105.z * 1664525u ) + 1013904223u );
	nodeVar405 = ( nodeVar405 + ( nodeVar406 * nodeVar407 ) );
	nodeVar406 = ( nodeVar406 + ( nodeVar407 * nodeVar405 ) );
	nodeVar407 = ( nodeVar407 + ( nodeVar405 * nodeVar406 ) );
	nodeVar405 = ( nodeVar405 ^ ( nodeVar405 >> 16u ) );
	nodeVar406 = ( nodeVar406 ^ ( nodeVar406 >> 16u ) );
	nodeVar407 = ( nodeVar407 ^ ( nodeVar407 >> 16u ) );
	nodeVar405 = ( nodeVar405 + ( nodeVar406 * nodeVar407 ) );
	nodeVar406 = ( nodeVar406 + ( nodeVar407 * nodeVar405 ) );
	nodeVar407 = ( nodeVar407 + ( nodeVar405 * nodeVar406 ) );
	nodeVar408 = ( ( nodeVar405 >> 24u ) & 15u );
	let nodeConst106 = vec3<u32>( tsl_mod_vec3( ( nodeVar386 + vec3<f32>( 1.0, 0.0, 1.0 ) ), vec3<f32>( 2.0 ) ) );
	nodeVar409 = ( ( nodeConst106.x * 1664525u ) + 1013904223u );
	nodeVar410 = ( ( nodeConst106.y * 1664525u ) + 1013904223u );
	nodeVar411 = ( ( nodeConst106.z * 1664525u ) + 1013904223u );
	nodeVar409 = ( nodeVar409 + ( nodeVar410 * nodeVar411 ) );
	nodeVar410 = ( nodeVar410 + ( nodeVar411 * nodeVar409 ) );
	nodeVar411 = ( nodeVar411 + ( nodeVar409 * nodeVar410 ) );
	nodeVar409 = ( nodeVar409 ^ ( nodeVar409 >> 16u ) );
	nodeVar410 = ( nodeVar410 ^ ( nodeVar410 >> 16u ) );
	nodeVar411 = ( nodeVar411 ^ ( nodeVar411 >> 16u ) );
	nodeVar409 = ( nodeVar409 + ( nodeVar410 * nodeVar411 ) );
	nodeVar410 = ( nodeVar410 + ( nodeVar411 * nodeVar409 ) );
	nodeVar411 = ( nodeVar411 + ( nodeVar409 * nodeVar410 ) );
	nodeVar412 = ( ( nodeVar409 >> 24u ) & 15u );
	let nodeConst107 = vec3<u32>( tsl_mod_vec3( ( nodeVar386 + vec3<f32>( 0.0, 1.0, 1.0 ) ), vec3<f32>( 2.0 ) ) );
	nodeVar413 = ( ( nodeConst107.x * 1664525u ) + 1013904223u );
	nodeVar414 = ( ( nodeConst107.y * 1664525u ) + 1013904223u );
	nodeVar415 = ( ( nodeConst107.z * 1664525u ) + 1013904223u );
	nodeVar413 = ( nodeVar413 + ( nodeVar414 * nodeVar415 ) );
	nodeVar414 = ( nodeVar414 + ( nodeVar415 * nodeVar413 ) );
	nodeVar415 = ( nodeVar415 + ( nodeVar413 * nodeVar414 ) );
	nodeVar413 = ( nodeVar413 ^ ( nodeVar413 >> 16u ) );
	nodeVar414 = ( nodeVar414 ^ ( nodeVar414 >> 16u ) );
	nodeVar415 = ( nodeVar415 ^ ( nodeVar415 >> 16u ) );
	nodeVar413 = ( nodeVar413 + ( nodeVar414 * nodeVar415 ) );
	nodeVar414 = ( nodeVar414 + ( nodeVar415 * nodeVar413 ) );
	nodeVar415 = ( nodeVar415 + ( nodeVar413 * nodeVar414 ) );
	nodeVar416 = ( ( nodeVar413 >> 24u ) & 15u );
	let nodeConst108 = vec3<u32>( tsl_mod_vec3( ( nodeVar386 + vec3<f32>( 1.0, 1.0, 1.0 ) ), vec3<f32>( 2.0 ) ) );
	nodeVar417 = ( ( nodeConst108.x * 1664525u ) + 1013904223u );
	nodeVar418 = ( ( nodeConst108.y * 1664525u ) + 1013904223u );
	nodeVar419 = ( ( nodeConst108.z * 1664525u ) + 1013904223u );
	nodeVar417 = ( nodeVar417 + ( nodeVar418 * nodeVar419 ) );
	nodeVar418 = ( nodeVar418 + ( nodeVar419 * nodeVar417 ) );
	nodeVar419 = ( nodeVar419 + ( nodeVar417 * nodeVar418 ) );
	nodeVar417 = ( nodeVar417 ^ ( nodeVar417 >> 16u ) );
	nodeVar418 = ( nodeVar418 ^ ( nodeVar418 >> 16u ) );
	nodeVar419 = ( nodeVar419 ^ ( nodeVar419 >> 16u ) );
	nodeVar417 = ( nodeVar417 + ( nodeVar418 * nodeVar419 ) );
	nodeVar418 = ( nodeVar418 + ( nodeVar419 * nodeVar417 ) );
	nodeVar419 = ( nodeVar419 + ( nodeVar417 * nodeVar418 ) );
	nodeVar420 = ( ( nodeVar417 >> 24u ) & 15u );

	if ( ( ( nodeVar7 & 1u ) == 0u ) ) {


		if ( ( nodeVar7 < 8u ) ) {

			let nodeConst109 = ( nodeVar2 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar422 = nodeConst109.x;

		} else {

			let nodeConst109 = ( nodeVar2 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar422 = nodeConst109.y;

		}

		nodeVar421 = nodeVar422;

	} else {


		if ( ( nodeVar7 < 8u ) ) {

			let nodeConst109 = ( nodeVar2 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar423 = nodeConst109.x;

		} else {

			let nodeConst109 = ( nodeVar2 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar423 = nodeConst109.y;

		}

		nodeVar421 = ( - nodeVar423 );

	}


	if ( ( ( nodeVar7 & 2u ) == 0u ) ) {


		if ( ( nodeVar7 < 4u ) ) {

			let nodeConst109 = ( nodeVar2 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar425 = nodeConst109.y;

		} else {


			if ( ( ( nodeVar7 == 12u ) || ( nodeVar7 == 14u ) ) ) {

				let nodeConst109 = ( nodeVar2 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar426 = nodeConst109.x;

			} else {

				let nodeConst109 = ( nodeVar2 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar426 = nodeConst109.z;

			}

			nodeVar425 = nodeVar426;

		}

		nodeVar424 = nodeVar425;

	} else {


		if ( ( nodeVar7 < 4u ) ) {

			let nodeConst109 = ( nodeVar2 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar427 = nodeConst109.y;

		} else {


			if ( ( ( nodeVar7 == 12u ) || ( nodeVar7 == 14u ) ) ) {

				let nodeConst109 = ( nodeVar2 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar428 = nodeConst109.x;

			} else {

				let nodeConst109 = ( nodeVar2 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar428 = nodeConst109.z;

			}

			nodeVar427 = nodeVar428;

		}

		nodeVar424 = ( - nodeVar427 );

	}


	if ( ( ( nodeVar11 & 1u ) == 0u ) ) {


		if ( ( nodeVar11 < 8u ) ) {

			let nodeConst110 = ( nodeVar2 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar430 = nodeConst110.x;

		} else {

			let nodeConst110 = ( nodeVar2 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar430 = nodeConst110.y;

		}

		nodeVar429 = nodeVar430;

	} else {


		if ( ( nodeVar11 < 8u ) ) {

			let nodeConst110 = ( nodeVar2 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar431 = nodeConst110.x;

		} else {

			let nodeConst110 = ( nodeVar2 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar431 = nodeConst110.y;

		}

		nodeVar429 = ( - nodeVar431 );

	}


	if ( ( ( nodeVar11 & 2u ) == 0u ) ) {


		if ( ( nodeVar11 < 4u ) ) {

			let nodeConst110 = ( nodeVar2 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar433 = nodeConst110.y;

		} else {


			if ( ( ( nodeVar11 == 12u ) || ( nodeVar11 == 14u ) ) ) {

				let nodeConst110 = ( nodeVar2 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar434 = nodeConst110.x;

			} else {

				let nodeConst110 = ( nodeVar2 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar434 = nodeConst110.z;

			}

			nodeVar433 = nodeVar434;

		}

		nodeVar432 = nodeVar433;

	} else {


		if ( ( nodeVar11 < 4u ) ) {

			let nodeConst110 = ( nodeVar2 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar435 = nodeConst110.y;

		} else {


			if ( ( ( nodeVar11 == 12u ) || ( nodeVar11 == 14u ) ) ) {

				let nodeConst110 = ( nodeVar2 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar436 = nodeConst110.x;

			} else {

				let nodeConst110 = ( nodeVar2 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar436 = nodeConst110.z;

			}

			nodeVar435 = nodeVar436;

		}

		nodeVar432 = ( - nodeVar435 );

	}


	if ( ( ( nodeVar15 & 1u ) == 0u ) ) {


		if ( ( nodeVar15 < 8u ) ) {

			let nodeConst111 = ( nodeVar2 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar438 = nodeConst111.x;

		} else {

			let nodeConst111 = ( nodeVar2 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar438 = nodeConst111.y;

		}

		nodeVar437 = nodeVar438;

	} else {


		if ( ( nodeVar15 < 8u ) ) {

			let nodeConst111 = ( nodeVar2 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar439 = nodeConst111.x;

		} else {

			let nodeConst111 = ( nodeVar2 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar439 = nodeConst111.y;

		}

		nodeVar437 = ( - nodeVar439 );

	}


	if ( ( ( nodeVar15 & 2u ) == 0u ) ) {


		if ( ( nodeVar15 < 4u ) ) {

			let nodeConst111 = ( nodeVar2 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar441 = nodeConst111.y;

		} else {


			if ( ( ( nodeVar15 == 12u ) || ( nodeVar15 == 14u ) ) ) {

				let nodeConst111 = ( nodeVar2 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar442 = nodeConst111.x;

			} else {

				let nodeConst111 = ( nodeVar2 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar442 = nodeConst111.z;

			}

			nodeVar441 = nodeVar442;

		}

		nodeVar440 = nodeVar441;

	} else {


		if ( ( nodeVar15 < 4u ) ) {

			let nodeConst111 = ( nodeVar2 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar443 = nodeConst111.y;

		} else {


			if ( ( ( nodeVar15 == 12u ) || ( nodeVar15 == 14u ) ) ) {

				let nodeConst111 = ( nodeVar2 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar444 = nodeConst111.x;

			} else {

				let nodeConst111 = ( nodeVar2 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar444 = nodeConst111.z;

			}

			nodeVar443 = nodeVar444;

		}

		nodeVar440 = ( - nodeVar443 );

	}


	if ( ( ( nodeVar19 & 1u ) == 0u ) ) {


		if ( ( nodeVar19 < 8u ) ) {

			let nodeConst112 = ( nodeVar2 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar446 = nodeConst112.x;

		} else {

			let nodeConst112 = ( nodeVar2 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar446 = nodeConst112.y;

		}

		nodeVar445 = nodeVar446;

	} else {


		if ( ( nodeVar19 < 8u ) ) {

			let nodeConst112 = ( nodeVar2 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar447 = nodeConst112.x;

		} else {

			let nodeConst112 = ( nodeVar2 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar447 = nodeConst112.y;

		}

		nodeVar445 = ( - nodeVar447 );

	}


	if ( ( ( nodeVar19 & 2u ) == 0u ) ) {


		if ( ( nodeVar19 < 4u ) ) {

			let nodeConst112 = ( nodeVar2 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar449 = nodeConst112.y;

		} else {


			if ( ( ( nodeVar19 == 12u ) || ( nodeVar19 == 14u ) ) ) {

				let nodeConst112 = ( nodeVar2 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar450 = nodeConst112.x;

			} else {

				let nodeConst112 = ( nodeVar2 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar450 = nodeConst112.z;

			}

			nodeVar449 = nodeVar450;

		}

		nodeVar448 = nodeVar449;

	} else {


		if ( ( nodeVar19 < 4u ) ) {

			let nodeConst112 = ( nodeVar2 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar451 = nodeConst112.y;

		} else {


			if ( ( ( nodeVar19 == 12u ) || ( nodeVar19 == 14u ) ) ) {

				let nodeConst112 = ( nodeVar2 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar452 = nodeConst112.x;

			} else {

				let nodeConst112 = ( nodeVar2 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar452 = nodeConst112.z;

			}

			nodeVar451 = nodeVar452;

		}

		nodeVar448 = ( - nodeVar451 );

	}


	if ( ( ( nodeVar23 & 1u ) == 0u ) ) {


		if ( ( nodeVar23 < 8u ) ) {

			let nodeConst113 = ( nodeVar2 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar454 = nodeConst113.x;

		} else {

			let nodeConst113 = ( nodeVar2 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar454 = nodeConst113.y;

		}

		nodeVar453 = nodeVar454;

	} else {


		if ( ( nodeVar23 < 8u ) ) {

			let nodeConst113 = ( nodeVar2 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar455 = nodeConst113.x;

		} else {

			let nodeConst113 = ( nodeVar2 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar455 = nodeConst113.y;

		}

		nodeVar453 = ( - nodeVar455 );

	}


	if ( ( ( nodeVar23 & 2u ) == 0u ) ) {


		if ( ( nodeVar23 < 4u ) ) {

			let nodeConst113 = ( nodeVar2 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar457 = nodeConst113.y;

		} else {


			if ( ( ( nodeVar23 == 12u ) || ( nodeVar23 == 14u ) ) ) {

				let nodeConst113 = ( nodeVar2 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar458 = nodeConst113.x;

			} else {

				let nodeConst113 = ( nodeVar2 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar458 = nodeConst113.z;

			}

			nodeVar457 = nodeVar458;

		}

		nodeVar456 = nodeVar457;

	} else {


		if ( ( nodeVar23 < 4u ) ) {

			let nodeConst113 = ( nodeVar2 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar459 = nodeConst113.y;

		} else {


			if ( ( ( nodeVar23 == 12u ) || ( nodeVar23 == 14u ) ) ) {

				let nodeConst113 = ( nodeVar2 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar460 = nodeConst113.x;

			} else {

				let nodeConst113 = ( nodeVar2 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar460 = nodeConst113.z;

			}

			nodeVar459 = nodeVar460;

		}

		nodeVar456 = ( - nodeVar459 );

	}


	if ( ( ( nodeVar27 & 1u ) == 0u ) ) {


		if ( ( nodeVar27 < 8u ) ) {

			let nodeConst114 = ( nodeVar2 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar462 = nodeConst114.x;

		} else {

			let nodeConst114 = ( nodeVar2 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar462 = nodeConst114.y;

		}

		nodeVar461 = nodeVar462;

	} else {


		if ( ( nodeVar27 < 8u ) ) {

			let nodeConst114 = ( nodeVar2 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar463 = nodeConst114.x;

		} else {

			let nodeConst114 = ( nodeVar2 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar463 = nodeConst114.y;

		}

		nodeVar461 = ( - nodeVar463 );

	}


	if ( ( ( nodeVar27 & 2u ) == 0u ) ) {


		if ( ( nodeVar27 < 4u ) ) {

			let nodeConst114 = ( nodeVar2 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar465 = nodeConst114.y;

		} else {


			if ( ( ( nodeVar27 == 12u ) || ( nodeVar27 == 14u ) ) ) {

				let nodeConst114 = ( nodeVar2 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar466 = nodeConst114.x;

			} else {

				let nodeConst114 = ( nodeVar2 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar466 = nodeConst114.z;

			}

			nodeVar465 = nodeVar466;

		}

		nodeVar464 = nodeVar465;

	} else {


		if ( ( nodeVar27 < 4u ) ) {

			let nodeConst114 = ( nodeVar2 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar467 = nodeConst114.y;

		} else {


			if ( ( ( nodeVar27 == 12u ) || ( nodeVar27 == 14u ) ) ) {

				let nodeConst114 = ( nodeVar2 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar468 = nodeConst114.x;

			} else {

				let nodeConst114 = ( nodeVar2 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar468 = nodeConst114.z;

			}

			nodeVar467 = nodeVar468;

		}

		nodeVar464 = ( - nodeVar467 );

	}


	if ( ( ( nodeVar31 & 1u ) == 0u ) ) {


		if ( ( nodeVar31 < 8u ) ) {

			let nodeConst115 = ( nodeVar2 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar470 = nodeConst115.x;

		} else {

			let nodeConst115 = ( nodeVar2 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar470 = nodeConst115.y;

		}

		nodeVar469 = nodeVar470;

	} else {


		if ( ( nodeVar31 < 8u ) ) {

			let nodeConst115 = ( nodeVar2 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar471 = nodeConst115.x;

		} else {

			let nodeConst115 = ( nodeVar2 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar471 = nodeConst115.y;

		}

		nodeVar469 = ( - nodeVar471 );

	}


	if ( ( ( nodeVar31 & 2u ) == 0u ) ) {


		if ( ( nodeVar31 < 4u ) ) {

			let nodeConst115 = ( nodeVar2 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar473 = nodeConst115.y;

		} else {


			if ( ( ( nodeVar31 == 12u ) || ( nodeVar31 == 14u ) ) ) {

				let nodeConst115 = ( nodeVar2 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar474 = nodeConst115.x;

			} else {

				let nodeConst115 = ( nodeVar2 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar474 = nodeConst115.z;

			}

			nodeVar473 = nodeVar474;

		}

		nodeVar472 = nodeVar473;

	} else {


		if ( ( nodeVar31 < 4u ) ) {

			let nodeConst115 = ( nodeVar2 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar475 = nodeConst115.y;

		} else {


			if ( ( ( nodeVar31 == 12u ) || ( nodeVar31 == 14u ) ) ) {

				let nodeConst115 = ( nodeVar2 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar476 = nodeConst115.x;

			} else {

				let nodeConst115 = ( nodeVar2 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar476 = nodeConst115.z;

			}

			nodeVar475 = nodeVar476;

		}

		nodeVar472 = ( - nodeVar475 );

	}


	if ( ( ( nodeVar35 & 1u ) == 0u ) ) {


		if ( ( nodeVar35 < 8u ) ) {

			let nodeConst116 = ( nodeVar2 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar478 = nodeConst116.x;

		} else {

			let nodeConst116 = ( nodeVar2 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar478 = nodeConst116.y;

		}

		nodeVar477 = nodeVar478;

	} else {


		if ( ( nodeVar35 < 8u ) ) {

			let nodeConst116 = ( nodeVar2 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar479 = nodeConst116.x;

		} else {

			let nodeConst116 = ( nodeVar2 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar479 = nodeConst116.y;

		}

		nodeVar477 = ( - nodeVar479 );

	}


	if ( ( ( nodeVar35 & 2u ) == 0u ) ) {


		if ( ( nodeVar35 < 4u ) ) {

			let nodeConst116 = ( nodeVar2 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar481 = nodeConst116.y;

		} else {


			if ( ( ( nodeVar35 == 12u ) || ( nodeVar35 == 14u ) ) ) {

				let nodeConst116 = ( nodeVar2 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar482 = nodeConst116.x;

			} else {

				let nodeConst116 = ( nodeVar2 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar482 = nodeConst116.z;

			}

			nodeVar481 = nodeVar482;

		}

		nodeVar480 = nodeVar481;

	} else {


		if ( ( nodeVar35 < 4u ) ) {

			let nodeConst116 = ( nodeVar2 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar483 = nodeConst116.y;

		} else {


			if ( ( ( nodeVar35 == 12u ) || ( nodeVar35 == 14u ) ) ) {

				let nodeConst116 = ( nodeVar2 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar484 = nodeConst116.x;

			} else {

				let nodeConst116 = ( nodeVar2 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar484 = nodeConst116.z;

			}

			nodeVar483 = nodeVar484;

		}

		nodeVar480 = ( - nodeVar483 );

	}


	if ( ( ( nodeVar42 & 1u ) == 0u ) ) {


		if ( ( nodeVar42 < 8u ) ) {

			let nodeConst117 = ( nodeVar37 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar486 = nodeConst117.x;

		} else {

			let nodeConst117 = ( nodeVar37 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar486 = nodeConst117.y;

		}

		nodeVar485 = nodeVar486;

	} else {


		if ( ( nodeVar42 < 8u ) ) {

			let nodeConst117 = ( nodeVar37 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar487 = nodeConst117.x;

		} else {

			let nodeConst117 = ( nodeVar37 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar487 = nodeConst117.y;

		}

		nodeVar485 = ( - nodeVar487 );

	}


	if ( ( ( nodeVar42 & 2u ) == 0u ) ) {


		if ( ( nodeVar42 < 4u ) ) {

			let nodeConst117 = ( nodeVar37 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar489 = nodeConst117.y;

		} else {


			if ( ( ( nodeVar42 == 12u ) || ( nodeVar42 == 14u ) ) ) {

				let nodeConst117 = ( nodeVar37 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar490 = nodeConst117.x;

			} else {

				let nodeConst117 = ( nodeVar37 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar490 = nodeConst117.z;

			}

			nodeVar489 = nodeVar490;

		}

		nodeVar488 = nodeVar489;

	} else {


		if ( ( nodeVar42 < 4u ) ) {

			let nodeConst117 = ( nodeVar37 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar491 = nodeConst117.y;

		} else {


			if ( ( ( nodeVar42 == 12u ) || ( nodeVar42 == 14u ) ) ) {

				let nodeConst117 = ( nodeVar37 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar492 = nodeConst117.x;

			} else {

				let nodeConst117 = ( nodeVar37 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar492 = nodeConst117.z;

			}

			nodeVar491 = nodeVar492;

		}

		nodeVar488 = ( - nodeVar491 );

	}


	if ( ( ( nodeVar46 & 1u ) == 0u ) ) {


		if ( ( nodeVar46 < 8u ) ) {

			let nodeConst118 = ( nodeVar37 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar494 = nodeConst118.x;

		} else {

			let nodeConst118 = ( nodeVar37 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar494 = nodeConst118.y;

		}

		nodeVar493 = nodeVar494;

	} else {


		if ( ( nodeVar46 < 8u ) ) {

			let nodeConst118 = ( nodeVar37 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar495 = nodeConst118.x;

		} else {

			let nodeConst118 = ( nodeVar37 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar495 = nodeConst118.y;

		}

		nodeVar493 = ( - nodeVar495 );

	}


	if ( ( ( nodeVar46 & 2u ) == 0u ) ) {


		if ( ( nodeVar46 < 4u ) ) {

			let nodeConst118 = ( nodeVar37 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar497 = nodeConst118.y;

		} else {


			if ( ( ( nodeVar46 == 12u ) || ( nodeVar46 == 14u ) ) ) {

				let nodeConst118 = ( nodeVar37 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar498 = nodeConst118.x;

			} else {

				let nodeConst118 = ( nodeVar37 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar498 = nodeConst118.z;

			}

			nodeVar497 = nodeVar498;

		}

		nodeVar496 = nodeVar497;

	} else {


		if ( ( nodeVar46 < 4u ) ) {

			let nodeConst118 = ( nodeVar37 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar499 = nodeConst118.y;

		} else {


			if ( ( ( nodeVar46 == 12u ) || ( nodeVar46 == 14u ) ) ) {

				let nodeConst118 = ( nodeVar37 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar500 = nodeConst118.x;

			} else {

				let nodeConst118 = ( nodeVar37 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar500 = nodeConst118.z;

			}

			nodeVar499 = nodeVar500;

		}

		nodeVar496 = ( - nodeVar499 );

	}


	if ( ( ( nodeVar50 & 1u ) == 0u ) ) {


		if ( ( nodeVar50 < 8u ) ) {

			let nodeConst119 = ( nodeVar37 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar502 = nodeConst119.x;

		} else {

			let nodeConst119 = ( nodeVar37 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar502 = nodeConst119.y;

		}

		nodeVar501 = nodeVar502;

	} else {


		if ( ( nodeVar50 < 8u ) ) {

			let nodeConst119 = ( nodeVar37 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar503 = nodeConst119.x;

		} else {

			let nodeConst119 = ( nodeVar37 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar503 = nodeConst119.y;

		}

		nodeVar501 = ( - nodeVar503 );

	}


	if ( ( ( nodeVar50 & 2u ) == 0u ) ) {


		if ( ( nodeVar50 < 4u ) ) {

			let nodeConst119 = ( nodeVar37 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar505 = nodeConst119.y;

		} else {


			if ( ( ( nodeVar50 == 12u ) || ( nodeVar50 == 14u ) ) ) {

				let nodeConst119 = ( nodeVar37 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar506 = nodeConst119.x;

			} else {

				let nodeConst119 = ( nodeVar37 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar506 = nodeConst119.z;

			}

			nodeVar505 = nodeVar506;

		}

		nodeVar504 = nodeVar505;

	} else {


		if ( ( nodeVar50 < 4u ) ) {

			let nodeConst119 = ( nodeVar37 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar507 = nodeConst119.y;

		} else {


			if ( ( ( nodeVar50 == 12u ) || ( nodeVar50 == 14u ) ) ) {

				let nodeConst119 = ( nodeVar37 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar508 = nodeConst119.x;

			} else {

				let nodeConst119 = ( nodeVar37 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar508 = nodeConst119.z;

			}

			nodeVar507 = nodeVar508;

		}

		nodeVar504 = ( - nodeVar507 );

	}


	if ( ( ( nodeVar54 & 1u ) == 0u ) ) {


		if ( ( nodeVar54 < 8u ) ) {

			let nodeConst120 = ( nodeVar37 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar510 = nodeConst120.x;

		} else {

			let nodeConst120 = ( nodeVar37 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar510 = nodeConst120.y;

		}

		nodeVar509 = nodeVar510;

	} else {


		if ( ( nodeVar54 < 8u ) ) {

			let nodeConst120 = ( nodeVar37 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar511 = nodeConst120.x;

		} else {

			let nodeConst120 = ( nodeVar37 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar511 = nodeConst120.y;

		}

		nodeVar509 = ( - nodeVar511 );

	}


	if ( ( ( nodeVar54 & 2u ) == 0u ) ) {


		if ( ( nodeVar54 < 4u ) ) {

			let nodeConst120 = ( nodeVar37 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar513 = nodeConst120.y;

		} else {


			if ( ( ( nodeVar54 == 12u ) || ( nodeVar54 == 14u ) ) ) {

				let nodeConst120 = ( nodeVar37 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar514 = nodeConst120.x;

			} else {

				let nodeConst120 = ( nodeVar37 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar514 = nodeConst120.z;

			}

			nodeVar513 = nodeVar514;

		}

		nodeVar512 = nodeVar513;

	} else {


		if ( ( nodeVar54 < 4u ) ) {

			let nodeConst120 = ( nodeVar37 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar515 = nodeConst120.y;

		} else {


			if ( ( ( nodeVar54 == 12u ) || ( nodeVar54 == 14u ) ) ) {

				let nodeConst120 = ( nodeVar37 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar516 = nodeConst120.x;

			} else {

				let nodeConst120 = ( nodeVar37 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar516 = nodeConst120.z;

			}

			nodeVar515 = nodeVar516;

		}

		nodeVar512 = ( - nodeVar515 );

	}


	if ( ( ( nodeVar58 & 1u ) == 0u ) ) {


		if ( ( nodeVar58 < 8u ) ) {

			let nodeConst121 = ( nodeVar37 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar518 = nodeConst121.x;

		} else {

			let nodeConst121 = ( nodeVar37 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar518 = nodeConst121.y;

		}

		nodeVar517 = nodeVar518;

	} else {


		if ( ( nodeVar58 < 8u ) ) {

			let nodeConst121 = ( nodeVar37 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar519 = nodeConst121.x;

		} else {

			let nodeConst121 = ( nodeVar37 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar519 = nodeConst121.y;

		}

		nodeVar517 = ( - nodeVar519 );

	}


	if ( ( ( nodeVar58 & 2u ) == 0u ) ) {


		if ( ( nodeVar58 < 4u ) ) {

			let nodeConst121 = ( nodeVar37 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar521 = nodeConst121.y;

		} else {


			if ( ( ( nodeVar58 == 12u ) || ( nodeVar58 == 14u ) ) ) {

				let nodeConst121 = ( nodeVar37 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar522 = nodeConst121.x;

			} else {

				let nodeConst121 = ( nodeVar37 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar522 = nodeConst121.z;

			}

			nodeVar521 = nodeVar522;

		}

		nodeVar520 = nodeVar521;

	} else {


		if ( ( nodeVar58 < 4u ) ) {

			let nodeConst121 = ( nodeVar37 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar523 = nodeConst121.y;

		} else {


			if ( ( ( nodeVar58 == 12u ) || ( nodeVar58 == 14u ) ) ) {

				let nodeConst121 = ( nodeVar37 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar524 = nodeConst121.x;

			} else {

				let nodeConst121 = ( nodeVar37 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar524 = nodeConst121.z;

			}

			nodeVar523 = nodeVar524;

		}

		nodeVar520 = ( - nodeVar523 );

	}


	if ( ( ( nodeVar62 & 1u ) == 0u ) ) {


		if ( ( nodeVar62 < 8u ) ) {

			let nodeConst122 = ( nodeVar37 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar526 = nodeConst122.x;

		} else {

			let nodeConst122 = ( nodeVar37 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar526 = nodeConst122.y;

		}

		nodeVar525 = nodeVar526;

	} else {


		if ( ( nodeVar62 < 8u ) ) {

			let nodeConst122 = ( nodeVar37 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar527 = nodeConst122.x;

		} else {

			let nodeConst122 = ( nodeVar37 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar527 = nodeConst122.y;

		}

		nodeVar525 = ( - nodeVar527 );

	}


	if ( ( ( nodeVar62 & 2u ) == 0u ) ) {


		if ( ( nodeVar62 < 4u ) ) {

			let nodeConst122 = ( nodeVar37 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar529 = nodeConst122.y;

		} else {


			if ( ( ( nodeVar62 == 12u ) || ( nodeVar62 == 14u ) ) ) {

				let nodeConst122 = ( nodeVar37 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar530 = nodeConst122.x;

			} else {

				let nodeConst122 = ( nodeVar37 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar530 = nodeConst122.z;

			}

			nodeVar529 = nodeVar530;

		}

		nodeVar528 = nodeVar529;

	} else {


		if ( ( nodeVar62 < 4u ) ) {

			let nodeConst122 = ( nodeVar37 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar531 = nodeConst122.y;

		} else {


			if ( ( ( nodeVar62 == 12u ) || ( nodeVar62 == 14u ) ) ) {

				let nodeConst122 = ( nodeVar37 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar532 = nodeConst122.x;

			} else {

				let nodeConst122 = ( nodeVar37 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar532 = nodeConst122.z;

			}

			nodeVar531 = nodeVar532;

		}

		nodeVar528 = ( - nodeVar531 );

	}


	if ( ( ( nodeVar66 & 1u ) == 0u ) ) {


		if ( ( nodeVar66 < 8u ) ) {

			let nodeConst123 = ( nodeVar37 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar534 = nodeConst123.x;

		} else {

			let nodeConst123 = ( nodeVar37 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar534 = nodeConst123.y;

		}

		nodeVar533 = nodeVar534;

	} else {


		if ( ( nodeVar66 < 8u ) ) {

			let nodeConst123 = ( nodeVar37 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar535 = nodeConst123.x;

		} else {

			let nodeConst123 = ( nodeVar37 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar535 = nodeConst123.y;

		}

		nodeVar533 = ( - nodeVar535 );

	}


	if ( ( ( nodeVar66 & 2u ) == 0u ) ) {


		if ( ( nodeVar66 < 4u ) ) {

			let nodeConst123 = ( nodeVar37 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar537 = nodeConst123.y;

		} else {


			if ( ( ( nodeVar66 == 12u ) || ( nodeVar66 == 14u ) ) ) {

				let nodeConst123 = ( nodeVar37 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar538 = nodeConst123.x;

			} else {

				let nodeConst123 = ( nodeVar37 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar538 = nodeConst123.z;

			}

			nodeVar537 = nodeVar538;

		}

		nodeVar536 = nodeVar537;

	} else {


		if ( ( nodeVar66 < 4u ) ) {

			let nodeConst123 = ( nodeVar37 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar539 = nodeConst123.y;

		} else {


			if ( ( ( nodeVar66 == 12u ) || ( nodeVar66 == 14u ) ) ) {

				let nodeConst123 = ( nodeVar37 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar540 = nodeConst123.x;

			} else {

				let nodeConst123 = ( nodeVar37 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar540 = nodeConst123.z;

			}

			nodeVar539 = nodeVar540;

		}

		nodeVar536 = ( - nodeVar539 );

	}


	if ( ( ( nodeVar70 & 1u ) == 0u ) ) {


		if ( ( nodeVar70 < 8u ) ) {

			let nodeConst124 = ( nodeVar37 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar542 = nodeConst124.x;

		} else {

			let nodeConst124 = ( nodeVar37 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar542 = nodeConst124.y;

		}

		nodeVar541 = nodeVar542;

	} else {


		if ( ( nodeVar70 < 8u ) ) {

			let nodeConst124 = ( nodeVar37 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar543 = nodeConst124.x;

		} else {

			let nodeConst124 = ( nodeVar37 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar543 = nodeConst124.y;

		}

		nodeVar541 = ( - nodeVar543 );

	}


	if ( ( ( nodeVar70 & 2u ) == 0u ) ) {


		if ( ( nodeVar70 < 4u ) ) {

			let nodeConst124 = ( nodeVar37 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar545 = nodeConst124.y;

		} else {


			if ( ( ( nodeVar70 == 12u ) || ( nodeVar70 == 14u ) ) ) {

				let nodeConst124 = ( nodeVar37 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar546 = nodeConst124.x;

			} else {

				let nodeConst124 = ( nodeVar37 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar546 = nodeConst124.z;

			}

			nodeVar545 = nodeVar546;

		}

		nodeVar544 = nodeVar545;

	} else {


		if ( ( nodeVar70 < 4u ) ) {

			let nodeConst124 = ( nodeVar37 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar547 = nodeConst124.y;

		} else {


			if ( ( ( nodeVar70 == 12u ) || ( nodeVar70 == 14u ) ) ) {

				let nodeConst124 = ( nodeVar37 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar548 = nodeConst124.x;

			} else {

				let nodeConst124 = ( nodeVar37 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar548 = nodeConst124.z;

			}

			nodeVar547 = nodeVar548;

		}

		nodeVar544 = ( - nodeVar547 );

	}


	if ( ( ( nodeVar77 & 1u ) == 0u ) ) {


		if ( ( nodeVar77 < 8u ) ) {

			let nodeConst125 = ( nodeVar72 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar550 = nodeConst125.x;

		} else {

			let nodeConst125 = ( nodeVar72 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar550 = nodeConst125.y;

		}

		nodeVar549 = nodeVar550;

	} else {


		if ( ( nodeVar77 < 8u ) ) {

			let nodeConst125 = ( nodeVar72 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar551 = nodeConst125.x;

		} else {

			let nodeConst125 = ( nodeVar72 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar551 = nodeConst125.y;

		}

		nodeVar549 = ( - nodeVar551 );

	}


	if ( ( ( nodeVar77 & 2u ) == 0u ) ) {


		if ( ( nodeVar77 < 4u ) ) {

			let nodeConst125 = ( nodeVar72 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar553 = nodeConst125.y;

		} else {


			if ( ( ( nodeVar77 == 12u ) || ( nodeVar77 == 14u ) ) ) {

				let nodeConst125 = ( nodeVar72 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar554 = nodeConst125.x;

			} else {

				let nodeConst125 = ( nodeVar72 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar554 = nodeConst125.z;

			}

			nodeVar553 = nodeVar554;

		}

		nodeVar552 = nodeVar553;

	} else {


		if ( ( nodeVar77 < 4u ) ) {

			let nodeConst125 = ( nodeVar72 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar555 = nodeConst125.y;

		} else {


			if ( ( ( nodeVar77 == 12u ) || ( nodeVar77 == 14u ) ) ) {

				let nodeConst125 = ( nodeVar72 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar556 = nodeConst125.x;

			} else {

				let nodeConst125 = ( nodeVar72 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar556 = nodeConst125.z;

			}

			nodeVar555 = nodeVar556;

		}

		nodeVar552 = ( - nodeVar555 );

	}


	if ( ( ( nodeVar81 & 1u ) == 0u ) ) {


		if ( ( nodeVar81 < 8u ) ) {

			let nodeConst126 = ( nodeVar72 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar558 = nodeConst126.x;

		} else {

			let nodeConst126 = ( nodeVar72 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar558 = nodeConst126.y;

		}

		nodeVar557 = nodeVar558;

	} else {


		if ( ( nodeVar81 < 8u ) ) {

			let nodeConst126 = ( nodeVar72 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar559 = nodeConst126.x;

		} else {

			let nodeConst126 = ( nodeVar72 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar559 = nodeConst126.y;

		}

		nodeVar557 = ( - nodeVar559 );

	}


	if ( ( ( nodeVar81 & 2u ) == 0u ) ) {


		if ( ( nodeVar81 < 4u ) ) {

			let nodeConst126 = ( nodeVar72 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar561 = nodeConst126.y;

		} else {


			if ( ( ( nodeVar81 == 12u ) || ( nodeVar81 == 14u ) ) ) {

				let nodeConst126 = ( nodeVar72 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar562 = nodeConst126.x;

			} else {

				let nodeConst126 = ( nodeVar72 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar562 = nodeConst126.z;

			}

			nodeVar561 = nodeVar562;

		}

		nodeVar560 = nodeVar561;

	} else {


		if ( ( nodeVar81 < 4u ) ) {

			let nodeConst126 = ( nodeVar72 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar563 = nodeConst126.y;

		} else {


			if ( ( ( nodeVar81 == 12u ) || ( nodeVar81 == 14u ) ) ) {

				let nodeConst126 = ( nodeVar72 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar564 = nodeConst126.x;

			} else {

				let nodeConst126 = ( nodeVar72 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar564 = nodeConst126.z;

			}

			nodeVar563 = nodeVar564;

		}

		nodeVar560 = ( - nodeVar563 );

	}


	if ( ( ( nodeVar85 & 1u ) == 0u ) ) {


		if ( ( nodeVar85 < 8u ) ) {

			let nodeConst127 = ( nodeVar72 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar566 = nodeConst127.x;

		} else {

			let nodeConst127 = ( nodeVar72 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar566 = nodeConst127.y;

		}

		nodeVar565 = nodeVar566;

	} else {


		if ( ( nodeVar85 < 8u ) ) {

			let nodeConst127 = ( nodeVar72 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar567 = nodeConst127.x;

		} else {

			let nodeConst127 = ( nodeVar72 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar567 = nodeConst127.y;

		}

		nodeVar565 = ( - nodeVar567 );

	}


	if ( ( ( nodeVar85 & 2u ) == 0u ) ) {


		if ( ( nodeVar85 < 4u ) ) {

			let nodeConst127 = ( nodeVar72 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar569 = nodeConst127.y;

		} else {


			if ( ( ( nodeVar85 == 12u ) || ( nodeVar85 == 14u ) ) ) {

				let nodeConst127 = ( nodeVar72 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar570 = nodeConst127.x;

			} else {

				let nodeConst127 = ( nodeVar72 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar570 = nodeConst127.z;

			}

			nodeVar569 = nodeVar570;

		}

		nodeVar568 = nodeVar569;

	} else {


		if ( ( nodeVar85 < 4u ) ) {

			let nodeConst127 = ( nodeVar72 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar571 = nodeConst127.y;

		} else {


			if ( ( ( nodeVar85 == 12u ) || ( nodeVar85 == 14u ) ) ) {

				let nodeConst127 = ( nodeVar72 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar572 = nodeConst127.x;

			} else {

				let nodeConst127 = ( nodeVar72 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar572 = nodeConst127.z;

			}

			nodeVar571 = nodeVar572;

		}

		nodeVar568 = ( - nodeVar571 );

	}


	if ( ( ( nodeVar89 & 1u ) == 0u ) ) {


		if ( ( nodeVar89 < 8u ) ) {

			let nodeConst128 = ( nodeVar72 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar574 = nodeConst128.x;

		} else {

			let nodeConst128 = ( nodeVar72 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar574 = nodeConst128.y;

		}

		nodeVar573 = nodeVar574;

	} else {


		if ( ( nodeVar89 < 8u ) ) {

			let nodeConst128 = ( nodeVar72 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar575 = nodeConst128.x;

		} else {

			let nodeConst128 = ( nodeVar72 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar575 = nodeConst128.y;

		}

		nodeVar573 = ( - nodeVar575 );

	}


	if ( ( ( nodeVar89 & 2u ) == 0u ) ) {


		if ( ( nodeVar89 < 4u ) ) {

			let nodeConst128 = ( nodeVar72 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar577 = nodeConst128.y;

		} else {


			if ( ( ( nodeVar89 == 12u ) || ( nodeVar89 == 14u ) ) ) {

				let nodeConst128 = ( nodeVar72 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar578 = nodeConst128.x;

			} else {

				let nodeConst128 = ( nodeVar72 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar578 = nodeConst128.z;

			}

			nodeVar577 = nodeVar578;

		}

		nodeVar576 = nodeVar577;

	} else {


		if ( ( nodeVar89 < 4u ) ) {

			let nodeConst128 = ( nodeVar72 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar579 = nodeConst128.y;

		} else {


			if ( ( ( nodeVar89 == 12u ) || ( nodeVar89 == 14u ) ) ) {

				let nodeConst128 = ( nodeVar72 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar580 = nodeConst128.x;

			} else {

				let nodeConst128 = ( nodeVar72 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar580 = nodeConst128.z;

			}

			nodeVar579 = nodeVar580;

		}

		nodeVar576 = ( - nodeVar579 );

	}


	if ( ( ( nodeVar93 & 1u ) == 0u ) ) {


		if ( ( nodeVar93 < 8u ) ) {

			let nodeConst129 = ( nodeVar72 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar582 = nodeConst129.x;

		} else {

			let nodeConst129 = ( nodeVar72 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar582 = nodeConst129.y;

		}

		nodeVar581 = nodeVar582;

	} else {


		if ( ( nodeVar93 < 8u ) ) {

			let nodeConst129 = ( nodeVar72 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar583 = nodeConst129.x;

		} else {

			let nodeConst129 = ( nodeVar72 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar583 = nodeConst129.y;

		}

		nodeVar581 = ( - nodeVar583 );

	}


	if ( ( ( nodeVar93 & 2u ) == 0u ) ) {


		if ( ( nodeVar93 < 4u ) ) {

			let nodeConst129 = ( nodeVar72 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar585 = nodeConst129.y;

		} else {


			if ( ( ( nodeVar93 == 12u ) || ( nodeVar93 == 14u ) ) ) {

				let nodeConst129 = ( nodeVar72 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar586 = nodeConst129.x;

			} else {

				let nodeConst129 = ( nodeVar72 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar586 = nodeConst129.z;

			}

			nodeVar585 = nodeVar586;

		}

		nodeVar584 = nodeVar585;

	} else {


		if ( ( nodeVar93 < 4u ) ) {

			let nodeConst129 = ( nodeVar72 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar587 = nodeConst129.y;

		} else {


			if ( ( ( nodeVar93 == 12u ) || ( nodeVar93 == 14u ) ) ) {

				let nodeConst129 = ( nodeVar72 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar588 = nodeConst129.x;

			} else {

				let nodeConst129 = ( nodeVar72 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar588 = nodeConst129.z;

			}

			nodeVar587 = nodeVar588;

		}

		nodeVar584 = ( - nodeVar587 );

	}


	if ( ( ( nodeVar97 & 1u ) == 0u ) ) {


		if ( ( nodeVar97 < 8u ) ) {

			let nodeConst130 = ( nodeVar72 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar590 = nodeConst130.x;

		} else {

			let nodeConst130 = ( nodeVar72 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar590 = nodeConst130.y;

		}

		nodeVar589 = nodeVar590;

	} else {


		if ( ( nodeVar97 < 8u ) ) {

			let nodeConst130 = ( nodeVar72 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar591 = nodeConst130.x;

		} else {

			let nodeConst130 = ( nodeVar72 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar591 = nodeConst130.y;

		}

		nodeVar589 = ( - nodeVar591 );

	}


	if ( ( ( nodeVar97 & 2u ) == 0u ) ) {


		if ( ( nodeVar97 < 4u ) ) {

			let nodeConst130 = ( nodeVar72 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar593 = nodeConst130.y;

		} else {


			if ( ( ( nodeVar97 == 12u ) || ( nodeVar97 == 14u ) ) ) {

				let nodeConst130 = ( nodeVar72 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar594 = nodeConst130.x;

			} else {

				let nodeConst130 = ( nodeVar72 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar594 = nodeConst130.z;

			}

			nodeVar593 = nodeVar594;

		}

		nodeVar592 = nodeVar593;

	} else {


		if ( ( nodeVar97 < 4u ) ) {

			let nodeConst130 = ( nodeVar72 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar595 = nodeConst130.y;

		} else {


			if ( ( ( nodeVar97 == 12u ) || ( nodeVar97 == 14u ) ) ) {

				let nodeConst130 = ( nodeVar72 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar596 = nodeConst130.x;

			} else {

				let nodeConst130 = ( nodeVar72 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar596 = nodeConst130.z;

			}

			nodeVar595 = nodeVar596;

		}

		nodeVar592 = ( - nodeVar595 );

	}


	if ( ( ( nodeVar101 & 1u ) == 0u ) ) {


		if ( ( nodeVar101 < 8u ) ) {

			let nodeConst131 = ( nodeVar72 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar598 = nodeConst131.x;

		} else {

			let nodeConst131 = ( nodeVar72 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar598 = nodeConst131.y;

		}

		nodeVar597 = nodeVar598;

	} else {


		if ( ( nodeVar101 < 8u ) ) {

			let nodeConst131 = ( nodeVar72 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar599 = nodeConst131.x;

		} else {

			let nodeConst131 = ( nodeVar72 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar599 = nodeConst131.y;

		}

		nodeVar597 = ( - nodeVar599 );

	}


	if ( ( ( nodeVar101 & 2u ) == 0u ) ) {


		if ( ( nodeVar101 < 4u ) ) {

			let nodeConst131 = ( nodeVar72 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar601 = nodeConst131.y;

		} else {


			if ( ( ( nodeVar101 == 12u ) || ( nodeVar101 == 14u ) ) ) {

				let nodeConst131 = ( nodeVar72 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar602 = nodeConst131.x;

			} else {

				let nodeConst131 = ( nodeVar72 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar602 = nodeConst131.z;

			}

			nodeVar601 = nodeVar602;

		}

		nodeVar600 = nodeVar601;

	} else {


		if ( ( nodeVar101 < 4u ) ) {

			let nodeConst131 = ( nodeVar72 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar603 = nodeConst131.y;

		} else {


			if ( ( ( nodeVar101 == 12u ) || ( nodeVar101 == 14u ) ) ) {

				let nodeConst131 = ( nodeVar72 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar604 = nodeConst131.x;

			} else {

				let nodeConst131 = ( nodeVar72 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar604 = nodeConst131.z;

			}

			nodeVar603 = nodeVar604;

		}

		nodeVar600 = ( - nodeVar603 );

	}


	if ( ( ( nodeVar105 & 1u ) == 0u ) ) {


		if ( ( nodeVar105 < 8u ) ) {

			let nodeConst132 = ( nodeVar72 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar606 = nodeConst132.x;

		} else {

			let nodeConst132 = ( nodeVar72 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar606 = nodeConst132.y;

		}

		nodeVar605 = nodeVar606;

	} else {


		if ( ( nodeVar105 < 8u ) ) {

			let nodeConst132 = ( nodeVar72 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar607 = nodeConst132.x;

		} else {

			let nodeConst132 = ( nodeVar72 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar607 = nodeConst132.y;

		}

		nodeVar605 = ( - nodeVar607 );

	}


	if ( ( ( nodeVar105 & 2u ) == 0u ) ) {


		if ( ( nodeVar105 < 4u ) ) {

			let nodeConst132 = ( nodeVar72 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar609 = nodeConst132.y;

		} else {


			if ( ( ( nodeVar105 == 12u ) || ( nodeVar105 == 14u ) ) ) {

				let nodeConst132 = ( nodeVar72 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar610 = nodeConst132.x;

			} else {

				let nodeConst132 = ( nodeVar72 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar610 = nodeConst132.z;

			}

			nodeVar609 = nodeVar610;

		}

		nodeVar608 = nodeVar609;

	} else {


		if ( ( nodeVar105 < 4u ) ) {

			let nodeConst132 = ( nodeVar72 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar611 = nodeConst132.y;

		} else {


			if ( ( ( nodeVar105 == 12u ) || ( nodeVar105 == 14u ) ) ) {

				let nodeConst132 = ( nodeVar72 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar612 = nodeConst132.x;

			} else {

				let nodeConst132 = ( nodeVar72 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar612 = nodeConst132.z;

			}

			nodeVar611 = nodeVar612;

		}

		nodeVar608 = ( - nodeVar611 );

	}


	if ( ( ( nodeVar112 & 1u ) == 0u ) ) {


		if ( ( nodeVar112 < 8u ) ) {

			let nodeConst133 = ( nodeVar107 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar614 = nodeConst133.x;

		} else {

			let nodeConst133 = ( nodeVar107 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar614 = nodeConst133.y;

		}

		nodeVar613 = nodeVar614;

	} else {


		if ( ( nodeVar112 < 8u ) ) {

			let nodeConst133 = ( nodeVar107 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar615 = nodeConst133.x;

		} else {

			let nodeConst133 = ( nodeVar107 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar615 = nodeConst133.y;

		}

		nodeVar613 = ( - nodeVar615 );

	}


	if ( ( ( nodeVar112 & 2u ) == 0u ) ) {


		if ( ( nodeVar112 < 4u ) ) {

			let nodeConst133 = ( nodeVar107 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar617 = nodeConst133.y;

		} else {


			if ( ( ( nodeVar112 == 12u ) || ( nodeVar112 == 14u ) ) ) {

				let nodeConst133 = ( nodeVar107 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar618 = nodeConst133.x;

			} else {

				let nodeConst133 = ( nodeVar107 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar618 = nodeConst133.z;

			}

			nodeVar617 = nodeVar618;

		}

		nodeVar616 = nodeVar617;

	} else {


		if ( ( nodeVar112 < 4u ) ) {

			let nodeConst133 = ( nodeVar107 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar619 = nodeConst133.y;

		} else {


			if ( ( ( nodeVar112 == 12u ) || ( nodeVar112 == 14u ) ) ) {

				let nodeConst133 = ( nodeVar107 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar620 = nodeConst133.x;

			} else {

				let nodeConst133 = ( nodeVar107 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar620 = nodeConst133.z;

			}

			nodeVar619 = nodeVar620;

		}

		nodeVar616 = ( - nodeVar619 );

	}


	if ( ( ( nodeVar116 & 1u ) == 0u ) ) {


		if ( ( nodeVar116 < 8u ) ) {

			let nodeConst134 = ( nodeVar107 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar622 = nodeConst134.x;

		} else {

			let nodeConst134 = ( nodeVar107 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar622 = nodeConst134.y;

		}

		nodeVar621 = nodeVar622;

	} else {


		if ( ( nodeVar116 < 8u ) ) {

			let nodeConst134 = ( nodeVar107 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar623 = nodeConst134.x;

		} else {

			let nodeConst134 = ( nodeVar107 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar623 = nodeConst134.y;

		}

		nodeVar621 = ( - nodeVar623 );

	}


	if ( ( ( nodeVar116 & 2u ) == 0u ) ) {


		if ( ( nodeVar116 < 4u ) ) {

			let nodeConst134 = ( nodeVar107 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar625 = nodeConst134.y;

		} else {


			if ( ( ( nodeVar116 == 12u ) || ( nodeVar116 == 14u ) ) ) {

				let nodeConst134 = ( nodeVar107 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar626 = nodeConst134.x;

			} else {

				let nodeConst134 = ( nodeVar107 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar626 = nodeConst134.z;

			}

			nodeVar625 = nodeVar626;

		}

		nodeVar624 = nodeVar625;

	} else {


		if ( ( nodeVar116 < 4u ) ) {

			let nodeConst134 = ( nodeVar107 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar627 = nodeConst134.y;

		} else {


			if ( ( ( nodeVar116 == 12u ) || ( nodeVar116 == 14u ) ) ) {

				let nodeConst134 = ( nodeVar107 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar628 = nodeConst134.x;

			} else {

				let nodeConst134 = ( nodeVar107 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar628 = nodeConst134.z;

			}

			nodeVar627 = nodeVar628;

		}

		nodeVar624 = ( - nodeVar627 );

	}


	if ( ( ( nodeVar120 & 1u ) == 0u ) ) {


		if ( ( nodeVar120 < 8u ) ) {

			let nodeConst135 = ( nodeVar107 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar630 = nodeConst135.x;

		} else {

			let nodeConst135 = ( nodeVar107 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar630 = nodeConst135.y;

		}

		nodeVar629 = nodeVar630;

	} else {


		if ( ( nodeVar120 < 8u ) ) {

			let nodeConst135 = ( nodeVar107 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar631 = nodeConst135.x;

		} else {

			let nodeConst135 = ( nodeVar107 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar631 = nodeConst135.y;

		}

		nodeVar629 = ( - nodeVar631 );

	}


	if ( ( ( nodeVar120 & 2u ) == 0u ) ) {


		if ( ( nodeVar120 < 4u ) ) {

			let nodeConst135 = ( nodeVar107 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar633 = nodeConst135.y;

		} else {


			if ( ( ( nodeVar120 == 12u ) || ( nodeVar120 == 14u ) ) ) {

				let nodeConst135 = ( nodeVar107 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar634 = nodeConst135.x;

			} else {

				let nodeConst135 = ( nodeVar107 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar634 = nodeConst135.z;

			}

			nodeVar633 = nodeVar634;

		}

		nodeVar632 = nodeVar633;

	} else {


		if ( ( nodeVar120 < 4u ) ) {

			let nodeConst135 = ( nodeVar107 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar635 = nodeConst135.y;

		} else {


			if ( ( ( nodeVar120 == 12u ) || ( nodeVar120 == 14u ) ) ) {

				let nodeConst135 = ( nodeVar107 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar636 = nodeConst135.x;

			} else {

				let nodeConst135 = ( nodeVar107 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar636 = nodeConst135.z;

			}

			nodeVar635 = nodeVar636;

		}

		nodeVar632 = ( - nodeVar635 );

	}


	if ( ( ( nodeVar124 & 1u ) == 0u ) ) {


		if ( ( nodeVar124 < 8u ) ) {

			let nodeConst136 = ( nodeVar107 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar638 = nodeConst136.x;

		} else {

			let nodeConst136 = ( nodeVar107 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar638 = nodeConst136.y;

		}

		nodeVar637 = nodeVar638;

	} else {


		if ( ( nodeVar124 < 8u ) ) {

			let nodeConst136 = ( nodeVar107 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar639 = nodeConst136.x;

		} else {

			let nodeConst136 = ( nodeVar107 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar639 = nodeConst136.y;

		}

		nodeVar637 = ( - nodeVar639 );

	}


	if ( ( ( nodeVar124 & 2u ) == 0u ) ) {


		if ( ( nodeVar124 < 4u ) ) {

			let nodeConst136 = ( nodeVar107 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar641 = nodeConst136.y;

		} else {


			if ( ( ( nodeVar124 == 12u ) || ( nodeVar124 == 14u ) ) ) {

				let nodeConst136 = ( nodeVar107 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar642 = nodeConst136.x;

			} else {

				let nodeConst136 = ( nodeVar107 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar642 = nodeConst136.z;

			}

			nodeVar641 = nodeVar642;

		}

		nodeVar640 = nodeVar641;

	} else {


		if ( ( nodeVar124 < 4u ) ) {

			let nodeConst136 = ( nodeVar107 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar643 = nodeConst136.y;

		} else {


			if ( ( ( nodeVar124 == 12u ) || ( nodeVar124 == 14u ) ) ) {

				let nodeConst136 = ( nodeVar107 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar644 = nodeConst136.x;

			} else {

				let nodeConst136 = ( nodeVar107 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar644 = nodeConst136.z;

			}

			nodeVar643 = nodeVar644;

		}

		nodeVar640 = ( - nodeVar643 );

	}


	if ( ( ( nodeVar128 & 1u ) == 0u ) ) {


		if ( ( nodeVar128 < 8u ) ) {

			let nodeConst137 = ( nodeVar107 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar646 = nodeConst137.x;

		} else {

			let nodeConst137 = ( nodeVar107 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar646 = nodeConst137.y;

		}

		nodeVar645 = nodeVar646;

	} else {


		if ( ( nodeVar128 < 8u ) ) {

			let nodeConst137 = ( nodeVar107 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar647 = nodeConst137.x;

		} else {

			let nodeConst137 = ( nodeVar107 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar647 = nodeConst137.y;

		}

		nodeVar645 = ( - nodeVar647 );

	}


	if ( ( ( nodeVar128 & 2u ) == 0u ) ) {


		if ( ( nodeVar128 < 4u ) ) {

			let nodeConst137 = ( nodeVar107 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar649 = nodeConst137.y;

		} else {


			if ( ( ( nodeVar128 == 12u ) || ( nodeVar128 == 14u ) ) ) {

				let nodeConst137 = ( nodeVar107 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar650 = nodeConst137.x;

			} else {

				let nodeConst137 = ( nodeVar107 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar650 = nodeConst137.z;

			}

			nodeVar649 = nodeVar650;

		}

		nodeVar648 = nodeVar649;

	} else {


		if ( ( nodeVar128 < 4u ) ) {

			let nodeConst137 = ( nodeVar107 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar651 = nodeConst137.y;

		} else {


			if ( ( ( nodeVar128 == 12u ) || ( nodeVar128 == 14u ) ) ) {

				let nodeConst137 = ( nodeVar107 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar652 = nodeConst137.x;

			} else {

				let nodeConst137 = ( nodeVar107 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar652 = nodeConst137.z;

			}

			nodeVar651 = nodeVar652;

		}

		nodeVar648 = ( - nodeVar651 );

	}


	if ( ( ( nodeVar132 & 1u ) == 0u ) ) {


		if ( ( nodeVar132 < 8u ) ) {

			let nodeConst138 = ( nodeVar107 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar654 = nodeConst138.x;

		} else {

			let nodeConst138 = ( nodeVar107 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar654 = nodeConst138.y;

		}

		nodeVar653 = nodeVar654;

	} else {


		if ( ( nodeVar132 < 8u ) ) {

			let nodeConst138 = ( nodeVar107 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar655 = nodeConst138.x;

		} else {

			let nodeConst138 = ( nodeVar107 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar655 = nodeConst138.y;

		}

		nodeVar653 = ( - nodeVar655 );

	}


	if ( ( ( nodeVar132 & 2u ) == 0u ) ) {


		if ( ( nodeVar132 < 4u ) ) {

			let nodeConst138 = ( nodeVar107 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar657 = nodeConst138.y;

		} else {


			if ( ( ( nodeVar132 == 12u ) || ( nodeVar132 == 14u ) ) ) {

				let nodeConst138 = ( nodeVar107 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar658 = nodeConst138.x;

			} else {

				let nodeConst138 = ( nodeVar107 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar658 = nodeConst138.z;

			}

			nodeVar657 = nodeVar658;

		}

		nodeVar656 = nodeVar657;

	} else {


		if ( ( nodeVar132 < 4u ) ) {

			let nodeConst138 = ( nodeVar107 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar659 = nodeConst138.y;

		} else {


			if ( ( ( nodeVar132 == 12u ) || ( nodeVar132 == 14u ) ) ) {

				let nodeConst138 = ( nodeVar107 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar660 = nodeConst138.x;

			} else {

				let nodeConst138 = ( nodeVar107 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar660 = nodeConst138.z;

			}

			nodeVar659 = nodeVar660;

		}

		nodeVar656 = ( - nodeVar659 );

	}


	if ( ( ( nodeVar136 & 1u ) == 0u ) ) {


		if ( ( nodeVar136 < 8u ) ) {

			let nodeConst139 = ( nodeVar107 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar662 = nodeConst139.x;

		} else {

			let nodeConst139 = ( nodeVar107 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar662 = nodeConst139.y;

		}

		nodeVar661 = nodeVar662;

	} else {


		if ( ( nodeVar136 < 8u ) ) {

			let nodeConst139 = ( nodeVar107 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar663 = nodeConst139.x;

		} else {

			let nodeConst139 = ( nodeVar107 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar663 = nodeConst139.y;

		}

		nodeVar661 = ( - nodeVar663 );

	}


	if ( ( ( nodeVar136 & 2u ) == 0u ) ) {


		if ( ( nodeVar136 < 4u ) ) {

			let nodeConst139 = ( nodeVar107 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar665 = nodeConst139.y;

		} else {


			if ( ( ( nodeVar136 == 12u ) || ( nodeVar136 == 14u ) ) ) {

				let nodeConst139 = ( nodeVar107 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar666 = nodeConst139.x;

			} else {

				let nodeConst139 = ( nodeVar107 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar666 = nodeConst139.z;

			}

			nodeVar665 = nodeVar666;

		}

		nodeVar664 = nodeVar665;

	} else {


		if ( ( nodeVar136 < 4u ) ) {

			let nodeConst139 = ( nodeVar107 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar667 = nodeConst139.y;

		} else {


			if ( ( ( nodeVar136 == 12u ) || ( nodeVar136 == 14u ) ) ) {

				let nodeConst139 = ( nodeVar107 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar668 = nodeConst139.x;

			} else {

				let nodeConst139 = ( nodeVar107 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar668 = nodeConst139.z;

			}

			nodeVar667 = nodeVar668;

		}

		nodeVar664 = ( - nodeVar667 );

	}


	if ( ( ( nodeVar140 & 1u ) == 0u ) ) {


		if ( ( nodeVar140 < 8u ) ) {

			let nodeConst140 = ( nodeVar107 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar670 = nodeConst140.x;

		} else {

			let nodeConst140 = ( nodeVar107 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar670 = nodeConst140.y;

		}

		nodeVar669 = nodeVar670;

	} else {


		if ( ( nodeVar140 < 8u ) ) {

			let nodeConst140 = ( nodeVar107 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar671 = nodeConst140.x;

		} else {

			let nodeConst140 = ( nodeVar107 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar671 = nodeConst140.y;

		}

		nodeVar669 = ( - nodeVar671 );

	}


	if ( ( ( nodeVar140 & 2u ) == 0u ) ) {


		if ( ( nodeVar140 < 4u ) ) {

			let nodeConst140 = ( nodeVar107 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar673 = nodeConst140.y;

		} else {


			if ( ( ( nodeVar140 == 12u ) || ( nodeVar140 == 14u ) ) ) {

				let nodeConst140 = ( nodeVar107 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar674 = nodeConst140.x;

			} else {

				let nodeConst140 = ( nodeVar107 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar674 = nodeConst140.z;

			}

			nodeVar673 = nodeVar674;

		}

		nodeVar672 = nodeVar673;

	} else {


		if ( ( nodeVar140 < 4u ) ) {

			let nodeConst140 = ( nodeVar107 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar675 = nodeConst140.y;

		} else {


			if ( ( ( nodeVar140 == 12u ) || ( nodeVar140 == 14u ) ) ) {

				let nodeConst140 = ( nodeVar107 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar676 = nodeConst140.x;

			} else {

				let nodeConst140 = ( nodeVar107 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar676 = nodeConst140.z;

			}

			nodeVar675 = nodeVar676;

		}

		nodeVar672 = ( - nodeVar675 );

	}


	if ( ( ( nodeVar147 & 1u ) == 0u ) ) {


		if ( ( nodeVar147 < 8u ) ) {

			let nodeConst141 = ( nodeVar142 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar678 = nodeConst141.x;

		} else {

			let nodeConst141 = ( nodeVar142 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar678 = nodeConst141.y;

		}

		nodeVar677 = nodeVar678;

	} else {


		if ( ( nodeVar147 < 8u ) ) {

			let nodeConst141 = ( nodeVar142 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar679 = nodeConst141.x;

		} else {

			let nodeConst141 = ( nodeVar142 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar679 = nodeConst141.y;

		}

		nodeVar677 = ( - nodeVar679 );

	}


	if ( ( ( nodeVar147 & 2u ) == 0u ) ) {


		if ( ( nodeVar147 < 4u ) ) {

			let nodeConst141 = ( nodeVar142 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar681 = nodeConst141.y;

		} else {


			if ( ( ( nodeVar147 == 12u ) || ( nodeVar147 == 14u ) ) ) {

				let nodeConst141 = ( nodeVar142 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar682 = nodeConst141.x;

			} else {

				let nodeConst141 = ( nodeVar142 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar682 = nodeConst141.z;

			}

			nodeVar681 = nodeVar682;

		}

		nodeVar680 = nodeVar681;

	} else {


		if ( ( nodeVar147 < 4u ) ) {

			let nodeConst141 = ( nodeVar142 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar683 = nodeConst141.y;

		} else {


			if ( ( ( nodeVar147 == 12u ) || ( nodeVar147 == 14u ) ) ) {

				let nodeConst141 = ( nodeVar142 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar684 = nodeConst141.x;

			} else {

				let nodeConst141 = ( nodeVar142 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar684 = nodeConst141.z;

			}

			nodeVar683 = nodeVar684;

		}

		nodeVar680 = ( - nodeVar683 );

	}


	if ( ( ( nodeVar151 & 1u ) == 0u ) ) {


		if ( ( nodeVar151 < 8u ) ) {

			let nodeConst142 = ( nodeVar142 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar686 = nodeConst142.x;

		} else {

			let nodeConst142 = ( nodeVar142 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar686 = nodeConst142.y;

		}

		nodeVar685 = nodeVar686;

	} else {


		if ( ( nodeVar151 < 8u ) ) {

			let nodeConst142 = ( nodeVar142 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar687 = nodeConst142.x;

		} else {

			let nodeConst142 = ( nodeVar142 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar687 = nodeConst142.y;

		}

		nodeVar685 = ( - nodeVar687 );

	}


	if ( ( ( nodeVar151 & 2u ) == 0u ) ) {


		if ( ( nodeVar151 < 4u ) ) {

			let nodeConst142 = ( nodeVar142 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar689 = nodeConst142.y;

		} else {


			if ( ( ( nodeVar151 == 12u ) || ( nodeVar151 == 14u ) ) ) {

				let nodeConst142 = ( nodeVar142 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar690 = nodeConst142.x;

			} else {

				let nodeConst142 = ( nodeVar142 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar690 = nodeConst142.z;

			}

			nodeVar689 = nodeVar690;

		}

		nodeVar688 = nodeVar689;

	} else {


		if ( ( nodeVar151 < 4u ) ) {

			let nodeConst142 = ( nodeVar142 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar691 = nodeConst142.y;

		} else {


			if ( ( ( nodeVar151 == 12u ) || ( nodeVar151 == 14u ) ) ) {

				let nodeConst142 = ( nodeVar142 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar692 = nodeConst142.x;

			} else {

				let nodeConst142 = ( nodeVar142 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar692 = nodeConst142.z;

			}

			nodeVar691 = nodeVar692;

		}

		nodeVar688 = ( - nodeVar691 );

	}


	if ( ( ( nodeVar155 & 1u ) == 0u ) ) {


		if ( ( nodeVar155 < 8u ) ) {

			let nodeConst143 = ( nodeVar142 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar694 = nodeConst143.x;

		} else {

			let nodeConst143 = ( nodeVar142 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar694 = nodeConst143.y;

		}

		nodeVar693 = nodeVar694;

	} else {


		if ( ( nodeVar155 < 8u ) ) {

			let nodeConst143 = ( nodeVar142 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar695 = nodeConst143.x;

		} else {

			let nodeConst143 = ( nodeVar142 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar695 = nodeConst143.y;

		}

		nodeVar693 = ( - nodeVar695 );

	}


	if ( ( ( nodeVar155 & 2u ) == 0u ) ) {


		if ( ( nodeVar155 < 4u ) ) {

			let nodeConst143 = ( nodeVar142 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar697 = nodeConst143.y;

		} else {


			if ( ( ( nodeVar155 == 12u ) || ( nodeVar155 == 14u ) ) ) {

				let nodeConst143 = ( nodeVar142 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar698 = nodeConst143.x;

			} else {

				let nodeConst143 = ( nodeVar142 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar698 = nodeConst143.z;

			}

			nodeVar697 = nodeVar698;

		}

		nodeVar696 = nodeVar697;

	} else {


		if ( ( nodeVar155 < 4u ) ) {

			let nodeConst143 = ( nodeVar142 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar699 = nodeConst143.y;

		} else {


			if ( ( ( nodeVar155 == 12u ) || ( nodeVar155 == 14u ) ) ) {

				let nodeConst143 = ( nodeVar142 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar700 = nodeConst143.x;

			} else {

				let nodeConst143 = ( nodeVar142 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar700 = nodeConst143.z;

			}

			nodeVar699 = nodeVar700;

		}

		nodeVar696 = ( - nodeVar699 );

	}


	if ( ( ( nodeVar159 & 1u ) == 0u ) ) {


		if ( ( nodeVar159 < 8u ) ) {

			let nodeConst144 = ( nodeVar142 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar702 = nodeConst144.x;

		} else {

			let nodeConst144 = ( nodeVar142 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar702 = nodeConst144.y;

		}

		nodeVar701 = nodeVar702;

	} else {


		if ( ( nodeVar159 < 8u ) ) {

			let nodeConst144 = ( nodeVar142 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar703 = nodeConst144.x;

		} else {

			let nodeConst144 = ( nodeVar142 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar703 = nodeConst144.y;

		}

		nodeVar701 = ( - nodeVar703 );

	}


	if ( ( ( nodeVar159 & 2u ) == 0u ) ) {


		if ( ( nodeVar159 < 4u ) ) {

			let nodeConst144 = ( nodeVar142 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar705 = nodeConst144.y;

		} else {


			if ( ( ( nodeVar159 == 12u ) || ( nodeVar159 == 14u ) ) ) {

				let nodeConst144 = ( nodeVar142 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar706 = nodeConst144.x;

			} else {

				let nodeConst144 = ( nodeVar142 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar706 = nodeConst144.z;

			}

			nodeVar705 = nodeVar706;

		}

		nodeVar704 = nodeVar705;

	} else {


		if ( ( nodeVar159 < 4u ) ) {

			let nodeConst144 = ( nodeVar142 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar707 = nodeConst144.y;

		} else {


			if ( ( ( nodeVar159 == 12u ) || ( nodeVar159 == 14u ) ) ) {

				let nodeConst144 = ( nodeVar142 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar708 = nodeConst144.x;

			} else {

				let nodeConst144 = ( nodeVar142 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar708 = nodeConst144.z;

			}

			nodeVar707 = nodeVar708;

		}

		nodeVar704 = ( - nodeVar707 );

	}


	if ( ( ( nodeVar163 & 1u ) == 0u ) ) {


		if ( ( nodeVar163 < 8u ) ) {

			let nodeConst145 = ( nodeVar142 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar710 = nodeConst145.x;

		} else {

			let nodeConst145 = ( nodeVar142 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar710 = nodeConst145.y;

		}

		nodeVar709 = nodeVar710;

	} else {


		if ( ( nodeVar163 < 8u ) ) {

			let nodeConst145 = ( nodeVar142 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar711 = nodeConst145.x;

		} else {

			let nodeConst145 = ( nodeVar142 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar711 = nodeConst145.y;

		}

		nodeVar709 = ( - nodeVar711 );

	}


	if ( ( ( nodeVar163 & 2u ) == 0u ) ) {


		if ( ( nodeVar163 < 4u ) ) {

			let nodeConst145 = ( nodeVar142 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar713 = nodeConst145.y;

		} else {


			if ( ( ( nodeVar163 == 12u ) || ( nodeVar163 == 14u ) ) ) {

				let nodeConst145 = ( nodeVar142 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar714 = nodeConst145.x;

			} else {

				let nodeConst145 = ( nodeVar142 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar714 = nodeConst145.z;

			}

			nodeVar713 = nodeVar714;

		}

		nodeVar712 = nodeVar713;

	} else {


		if ( ( nodeVar163 < 4u ) ) {

			let nodeConst145 = ( nodeVar142 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar715 = nodeConst145.y;

		} else {


			if ( ( ( nodeVar163 == 12u ) || ( nodeVar163 == 14u ) ) ) {

				let nodeConst145 = ( nodeVar142 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar716 = nodeConst145.x;

			} else {

				let nodeConst145 = ( nodeVar142 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar716 = nodeConst145.z;

			}

			nodeVar715 = nodeVar716;

		}

		nodeVar712 = ( - nodeVar715 );

	}


	if ( ( ( nodeVar167 & 1u ) == 0u ) ) {


		if ( ( nodeVar167 < 8u ) ) {

			let nodeConst146 = ( nodeVar142 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar718 = nodeConst146.x;

		} else {

			let nodeConst146 = ( nodeVar142 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar718 = nodeConst146.y;

		}

		nodeVar717 = nodeVar718;

	} else {


		if ( ( nodeVar167 < 8u ) ) {

			let nodeConst146 = ( nodeVar142 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar719 = nodeConst146.x;

		} else {

			let nodeConst146 = ( nodeVar142 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar719 = nodeConst146.y;

		}

		nodeVar717 = ( - nodeVar719 );

	}


	if ( ( ( nodeVar167 & 2u ) == 0u ) ) {


		if ( ( nodeVar167 < 4u ) ) {

			let nodeConst146 = ( nodeVar142 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar721 = nodeConst146.y;

		} else {


			if ( ( ( nodeVar167 == 12u ) || ( nodeVar167 == 14u ) ) ) {

				let nodeConst146 = ( nodeVar142 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar722 = nodeConst146.x;

			} else {

				let nodeConst146 = ( nodeVar142 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar722 = nodeConst146.z;

			}

			nodeVar721 = nodeVar722;

		}

		nodeVar720 = nodeVar721;

	} else {


		if ( ( nodeVar167 < 4u ) ) {

			let nodeConst146 = ( nodeVar142 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar723 = nodeConst146.y;

		} else {


			if ( ( ( nodeVar167 == 12u ) || ( nodeVar167 == 14u ) ) ) {

				let nodeConst146 = ( nodeVar142 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar724 = nodeConst146.x;

			} else {

				let nodeConst146 = ( nodeVar142 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar724 = nodeConst146.z;

			}

			nodeVar723 = nodeVar724;

		}

		nodeVar720 = ( - nodeVar723 );

	}


	if ( ( ( nodeVar171 & 1u ) == 0u ) ) {


		if ( ( nodeVar171 < 8u ) ) {

			let nodeConst147 = ( nodeVar142 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar726 = nodeConst147.x;

		} else {

			let nodeConst147 = ( nodeVar142 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar726 = nodeConst147.y;

		}

		nodeVar725 = nodeVar726;

	} else {


		if ( ( nodeVar171 < 8u ) ) {

			let nodeConst147 = ( nodeVar142 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar727 = nodeConst147.x;

		} else {

			let nodeConst147 = ( nodeVar142 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar727 = nodeConst147.y;

		}

		nodeVar725 = ( - nodeVar727 );

	}


	if ( ( ( nodeVar171 & 2u ) == 0u ) ) {


		if ( ( nodeVar171 < 4u ) ) {

			let nodeConst147 = ( nodeVar142 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar729 = nodeConst147.y;

		} else {


			if ( ( ( nodeVar171 == 12u ) || ( nodeVar171 == 14u ) ) ) {

				let nodeConst147 = ( nodeVar142 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar730 = nodeConst147.x;

			} else {

				let nodeConst147 = ( nodeVar142 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar730 = nodeConst147.z;

			}

			nodeVar729 = nodeVar730;

		}

		nodeVar728 = nodeVar729;

	} else {


		if ( ( nodeVar171 < 4u ) ) {

			let nodeConst147 = ( nodeVar142 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar731 = nodeConst147.y;

		} else {


			if ( ( ( nodeVar171 == 12u ) || ( nodeVar171 == 14u ) ) ) {

				let nodeConst147 = ( nodeVar142 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar732 = nodeConst147.x;

			} else {

				let nodeConst147 = ( nodeVar142 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar732 = nodeConst147.z;

			}

			nodeVar731 = nodeVar732;

		}

		nodeVar728 = ( - nodeVar731 );

	}


	if ( ( ( nodeVar175 & 1u ) == 0u ) ) {


		if ( ( nodeVar175 < 8u ) ) {

			let nodeConst148 = ( nodeVar142 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar734 = nodeConst148.x;

		} else {

			let nodeConst148 = ( nodeVar142 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar734 = nodeConst148.y;

		}

		nodeVar733 = nodeVar734;

	} else {


		if ( ( nodeVar175 < 8u ) ) {

			let nodeConst148 = ( nodeVar142 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar735 = nodeConst148.x;

		} else {

			let nodeConst148 = ( nodeVar142 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar735 = nodeConst148.y;

		}

		nodeVar733 = ( - nodeVar735 );

	}


	if ( ( ( nodeVar175 & 2u ) == 0u ) ) {


		if ( ( nodeVar175 < 4u ) ) {

			let nodeConst148 = ( nodeVar142 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar737 = nodeConst148.y;

		} else {


			if ( ( ( nodeVar175 == 12u ) || ( nodeVar175 == 14u ) ) ) {

				let nodeConst148 = ( nodeVar142 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar738 = nodeConst148.x;

			} else {

				let nodeConst148 = ( nodeVar142 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar738 = nodeConst148.z;

			}

			nodeVar737 = nodeVar738;

		}

		nodeVar736 = nodeVar737;

	} else {


		if ( ( nodeVar175 < 4u ) ) {

			let nodeConst148 = ( nodeVar142 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar739 = nodeConst148.y;

		} else {


			if ( ( ( nodeVar175 == 12u ) || ( nodeVar175 == 14u ) ) ) {

				let nodeConst148 = ( nodeVar142 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar740 = nodeConst148.x;

			} else {

				let nodeConst148 = ( nodeVar142 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar740 = nodeConst148.z;

			}

			nodeVar739 = nodeVar740;

		}

		nodeVar736 = ( - nodeVar739 );

	}


	if ( ( ( nodeVar182 & 1u ) == 0u ) ) {


		if ( ( nodeVar182 < 8u ) ) {

			let nodeConst149 = ( nodeVar177 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar742 = nodeConst149.x;

		} else {

			let nodeConst149 = ( nodeVar177 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar742 = nodeConst149.y;

		}

		nodeVar741 = nodeVar742;

	} else {


		if ( ( nodeVar182 < 8u ) ) {

			let nodeConst149 = ( nodeVar177 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar743 = nodeConst149.x;

		} else {

			let nodeConst149 = ( nodeVar177 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar743 = nodeConst149.y;

		}

		nodeVar741 = ( - nodeVar743 );

	}


	if ( ( ( nodeVar182 & 2u ) == 0u ) ) {


		if ( ( nodeVar182 < 4u ) ) {

			let nodeConst149 = ( nodeVar177 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar745 = nodeConst149.y;

		} else {


			if ( ( ( nodeVar182 == 12u ) || ( nodeVar182 == 14u ) ) ) {

				let nodeConst149 = ( nodeVar177 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar746 = nodeConst149.x;

			} else {

				let nodeConst149 = ( nodeVar177 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar746 = nodeConst149.z;

			}

			nodeVar745 = nodeVar746;

		}

		nodeVar744 = nodeVar745;

	} else {


		if ( ( nodeVar182 < 4u ) ) {

			let nodeConst149 = ( nodeVar177 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar747 = nodeConst149.y;

		} else {


			if ( ( ( nodeVar182 == 12u ) || ( nodeVar182 == 14u ) ) ) {

				let nodeConst149 = ( nodeVar177 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar748 = nodeConst149.x;

			} else {

				let nodeConst149 = ( nodeVar177 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar748 = nodeConst149.z;

			}

			nodeVar747 = nodeVar748;

		}

		nodeVar744 = ( - nodeVar747 );

	}


	if ( ( ( nodeVar186 & 1u ) == 0u ) ) {


		if ( ( nodeVar186 < 8u ) ) {

			let nodeConst150 = ( nodeVar177 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar750 = nodeConst150.x;

		} else {

			let nodeConst150 = ( nodeVar177 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar750 = nodeConst150.y;

		}

		nodeVar749 = nodeVar750;

	} else {


		if ( ( nodeVar186 < 8u ) ) {

			let nodeConst150 = ( nodeVar177 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar751 = nodeConst150.x;

		} else {

			let nodeConst150 = ( nodeVar177 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar751 = nodeConst150.y;

		}

		nodeVar749 = ( - nodeVar751 );

	}


	if ( ( ( nodeVar186 & 2u ) == 0u ) ) {


		if ( ( nodeVar186 < 4u ) ) {

			let nodeConst150 = ( nodeVar177 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar753 = nodeConst150.y;

		} else {


			if ( ( ( nodeVar186 == 12u ) || ( nodeVar186 == 14u ) ) ) {

				let nodeConst150 = ( nodeVar177 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar754 = nodeConst150.x;

			} else {

				let nodeConst150 = ( nodeVar177 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar754 = nodeConst150.z;

			}

			nodeVar753 = nodeVar754;

		}

		nodeVar752 = nodeVar753;

	} else {


		if ( ( nodeVar186 < 4u ) ) {

			let nodeConst150 = ( nodeVar177 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar755 = nodeConst150.y;

		} else {


			if ( ( ( nodeVar186 == 12u ) || ( nodeVar186 == 14u ) ) ) {

				let nodeConst150 = ( nodeVar177 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar756 = nodeConst150.x;

			} else {

				let nodeConst150 = ( nodeVar177 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar756 = nodeConst150.z;

			}

			nodeVar755 = nodeVar756;

		}

		nodeVar752 = ( - nodeVar755 );

	}


	if ( ( ( nodeVar190 & 1u ) == 0u ) ) {


		if ( ( nodeVar190 < 8u ) ) {

			let nodeConst151 = ( nodeVar177 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar758 = nodeConst151.x;

		} else {

			let nodeConst151 = ( nodeVar177 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar758 = nodeConst151.y;

		}

		nodeVar757 = nodeVar758;

	} else {


		if ( ( nodeVar190 < 8u ) ) {

			let nodeConst151 = ( nodeVar177 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar759 = nodeConst151.x;

		} else {

			let nodeConst151 = ( nodeVar177 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar759 = nodeConst151.y;

		}

		nodeVar757 = ( - nodeVar759 );

	}


	if ( ( ( nodeVar190 & 2u ) == 0u ) ) {


		if ( ( nodeVar190 < 4u ) ) {

			let nodeConst151 = ( nodeVar177 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar761 = nodeConst151.y;

		} else {


			if ( ( ( nodeVar190 == 12u ) || ( nodeVar190 == 14u ) ) ) {

				let nodeConst151 = ( nodeVar177 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar762 = nodeConst151.x;

			} else {

				let nodeConst151 = ( nodeVar177 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar762 = nodeConst151.z;

			}

			nodeVar761 = nodeVar762;

		}

		nodeVar760 = nodeVar761;

	} else {


		if ( ( nodeVar190 < 4u ) ) {

			let nodeConst151 = ( nodeVar177 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar763 = nodeConst151.y;

		} else {


			if ( ( ( nodeVar190 == 12u ) || ( nodeVar190 == 14u ) ) ) {

				let nodeConst151 = ( nodeVar177 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar764 = nodeConst151.x;

			} else {

				let nodeConst151 = ( nodeVar177 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar764 = nodeConst151.z;

			}

			nodeVar763 = nodeVar764;

		}

		nodeVar760 = ( - nodeVar763 );

	}


	if ( ( ( nodeVar194 & 1u ) == 0u ) ) {


		if ( ( nodeVar194 < 8u ) ) {

			let nodeConst152 = ( nodeVar177 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar766 = nodeConst152.x;

		} else {

			let nodeConst152 = ( nodeVar177 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar766 = nodeConst152.y;

		}

		nodeVar765 = nodeVar766;

	} else {


		if ( ( nodeVar194 < 8u ) ) {

			let nodeConst152 = ( nodeVar177 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar767 = nodeConst152.x;

		} else {

			let nodeConst152 = ( nodeVar177 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar767 = nodeConst152.y;

		}

		nodeVar765 = ( - nodeVar767 );

	}


	if ( ( ( nodeVar194 & 2u ) == 0u ) ) {


		if ( ( nodeVar194 < 4u ) ) {

			let nodeConst152 = ( nodeVar177 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar769 = nodeConst152.y;

		} else {


			if ( ( ( nodeVar194 == 12u ) || ( nodeVar194 == 14u ) ) ) {

				let nodeConst152 = ( nodeVar177 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar770 = nodeConst152.x;

			} else {

				let nodeConst152 = ( nodeVar177 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar770 = nodeConst152.z;

			}

			nodeVar769 = nodeVar770;

		}

		nodeVar768 = nodeVar769;

	} else {


		if ( ( nodeVar194 < 4u ) ) {

			let nodeConst152 = ( nodeVar177 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar771 = nodeConst152.y;

		} else {


			if ( ( ( nodeVar194 == 12u ) || ( nodeVar194 == 14u ) ) ) {

				let nodeConst152 = ( nodeVar177 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar772 = nodeConst152.x;

			} else {

				let nodeConst152 = ( nodeVar177 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar772 = nodeConst152.z;

			}

			nodeVar771 = nodeVar772;

		}

		nodeVar768 = ( - nodeVar771 );

	}


	if ( ( ( nodeVar198 & 1u ) == 0u ) ) {


		if ( ( nodeVar198 < 8u ) ) {

			let nodeConst153 = ( nodeVar177 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar774 = nodeConst153.x;

		} else {

			let nodeConst153 = ( nodeVar177 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar774 = nodeConst153.y;

		}

		nodeVar773 = nodeVar774;

	} else {


		if ( ( nodeVar198 < 8u ) ) {

			let nodeConst153 = ( nodeVar177 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar775 = nodeConst153.x;

		} else {

			let nodeConst153 = ( nodeVar177 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar775 = nodeConst153.y;

		}

		nodeVar773 = ( - nodeVar775 );

	}


	if ( ( ( nodeVar198 & 2u ) == 0u ) ) {


		if ( ( nodeVar198 < 4u ) ) {

			let nodeConst153 = ( nodeVar177 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar777 = nodeConst153.y;

		} else {


			if ( ( ( nodeVar198 == 12u ) || ( nodeVar198 == 14u ) ) ) {

				let nodeConst153 = ( nodeVar177 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar778 = nodeConst153.x;

			} else {

				let nodeConst153 = ( nodeVar177 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar778 = nodeConst153.z;

			}

			nodeVar777 = nodeVar778;

		}

		nodeVar776 = nodeVar777;

	} else {


		if ( ( nodeVar198 < 4u ) ) {

			let nodeConst153 = ( nodeVar177 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar779 = nodeConst153.y;

		} else {


			if ( ( ( nodeVar198 == 12u ) || ( nodeVar198 == 14u ) ) ) {

				let nodeConst153 = ( nodeVar177 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar780 = nodeConst153.x;

			} else {

				let nodeConst153 = ( nodeVar177 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar780 = nodeConst153.z;

			}

			nodeVar779 = nodeVar780;

		}

		nodeVar776 = ( - nodeVar779 );

	}


	if ( ( ( nodeVar202 & 1u ) == 0u ) ) {


		if ( ( nodeVar202 < 8u ) ) {

			let nodeConst154 = ( nodeVar177 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar782 = nodeConst154.x;

		} else {

			let nodeConst154 = ( nodeVar177 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar782 = nodeConst154.y;

		}

		nodeVar781 = nodeVar782;

	} else {


		if ( ( nodeVar202 < 8u ) ) {

			let nodeConst154 = ( nodeVar177 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar783 = nodeConst154.x;

		} else {

			let nodeConst154 = ( nodeVar177 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar783 = nodeConst154.y;

		}

		nodeVar781 = ( - nodeVar783 );

	}


	if ( ( ( nodeVar202 & 2u ) == 0u ) ) {


		if ( ( nodeVar202 < 4u ) ) {

			let nodeConst154 = ( nodeVar177 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar785 = nodeConst154.y;

		} else {


			if ( ( ( nodeVar202 == 12u ) || ( nodeVar202 == 14u ) ) ) {

				let nodeConst154 = ( nodeVar177 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar786 = nodeConst154.x;

			} else {

				let nodeConst154 = ( nodeVar177 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar786 = nodeConst154.z;

			}

			nodeVar785 = nodeVar786;

		}

		nodeVar784 = nodeVar785;

	} else {


		if ( ( nodeVar202 < 4u ) ) {

			let nodeConst154 = ( nodeVar177 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar787 = nodeConst154.y;

		} else {


			if ( ( ( nodeVar202 == 12u ) || ( nodeVar202 == 14u ) ) ) {

				let nodeConst154 = ( nodeVar177 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar788 = nodeConst154.x;

			} else {

				let nodeConst154 = ( nodeVar177 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar788 = nodeConst154.z;

			}

			nodeVar787 = nodeVar788;

		}

		nodeVar784 = ( - nodeVar787 );

	}


	if ( ( ( nodeVar206 & 1u ) == 0u ) ) {


		if ( ( nodeVar206 < 8u ) ) {

			let nodeConst155 = ( nodeVar177 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar790 = nodeConst155.x;

		} else {

			let nodeConst155 = ( nodeVar177 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar790 = nodeConst155.y;

		}

		nodeVar789 = nodeVar790;

	} else {


		if ( ( nodeVar206 < 8u ) ) {

			let nodeConst155 = ( nodeVar177 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar791 = nodeConst155.x;

		} else {

			let nodeConst155 = ( nodeVar177 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar791 = nodeConst155.y;

		}

		nodeVar789 = ( - nodeVar791 );

	}


	if ( ( ( nodeVar206 & 2u ) == 0u ) ) {


		if ( ( nodeVar206 < 4u ) ) {

			let nodeConst155 = ( nodeVar177 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar793 = nodeConst155.y;

		} else {


			if ( ( ( nodeVar206 == 12u ) || ( nodeVar206 == 14u ) ) ) {

				let nodeConst155 = ( nodeVar177 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar794 = nodeConst155.x;

			} else {

				let nodeConst155 = ( nodeVar177 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar794 = nodeConst155.z;

			}

			nodeVar793 = nodeVar794;

		}

		nodeVar792 = nodeVar793;

	} else {


		if ( ( nodeVar206 < 4u ) ) {

			let nodeConst155 = ( nodeVar177 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar795 = nodeConst155.y;

		} else {


			if ( ( ( nodeVar206 == 12u ) || ( nodeVar206 == 14u ) ) ) {

				let nodeConst155 = ( nodeVar177 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar796 = nodeConst155.x;

			} else {

				let nodeConst155 = ( nodeVar177 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar796 = nodeConst155.z;

			}

			nodeVar795 = nodeVar796;

		}

		nodeVar792 = ( - nodeVar795 );

	}


	if ( ( ( nodeVar210 & 1u ) == 0u ) ) {


		if ( ( nodeVar210 < 8u ) ) {

			let nodeConst156 = ( nodeVar177 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar798 = nodeConst156.x;

		} else {

			let nodeConst156 = ( nodeVar177 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar798 = nodeConst156.y;

		}

		nodeVar797 = nodeVar798;

	} else {


		if ( ( nodeVar210 < 8u ) ) {

			let nodeConst156 = ( nodeVar177 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar799 = nodeConst156.x;

		} else {

			let nodeConst156 = ( nodeVar177 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar799 = nodeConst156.y;

		}

		nodeVar797 = ( - nodeVar799 );

	}


	if ( ( ( nodeVar210 & 2u ) == 0u ) ) {


		if ( ( nodeVar210 < 4u ) ) {

			let nodeConst156 = ( nodeVar177 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar801 = nodeConst156.y;

		} else {


			if ( ( ( nodeVar210 == 12u ) || ( nodeVar210 == 14u ) ) ) {

				let nodeConst156 = ( nodeVar177 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar802 = nodeConst156.x;

			} else {

				let nodeConst156 = ( nodeVar177 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar802 = nodeConst156.z;

			}

			nodeVar801 = nodeVar802;

		}

		nodeVar800 = nodeVar801;

	} else {


		if ( ( nodeVar210 < 4u ) ) {

			let nodeConst156 = ( nodeVar177 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar803 = nodeConst156.y;

		} else {


			if ( ( ( nodeVar210 == 12u ) || ( nodeVar210 == 14u ) ) ) {

				let nodeConst156 = ( nodeVar177 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar804 = nodeConst156.x;

			} else {

				let nodeConst156 = ( nodeVar177 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar804 = nodeConst156.z;

			}

			nodeVar803 = nodeVar804;

		}

		nodeVar800 = ( - nodeVar803 );

	}


	if ( ( ( nodeVar217 & 1u ) == 0u ) ) {


		if ( ( nodeVar217 < 8u ) ) {

			let nodeConst157 = ( nodeVar212 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar806 = nodeConst157.x;

		} else {

			let nodeConst157 = ( nodeVar212 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar806 = nodeConst157.y;

		}

		nodeVar805 = nodeVar806;

	} else {


		if ( ( nodeVar217 < 8u ) ) {

			let nodeConst157 = ( nodeVar212 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar807 = nodeConst157.x;

		} else {

			let nodeConst157 = ( nodeVar212 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar807 = nodeConst157.y;

		}

		nodeVar805 = ( - nodeVar807 );

	}


	if ( ( ( nodeVar217 & 2u ) == 0u ) ) {


		if ( ( nodeVar217 < 4u ) ) {

			let nodeConst157 = ( nodeVar212 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar809 = nodeConst157.y;

		} else {


			if ( ( ( nodeVar217 == 12u ) || ( nodeVar217 == 14u ) ) ) {

				let nodeConst157 = ( nodeVar212 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar810 = nodeConst157.x;

			} else {

				let nodeConst157 = ( nodeVar212 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar810 = nodeConst157.z;

			}

			nodeVar809 = nodeVar810;

		}

		nodeVar808 = nodeVar809;

	} else {


		if ( ( nodeVar217 < 4u ) ) {

			let nodeConst157 = ( nodeVar212 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar811 = nodeConst157.y;

		} else {


			if ( ( ( nodeVar217 == 12u ) || ( nodeVar217 == 14u ) ) ) {

				let nodeConst157 = ( nodeVar212 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar812 = nodeConst157.x;

			} else {

				let nodeConst157 = ( nodeVar212 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar812 = nodeConst157.z;

			}

			nodeVar811 = nodeVar812;

		}

		nodeVar808 = ( - nodeVar811 );

	}


	if ( ( ( nodeVar221 & 1u ) == 0u ) ) {


		if ( ( nodeVar221 < 8u ) ) {

			let nodeConst158 = ( nodeVar212 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar814 = nodeConst158.x;

		} else {

			let nodeConst158 = ( nodeVar212 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar814 = nodeConst158.y;

		}

		nodeVar813 = nodeVar814;

	} else {


		if ( ( nodeVar221 < 8u ) ) {

			let nodeConst158 = ( nodeVar212 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar815 = nodeConst158.x;

		} else {

			let nodeConst158 = ( nodeVar212 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar815 = nodeConst158.y;

		}

		nodeVar813 = ( - nodeVar815 );

	}


	if ( ( ( nodeVar221 & 2u ) == 0u ) ) {


		if ( ( nodeVar221 < 4u ) ) {

			let nodeConst158 = ( nodeVar212 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar817 = nodeConst158.y;

		} else {


			if ( ( ( nodeVar221 == 12u ) || ( nodeVar221 == 14u ) ) ) {

				let nodeConst158 = ( nodeVar212 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar818 = nodeConst158.x;

			} else {

				let nodeConst158 = ( nodeVar212 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar818 = nodeConst158.z;

			}

			nodeVar817 = nodeVar818;

		}

		nodeVar816 = nodeVar817;

	} else {


		if ( ( nodeVar221 < 4u ) ) {

			let nodeConst158 = ( nodeVar212 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar819 = nodeConst158.y;

		} else {


			if ( ( ( nodeVar221 == 12u ) || ( nodeVar221 == 14u ) ) ) {

				let nodeConst158 = ( nodeVar212 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar820 = nodeConst158.x;

			} else {

				let nodeConst158 = ( nodeVar212 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar820 = nodeConst158.z;

			}

			nodeVar819 = nodeVar820;

		}

		nodeVar816 = ( - nodeVar819 );

	}


	if ( ( ( nodeVar225 & 1u ) == 0u ) ) {


		if ( ( nodeVar225 < 8u ) ) {

			let nodeConst159 = ( nodeVar212 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar822 = nodeConst159.x;

		} else {

			let nodeConst159 = ( nodeVar212 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar822 = nodeConst159.y;

		}

		nodeVar821 = nodeVar822;

	} else {


		if ( ( nodeVar225 < 8u ) ) {

			let nodeConst159 = ( nodeVar212 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar823 = nodeConst159.x;

		} else {

			let nodeConst159 = ( nodeVar212 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar823 = nodeConst159.y;

		}

		nodeVar821 = ( - nodeVar823 );

	}


	if ( ( ( nodeVar225 & 2u ) == 0u ) ) {


		if ( ( nodeVar225 < 4u ) ) {

			let nodeConst159 = ( nodeVar212 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar825 = nodeConst159.y;

		} else {


			if ( ( ( nodeVar225 == 12u ) || ( nodeVar225 == 14u ) ) ) {

				let nodeConst159 = ( nodeVar212 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar826 = nodeConst159.x;

			} else {

				let nodeConst159 = ( nodeVar212 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar826 = nodeConst159.z;

			}

			nodeVar825 = nodeVar826;

		}

		nodeVar824 = nodeVar825;

	} else {


		if ( ( nodeVar225 < 4u ) ) {

			let nodeConst159 = ( nodeVar212 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar827 = nodeConst159.y;

		} else {


			if ( ( ( nodeVar225 == 12u ) || ( nodeVar225 == 14u ) ) ) {

				let nodeConst159 = ( nodeVar212 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar828 = nodeConst159.x;

			} else {

				let nodeConst159 = ( nodeVar212 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar828 = nodeConst159.z;

			}

			nodeVar827 = nodeVar828;

		}

		nodeVar824 = ( - nodeVar827 );

	}


	if ( ( ( nodeVar229 & 1u ) == 0u ) ) {


		if ( ( nodeVar229 < 8u ) ) {

			let nodeConst160 = ( nodeVar212 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar830 = nodeConst160.x;

		} else {

			let nodeConst160 = ( nodeVar212 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar830 = nodeConst160.y;

		}

		nodeVar829 = nodeVar830;

	} else {


		if ( ( nodeVar229 < 8u ) ) {

			let nodeConst160 = ( nodeVar212 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar831 = nodeConst160.x;

		} else {

			let nodeConst160 = ( nodeVar212 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar831 = nodeConst160.y;

		}

		nodeVar829 = ( - nodeVar831 );

	}


	if ( ( ( nodeVar229 & 2u ) == 0u ) ) {


		if ( ( nodeVar229 < 4u ) ) {

			let nodeConst160 = ( nodeVar212 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar833 = nodeConst160.y;

		} else {


			if ( ( ( nodeVar229 == 12u ) || ( nodeVar229 == 14u ) ) ) {

				let nodeConst160 = ( nodeVar212 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar834 = nodeConst160.x;

			} else {

				let nodeConst160 = ( nodeVar212 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar834 = nodeConst160.z;

			}

			nodeVar833 = nodeVar834;

		}

		nodeVar832 = nodeVar833;

	} else {


		if ( ( nodeVar229 < 4u ) ) {

			let nodeConst160 = ( nodeVar212 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar835 = nodeConst160.y;

		} else {


			if ( ( ( nodeVar229 == 12u ) || ( nodeVar229 == 14u ) ) ) {

				let nodeConst160 = ( nodeVar212 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar836 = nodeConst160.x;

			} else {

				let nodeConst160 = ( nodeVar212 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar836 = nodeConst160.z;

			}

			nodeVar835 = nodeVar836;

		}

		nodeVar832 = ( - nodeVar835 );

	}


	if ( ( ( nodeVar233 & 1u ) == 0u ) ) {


		if ( ( nodeVar233 < 8u ) ) {

			let nodeConst161 = ( nodeVar212 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar838 = nodeConst161.x;

		} else {

			let nodeConst161 = ( nodeVar212 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar838 = nodeConst161.y;

		}

		nodeVar837 = nodeVar838;

	} else {


		if ( ( nodeVar233 < 8u ) ) {

			let nodeConst161 = ( nodeVar212 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar839 = nodeConst161.x;

		} else {

			let nodeConst161 = ( nodeVar212 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar839 = nodeConst161.y;

		}

		nodeVar837 = ( - nodeVar839 );

	}


	if ( ( ( nodeVar233 & 2u ) == 0u ) ) {


		if ( ( nodeVar233 < 4u ) ) {

			let nodeConst161 = ( nodeVar212 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar841 = nodeConst161.y;

		} else {


			if ( ( ( nodeVar233 == 12u ) || ( nodeVar233 == 14u ) ) ) {

				let nodeConst161 = ( nodeVar212 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar842 = nodeConst161.x;

			} else {

				let nodeConst161 = ( nodeVar212 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar842 = nodeConst161.z;

			}

			nodeVar841 = nodeVar842;

		}

		nodeVar840 = nodeVar841;

	} else {


		if ( ( nodeVar233 < 4u ) ) {

			let nodeConst161 = ( nodeVar212 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar843 = nodeConst161.y;

		} else {


			if ( ( ( nodeVar233 == 12u ) || ( nodeVar233 == 14u ) ) ) {

				let nodeConst161 = ( nodeVar212 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar844 = nodeConst161.x;

			} else {

				let nodeConst161 = ( nodeVar212 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar844 = nodeConst161.z;

			}

			nodeVar843 = nodeVar844;

		}

		nodeVar840 = ( - nodeVar843 );

	}


	if ( ( ( nodeVar237 & 1u ) == 0u ) ) {


		if ( ( nodeVar237 < 8u ) ) {

			let nodeConst162 = ( nodeVar212 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar846 = nodeConst162.x;

		} else {

			let nodeConst162 = ( nodeVar212 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar846 = nodeConst162.y;

		}

		nodeVar845 = nodeVar846;

	} else {


		if ( ( nodeVar237 < 8u ) ) {

			let nodeConst162 = ( nodeVar212 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar847 = nodeConst162.x;

		} else {

			let nodeConst162 = ( nodeVar212 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar847 = nodeConst162.y;

		}

		nodeVar845 = ( - nodeVar847 );

	}


	if ( ( ( nodeVar237 & 2u ) == 0u ) ) {


		if ( ( nodeVar237 < 4u ) ) {

			let nodeConst162 = ( nodeVar212 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar849 = nodeConst162.y;

		} else {


			if ( ( ( nodeVar237 == 12u ) || ( nodeVar237 == 14u ) ) ) {

				let nodeConst162 = ( nodeVar212 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar850 = nodeConst162.x;

			} else {

				let nodeConst162 = ( nodeVar212 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar850 = nodeConst162.z;

			}

			nodeVar849 = nodeVar850;

		}

		nodeVar848 = nodeVar849;

	} else {


		if ( ( nodeVar237 < 4u ) ) {

			let nodeConst162 = ( nodeVar212 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar851 = nodeConst162.y;

		} else {


			if ( ( ( nodeVar237 == 12u ) || ( nodeVar237 == 14u ) ) ) {

				let nodeConst162 = ( nodeVar212 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar852 = nodeConst162.x;

			} else {

				let nodeConst162 = ( nodeVar212 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar852 = nodeConst162.z;

			}

			nodeVar851 = nodeVar852;

		}

		nodeVar848 = ( - nodeVar851 );

	}


	if ( ( ( nodeVar241 & 1u ) == 0u ) ) {


		if ( ( nodeVar241 < 8u ) ) {

			let nodeConst163 = ( nodeVar212 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar854 = nodeConst163.x;

		} else {

			let nodeConst163 = ( nodeVar212 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar854 = nodeConst163.y;

		}

		nodeVar853 = nodeVar854;

	} else {


		if ( ( nodeVar241 < 8u ) ) {

			let nodeConst163 = ( nodeVar212 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar855 = nodeConst163.x;

		} else {

			let nodeConst163 = ( nodeVar212 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar855 = nodeConst163.y;

		}

		nodeVar853 = ( - nodeVar855 );

	}


	if ( ( ( nodeVar241 & 2u ) == 0u ) ) {


		if ( ( nodeVar241 < 4u ) ) {

			let nodeConst163 = ( nodeVar212 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar857 = nodeConst163.y;

		} else {


			if ( ( ( nodeVar241 == 12u ) || ( nodeVar241 == 14u ) ) ) {

				let nodeConst163 = ( nodeVar212 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar858 = nodeConst163.x;

			} else {

				let nodeConst163 = ( nodeVar212 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar858 = nodeConst163.z;

			}

			nodeVar857 = nodeVar858;

		}

		nodeVar856 = nodeVar857;

	} else {


		if ( ( nodeVar241 < 4u ) ) {

			let nodeConst163 = ( nodeVar212 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar859 = nodeConst163.y;

		} else {


			if ( ( ( nodeVar241 == 12u ) || ( nodeVar241 == 14u ) ) ) {

				let nodeConst163 = ( nodeVar212 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar860 = nodeConst163.x;

			} else {

				let nodeConst163 = ( nodeVar212 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar860 = nodeConst163.z;

			}

			nodeVar859 = nodeVar860;

		}

		nodeVar856 = ( - nodeVar859 );

	}


	if ( ( ( nodeVar245 & 1u ) == 0u ) ) {


		if ( ( nodeVar245 < 8u ) ) {

			let nodeConst164 = ( nodeVar212 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar862 = nodeConst164.x;

		} else {

			let nodeConst164 = ( nodeVar212 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar862 = nodeConst164.y;

		}

		nodeVar861 = nodeVar862;

	} else {


		if ( ( nodeVar245 < 8u ) ) {

			let nodeConst164 = ( nodeVar212 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar863 = nodeConst164.x;

		} else {

			let nodeConst164 = ( nodeVar212 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar863 = nodeConst164.y;

		}

		nodeVar861 = ( - nodeVar863 );

	}


	if ( ( ( nodeVar245 & 2u ) == 0u ) ) {


		if ( ( nodeVar245 < 4u ) ) {

			let nodeConst164 = ( nodeVar212 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar865 = nodeConst164.y;

		} else {


			if ( ( ( nodeVar245 == 12u ) || ( nodeVar245 == 14u ) ) ) {

				let nodeConst164 = ( nodeVar212 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar866 = nodeConst164.x;

			} else {

				let nodeConst164 = ( nodeVar212 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar866 = nodeConst164.z;

			}

			nodeVar865 = nodeVar866;

		}

		nodeVar864 = nodeVar865;

	} else {


		if ( ( nodeVar245 < 4u ) ) {

			let nodeConst164 = ( nodeVar212 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar867 = nodeConst164.y;

		} else {


			if ( ( ( nodeVar245 == 12u ) || ( nodeVar245 == 14u ) ) ) {

				let nodeConst164 = ( nodeVar212 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar868 = nodeConst164.x;

			} else {

				let nodeConst164 = ( nodeVar212 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar868 = nodeConst164.z;

			}

			nodeVar867 = nodeVar868;

		}

		nodeVar864 = ( - nodeVar867 );

	}


	if ( ( ( nodeVar252 & 1u ) == 0u ) ) {


		if ( ( nodeVar252 < 8u ) ) {

			let nodeConst165 = ( nodeVar247 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar870 = nodeConst165.x;

		} else {

			let nodeConst165 = ( nodeVar247 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar870 = nodeConst165.y;

		}

		nodeVar869 = nodeVar870;

	} else {


		if ( ( nodeVar252 < 8u ) ) {

			let nodeConst165 = ( nodeVar247 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar871 = nodeConst165.x;

		} else {

			let nodeConst165 = ( nodeVar247 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar871 = nodeConst165.y;

		}

		nodeVar869 = ( - nodeVar871 );

	}


	if ( ( ( nodeVar252 & 2u ) == 0u ) ) {


		if ( ( nodeVar252 < 4u ) ) {

			let nodeConst165 = ( nodeVar247 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar873 = nodeConst165.y;

		} else {


			if ( ( ( nodeVar252 == 12u ) || ( nodeVar252 == 14u ) ) ) {

				let nodeConst165 = ( nodeVar247 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar874 = nodeConst165.x;

			} else {

				let nodeConst165 = ( nodeVar247 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar874 = nodeConst165.z;

			}

			nodeVar873 = nodeVar874;

		}

		nodeVar872 = nodeVar873;

	} else {


		if ( ( nodeVar252 < 4u ) ) {

			let nodeConst165 = ( nodeVar247 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar875 = nodeConst165.y;

		} else {


			if ( ( ( nodeVar252 == 12u ) || ( nodeVar252 == 14u ) ) ) {

				let nodeConst165 = ( nodeVar247 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar876 = nodeConst165.x;

			} else {

				let nodeConst165 = ( nodeVar247 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar876 = nodeConst165.z;

			}

			nodeVar875 = nodeVar876;

		}

		nodeVar872 = ( - nodeVar875 );

	}


	if ( ( ( nodeVar256 & 1u ) == 0u ) ) {


		if ( ( nodeVar256 < 8u ) ) {

			let nodeConst166 = ( nodeVar247 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar878 = nodeConst166.x;

		} else {

			let nodeConst166 = ( nodeVar247 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar878 = nodeConst166.y;

		}

		nodeVar877 = nodeVar878;

	} else {


		if ( ( nodeVar256 < 8u ) ) {

			let nodeConst166 = ( nodeVar247 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar879 = nodeConst166.x;

		} else {

			let nodeConst166 = ( nodeVar247 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar879 = nodeConst166.y;

		}

		nodeVar877 = ( - nodeVar879 );

	}


	if ( ( ( nodeVar256 & 2u ) == 0u ) ) {


		if ( ( nodeVar256 < 4u ) ) {

			let nodeConst166 = ( nodeVar247 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar881 = nodeConst166.y;

		} else {


			if ( ( ( nodeVar256 == 12u ) || ( nodeVar256 == 14u ) ) ) {

				let nodeConst166 = ( nodeVar247 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar882 = nodeConst166.x;

			} else {

				let nodeConst166 = ( nodeVar247 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar882 = nodeConst166.z;

			}

			nodeVar881 = nodeVar882;

		}

		nodeVar880 = nodeVar881;

	} else {


		if ( ( nodeVar256 < 4u ) ) {

			let nodeConst166 = ( nodeVar247 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar883 = nodeConst166.y;

		} else {


			if ( ( ( nodeVar256 == 12u ) || ( nodeVar256 == 14u ) ) ) {

				let nodeConst166 = ( nodeVar247 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar884 = nodeConst166.x;

			} else {

				let nodeConst166 = ( nodeVar247 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar884 = nodeConst166.z;

			}

			nodeVar883 = nodeVar884;

		}

		nodeVar880 = ( - nodeVar883 );

	}


	if ( ( ( nodeVar260 & 1u ) == 0u ) ) {


		if ( ( nodeVar260 < 8u ) ) {

			let nodeConst167 = ( nodeVar247 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar886 = nodeConst167.x;

		} else {

			let nodeConst167 = ( nodeVar247 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar886 = nodeConst167.y;

		}

		nodeVar885 = nodeVar886;

	} else {


		if ( ( nodeVar260 < 8u ) ) {

			let nodeConst167 = ( nodeVar247 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar887 = nodeConst167.x;

		} else {

			let nodeConst167 = ( nodeVar247 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar887 = nodeConst167.y;

		}

		nodeVar885 = ( - nodeVar887 );

	}


	if ( ( ( nodeVar260 & 2u ) == 0u ) ) {


		if ( ( nodeVar260 < 4u ) ) {

			let nodeConst167 = ( nodeVar247 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar889 = nodeConst167.y;

		} else {


			if ( ( ( nodeVar260 == 12u ) || ( nodeVar260 == 14u ) ) ) {

				let nodeConst167 = ( nodeVar247 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar890 = nodeConst167.x;

			} else {

				let nodeConst167 = ( nodeVar247 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar890 = nodeConst167.z;

			}

			nodeVar889 = nodeVar890;

		}

		nodeVar888 = nodeVar889;

	} else {


		if ( ( nodeVar260 < 4u ) ) {

			let nodeConst167 = ( nodeVar247 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar891 = nodeConst167.y;

		} else {


			if ( ( ( nodeVar260 == 12u ) || ( nodeVar260 == 14u ) ) ) {

				let nodeConst167 = ( nodeVar247 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar892 = nodeConst167.x;

			} else {

				let nodeConst167 = ( nodeVar247 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar892 = nodeConst167.z;

			}

			nodeVar891 = nodeVar892;

		}

		nodeVar888 = ( - nodeVar891 );

	}


	if ( ( ( nodeVar264 & 1u ) == 0u ) ) {


		if ( ( nodeVar264 < 8u ) ) {

			let nodeConst168 = ( nodeVar247 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar894 = nodeConst168.x;

		} else {

			let nodeConst168 = ( nodeVar247 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar894 = nodeConst168.y;

		}

		nodeVar893 = nodeVar894;

	} else {


		if ( ( nodeVar264 < 8u ) ) {

			let nodeConst168 = ( nodeVar247 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar895 = nodeConst168.x;

		} else {

			let nodeConst168 = ( nodeVar247 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar895 = nodeConst168.y;

		}

		nodeVar893 = ( - nodeVar895 );

	}


	if ( ( ( nodeVar264 & 2u ) == 0u ) ) {


		if ( ( nodeVar264 < 4u ) ) {

			let nodeConst168 = ( nodeVar247 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar897 = nodeConst168.y;

		} else {


			if ( ( ( nodeVar264 == 12u ) || ( nodeVar264 == 14u ) ) ) {

				let nodeConst168 = ( nodeVar247 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar898 = nodeConst168.x;

			} else {

				let nodeConst168 = ( nodeVar247 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar898 = nodeConst168.z;

			}

			nodeVar897 = nodeVar898;

		}

		nodeVar896 = nodeVar897;

	} else {


		if ( ( nodeVar264 < 4u ) ) {

			let nodeConst168 = ( nodeVar247 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar899 = nodeConst168.y;

		} else {


			if ( ( ( nodeVar264 == 12u ) || ( nodeVar264 == 14u ) ) ) {

				let nodeConst168 = ( nodeVar247 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar900 = nodeConst168.x;

			} else {

				let nodeConst168 = ( nodeVar247 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar900 = nodeConst168.z;

			}

			nodeVar899 = nodeVar900;

		}

		nodeVar896 = ( - nodeVar899 );

	}


	if ( ( ( nodeVar268 & 1u ) == 0u ) ) {


		if ( ( nodeVar268 < 8u ) ) {

			let nodeConst169 = ( nodeVar247 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar902 = nodeConst169.x;

		} else {

			let nodeConst169 = ( nodeVar247 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar902 = nodeConst169.y;

		}

		nodeVar901 = nodeVar902;

	} else {


		if ( ( nodeVar268 < 8u ) ) {

			let nodeConst169 = ( nodeVar247 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar903 = nodeConst169.x;

		} else {

			let nodeConst169 = ( nodeVar247 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar903 = nodeConst169.y;

		}

		nodeVar901 = ( - nodeVar903 );

	}


	if ( ( ( nodeVar268 & 2u ) == 0u ) ) {


		if ( ( nodeVar268 < 4u ) ) {

			let nodeConst169 = ( nodeVar247 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar905 = nodeConst169.y;

		} else {


			if ( ( ( nodeVar268 == 12u ) || ( nodeVar268 == 14u ) ) ) {

				let nodeConst169 = ( nodeVar247 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar906 = nodeConst169.x;

			} else {

				let nodeConst169 = ( nodeVar247 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar906 = nodeConst169.z;

			}

			nodeVar905 = nodeVar906;

		}

		nodeVar904 = nodeVar905;

	} else {


		if ( ( nodeVar268 < 4u ) ) {

			let nodeConst169 = ( nodeVar247 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar907 = nodeConst169.y;

		} else {


			if ( ( ( nodeVar268 == 12u ) || ( nodeVar268 == 14u ) ) ) {

				let nodeConst169 = ( nodeVar247 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar908 = nodeConst169.x;

			} else {

				let nodeConst169 = ( nodeVar247 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar908 = nodeConst169.z;

			}

			nodeVar907 = nodeVar908;

		}

		nodeVar904 = ( - nodeVar907 );

	}


	if ( ( ( nodeVar272 & 1u ) == 0u ) ) {


		if ( ( nodeVar272 < 8u ) ) {

			let nodeConst170 = ( nodeVar247 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar910 = nodeConst170.x;

		} else {

			let nodeConst170 = ( nodeVar247 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar910 = nodeConst170.y;

		}

		nodeVar909 = nodeVar910;

	} else {


		if ( ( nodeVar272 < 8u ) ) {

			let nodeConst170 = ( nodeVar247 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar911 = nodeConst170.x;

		} else {

			let nodeConst170 = ( nodeVar247 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar911 = nodeConst170.y;

		}

		nodeVar909 = ( - nodeVar911 );

	}


	if ( ( ( nodeVar272 & 2u ) == 0u ) ) {


		if ( ( nodeVar272 < 4u ) ) {

			let nodeConst170 = ( nodeVar247 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar913 = nodeConst170.y;

		} else {


			if ( ( ( nodeVar272 == 12u ) || ( nodeVar272 == 14u ) ) ) {

				let nodeConst170 = ( nodeVar247 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar914 = nodeConst170.x;

			} else {

				let nodeConst170 = ( nodeVar247 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar914 = nodeConst170.z;

			}

			nodeVar913 = nodeVar914;

		}

		nodeVar912 = nodeVar913;

	} else {


		if ( ( nodeVar272 < 4u ) ) {

			let nodeConst170 = ( nodeVar247 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar915 = nodeConst170.y;

		} else {


			if ( ( ( nodeVar272 == 12u ) || ( nodeVar272 == 14u ) ) ) {

				let nodeConst170 = ( nodeVar247 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar916 = nodeConst170.x;

			} else {

				let nodeConst170 = ( nodeVar247 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar916 = nodeConst170.z;

			}

			nodeVar915 = nodeVar916;

		}

		nodeVar912 = ( - nodeVar915 );

	}


	if ( ( ( nodeVar276 & 1u ) == 0u ) ) {


		if ( ( nodeVar276 < 8u ) ) {

			let nodeConst171 = ( nodeVar247 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar918 = nodeConst171.x;

		} else {

			let nodeConst171 = ( nodeVar247 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar918 = nodeConst171.y;

		}

		nodeVar917 = nodeVar918;

	} else {


		if ( ( nodeVar276 < 8u ) ) {

			let nodeConst171 = ( nodeVar247 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar919 = nodeConst171.x;

		} else {

			let nodeConst171 = ( nodeVar247 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar919 = nodeConst171.y;

		}

		nodeVar917 = ( - nodeVar919 );

	}


	if ( ( ( nodeVar276 & 2u ) == 0u ) ) {


		if ( ( nodeVar276 < 4u ) ) {

			let nodeConst171 = ( nodeVar247 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar921 = nodeConst171.y;

		} else {


			if ( ( ( nodeVar276 == 12u ) || ( nodeVar276 == 14u ) ) ) {

				let nodeConst171 = ( nodeVar247 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar922 = nodeConst171.x;

			} else {

				let nodeConst171 = ( nodeVar247 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar922 = nodeConst171.z;

			}

			nodeVar921 = nodeVar922;

		}

		nodeVar920 = nodeVar921;

	} else {


		if ( ( nodeVar276 < 4u ) ) {

			let nodeConst171 = ( nodeVar247 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar923 = nodeConst171.y;

		} else {


			if ( ( ( nodeVar276 == 12u ) || ( nodeVar276 == 14u ) ) ) {

				let nodeConst171 = ( nodeVar247 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar924 = nodeConst171.x;

			} else {

				let nodeConst171 = ( nodeVar247 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar924 = nodeConst171.z;

			}

			nodeVar923 = nodeVar924;

		}

		nodeVar920 = ( - nodeVar923 );

	}


	if ( ( ( nodeVar280 & 1u ) == 0u ) ) {


		if ( ( nodeVar280 < 8u ) ) {

			let nodeConst172 = ( nodeVar247 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar926 = nodeConst172.x;

		} else {

			let nodeConst172 = ( nodeVar247 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar926 = nodeConst172.y;

		}

		nodeVar925 = nodeVar926;

	} else {


		if ( ( nodeVar280 < 8u ) ) {

			let nodeConst172 = ( nodeVar247 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar927 = nodeConst172.x;

		} else {

			let nodeConst172 = ( nodeVar247 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar927 = nodeConst172.y;

		}

		nodeVar925 = ( - nodeVar927 );

	}


	if ( ( ( nodeVar280 & 2u ) == 0u ) ) {


		if ( ( nodeVar280 < 4u ) ) {

			let nodeConst172 = ( nodeVar247 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar929 = nodeConst172.y;

		} else {


			if ( ( ( nodeVar280 == 12u ) || ( nodeVar280 == 14u ) ) ) {

				let nodeConst172 = ( nodeVar247 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar930 = nodeConst172.x;

			} else {

				let nodeConst172 = ( nodeVar247 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar930 = nodeConst172.z;

			}

			nodeVar929 = nodeVar930;

		}

		nodeVar928 = nodeVar929;

	} else {


		if ( ( nodeVar280 < 4u ) ) {

			let nodeConst172 = ( nodeVar247 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar931 = nodeConst172.y;

		} else {


			if ( ( ( nodeVar280 == 12u ) || ( nodeVar280 == 14u ) ) ) {

				let nodeConst172 = ( nodeVar247 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar932 = nodeConst172.x;

			} else {

				let nodeConst172 = ( nodeVar247 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar932 = nodeConst172.z;

			}

			nodeVar931 = nodeVar932;

		}

		nodeVar928 = ( - nodeVar931 );

	}


	if ( ( ( nodeVar287 & 1u ) == 0u ) ) {


		if ( ( nodeVar287 < 8u ) ) {

			let nodeConst173 = ( nodeVar282 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar934 = nodeConst173.x;

		} else {

			let nodeConst173 = ( nodeVar282 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar934 = nodeConst173.y;

		}

		nodeVar933 = nodeVar934;

	} else {


		if ( ( nodeVar287 < 8u ) ) {

			let nodeConst173 = ( nodeVar282 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar935 = nodeConst173.x;

		} else {

			let nodeConst173 = ( nodeVar282 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar935 = nodeConst173.y;

		}

		nodeVar933 = ( - nodeVar935 );

	}


	if ( ( ( nodeVar287 & 2u ) == 0u ) ) {


		if ( ( nodeVar287 < 4u ) ) {

			let nodeConst173 = ( nodeVar282 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar937 = nodeConst173.y;

		} else {


			if ( ( ( nodeVar287 == 12u ) || ( nodeVar287 == 14u ) ) ) {

				let nodeConst173 = ( nodeVar282 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar938 = nodeConst173.x;

			} else {

				let nodeConst173 = ( nodeVar282 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar938 = nodeConst173.z;

			}

			nodeVar937 = nodeVar938;

		}

		nodeVar936 = nodeVar937;

	} else {


		if ( ( nodeVar287 < 4u ) ) {

			let nodeConst173 = ( nodeVar282 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar939 = nodeConst173.y;

		} else {


			if ( ( ( nodeVar287 == 12u ) || ( nodeVar287 == 14u ) ) ) {

				let nodeConst173 = ( nodeVar282 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar940 = nodeConst173.x;

			} else {

				let nodeConst173 = ( nodeVar282 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar940 = nodeConst173.z;

			}

			nodeVar939 = nodeVar940;

		}

		nodeVar936 = ( - nodeVar939 );

	}


	if ( ( ( nodeVar291 & 1u ) == 0u ) ) {


		if ( ( nodeVar291 < 8u ) ) {

			let nodeConst174 = ( nodeVar282 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar942 = nodeConst174.x;

		} else {

			let nodeConst174 = ( nodeVar282 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar942 = nodeConst174.y;

		}

		nodeVar941 = nodeVar942;

	} else {


		if ( ( nodeVar291 < 8u ) ) {

			let nodeConst174 = ( nodeVar282 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar943 = nodeConst174.x;

		} else {

			let nodeConst174 = ( nodeVar282 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar943 = nodeConst174.y;

		}

		nodeVar941 = ( - nodeVar943 );

	}


	if ( ( ( nodeVar291 & 2u ) == 0u ) ) {


		if ( ( nodeVar291 < 4u ) ) {

			let nodeConst174 = ( nodeVar282 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar945 = nodeConst174.y;

		} else {


			if ( ( ( nodeVar291 == 12u ) || ( nodeVar291 == 14u ) ) ) {

				let nodeConst174 = ( nodeVar282 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar946 = nodeConst174.x;

			} else {

				let nodeConst174 = ( nodeVar282 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar946 = nodeConst174.z;

			}

			nodeVar945 = nodeVar946;

		}

		nodeVar944 = nodeVar945;

	} else {


		if ( ( nodeVar291 < 4u ) ) {

			let nodeConst174 = ( nodeVar282 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar947 = nodeConst174.y;

		} else {


			if ( ( ( nodeVar291 == 12u ) || ( nodeVar291 == 14u ) ) ) {

				let nodeConst174 = ( nodeVar282 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar948 = nodeConst174.x;

			} else {

				let nodeConst174 = ( nodeVar282 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar948 = nodeConst174.z;

			}

			nodeVar947 = nodeVar948;

		}

		nodeVar944 = ( - nodeVar947 );

	}


	if ( ( ( nodeVar295 & 1u ) == 0u ) ) {


		if ( ( nodeVar295 < 8u ) ) {

			let nodeConst175 = ( nodeVar282 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar950 = nodeConst175.x;

		} else {

			let nodeConst175 = ( nodeVar282 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar950 = nodeConst175.y;

		}

		nodeVar949 = nodeVar950;

	} else {


		if ( ( nodeVar295 < 8u ) ) {

			let nodeConst175 = ( nodeVar282 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar951 = nodeConst175.x;

		} else {

			let nodeConst175 = ( nodeVar282 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar951 = nodeConst175.y;

		}

		nodeVar949 = ( - nodeVar951 );

	}


	if ( ( ( nodeVar295 & 2u ) == 0u ) ) {


		if ( ( nodeVar295 < 4u ) ) {

			let nodeConst175 = ( nodeVar282 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar953 = nodeConst175.y;

		} else {


			if ( ( ( nodeVar295 == 12u ) || ( nodeVar295 == 14u ) ) ) {

				let nodeConst175 = ( nodeVar282 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar954 = nodeConst175.x;

			} else {

				let nodeConst175 = ( nodeVar282 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar954 = nodeConst175.z;

			}

			nodeVar953 = nodeVar954;

		}

		nodeVar952 = nodeVar953;

	} else {


		if ( ( nodeVar295 < 4u ) ) {

			let nodeConst175 = ( nodeVar282 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar955 = nodeConst175.y;

		} else {


			if ( ( ( nodeVar295 == 12u ) || ( nodeVar295 == 14u ) ) ) {

				let nodeConst175 = ( nodeVar282 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar956 = nodeConst175.x;

			} else {

				let nodeConst175 = ( nodeVar282 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar956 = nodeConst175.z;

			}

			nodeVar955 = nodeVar956;

		}

		nodeVar952 = ( - nodeVar955 );

	}


	if ( ( ( nodeVar299 & 1u ) == 0u ) ) {


		if ( ( nodeVar299 < 8u ) ) {

			let nodeConst176 = ( nodeVar282 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar958 = nodeConst176.x;

		} else {

			let nodeConst176 = ( nodeVar282 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar958 = nodeConst176.y;

		}

		nodeVar957 = nodeVar958;

	} else {


		if ( ( nodeVar299 < 8u ) ) {

			let nodeConst176 = ( nodeVar282 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar959 = nodeConst176.x;

		} else {

			let nodeConst176 = ( nodeVar282 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar959 = nodeConst176.y;

		}

		nodeVar957 = ( - nodeVar959 );

	}


	if ( ( ( nodeVar299 & 2u ) == 0u ) ) {


		if ( ( nodeVar299 < 4u ) ) {

			let nodeConst176 = ( nodeVar282 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar961 = nodeConst176.y;

		} else {


			if ( ( ( nodeVar299 == 12u ) || ( nodeVar299 == 14u ) ) ) {

				let nodeConst176 = ( nodeVar282 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar962 = nodeConst176.x;

			} else {

				let nodeConst176 = ( nodeVar282 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar962 = nodeConst176.z;

			}

			nodeVar961 = nodeVar962;

		}

		nodeVar960 = nodeVar961;

	} else {


		if ( ( nodeVar299 < 4u ) ) {

			let nodeConst176 = ( nodeVar282 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar963 = nodeConst176.y;

		} else {


			if ( ( ( nodeVar299 == 12u ) || ( nodeVar299 == 14u ) ) ) {

				let nodeConst176 = ( nodeVar282 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar964 = nodeConst176.x;

			} else {

				let nodeConst176 = ( nodeVar282 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar964 = nodeConst176.z;

			}

			nodeVar963 = nodeVar964;

		}

		nodeVar960 = ( - nodeVar963 );

	}


	if ( ( ( nodeVar303 & 1u ) == 0u ) ) {


		if ( ( nodeVar303 < 8u ) ) {

			let nodeConst177 = ( nodeVar282 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar966 = nodeConst177.x;

		} else {

			let nodeConst177 = ( nodeVar282 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar966 = nodeConst177.y;

		}

		nodeVar965 = nodeVar966;

	} else {


		if ( ( nodeVar303 < 8u ) ) {

			let nodeConst177 = ( nodeVar282 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar967 = nodeConst177.x;

		} else {

			let nodeConst177 = ( nodeVar282 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar967 = nodeConst177.y;

		}

		nodeVar965 = ( - nodeVar967 );

	}


	if ( ( ( nodeVar303 & 2u ) == 0u ) ) {


		if ( ( nodeVar303 < 4u ) ) {

			let nodeConst177 = ( nodeVar282 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar969 = nodeConst177.y;

		} else {


			if ( ( ( nodeVar303 == 12u ) || ( nodeVar303 == 14u ) ) ) {

				let nodeConst177 = ( nodeVar282 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar970 = nodeConst177.x;

			} else {

				let nodeConst177 = ( nodeVar282 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar970 = nodeConst177.z;

			}

			nodeVar969 = nodeVar970;

		}

		nodeVar968 = nodeVar969;

	} else {


		if ( ( nodeVar303 < 4u ) ) {

			let nodeConst177 = ( nodeVar282 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar971 = nodeConst177.y;

		} else {


			if ( ( ( nodeVar303 == 12u ) || ( nodeVar303 == 14u ) ) ) {

				let nodeConst177 = ( nodeVar282 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar972 = nodeConst177.x;

			} else {

				let nodeConst177 = ( nodeVar282 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar972 = nodeConst177.z;

			}

			nodeVar971 = nodeVar972;

		}

		nodeVar968 = ( - nodeVar971 );

	}


	if ( ( ( nodeVar307 & 1u ) == 0u ) ) {


		if ( ( nodeVar307 < 8u ) ) {

			let nodeConst178 = ( nodeVar282 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar974 = nodeConst178.x;

		} else {

			let nodeConst178 = ( nodeVar282 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar974 = nodeConst178.y;

		}

		nodeVar973 = nodeVar974;

	} else {


		if ( ( nodeVar307 < 8u ) ) {

			let nodeConst178 = ( nodeVar282 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar975 = nodeConst178.x;

		} else {

			let nodeConst178 = ( nodeVar282 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar975 = nodeConst178.y;

		}

		nodeVar973 = ( - nodeVar975 );

	}


	if ( ( ( nodeVar307 & 2u ) == 0u ) ) {


		if ( ( nodeVar307 < 4u ) ) {

			let nodeConst178 = ( nodeVar282 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar977 = nodeConst178.y;

		} else {


			if ( ( ( nodeVar307 == 12u ) || ( nodeVar307 == 14u ) ) ) {

				let nodeConst178 = ( nodeVar282 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar978 = nodeConst178.x;

			} else {

				let nodeConst178 = ( nodeVar282 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar978 = nodeConst178.z;

			}

			nodeVar977 = nodeVar978;

		}

		nodeVar976 = nodeVar977;

	} else {


		if ( ( nodeVar307 < 4u ) ) {

			let nodeConst178 = ( nodeVar282 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar979 = nodeConst178.y;

		} else {


			if ( ( ( nodeVar307 == 12u ) || ( nodeVar307 == 14u ) ) ) {

				let nodeConst178 = ( nodeVar282 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar980 = nodeConst178.x;

			} else {

				let nodeConst178 = ( nodeVar282 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar980 = nodeConst178.z;

			}

			nodeVar979 = nodeVar980;

		}

		nodeVar976 = ( - nodeVar979 );

	}


	if ( ( ( nodeVar311 & 1u ) == 0u ) ) {


		if ( ( nodeVar311 < 8u ) ) {

			let nodeConst179 = ( nodeVar282 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar982 = nodeConst179.x;

		} else {

			let nodeConst179 = ( nodeVar282 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar982 = nodeConst179.y;

		}

		nodeVar981 = nodeVar982;

	} else {


		if ( ( nodeVar311 < 8u ) ) {

			let nodeConst179 = ( nodeVar282 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar983 = nodeConst179.x;

		} else {

			let nodeConst179 = ( nodeVar282 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar983 = nodeConst179.y;

		}

		nodeVar981 = ( - nodeVar983 );

	}


	if ( ( ( nodeVar311 & 2u ) == 0u ) ) {


		if ( ( nodeVar311 < 4u ) ) {

			let nodeConst179 = ( nodeVar282 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar985 = nodeConst179.y;

		} else {


			if ( ( ( nodeVar311 == 12u ) || ( nodeVar311 == 14u ) ) ) {

				let nodeConst179 = ( nodeVar282 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar986 = nodeConst179.x;

			} else {

				let nodeConst179 = ( nodeVar282 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar986 = nodeConst179.z;

			}

			nodeVar985 = nodeVar986;

		}

		nodeVar984 = nodeVar985;

	} else {


		if ( ( nodeVar311 < 4u ) ) {

			let nodeConst179 = ( nodeVar282 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar987 = nodeConst179.y;

		} else {


			if ( ( ( nodeVar311 == 12u ) || ( nodeVar311 == 14u ) ) ) {

				let nodeConst179 = ( nodeVar282 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar988 = nodeConst179.x;

			} else {

				let nodeConst179 = ( nodeVar282 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar988 = nodeConst179.z;

			}

			nodeVar987 = nodeVar988;

		}

		nodeVar984 = ( - nodeVar987 );

	}


	if ( ( ( nodeVar315 & 1u ) == 0u ) ) {


		if ( ( nodeVar315 < 8u ) ) {

			let nodeConst180 = ( nodeVar282 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar990 = nodeConst180.x;

		} else {

			let nodeConst180 = ( nodeVar282 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar990 = nodeConst180.y;

		}

		nodeVar989 = nodeVar990;

	} else {


		if ( ( nodeVar315 < 8u ) ) {

			let nodeConst180 = ( nodeVar282 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar991 = nodeConst180.x;

		} else {

			let nodeConst180 = ( nodeVar282 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar991 = nodeConst180.y;

		}

		nodeVar989 = ( - nodeVar991 );

	}


	if ( ( ( nodeVar315 & 2u ) == 0u ) ) {


		if ( ( nodeVar315 < 4u ) ) {

			let nodeConst180 = ( nodeVar282 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar993 = nodeConst180.y;

		} else {


			if ( ( ( nodeVar315 == 12u ) || ( nodeVar315 == 14u ) ) ) {

				let nodeConst180 = ( nodeVar282 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar994 = nodeConst180.x;

			} else {

				let nodeConst180 = ( nodeVar282 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar994 = nodeConst180.z;

			}

			nodeVar993 = nodeVar994;

		}

		nodeVar992 = nodeVar993;

	} else {


		if ( ( nodeVar315 < 4u ) ) {

			let nodeConst180 = ( nodeVar282 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar995 = nodeConst180.y;

		} else {


			if ( ( ( nodeVar315 == 12u ) || ( nodeVar315 == 14u ) ) ) {

				let nodeConst180 = ( nodeVar282 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar996 = nodeConst180.x;

			} else {

				let nodeConst180 = ( nodeVar282 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar996 = nodeConst180.z;

			}

			nodeVar995 = nodeVar996;

		}

		nodeVar992 = ( - nodeVar995 );

	}


	if ( ( ( nodeVar322 & 1u ) == 0u ) ) {


		if ( ( nodeVar322 < 8u ) ) {

			let nodeConst181 = ( nodeVar317 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar998 = nodeConst181.x;

		} else {

			let nodeConst181 = ( nodeVar317 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar998 = nodeConst181.y;

		}

		nodeVar997 = nodeVar998;

	} else {


		if ( ( nodeVar322 < 8u ) ) {

			let nodeConst181 = ( nodeVar317 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar999 = nodeConst181.x;

		} else {

			let nodeConst181 = ( nodeVar317 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar999 = nodeConst181.y;

		}

		nodeVar997 = ( - nodeVar999 );

	}


	if ( ( ( nodeVar322 & 2u ) == 0u ) ) {


		if ( ( nodeVar322 < 4u ) ) {

			let nodeConst181 = ( nodeVar317 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar1001 = nodeConst181.y;

		} else {


			if ( ( ( nodeVar322 == 12u ) || ( nodeVar322 == 14u ) ) ) {

				let nodeConst181 = ( nodeVar317 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar1002 = nodeConst181.x;

			} else {

				let nodeConst181 = ( nodeVar317 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar1002 = nodeConst181.z;

			}

			nodeVar1001 = nodeVar1002;

		}

		nodeVar1000 = nodeVar1001;

	} else {


		if ( ( nodeVar322 < 4u ) ) {

			let nodeConst181 = ( nodeVar317 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar1003 = nodeConst181.y;

		} else {


			if ( ( ( nodeVar322 == 12u ) || ( nodeVar322 == 14u ) ) ) {

				let nodeConst181 = ( nodeVar317 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar1004 = nodeConst181.x;

			} else {

				let nodeConst181 = ( nodeVar317 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar1004 = nodeConst181.z;

			}

			nodeVar1003 = nodeVar1004;

		}

		nodeVar1000 = ( - nodeVar1003 );

	}


	if ( ( ( nodeVar326 & 1u ) == 0u ) ) {


		if ( ( nodeVar326 < 8u ) ) {

			let nodeConst182 = ( nodeVar317 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar1006 = nodeConst182.x;

		} else {

			let nodeConst182 = ( nodeVar317 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar1006 = nodeConst182.y;

		}

		nodeVar1005 = nodeVar1006;

	} else {


		if ( ( nodeVar326 < 8u ) ) {

			let nodeConst182 = ( nodeVar317 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar1007 = nodeConst182.x;

		} else {

			let nodeConst182 = ( nodeVar317 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar1007 = nodeConst182.y;

		}

		nodeVar1005 = ( - nodeVar1007 );

	}


	if ( ( ( nodeVar326 & 2u ) == 0u ) ) {


		if ( ( nodeVar326 < 4u ) ) {

			let nodeConst182 = ( nodeVar317 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar1009 = nodeConst182.y;

		} else {


			if ( ( ( nodeVar326 == 12u ) || ( nodeVar326 == 14u ) ) ) {

				let nodeConst182 = ( nodeVar317 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar1010 = nodeConst182.x;

			} else {

				let nodeConst182 = ( nodeVar317 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar1010 = nodeConst182.z;

			}

			nodeVar1009 = nodeVar1010;

		}

		nodeVar1008 = nodeVar1009;

	} else {


		if ( ( nodeVar326 < 4u ) ) {

			let nodeConst182 = ( nodeVar317 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar1011 = nodeConst182.y;

		} else {


			if ( ( ( nodeVar326 == 12u ) || ( nodeVar326 == 14u ) ) ) {

				let nodeConst182 = ( nodeVar317 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar1012 = nodeConst182.x;

			} else {

				let nodeConst182 = ( nodeVar317 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar1012 = nodeConst182.z;

			}

			nodeVar1011 = nodeVar1012;

		}

		nodeVar1008 = ( - nodeVar1011 );

	}


	if ( ( ( nodeVar330 & 1u ) == 0u ) ) {


		if ( ( nodeVar330 < 8u ) ) {

			let nodeConst183 = ( nodeVar317 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar1014 = nodeConst183.x;

		} else {

			let nodeConst183 = ( nodeVar317 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar1014 = nodeConst183.y;

		}

		nodeVar1013 = nodeVar1014;

	} else {


		if ( ( nodeVar330 < 8u ) ) {

			let nodeConst183 = ( nodeVar317 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar1015 = nodeConst183.x;

		} else {

			let nodeConst183 = ( nodeVar317 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar1015 = nodeConst183.y;

		}

		nodeVar1013 = ( - nodeVar1015 );

	}


	if ( ( ( nodeVar330 & 2u ) == 0u ) ) {


		if ( ( nodeVar330 < 4u ) ) {

			let nodeConst183 = ( nodeVar317 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar1017 = nodeConst183.y;

		} else {


			if ( ( ( nodeVar330 == 12u ) || ( nodeVar330 == 14u ) ) ) {

				let nodeConst183 = ( nodeVar317 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar1018 = nodeConst183.x;

			} else {

				let nodeConst183 = ( nodeVar317 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar1018 = nodeConst183.z;

			}

			nodeVar1017 = nodeVar1018;

		}

		nodeVar1016 = nodeVar1017;

	} else {


		if ( ( nodeVar330 < 4u ) ) {

			let nodeConst183 = ( nodeVar317 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar1019 = nodeConst183.y;

		} else {


			if ( ( ( nodeVar330 == 12u ) || ( nodeVar330 == 14u ) ) ) {

				let nodeConst183 = ( nodeVar317 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar1020 = nodeConst183.x;

			} else {

				let nodeConst183 = ( nodeVar317 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar1020 = nodeConst183.z;

			}

			nodeVar1019 = nodeVar1020;

		}

		nodeVar1016 = ( - nodeVar1019 );

	}


	if ( ( ( nodeVar334 & 1u ) == 0u ) ) {


		if ( ( nodeVar334 < 8u ) ) {

			let nodeConst184 = ( nodeVar317 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar1022 = nodeConst184.x;

		} else {

			let nodeConst184 = ( nodeVar317 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar1022 = nodeConst184.y;

		}

		nodeVar1021 = nodeVar1022;

	} else {


		if ( ( nodeVar334 < 8u ) ) {

			let nodeConst184 = ( nodeVar317 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar1023 = nodeConst184.x;

		} else {

			let nodeConst184 = ( nodeVar317 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar1023 = nodeConst184.y;

		}

		nodeVar1021 = ( - nodeVar1023 );

	}


	if ( ( ( nodeVar334 & 2u ) == 0u ) ) {


		if ( ( nodeVar334 < 4u ) ) {

			let nodeConst184 = ( nodeVar317 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar1025 = nodeConst184.y;

		} else {


			if ( ( ( nodeVar334 == 12u ) || ( nodeVar334 == 14u ) ) ) {

				let nodeConst184 = ( nodeVar317 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar1026 = nodeConst184.x;

			} else {

				let nodeConst184 = ( nodeVar317 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar1026 = nodeConst184.z;

			}

			nodeVar1025 = nodeVar1026;

		}

		nodeVar1024 = nodeVar1025;

	} else {


		if ( ( nodeVar334 < 4u ) ) {

			let nodeConst184 = ( nodeVar317 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar1027 = nodeConst184.y;

		} else {


			if ( ( ( nodeVar334 == 12u ) || ( nodeVar334 == 14u ) ) ) {

				let nodeConst184 = ( nodeVar317 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar1028 = nodeConst184.x;

			} else {

				let nodeConst184 = ( nodeVar317 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar1028 = nodeConst184.z;

			}

			nodeVar1027 = nodeVar1028;

		}

		nodeVar1024 = ( - nodeVar1027 );

	}


	if ( ( ( nodeVar338 & 1u ) == 0u ) ) {


		if ( ( nodeVar338 < 8u ) ) {

			let nodeConst185 = ( nodeVar317 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar1030 = nodeConst185.x;

		} else {

			let nodeConst185 = ( nodeVar317 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar1030 = nodeConst185.y;

		}

		nodeVar1029 = nodeVar1030;

	} else {


		if ( ( nodeVar338 < 8u ) ) {

			let nodeConst185 = ( nodeVar317 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar1031 = nodeConst185.x;

		} else {

			let nodeConst185 = ( nodeVar317 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar1031 = nodeConst185.y;

		}

		nodeVar1029 = ( - nodeVar1031 );

	}


	if ( ( ( nodeVar338 & 2u ) == 0u ) ) {


		if ( ( nodeVar338 < 4u ) ) {

			let nodeConst185 = ( nodeVar317 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar1033 = nodeConst185.y;

		} else {


			if ( ( ( nodeVar338 == 12u ) || ( nodeVar338 == 14u ) ) ) {

				let nodeConst185 = ( nodeVar317 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar1034 = nodeConst185.x;

			} else {

				let nodeConst185 = ( nodeVar317 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar1034 = nodeConst185.z;

			}

			nodeVar1033 = nodeVar1034;

		}

		nodeVar1032 = nodeVar1033;

	} else {


		if ( ( nodeVar338 < 4u ) ) {

			let nodeConst185 = ( nodeVar317 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar1035 = nodeConst185.y;

		} else {


			if ( ( ( nodeVar338 == 12u ) || ( nodeVar338 == 14u ) ) ) {

				let nodeConst185 = ( nodeVar317 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar1036 = nodeConst185.x;

			} else {

				let nodeConst185 = ( nodeVar317 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar1036 = nodeConst185.z;

			}

			nodeVar1035 = nodeVar1036;

		}

		nodeVar1032 = ( - nodeVar1035 );

	}


	if ( ( ( nodeVar342 & 1u ) == 0u ) ) {


		if ( ( nodeVar342 < 8u ) ) {

			let nodeConst186 = ( nodeVar317 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar1038 = nodeConst186.x;

		} else {

			let nodeConst186 = ( nodeVar317 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar1038 = nodeConst186.y;

		}

		nodeVar1037 = nodeVar1038;

	} else {


		if ( ( nodeVar342 < 8u ) ) {

			let nodeConst186 = ( nodeVar317 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar1039 = nodeConst186.x;

		} else {

			let nodeConst186 = ( nodeVar317 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar1039 = nodeConst186.y;

		}

		nodeVar1037 = ( - nodeVar1039 );

	}


	if ( ( ( nodeVar342 & 2u ) == 0u ) ) {


		if ( ( nodeVar342 < 4u ) ) {

			let nodeConst186 = ( nodeVar317 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar1041 = nodeConst186.y;

		} else {


			if ( ( ( nodeVar342 == 12u ) || ( nodeVar342 == 14u ) ) ) {

				let nodeConst186 = ( nodeVar317 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar1042 = nodeConst186.x;

			} else {

				let nodeConst186 = ( nodeVar317 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar1042 = nodeConst186.z;

			}

			nodeVar1041 = nodeVar1042;

		}

		nodeVar1040 = nodeVar1041;

	} else {


		if ( ( nodeVar342 < 4u ) ) {

			let nodeConst186 = ( nodeVar317 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar1043 = nodeConst186.y;

		} else {


			if ( ( ( nodeVar342 == 12u ) || ( nodeVar342 == 14u ) ) ) {

				let nodeConst186 = ( nodeVar317 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar1044 = nodeConst186.x;

			} else {

				let nodeConst186 = ( nodeVar317 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar1044 = nodeConst186.z;

			}

			nodeVar1043 = nodeVar1044;

		}

		nodeVar1040 = ( - nodeVar1043 );

	}


	if ( ( ( nodeVar346 & 1u ) == 0u ) ) {


		if ( ( nodeVar346 < 8u ) ) {

			let nodeConst187 = ( nodeVar317 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar1046 = nodeConst187.x;

		} else {

			let nodeConst187 = ( nodeVar317 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar1046 = nodeConst187.y;

		}

		nodeVar1045 = nodeVar1046;

	} else {


		if ( ( nodeVar346 < 8u ) ) {

			let nodeConst187 = ( nodeVar317 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar1047 = nodeConst187.x;

		} else {

			let nodeConst187 = ( nodeVar317 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar1047 = nodeConst187.y;

		}

		nodeVar1045 = ( - nodeVar1047 );

	}


	if ( ( ( nodeVar346 & 2u ) == 0u ) ) {


		if ( ( nodeVar346 < 4u ) ) {

			let nodeConst187 = ( nodeVar317 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar1049 = nodeConst187.y;

		} else {


			if ( ( ( nodeVar346 == 12u ) || ( nodeVar346 == 14u ) ) ) {

				let nodeConst187 = ( nodeVar317 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar1050 = nodeConst187.x;

			} else {

				let nodeConst187 = ( nodeVar317 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar1050 = nodeConst187.z;

			}

			nodeVar1049 = nodeVar1050;

		}

		nodeVar1048 = nodeVar1049;

	} else {


		if ( ( nodeVar346 < 4u ) ) {

			let nodeConst187 = ( nodeVar317 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar1051 = nodeConst187.y;

		} else {


			if ( ( ( nodeVar346 == 12u ) || ( nodeVar346 == 14u ) ) ) {

				let nodeConst187 = ( nodeVar317 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar1052 = nodeConst187.x;

			} else {

				let nodeConst187 = ( nodeVar317 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar1052 = nodeConst187.z;

			}

			nodeVar1051 = nodeVar1052;

		}

		nodeVar1048 = ( - nodeVar1051 );

	}


	if ( ( ( nodeVar350 & 1u ) == 0u ) ) {


		if ( ( nodeVar350 < 8u ) ) {

			let nodeConst188 = ( nodeVar317 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar1054 = nodeConst188.x;

		} else {

			let nodeConst188 = ( nodeVar317 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar1054 = nodeConst188.y;

		}

		nodeVar1053 = nodeVar1054;

	} else {


		if ( ( nodeVar350 < 8u ) ) {

			let nodeConst188 = ( nodeVar317 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar1055 = nodeConst188.x;

		} else {

			let nodeConst188 = ( nodeVar317 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar1055 = nodeConst188.y;

		}

		nodeVar1053 = ( - nodeVar1055 );

	}


	if ( ( ( nodeVar350 & 2u ) == 0u ) ) {


		if ( ( nodeVar350 < 4u ) ) {

			let nodeConst188 = ( nodeVar317 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar1057 = nodeConst188.y;

		} else {


			if ( ( ( nodeVar350 == 12u ) || ( nodeVar350 == 14u ) ) ) {

				let nodeConst188 = ( nodeVar317 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar1058 = nodeConst188.x;

			} else {

				let nodeConst188 = ( nodeVar317 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar1058 = nodeConst188.z;

			}

			nodeVar1057 = nodeVar1058;

		}

		nodeVar1056 = nodeVar1057;

	} else {


		if ( ( nodeVar350 < 4u ) ) {

			let nodeConst188 = ( nodeVar317 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar1059 = nodeConst188.y;

		} else {


			if ( ( ( nodeVar350 == 12u ) || ( nodeVar350 == 14u ) ) ) {

				let nodeConst188 = ( nodeVar317 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar1060 = nodeConst188.x;

			} else {

				let nodeConst188 = ( nodeVar317 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar1060 = nodeConst188.z;

			}

			nodeVar1059 = nodeVar1060;

		}

		nodeVar1056 = ( - nodeVar1059 );

	}


	if ( ( ( nodeVar357 & 1u ) == 0u ) ) {


		if ( ( nodeVar357 < 8u ) ) {

			let nodeConst189 = ( nodeVar352 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar1062 = nodeConst189.x;

		} else {

			let nodeConst189 = ( nodeVar352 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar1062 = nodeConst189.y;

		}

		nodeVar1061 = nodeVar1062;

	} else {


		if ( ( nodeVar357 < 8u ) ) {

			let nodeConst189 = ( nodeVar352 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar1063 = nodeConst189.x;

		} else {

			let nodeConst189 = ( nodeVar352 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar1063 = nodeConst189.y;

		}

		nodeVar1061 = ( - nodeVar1063 );

	}


	if ( ( ( nodeVar357 & 2u ) == 0u ) ) {


		if ( ( nodeVar357 < 4u ) ) {

			let nodeConst189 = ( nodeVar352 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar1065 = nodeConst189.y;

		} else {


			if ( ( ( nodeVar357 == 12u ) || ( nodeVar357 == 14u ) ) ) {

				let nodeConst189 = ( nodeVar352 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar1066 = nodeConst189.x;

			} else {

				let nodeConst189 = ( nodeVar352 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar1066 = nodeConst189.z;

			}

			nodeVar1065 = nodeVar1066;

		}

		nodeVar1064 = nodeVar1065;

	} else {


		if ( ( nodeVar357 < 4u ) ) {

			let nodeConst189 = ( nodeVar352 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar1067 = nodeConst189.y;

		} else {


			if ( ( ( nodeVar357 == 12u ) || ( nodeVar357 == 14u ) ) ) {

				let nodeConst189 = ( nodeVar352 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar1068 = nodeConst189.x;

			} else {

				let nodeConst189 = ( nodeVar352 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar1068 = nodeConst189.z;

			}

			nodeVar1067 = nodeVar1068;

		}

		nodeVar1064 = ( - nodeVar1067 );

	}


	if ( ( ( nodeVar361 & 1u ) == 0u ) ) {


		if ( ( nodeVar361 < 8u ) ) {

			let nodeConst190 = ( nodeVar352 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar1070 = nodeConst190.x;

		} else {

			let nodeConst190 = ( nodeVar352 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar1070 = nodeConst190.y;

		}

		nodeVar1069 = nodeVar1070;

	} else {


		if ( ( nodeVar361 < 8u ) ) {

			let nodeConst190 = ( nodeVar352 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar1071 = nodeConst190.x;

		} else {

			let nodeConst190 = ( nodeVar352 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar1071 = nodeConst190.y;

		}

		nodeVar1069 = ( - nodeVar1071 );

	}


	if ( ( ( nodeVar361 & 2u ) == 0u ) ) {


		if ( ( nodeVar361 < 4u ) ) {

			let nodeConst190 = ( nodeVar352 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar1073 = nodeConst190.y;

		} else {


			if ( ( ( nodeVar361 == 12u ) || ( nodeVar361 == 14u ) ) ) {

				let nodeConst190 = ( nodeVar352 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar1074 = nodeConst190.x;

			} else {

				let nodeConst190 = ( nodeVar352 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar1074 = nodeConst190.z;

			}

			nodeVar1073 = nodeVar1074;

		}

		nodeVar1072 = nodeVar1073;

	} else {


		if ( ( nodeVar361 < 4u ) ) {

			let nodeConst190 = ( nodeVar352 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar1075 = nodeConst190.y;

		} else {


			if ( ( ( nodeVar361 == 12u ) || ( nodeVar361 == 14u ) ) ) {

				let nodeConst190 = ( nodeVar352 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar1076 = nodeConst190.x;

			} else {

				let nodeConst190 = ( nodeVar352 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar1076 = nodeConst190.z;

			}

			nodeVar1075 = nodeVar1076;

		}

		nodeVar1072 = ( - nodeVar1075 );

	}


	if ( ( ( nodeVar365 & 1u ) == 0u ) ) {


		if ( ( nodeVar365 < 8u ) ) {

			let nodeConst191 = ( nodeVar352 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar1078 = nodeConst191.x;

		} else {

			let nodeConst191 = ( nodeVar352 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar1078 = nodeConst191.y;

		}

		nodeVar1077 = nodeVar1078;

	} else {


		if ( ( nodeVar365 < 8u ) ) {

			let nodeConst191 = ( nodeVar352 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar1079 = nodeConst191.x;

		} else {

			let nodeConst191 = ( nodeVar352 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar1079 = nodeConst191.y;

		}

		nodeVar1077 = ( - nodeVar1079 );

	}


	if ( ( ( nodeVar365 & 2u ) == 0u ) ) {


		if ( ( nodeVar365 < 4u ) ) {

			let nodeConst191 = ( nodeVar352 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar1081 = nodeConst191.y;

		} else {


			if ( ( ( nodeVar365 == 12u ) || ( nodeVar365 == 14u ) ) ) {

				let nodeConst191 = ( nodeVar352 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar1082 = nodeConst191.x;

			} else {

				let nodeConst191 = ( nodeVar352 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar1082 = nodeConst191.z;

			}

			nodeVar1081 = nodeVar1082;

		}

		nodeVar1080 = nodeVar1081;

	} else {


		if ( ( nodeVar365 < 4u ) ) {

			let nodeConst191 = ( nodeVar352 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar1083 = nodeConst191.y;

		} else {


			if ( ( ( nodeVar365 == 12u ) || ( nodeVar365 == 14u ) ) ) {

				let nodeConst191 = ( nodeVar352 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar1084 = nodeConst191.x;

			} else {

				let nodeConst191 = ( nodeVar352 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar1084 = nodeConst191.z;

			}

			nodeVar1083 = nodeVar1084;

		}

		nodeVar1080 = ( - nodeVar1083 );

	}


	if ( ( ( nodeVar369 & 1u ) == 0u ) ) {


		if ( ( nodeVar369 < 8u ) ) {

			let nodeConst192 = ( nodeVar352 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar1086 = nodeConst192.x;

		} else {

			let nodeConst192 = ( nodeVar352 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar1086 = nodeConst192.y;

		}

		nodeVar1085 = nodeVar1086;

	} else {


		if ( ( nodeVar369 < 8u ) ) {

			let nodeConst192 = ( nodeVar352 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar1087 = nodeConst192.x;

		} else {

			let nodeConst192 = ( nodeVar352 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar1087 = nodeConst192.y;

		}

		nodeVar1085 = ( - nodeVar1087 );

	}


	if ( ( ( nodeVar369 & 2u ) == 0u ) ) {


		if ( ( nodeVar369 < 4u ) ) {

			let nodeConst192 = ( nodeVar352 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar1089 = nodeConst192.y;

		} else {


			if ( ( ( nodeVar369 == 12u ) || ( nodeVar369 == 14u ) ) ) {

				let nodeConst192 = ( nodeVar352 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar1090 = nodeConst192.x;

			} else {

				let nodeConst192 = ( nodeVar352 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar1090 = nodeConst192.z;

			}

			nodeVar1089 = nodeVar1090;

		}

		nodeVar1088 = nodeVar1089;

	} else {


		if ( ( nodeVar369 < 4u ) ) {

			let nodeConst192 = ( nodeVar352 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar1091 = nodeConst192.y;

		} else {


			if ( ( ( nodeVar369 == 12u ) || ( nodeVar369 == 14u ) ) ) {

				let nodeConst192 = ( nodeVar352 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar1092 = nodeConst192.x;

			} else {

				let nodeConst192 = ( nodeVar352 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar1092 = nodeConst192.z;

			}

			nodeVar1091 = nodeVar1092;

		}

		nodeVar1088 = ( - nodeVar1091 );

	}


	if ( ( ( nodeVar373 & 1u ) == 0u ) ) {


		if ( ( nodeVar373 < 8u ) ) {

			let nodeConst193 = ( nodeVar352 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar1094 = nodeConst193.x;

		} else {

			let nodeConst193 = ( nodeVar352 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar1094 = nodeConst193.y;

		}

		nodeVar1093 = nodeVar1094;

	} else {


		if ( ( nodeVar373 < 8u ) ) {

			let nodeConst193 = ( nodeVar352 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar1095 = nodeConst193.x;

		} else {

			let nodeConst193 = ( nodeVar352 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar1095 = nodeConst193.y;

		}

		nodeVar1093 = ( - nodeVar1095 );

	}


	if ( ( ( nodeVar373 & 2u ) == 0u ) ) {


		if ( ( nodeVar373 < 4u ) ) {

			let nodeConst193 = ( nodeVar352 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar1097 = nodeConst193.y;

		} else {


			if ( ( ( nodeVar373 == 12u ) || ( nodeVar373 == 14u ) ) ) {

				let nodeConst193 = ( nodeVar352 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar1098 = nodeConst193.x;

			} else {

				let nodeConst193 = ( nodeVar352 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar1098 = nodeConst193.z;

			}

			nodeVar1097 = nodeVar1098;

		}

		nodeVar1096 = nodeVar1097;

	} else {


		if ( ( nodeVar373 < 4u ) ) {

			let nodeConst193 = ( nodeVar352 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar1099 = nodeConst193.y;

		} else {


			if ( ( ( nodeVar373 == 12u ) || ( nodeVar373 == 14u ) ) ) {

				let nodeConst193 = ( nodeVar352 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar1100 = nodeConst193.x;

			} else {

				let nodeConst193 = ( nodeVar352 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar1100 = nodeConst193.z;

			}

			nodeVar1099 = nodeVar1100;

		}

		nodeVar1096 = ( - nodeVar1099 );

	}


	if ( ( ( nodeVar377 & 1u ) == 0u ) ) {


		if ( ( nodeVar377 < 8u ) ) {

			let nodeConst194 = ( nodeVar352 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar1102 = nodeConst194.x;

		} else {

			let nodeConst194 = ( nodeVar352 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar1102 = nodeConst194.y;

		}

		nodeVar1101 = nodeVar1102;

	} else {


		if ( ( nodeVar377 < 8u ) ) {

			let nodeConst194 = ( nodeVar352 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar1103 = nodeConst194.x;

		} else {

			let nodeConst194 = ( nodeVar352 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar1103 = nodeConst194.y;

		}

		nodeVar1101 = ( - nodeVar1103 );

	}


	if ( ( ( nodeVar377 & 2u ) == 0u ) ) {


		if ( ( nodeVar377 < 4u ) ) {

			let nodeConst194 = ( nodeVar352 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar1105 = nodeConst194.y;

		} else {


			if ( ( ( nodeVar377 == 12u ) || ( nodeVar377 == 14u ) ) ) {

				let nodeConst194 = ( nodeVar352 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar1106 = nodeConst194.x;

			} else {

				let nodeConst194 = ( nodeVar352 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar1106 = nodeConst194.z;

			}

			nodeVar1105 = nodeVar1106;

		}

		nodeVar1104 = nodeVar1105;

	} else {


		if ( ( nodeVar377 < 4u ) ) {

			let nodeConst194 = ( nodeVar352 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar1107 = nodeConst194.y;

		} else {


			if ( ( ( nodeVar377 == 12u ) || ( nodeVar377 == 14u ) ) ) {

				let nodeConst194 = ( nodeVar352 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar1108 = nodeConst194.x;

			} else {

				let nodeConst194 = ( nodeVar352 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar1108 = nodeConst194.z;

			}

			nodeVar1107 = nodeVar1108;

		}

		nodeVar1104 = ( - nodeVar1107 );

	}


	if ( ( ( nodeVar381 & 1u ) == 0u ) ) {


		if ( ( nodeVar381 < 8u ) ) {

			let nodeConst195 = ( nodeVar352 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar1110 = nodeConst195.x;

		} else {

			let nodeConst195 = ( nodeVar352 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar1110 = nodeConst195.y;

		}

		nodeVar1109 = nodeVar1110;

	} else {


		if ( ( nodeVar381 < 8u ) ) {

			let nodeConst195 = ( nodeVar352 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar1111 = nodeConst195.x;

		} else {

			let nodeConst195 = ( nodeVar352 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar1111 = nodeConst195.y;

		}

		nodeVar1109 = ( - nodeVar1111 );

	}


	if ( ( ( nodeVar381 & 2u ) == 0u ) ) {


		if ( ( nodeVar381 < 4u ) ) {

			let nodeConst195 = ( nodeVar352 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar1113 = nodeConst195.y;

		} else {


			if ( ( ( nodeVar381 == 12u ) || ( nodeVar381 == 14u ) ) ) {

				let nodeConst195 = ( nodeVar352 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar1114 = nodeConst195.x;

			} else {

				let nodeConst195 = ( nodeVar352 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar1114 = nodeConst195.z;

			}

			nodeVar1113 = nodeVar1114;

		}

		nodeVar1112 = nodeVar1113;

	} else {


		if ( ( nodeVar381 < 4u ) ) {

			let nodeConst195 = ( nodeVar352 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar1115 = nodeConst195.y;

		} else {


			if ( ( ( nodeVar381 == 12u ) || ( nodeVar381 == 14u ) ) ) {

				let nodeConst195 = ( nodeVar352 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar1116 = nodeConst195.x;

			} else {

				let nodeConst195 = ( nodeVar352 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar1116 = nodeConst195.z;

			}

			nodeVar1115 = nodeVar1116;

		}

		nodeVar1112 = ( - nodeVar1115 );

	}


	if ( ( ( nodeVar385 & 1u ) == 0u ) ) {


		if ( ( nodeVar385 < 8u ) ) {

			let nodeConst196 = ( nodeVar352 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar1118 = nodeConst196.x;

		} else {

			let nodeConst196 = ( nodeVar352 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar1118 = nodeConst196.y;

		}

		nodeVar1117 = nodeVar1118;

	} else {


		if ( ( nodeVar385 < 8u ) ) {

			let nodeConst196 = ( nodeVar352 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar1119 = nodeConst196.x;

		} else {

			let nodeConst196 = ( nodeVar352 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar1119 = nodeConst196.y;

		}

		nodeVar1117 = ( - nodeVar1119 );

	}


	if ( ( ( nodeVar385 & 2u ) == 0u ) ) {


		if ( ( nodeVar385 < 4u ) ) {

			let nodeConst196 = ( nodeVar352 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar1121 = nodeConst196.y;

		} else {


			if ( ( ( nodeVar385 == 12u ) || ( nodeVar385 == 14u ) ) ) {

				let nodeConst196 = ( nodeVar352 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar1122 = nodeConst196.x;

			} else {

				let nodeConst196 = ( nodeVar352 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar1122 = nodeConst196.z;

			}

			nodeVar1121 = nodeVar1122;

		}

		nodeVar1120 = nodeVar1121;

	} else {


		if ( ( nodeVar385 < 4u ) ) {

			let nodeConst196 = ( nodeVar352 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar1123 = nodeConst196.y;

		} else {


			if ( ( ( nodeVar385 == 12u ) || ( nodeVar385 == 14u ) ) ) {

				let nodeConst196 = ( nodeVar352 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar1124 = nodeConst196.x;

			} else {

				let nodeConst196 = ( nodeVar352 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar1124 = nodeConst196.z;

			}

			nodeVar1123 = nodeVar1124;

		}

		nodeVar1120 = ( - nodeVar1123 );

	}


	if ( ( ( nodeVar392 & 1u ) == 0u ) ) {


		if ( ( nodeVar392 < 8u ) ) {

			let nodeConst197 = ( nodeVar387 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar1126 = nodeConst197.x;

		} else {

			let nodeConst197 = ( nodeVar387 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar1126 = nodeConst197.y;

		}

		nodeVar1125 = nodeVar1126;

	} else {


		if ( ( nodeVar392 < 8u ) ) {

			let nodeConst197 = ( nodeVar387 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar1127 = nodeConst197.x;

		} else {

			let nodeConst197 = ( nodeVar387 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar1127 = nodeConst197.y;

		}

		nodeVar1125 = ( - nodeVar1127 );

	}


	if ( ( ( nodeVar392 & 2u ) == 0u ) ) {


		if ( ( nodeVar392 < 4u ) ) {

			let nodeConst197 = ( nodeVar387 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar1129 = nodeConst197.y;

		} else {


			if ( ( ( nodeVar392 == 12u ) || ( nodeVar392 == 14u ) ) ) {

				let nodeConst197 = ( nodeVar387 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar1130 = nodeConst197.x;

			} else {

				let nodeConst197 = ( nodeVar387 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar1130 = nodeConst197.z;

			}

			nodeVar1129 = nodeVar1130;

		}

		nodeVar1128 = nodeVar1129;

	} else {


		if ( ( nodeVar392 < 4u ) ) {

			let nodeConst197 = ( nodeVar387 - vec3<f32>( 0.0, 0.0, 0.0 ) );
			nodeVar1131 = nodeConst197.y;

		} else {


			if ( ( ( nodeVar392 == 12u ) || ( nodeVar392 == 14u ) ) ) {

				let nodeConst197 = ( nodeVar387 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar1132 = nodeConst197.x;

			} else {

				let nodeConst197 = ( nodeVar387 - vec3<f32>( 0.0, 0.0, 0.0 ) );
				nodeVar1132 = nodeConst197.z;

			}

			nodeVar1131 = nodeVar1132;

		}

		nodeVar1128 = ( - nodeVar1131 );

	}


	if ( ( ( nodeVar396 & 1u ) == 0u ) ) {


		if ( ( nodeVar396 < 8u ) ) {

			let nodeConst198 = ( nodeVar387 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar1134 = nodeConst198.x;

		} else {

			let nodeConst198 = ( nodeVar387 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar1134 = nodeConst198.y;

		}

		nodeVar1133 = nodeVar1134;

	} else {


		if ( ( nodeVar396 < 8u ) ) {

			let nodeConst198 = ( nodeVar387 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar1135 = nodeConst198.x;

		} else {

			let nodeConst198 = ( nodeVar387 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar1135 = nodeConst198.y;

		}

		nodeVar1133 = ( - nodeVar1135 );

	}


	if ( ( ( nodeVar396 & 2u ) == 0u ) ) {


		if ( ( nodeVar396 < 4u ) ) {

			let nodeConst198 = ( nodeVar387 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar1137 = nodeConst198.y;

		} else {


			if ( ( ( nodeVar396 == 12u ) || ( nodeVar396 == 14u ) ) ) {

				let nodeConst198 = ( nodeVar387 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar1138 = nodeConst198.x;

			} else {

				let nodeConst198 = ( nodeVar387 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar1138 = nodeConst198.z;

			}

			nodeVar1137 = nodeVar1138;

		}

		nodeVar1136 = nodeVar1137;

	} else {


		if ( ( nodeVar396 < 4u ) ) {

			let nodeConst198 = ( nodeVar387 - vec3<f32>( 1.0, 0.0, 0.0 ) );
			nodeVar1139 = nodeConst198.y;

		} else {


			if ( ( ( nodeVar396 == 12u ) || ( nodeVar396 == 14u ) ) ) {

				let nodeConst198 = ( nodeVar387 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar1140 = nodeConst198.x;

			} else {

				let nodeConst198 = ( nodeVar387 - vec3<f32>( 1.0, 0.0, 0.0 ) );
				nodeVar1140 = nodeConst198.z;

			}

			nodeVar1139 = nodeVar1140;

		}

		nodeVar1136 = ( - nodeVar1139 );

	}


	if ( ( ( nodeVar400 & 1u ) == 0u ) ) {


		if ( ( nodeVar400 < 8u ) ) {

			let nodeConst199 = ( nodeVar387 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar1142 = nodeConst199.x;

		} else {

			let nodeConst199 = ( nodeVar387 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar1142 = nodeConst199.y;

		}

		nodeVar1141 = nodeVar1142;

	} else {


		if ( ( nodeVar400 < 8u ) ) {

			let nodeConst199 = ( nodeVar387 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar1143 = nodeConst199.x;

		} else {

			let nodeConst199 = ( nodeVar387 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar1143 = nodeConst199.y;

		}

		nodeVar1141 = ( - nodeVar1143 );

	}


	if ( ( ( nodeVar400 & 2u ) == 0u ) ) {


		if ( ( nodeVar400 < 4u ) ) {

			let nodeConst199 = ( nodeVar387 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar1145 = nodeConst199.y;

		} else {


			if ( ( ( nodeVar400 == 12u ) || ( nodeVar400 == 14u ) ) ) {

				let nodeConst199 = ( nodeVar387 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar1146 = nodeConst199.x;

			} else {

				let nodeConst199 = ( nodeVar387 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar1146 = nodeConst199.z;

			}

			nodeVar1145 = nodeVar1146;

		}

		nodeVar1144 = nodeVar1145;

	} else {


		if ( ( nodeVar400 < 4u ) ) {

			let nodeConst199 = ( nodeVar387 - vec3<f32>( 0.0, 1.0, 0.0 ) );
			nodeVar1147 = nodeConst199.y;

		} else {


			if ( ( ( nodeVar400 == 12u ) || ( nodeVar400 == 14u ) ) ) {

				let nodeConst199 = ( nodeVar387 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar1148 = nodeConst199.x;

			} else {

				let nodeConst199 = ( nodeVar387 - vec3<f32>( 0.0, 1.0, 0.0 ) );
				nodeVar1148 = nodeConst199.z;

			}

			nodeVar1147 = nodeVar1148;

		}

		nodeVar1144 = ( - nodeVar1147 );

	}


	if ( ( ( nodeVar404 & 1u ) == 0u ) ) {


		if ( ( nodeVar404 < 8u ) ) {

			let nodeConst200 = ( nodeVar387 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar1150 = nodeConst200.x;

		} else {

			let nodeConst200 = ( nodeVar387 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar1150 = nodeConst200.y;

		}

		nodeVar1149 = nodeVar1150;

	} else {


		if ( ( nodeVar404 < 8u ) ) {

			let nodeConst200 = ( nodeVar387 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar1151 = nodeConst200.x;

		} else {

			let nodeConst200 = ( nodeVar387 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar1151 = nodeConst200.y;

		}

		nodeVar1149 = ( - nodeVar1151 );

	}


	if ( ( ( nodeVar404 & 2u ) == 0u ) ) {


		if ( ( nodeVar404 < 4u ) ) {

			let nodeConst200 = ( nodeVar387 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar1153 = nodeConst200.y;

		} else {


			if ( ( ( nodeVar404 == 12u ) || ( nodeVar404 == 14u ) ) ) {

				let nodeConst200 = ( nodeVar387 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar1154 = nodeConst200.x;

			} else {

				let nodeConst200 = ( nodeVar387 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar1154 = nodeConst200.z;

			}

			nodeVar1153 = nodeVar1154;

		}

		nodeVar1152 = nodeVar1153;

	} else {


		if ( ( nodeVar404 < 4u ) ) {

			let nodeConst200 = ( nodeVar387 - vec3<f32>( 1.0, 1.0, 0.0 ) );
			nodeVar1155 = nodeConst200.y;

		} else {


			if ( ( ( nodeVar404 == 12u ) || ( nodeVar404 == 14u ) ) ) {

				let nodeConst200 = ( nodeVar387 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar1156 = nodeConst200.x;

			} else {

				let nodeConst200 = ( nodeVar387 - vec3<f32>( 1.0, 1.0, 0.0 ) );
				nodeVar1156 = nodeConst200.z;

			}

			nodeVar1155 = nodeVar1156;

		}

		nodeVar1152 = ( - nodeVar1155 );

	}


	if ( ( ( nodeVar408 & 1u ) == 0u ) ) {


		if ( ( nodeVar408 < 8u ) ) {

			let nodeConst201 = ( nodeVar387 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar1158 = nodeConst201.x;

		} else {

			let nodeConst201 = ( nodeVar387 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar1158 = nodeConst201.y;

		}

		nodeVar1157 = nodeVar1158;

	} else {


		if ( ( nodeVar408 < 8u ) ) {

			let nodeConst201 = ( nodeVar387 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar1159 = nodeConst201.x;

		} else {

			let nodeConst201 = ( nodeVar387 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar1159 = nodeConst201.y;

		}

		nodeVar1157 = ( - nodeVar1159 );

	}


	if ( ( ( nodeVar408 & 2u ) == 0u ) ) {


		if ( ( nodeVar408 < 4u ) ) {

			let nodeConst201 = ( nodeVar387 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar1161 = nodeConst201.y;

		} else {


			if ( ( ( nodeVar408 == 12u ) || ( nodeVar408 == 14u ) ) ) {

				let nodeConst201 = ( nodeVar387 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar1162 = nodeConst201.x;

			} else {

				let nodeConst201 = ( nodeVar387 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar1162 = nodeConst201.z;

			}

			nodeVar1161 = nodeVar1162;

		}

		nodeVar1160 = nodeVar1161;

	} else {


		if ( ( nodeVar408 < 4u ) ) {

			let nodeConst201 = ( nodeVar387 - vec3<f32>( 0.0, 0.0, 1.0 ) );
			nodeVar1163 = nodeConst201.y;

		} else {


			if ( ( ( nodeVar408 == 12u ) || ( nodeVar408 == 14u ) ) ) {

				let nodeConst201 = ( nodeVar387 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar1164 = nodeConst201.x;

			} else {

				let nodeConst201 = ( nodeVar387 - vec3<f32>( 0.0, 0.0, 1.0 ) );
				nodeVar1164 = nodeConst201.z;

			}

			nodeVar1163 = nodeVar1164;

		}

		nodeVar1160 = ( - nodeVar1163 );

	}


	if ( ( ( nodeVar412 & 1u ) == 0u ) ) {


		if ( ( nodeVar412 < 8u ) ) {

			let nodeConst202 = ( nodeVar387 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar1166 = nodeConst202.x;

		} else {

			let nodeConst202 = ( nodeVar387 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar1166 = nodeConst202.y;

		}

		nodeVar1165 = nodeVar1166;

	} else {


		if ( ( nodeVar412 < 8u ) ) {

			let nodeConst202 = ( nodeVar387 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar1167 = nodeConst202.x;

		} else {

			let nodeConst202 = ( nodeVar387 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar1167 = nodeConst202.y;

		}

		nodeVar1165 = ( - nodeVar1167 );

	}


	if ( ( ( nodeVar412 & 2u ) == 0u ) ) {


		if ( ( nodeVar412 < 4u ) ) {

			let nodeConst202 = ( nodeVar387 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar1169 = nodeConst202.y;

		} else {


			if ( ( ( nodeVar412 == 12u ) || ( nodeVar412 == 14u ) ) ) {

				let nodeConst202 = ( nodeVar387 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar1170 = nodeConst202.x;

			} else {

				let nodeConst202 = ( nodeVar387 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar1170 = nodeConst202.z;

			}

			nodeVar1169 = nodeVar1170;

		}

		nodeVar1168 = nodeVar1169;

	} else {


		if ( ( nodeVar412 < 4u ) ) {

			let nodeConst202 = ( nodeVar387 - vec3<f32>( 1.0, 0.0, 1.0 ) );
			nodeVar1171 = nodeConst202.y;

		} else {


			if ( ( ( nodeVar412 == 12u ) || ( nodeVar412 == 14u ) ) ) {

				let nodeConst202 = ( nodeVar387 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar1172 = nodeConst202.x;

			} else {

				let nodeConst202 = ( nodeVar387 - vec3<f32>( 1.0, 0.0, 1.0 ) );
				nodeVar1172 = nodeConst202.z;

			}

			nodeVar1171 = nodeVar1172;

		}

		nodeVar1168 = ( - nodeVar1171 );

	}


	if ( ( ( nodeVar416 & 1u ) == 0u ) ) {


		if ( ( nodeVar416 < 8u ) ) {

			let nodeConst203 = ( nodeVar387 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar1174 = nodeConst203.x;

		} else {

			let nodeConst203 = ( nodeVar387 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar1174 = nodeConst203.y;

		}

		nodeVar1173 = nodeVar1174;

	} else {


		if ( ( nodeVar416 < 8u ) ) {

			let nodeConst203 = ( nodeVar387 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar1175 = nodeConst203.x;

		} else {

			let nodeConst203 = ( nodeVar387 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar1175 = nodeConst203.y;

		}

		nodeVar1173 = ( - nodeVar1175 );

	}


	if ( ( ( nodeVar416 & 2u ) == 0u ) ) {


		if ( ( nodeVar416 < 4u ) ) {

			let nodeConst203 = ( nodeVar387 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar1177 = nodeConst203.y;

		} else {


			if ( ( ( nodeVar416 == 12u ) || ( nodeVar416 == 14u ) ) ) {

				let nodeConst203 = ( nodeVar387 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar1178 = nodeConst203.x;

			} else {

				let nodeConst203 = ( nodeVar387 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar1178 = nodeConst203.z;

			}

			nodeVar1177 = nodeVar1178;

		}

		nodeVar1176 = nodeVar1177;

	} else {


		if ( ( nodeVar416 < 4u ) ) {

			let nodeConst203 = ( nodeVar387 - vec3<f32>( 0.0, 1.0, 1.0 ) );
			nodeVar1179 = nodeConst203.y;

		} else {


			if ( ( ( nodeVar416 == 12u ) || ( nodeVar416 == 14u ) ) ) {

				let nodeConst203 = ( nodeVar387 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar1180 = nodeConst203.x;

			} else {

				let nodeConst203 = ( nodeVar387 - vec3<f32>( 0.0, 1.0, 1.0 ) );
				nodeVar1180 = nodeConst203.z;

			}

			nodeVar1179 = nodeVar1180;

		}

		nodeVar1176 = ( - nodeVar1179 );

	}


	if ( ( ( nodeVar420 & 1u ) == 0u ) ) {


		if ( ( nodeVar420 < 8u ) ) {

			let nodeConst204 = ( nodeVar387 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar1182 = nodeConst204.x;

		} else {

			let nodeConst204 = ( nodeVar387 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar1182 = nodeConst204.y;

		}

		nodeVar1181 = nodeVar1182;

	} else {


		if ( ( nodeVar420 < 8u ) ) {

			let nodeConst204 = ( nodeVar387 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar1183 = nodeConst204.x;

		} else {

			let nodeConst204 = ( nodeVar387 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar1183 = nodeConst204.y;

		}

		nodeVar1181 = ( - nodeVar1183 );

	}


	if ( ( ( nodeVar420 & 2u ) == 0u ) ) {


		if ( ( nodeVar420 < 4u ) ) {

			let nodeConst204 = ( nodeVar387 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar1185 = nodeConst204.y;

		} else {


			if ( ( ( nodeVar420 == 12u ) || ( nodeVar420 == 14u ) ) ) {

				let nodeConst204 = ( nodeVar387 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar1186 = nodeConst204.x;

			} else {

				let nodeConst204 = ( nodeVar387 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar1186 = nodeConst204.z;

			}

			nodeVar1185 = nodeVar1186;

		}

		nodeVar1184 = nodeVar1185;

	} else {


		if ( ( nodeVar420 < 4u ) ) {

			let nodeConst204 = ( nodeVar387 - vec3<f32>( 1.0, 1.0, 1.0 ) );
			nodeVar1187 = nodeConst204.y;

		} else {


			if ( ( ( nodeVar420 == 12u ) || ( nodeVar420 == 14u ) ) ) {

				let nodeConst204 = ( nodeVar387 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar1188 = nodeConst204.x;

			} else {

				let nodeConst204 = ( nodeVar387 - vec3<f32>( 1.0, 1.0, 1.0 ) );
				nodeVar1188 = nodeConst204.z;

			}

			nodeVar1187 = nodeVar1188;

		}

		nodeVar1184 = ( - nodeVar1187 );

	}

	textureStore( nodeUniform0, vec2<u32>( nodeConst0 ), vec4<f32>( clamp( ( ( clamp( ( ( ( ( ( ( ( ( ( ( ( 0.0 + ( mix( mix( mix( ( nodeVar421 + nodeVar424 ), ( nodeVar429 + nodeVar432 ), nodeVar3.x ), mix( ( nodeVar437 + nodeVar440 ), ( nodeVar445 + nodeVar448 ), nodeVar3.x ), nodeVar3.y ), mix( mix( ( nodeVar453 + nodeVar456 ), ( nodeVar461 + nodeVar464 ), nodeVar3.x ), mix( ( nodeVar469 + nodeVar472 ), ( nodeVar477 + nodeVar480 ), nodeVar3.x ), nodeVar3.y ), nodeVar3.z ) * 0.5 ) ) + ( mix( mix( mix( ( nodeVar485 + nodeVar488 ), ( nodeVar493 + nodeVar496 ), nodeVar38.x ), mix( ( nodeVar501 + nodeVar504 ), ( nodeVar509 + nodeVar512 ), nodeVar38.x ), nodeVar38.y ), mix( mix( ( nodeVar517 + nodeVar520 ), ( nodeVar525 + nodeVar528 ), nodeVar38.x ), mix( ( nodeVar533 + nodeVar536 ), ( nodeVar541 + nodeVar544 ), nodeVar38.x ), nodeVar38.y ), nodeVar38.z ) * 0.25 ) ) + ( mix( mix( mix( ( nodeVar549 + nodeVar552 ), ( nodeVar557 + nodeVar560 ), nodeVar73.x ), mix( ( nodeVar565 + nodeVar568 ), ( nodeVar573 + nodeVar576 ), nodeVar73.x ), nodeVar73.y ), mix( mix( ( nodeVar581 + nodeVar584 ), ( nodeVar589 + nodeVar592 ), nodeVar73.x ), mix( ( nodeVar597 + nodeVar600 ), ( nodeVar605 + nodeVar608 ), nodeVar73.x ), nodeVar73.y ), nodeVar73.z ) * 0.125 ) ) + ( mix( mix( mix( ( nodeVar613 + nodeVar616 ), ( nodeVar621 + nodeVar624 ), nodeVar108.x ), mix( ( nodeVar629 + nodeVar632 ), ( nodeVar637 + nodeVar640 ), nodeVar108.x ), nodeVar108.y ), mix( mix( ( nodeVar645 + nodeVar648 ), ( nodeVar653 + nodeVar656 ), nodeVar108.x ), mix( ( nodeVar661 + nodeVar664 ), ( nodeVar669 + nodeVar672 ), nodeVar108.x ), nodeVar108.y ), nodeVar108.z ) * 0.0625 ) ) + ( mix( mix( mix( ( nodeVar677 + nodeVar680 ), ( nodeVar685 + nodeVar688 ), nodeVar143.x ), mix( ( nodeVar693 + nodeVar696 ), ( nodeVar701 + nodeVar704 ), nodeVar143.x ), nodeVar143.y ), mix( mix( ( nodeVar709 + nodeVar712 ), ( nodeVar717 + nodeVar720 ), nodeVar143.x ), mix( ( nodeVar725 + nodeVar728 ), ( nodeVar733 + nodeVar736 ), nodeVar143.x ), nodeVar143.y ), nodeVar143.z ) * 0.03125 ) ) / 0.96875 ) * 0.5 ) + 0.5 ) - 0.5 ) * 1.32 ) + 0.5 ), 0.0, 1.0 ) + ( ( ( ( ( ( ( ( ( ( ( ( 0.0 + ( mix( mix( mix( ( nodeVar741 + nodeVar744 ), ( nodeVar749 + nodeVar752 ), nodeVar178.x ), mix( ( nodeVar757 + nodeVar760 ), ( nodeVar765 + nodeVar768 ), nodeVar178.x ), nodeVar178.y ), mix( mix( ( nodeVar773 + nodeVar776 ), ( nodeVar781 + nodeVar784 ), nodeVar178.x ), mix( ( nodeVar789 + nodeVar792 ), ( nodeVar797 + nodeVar800 ), nodeVar178.x ), nodeVar178.y ), nodeVar178.z ) * 0.5 ) ) + ( mix( mix( mix( ( nodeVar805 + nodeVar808 ), ( nodeVar813 + nodeVar816 ), nodeVar213.x ), mix( ( nodeVar821 + nodeVar824 ), ( nodeVar829 + nodeVar832 ), nodeVar213.x ), nodeVar213.y ), mix( mix( ( nodeVar837 + nodeVar840 ), ( nodeVar845 + nodeVar848 ), nodeVar213.x ), mix( ( nodeVar853 + nodeVar856 ), ( nodeVar861 + nodeVar864 ), nodeVar213.x ), nodeVar213.y ), nodeVar213.z ) * 0.25 ) ) + ( mix( mix( mix( ( nodeVar869 + nodeVar872 ), ( nodeVar877 + nodeVar880 ), nodeVar248.x ), mix( ( nodeVar885 + nodeVar888 ), ( nodeVar893 + nodeVar896 ), nodeVar248.x ), nodeVar248.y ), mix( mix( ( nodeVar901 + nodeVar904 ), ( nodeVar909 + nodeVar912 ), nodeVar248.x ), mix( ( nodeVar917 + nodeVar920 ), ( nodeVar925 + nodeVar928 ), nodeVar248.x ), nodeVar248.y ), nodeVar248.z ) * 0.125 ) ) + ( mix( mix( mix( ( nodeVar933 + nodeVar936 ), ( nodeVar941 + nodeVar944 ), nodeVar283.x ), mix( ( nodeVar949 + nodeVar952 ), ( nodeVar957 + nodeVar960 ), nodeVar283.x ), nodeVar283.y ), mix( mix( ( nodeVar965 + nodeVar968 ), ( nodeVar973 + nodeVar976 ), nodeVar283.x ), mix( ( nodeVar981 + nodeVar984 ), ( nodeVar989 + nodeVar992 ), nodeVar283.x ), nodeVar283.y ), nodeVar283.z ) * 0.0625 ) ) + ( mix( mix( mix( ( nodeVar997 + nodeVar1000 ), ( nodeVar1005 + nodeVar1008 ), nodeVar318.x ), mix( ( nodeVar1013 + nodeVar1016 ), ( nodeVar1021 + nodeVar1024 ), nodeVar318.x ), nodeVar318.y ), mix( mix( ( nodeVar1029 + nodeVar1032 ), ( nodeVar1037 + nodeVar1040 ), nodeVar318.x ), mix( ( nodeVar1045 + nodeVar1048 ), ( nodeVar1053 + nodeVar1056 ), nodeVar318.x ), nodeVar318.y ), nodeVar318.z ) * 0.03125 ) ) + ( mix( mix( mix( ( nodeVar1061 + nodeVar1064 ), ( nodeVar1069 + nodeVar1072 ), nodeVar353.x ), mix( ( nodeVar1077 + nodeVar1080 ), ( nodeVar1085 + nodeVar1088 ), nodeVar353.x ), nodeVar353.y ), mix( mix( ( nodeVar1093 + nodeVar1096 ), ( nodeVar1101 + nodeVar1104 ), nodeVar353.x ), mix( ( nodeVar1109 + nodeVar1112 ), ( nodeVar1117 + nodeVar1120 ), nodeVar353.x ), nodeVar353.y ), nodeVar353.z ) * 0.015625 ) ) / 0.984375 ) * 0.5 ) + 0.5 ) * 2.0 ) - 1.0 ) * 0.13 ) ) + -0.24 ), 0.0, 1.0 ), clamp( ( ( ( ( 0.0 + ( mix( mix( mix( ( nodeVar1125 + nodeVar1128 ), ( nodeVar1133 + nodeVar1136 ), nodeVar388.x ), mix( ( nodeVar1141 + nodeVar1144 ), ( nodeVar1149 + nodeVar1152 ), nodeVar388.x ), nodeVar388.y ), mix( mix( ( nodeVar1157 + nodeVar1160 ), ( nodeVar1165 + nodeVar1168 ), nodeVar388.x ), mix( ( nodeVar1173 + nodeVar1176 ), ( nodeVar1181 + nodeVar1184 ), nodeVar388.x ), nodeVar388.y ), nodeVar388.z ) * 0.5 ) ) / 0.5 ) * 0.5 ) + 0.5 ), 0.0, 1.0 ), 0.0, 1.0 ) );

	

}
