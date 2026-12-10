#pragma once
#include <stdint.h>

typedef struct jka_trace_s {
    float fraction, end[3], normal[3], distance;
    int32_t surface_flags, contents, entity, start_solid, all_solid;
} jka_trace;
typedef void (*jka_trace_fn)(void *, jka_trace *, const float *, const float *, const float *, const float *, int32_t, int32_t);
typedef int32_t (*jka_contents_fn)(void *, const float *, int32_t);
typedef struct jka_cmd_s {
    int32_t time, angles[3], buttons;
    uint8_t weapon, force_selection, inventory_selection, generic_command;
    int8_t forward, right, up;
} jka_cmd;
typedef struct jka_view_s {
    float origin[3], velocity[3], angles[3], mins[3], maxs[3];
    int32_t time, pm_type, flags, timer, ground_entity, view_height, bob_cycle;
    int32_t legs_anim, legs_timer, torso_anim, torso_timer;
    int32_t water_level, water_type, force_power, force_jump_level;
    int32_t event_sequence, events[2], event_parms[2];
    int32_t touch_count, touches[32];
    int32_t delta_angles[3], health, active_powers, rage_recovery;
    int32_t armor, max_health, force_power_max, weapon, ammo;
    /* Host-only prediction metadata: the final PmoveSingle forced viewangles
     * through OpenJK PM_SetPMViewAngle. Not part of playerState_t/network state. */
    int32_t view_forced;
} jka_view;

/* Read-only presentation projection produced by OpenJK BG_PlayerStateToEntityState. */
typedef struct jka_entity_view_s {
    int32_t number, e_type, client_num;
    float origin[3], velocity[3], angles[3], speed, origin2[3];
    int32_t trickedentindex, trickedentindex2, trickedentindex3, trickedentindex4;
    int32_t force_frame, emplaced_owner, generic_enemy_index, active_force_pass, movement_dir;
    int32_t legs_anim, torso_anim, legs_flip, torso_flip, e_flags, e_flags2;
    int32_t saber_in_flight, saber_entity_num, saber_move, force_powers_active;
    int32_t bolt1, other_entity_num2, saber_holstered, event, event_parm;
    int32_t weapon, ground_entity_num, powerups, loop_sound, generic1;
    int32_t modelindex2, constant_light, is_jedi_master, time2, fireflag;
    int32_t held_by_client, rag_attach, model_scale, broken_limbs;
    int32_t has_look_target, look_target, custom_rgba[4], vehicle_num;
    /* PlayerState values used by OpenJK's CG_DrawActiveFrame camera decision. */
    int32_t pm_type, view_height, health, dead_yaw, team, zoom_mode;
    int32_t emplaced_index, force_hand_extend, falling_to_death;
} jka_entity_view;


/* Minimal entityState projection consumed by stock OpenJK BG_G2PlayerAngles. */
typedef struct jka_player_angle_entity_s {
    int32_t number, entity_type;
    float velocity[3];
    int32_t movement_dir, legs_anim, torso_anim, e_flags, weapon, ground_entity_num;
    int32_t force_frame, saber_move, vehicle_num, held_by_client, other_entity_num2;
} jka_player_angle_entity;

/* Persistent centity/clientInfo presentation state consumed and updated by
 * OpenJK BG_G2PlayerAngles / BG_SwingAngles / BG_UpdateLookAngles. */
typedef struct jka_player_angle_state_s {
    int32_t torso_yawing, torso_pitching, legs_yawing;
    float torso_yaw_angle, torso_pitch_angle, legs_yaw_angle;
    int32_t corr_time, look_time, super_smooth_time;
    float last_head_angles[3];
} jka_player_angle_state;

#define JKA_MAX_BONE_ANGLE_COMMANDS 16
#define JKA_BONE_NAME_CAP 64
typedef struct jka_bone_angle_command_s {
    char bone_name[JKA_BONE_NAME_CAP];
    float angles[3];
    int32_t flags, up, right, forward;
} jka_bone_angle_command;

typedef struct jka_player_angle_result_s {
    float legs_axis[9];
    float legs_angles[3];
    float tur_angles[3];
    int32_t command_count;
    jka_bone_angle_command commands[JKA_MAX_BONE_ANGLE_COMMANDS];
} jka_player_angle_result;

/* Per-saber gameplay metadata consumed by stock BG/Pmove. Rendering keeps
 * using the Rust asset/presentation path; this exists so the local authority
 * presents the same saberInfo_t state that a real OpenJK server/cgame owns. */
