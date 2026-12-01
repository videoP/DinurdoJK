/* Generated from crates/jka-protocol/src/player_fields.rs (stock protocol-26
 * playerStateFields order). Each entry is the 4-byte playerState_t slot that
 * MSG_ReadDeltaPlayerstate writes through *(int *). Regenerate if the schema changes. */
static const size_t jka_ps_field_offsets[] = {
    offsetof(playerState_t, commandTime), /* 32 bits */
    offsetof(playerState_t, origin[1]), /* 0 bits */
    offsetof(playerState_t, origin[0]), /* 0 bits */
    offsetof(playerState_t, viewangles[1]), /* 0 bits */
    offsetof(playerState_t, viewangles[0]), /* 0 bits */
    offsetof(playerState_t, origin[2]), /* 0 bits */
    offsetof(playerState_t, velocity[0]), /* 0 bits */
    offsetof(playerState_t, velocity[1]), /* 0 bits */
    offsetof(playerState_t, velocity[2]), /* 0 bits */
    offsetof(playerState_t, bobCycle), /* 8 bits */
    offsetof(playerState_t, weaponTime), /* -16 bits */
    offsetof(playerState_t, delta_angles[1]), /* 16 bits */
    offsetof(playerState_t, speed), /* 0 bits */
    offsetof(playerState_t, legsAnim), /* 16 bits */
    offsetof(playerState_t, delta_angles[0]), /* 16 bits */
    offsetof(playerState_t, torsoAnim), /* 16 bits */
    offsetof(playerState_t, groundEntityNum), /* 10 bits */
    offsetof(playerState_t, eFlags), /* 32 bits */
    offsetof(playerState_t, fd.forcePower), /* 8 bits */
    offsetof(playerState_t, eventSequence), /* 16 bits */
    offsetof(playerState_t, torsoTimer), /* 16 bits */
    offsetof(playerState_t, legsTimer), /* 16 bits */
    offsetof(playerState_t, viewheight), /* -8 bits */
    offsetof(playerState_t, fd.saberAnimLevel), /* 4 bits */
    offsetof(playerState_t, rocketLockIndex), /* 10 bits */
    offsetof(playerState_t, fd.saberDrawAnimLevel), /* 4 bits */
    offsetof(playerState_t, genericEnemyIndex), /* 32 bits */
    offsetof(playerState_t, events[0]), /* 10 bits */
    offsetof(playerState_t, events[1]), /* 10 bits */
    offsetof(playerState_t, customRGBA[0]), /* 8 bits */
    offsetof(playerState_t, movementDir), /* 4 bits */
    offsetof(playerState_t, saberEntityNum), /* 10 bits */
    offsetof(playerState_t, customRGBA[3]), /* 8 bits */
    offsetof(playerState_t, weaponstate), /* 4 bits */
    offsetof(playerState_t, saberMove), /* 32 bits */
    offsetof(playerState_t, standheight), /* 10 bits */
    offsetof(playerState_t, crouchheight), /* 10 bits */
    offsetof(playerState_t, basespeed), /* -16 bits */
    offsetof(playerState_t, pm_flags), /* 16 bits */
    offsetof(playerState_t, jetpackFuel), /* 8 bits */
    offsetof(playerState_t, cloakFuel), /* 8 bits */
    offsetof(playerState_t, pm_time), /* -16 bits */
    offsetof(playerState_t, customRGBA[1]), /* 8 bits */
    offsetof(playerState_t, clientNum), /* 10 bits */
    offsetof(playerState_t, duelIndex), /* 10 bits */
    offsetof(playerState_t, customRGBA[2]), /* 8 bits */
    offsetof(playerState_t, gravity), /* 16 bits */
    offsetof(playerState_t, weapon), /* 8 bits */
    offsetof(playerState_t, delta_angles[2]), /* 16 bits */
    offsetof(playerState_t, saberCanThrow), /* 1 bits */
    offsetof(playerState_t, viewangles[2]), /* 0 bits */
    offsetof(playerState_t, fd.forcePowersKnown), /* 32 bits */
    offsetof(playerState_t, fd.forcePowerLevel[FP_LEVITATION]), /* 2 bits */
    offsetof(playerState_t, fd.forcePowerDebounce[FP_LEVITATION]), /* 32 bits */
    offsetof(playerState_t, fd.forcePowerSelected), /* 8 bits */
    offsetof(playerState_t, torsoFlip), /* 1 bits */
    offsetof(playerState_t, externalEvent), /* 10 bits */
    offsetof(playerState_t, damageYaw), /* 8 bits */
    offsetof(playerState_t, damageCount), /* 8 bits */
    offsetof(playerState_t, inAirAnim), /* 1 bits */
    offsetof(playerState_t, eventParms[1]), /* 8 bits */
    offsetof(playerState_t, fd.forceSide), /* 2 bits */
    offsetof(playerState_t, saberAttackChainCount), /* 4 bits */
    offsetof(playerState_t, pm_type), /* 8 bits */
    offsetof(playerState_t, externalEventParm), /* 8 bits */
    offsetof(playerState_t, eventParms[0]), /* -16 bits */
    offsetof(playerState_t, lookTarget), /* 10 bits */
    offsetof(playerState_t, weaponChargeSubtractTime), /* 32 bits */
    offsetof(playerState_t, weaponChargeTime), /* 32 bits */
    offsetof(playerState_t, legsFlip), /* 1 bits */
    offsetof(playerState_t, damageEvent), /* 8 bits */
    offsetof(playerState_t, rocketTargetTime), /* 32 bits */
    offsetof(playerState_t, activeForcePass), /* 6 bits */
    offsetof(playerState_t, electrifyTime), /* 32 bits */
    offsetof(playerState_t, fd.forceJumpZStart), /* 0 bits */
    offsetof(playerState_t, loopSound), /* 16 bits */
    offsetof(playerState_t, hasLookTarget), /* 1 bits */
    offsetof(playerState_t, saberBlocked), /* 8 bits */
    offsetof(playerState_t, damageType), /* 2 bits */
    offsetof(playerState_t, rocketLockTime), /* 32 bits */
    offsetof(playerState_t, forceHandExtend), /* 8 bits */
    offsetof(playerState_t, saberHolstered), /* 2 bits */
    offsetof(playerState_t, fd.forcePowersActive), /* 32 bits */
    offsetof(playerState_t, damagePitch), /* 8 bits */
    offsetof(playerState_t, m_iVehicleNum), /* 10 bits */
    offsetof(playerState_t, generic1), /* 8 bits */
    offsetof(playerState_t, jumppad_ent), /* 10 bits */
    offsetof(playerState_t, hasDetPackPlanted), /* 1 bits */
    offsetof(playerState_t, saberInFlight), /* 1 bits */
    offsetof(playerState_t, forceDodgeAnim), /* 16 bits */
    offsetof(playerState_t, zoomMode), /* 2 bits */
    offsetof(playerState_t, hackingTime), /* 32 bits */
    offsetof(playerState_t, zoomTime), /* 32 bits */
    offsetof(playerState_t, brokenLimbs), /* 8 bits */
    offsetof(playerState_t, zoomLocked), /* 1 bits */
    offsetof(playerState_t, zoomFov), /* 0 bits */
    offsetof(playerState_t, fd.forceRageRecoveryTime), /* 32 bits */
    offsetof(playerState_t, fallingToDeath), /* 32 bits */
    offsetof(playerState_t, fd.forceMindtrickTargetIndex), /* 16 bits */
    offsetof(playerState_t, fd.forceMindtrickTargetIndex2), /* 16 bits */
    offsetof(playerState_t, lastHitLoc[2]), /* 0 bits */
    offsetof(playerState_t, fd.forceMindtrickTargetIndex3), /* 16 bits */
    offsetof(playerState_t, lastHitLoc[0]), /* 0 bits */
    offsetof(playerState_t, eFlags2), /* 10 bits */
    offsetof(playerState_t, fd.forceMindtrickTargetIndex4), /* 16 bits */
    offsetof(playerState_t, lastHitLoc[1]), /* 0 bits */
    offsetof(playerState_t, fd.sentryDeployed), /* 1 bits */
    offsetof(playerState_t, saberLockTime), /* 32 bits */
    offsetof(playerState_t, saberLockFrame), /* 16 bits */
    offsetof(playerState_t, fd.forcePowerLevel[FP_SEE]), /* 2 bits */
    offsetof(playerState_t, saberLockEnemy), /* 10 bits */
    offsetof(playerState_t, fd.forceGripCripple), /* 1 bits */
    offsetof(playerState_t, emplacedIndex), /* 10 bits */
    offsetof(playerState_t, holocronBits), /* 32 bits */
    offsetof(playerState_t, isJediMaster), /* 1 bits */
    offsetof(playerState_t, forceRestricted), /* 1 bits */
    offsetof(playerState_t, trueJedi), /* 1 bits */
    offsetof(playerState_t, trueNonJedi), /* 1 bits */
    offsetof(playerState_t, duelTime), /* 32 bits */
    offsetof(playerState_t, duelInProgress), /* 1 bits */
    offsetof(playerState_t, saberLockAdvance), /* 1 bits */
    offsetof(playerState_t, heldByClient), /* 6 bits */
    offsetof(playerState_t, ragAttach), /* 10 bits */
    offsetof(playerState_t, iModelScale), /* 10 bits */
    offsetof(playerState_t, hackingBaseTime), /* 16 bits */
    offsetof(playerState_t, userInt1), /* 1 bits */
    offsetof(playerState_t, userInt2), /* 1 bits */
    offsetof(playerState_t, userInt3), /* 1 bits */
    offsetof(playerState_t, userFloat1), /* 1 bits */
    offsetof(playerState_t, userFloat2), /* 1 bits */
    offsetof(playerState_t, userFloat3), /* 1 bits */
    offsetof(playerState_t, userVec1[0]), /* 1 bits */
    offsetof(playerState_t, userVec1[1]), /* 1 bits */
    offsetof(playerState_t, userVec1[2]), /* 1 bits */
    offsetof(playerState_t, userVec2[0]), /* 1 bits */
    offsetof(playerState_t, userVec2[1]), /* 1 bits */
    offsetof(playerState_t, userVec2[2]), /* 1 bits */
};
#define JKA_PS_FIELD_COUNT 137

/* Generated from VEHICLE_ONLY_FIELDS: the optimized pilot/vehicle schemas'
 * playerState_t slots that the ordinary table does not carry (same order). */
static const size_t jka_ps_vehicle_field_offsets[] = {
    offsetof(playerState_t, moveDir[0]),
    offsetof(playerState_t, moveDir[1]),
    offsetof(playerState_t, moveDir[2]),
    offsetof(playerState_t, vehOrientation[0]),
    offsetof(playerState_t, vehOrientation[1]),
    offsetof(playerState_t, vehOrientation[2]),
    offsetof(playerState_t, vehTurnaroundTime),
    offsetof(playerState_t, vehWeaponsLinked),
    offsetof(playerState_t, hyperSpaceTime),
    offsetof(playerState_t, hyperSpaceAngles[1]),
    offsetof(playerState_t, vehBoarding),
    offsetof(playerState_t, vehTurnaroundIndex),
    offsetof(playerState_t, vehSurfaces),
    offsetof(playerState_t, hyperSpaceAngles[0]),
    offsetof(playerState_t, hyperSpaceAngles[2]),
};
#define JKA_PS_VEHICLE_FIELD_COUNT 15