typedef struct jka_saber_movement_info_s {
    int32_t present;
    int32_t num_blades;
    int32_t styles_learned;
    int32_t styles_forbidden;
    int32_t saber_flags;
    float move_speed_scale;
    float anim_speed_scale;
    int32_t ready_anim;
    int32_t draw_anim;
    int32_t putaway_anim;
    /* Local authority only: reserve the first non-client entity slot as the
     * playerState ownership token. Network prediction keeps the snapshot's
     * saberEntityNum untouched. */
    int32_t owns_entity_slot;
    /* Local authority only (Cmd_SaberAttackCycle_f / ClientThink stance rules):
     * blade toggling limits and the stance used with one blade lit. */
    int32_t no_manual_deactivate, no_manual_deactivate2;
    int32_t blade_style2_start, single_blade_style;
} jka_saber_movement_info;

/* Server-provided Pmove configuration for CG_PredictPlayerState. */
typedef struct jka_predict_settings_s {
    int32_t pmove_fixed, pmove_msec, pmove_float, gametype;
    int32_t debug_melee, step_slide_fix, no_spec_move, tracemask, no_footsteps;
    int32_t server_mod, cinfo, jcinfo, jcinfo2, taystjk_info, dmflags, hook_pull, restricts, base_game, plugin_disable;
    uint32_t legacy_fixes;
    /* EV_PRIVATE_DUEL eventParm for the locally predicted client: 1=NF, 2=FF.
     * 0 is unset/ended; other positive values are jaPRO gun duels. */
    int32_t duel_client, duel_type;
    int32_t roll_debug; /* live cg_predictionDebug; no logging inside Pmove */
    int32_t fighter_alt_control; /* CVAR_SYSTEMINFO bg_fighterAltControl */
} jka_predict_settings;

typedef struct jka_roll_debug_s {
    int32_t queries, roll_queries, mode, client_num, duel_type, duel_in_progress;
    int32_t command_time, legs_anim;
} jka_roll_debug;

typedef struct jka_prediction_entity_s {
    int32_t number, entity_type, model_index, bolt1, trajectory_type;
    float origin[3], velocity[3], angular_velocity[3];
    int32_t legs_anim, torso_anim, saber_move;
    /* BSP map classname classification, not inferred from trajectory.
       0 = unknown; 1 = func_train; 2 = race pass-through door/plat. */
    int32_t mover_class;
    /* entityState_t.solid, e.g. SOLID_BMODEL for inline brush models. */
    int32_t solid;
    /* currentState fields BG reads through PM_BGEntForNum (NPC bounce,
     * vehicle/rider relations) and the CG_PredictPlayerState cgSendPS copy. */
    int32_t npc_class, vehicle_num, owner, client_num;
    int32_t legs_flip, torso_flip, force_frame;
} jka_prediction_entity;

/* trap->FS_Open / FS_GetFileList for the cgame's vehicle reads. The data
 * pointer must stay valid until the native call that requested it returns. */
typedef int32_t (*jka_file_fn)(void *, const char *, const uint8_t **, int32_t *);
typedef int32_t (*jka_list_fn)(void *, const char *, const char *, char *, int32_t);

/* The ridden vehicle's centity, apart from its snapshot entityState_t. */
typedef struct jka_vehicle_setup_s {
    int32_t piloting;       /* CG_Piloting(m_iVehicleNum) for the predicted client */
    int32_t driver_valid;   /* the vehicle has a posed Ghoul2 instance with "*driver" */
    float driver_bolt[3];   /* "*driver" in model space for angles {0, yaw, 0}, scaled */
    float model_scale[3];   /* centity_t::modelScale */
    float cam_pos[3];       /* CG_GetVehicleCamPos: previous cg.refdef.vieworg */
    int32_t cg_time;        /* BG_GetTime: cg.time */
    char name[64];          /* CS_MODELS string without the leading '$' */
} jka_vehicle_setup;

/* One effect (kind 1, FX_PlayEffectID) or sound (kind 2, S_StartSound)
 * request made by BG during predicted Pmove. Handles name registrations:
 * jka_host_effect_name / jka_host_sound_name. */
/* vehicleInfo_t fields the cgame vehicle HUD (CG_DrawVehicleHud) reads.
 * Image fields are registered-shader handles: jka_host_shader_name. */
typedef struct jka_vehicle_hud_info_s {
    int32_t type, hide_rider, shields, armor, turbo_recharge;
    float speed_max;
    int32_t weapon_id[2], weapon_ammo_max[2], weapon_linkable[2];
    int32_t dmg_frame, dmg_shield, dmg_background;
    int32_t icon_front, icon_back, icon_left, icon_right;
    int32_t crosshair_shader;
    float height;
    int32_t max_passengers;
    int32_t turret_ammo_max[2], turret_passenger[2], turret_muzzles[2][2];
} jka_vehicle_hud_info;

typedef struct jka_vehicle_event_s {
    int32_t kind, handle, entity, channel, has_origin;
    float origin[3], dir[3];
} jka_vehicle_event;

/* Read-only OpenJK presentation queries used by the Rust CGame renderer. */
int jka_saber_move_trail_length(int move);
int jka_super_break_win_anim(int anim);
