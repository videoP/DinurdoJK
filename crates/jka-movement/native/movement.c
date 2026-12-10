/* The host owns state and services for the pinned TaystJK BG/Pmove sources.
 * Server identity (Base, JA+, jaPRO) is runtime state in cgs, set from
 * jka_predict_settings; there is one native implementation for every server. */
#include "qcommon/q_shared.h"
#include "cgame/cg_local.h"
#include "game/bg_local.h"
#include "bridge.h"
#include <setjmp.h>
#include "taunt_cancel.h"
#include <stddef.h>
#include "ps_fields.inc"

/* Pure query: no Pmove globals, playerState mutations, or native lock needed. */
extern qboolean BG_FullBodyTauntAnim(int anim);
int jka_full_body_taunt(int torso_anim, int legs_anim) {
    return BG_FullBodyTauntAnim(torso_anim) && BG_FullBodyTauntAnim(legs_anim);
}
int jka_taunt_should_cancel(int torso_anim, int legs_anim, int buttons, int upmove) {
    return jka_full_body_taunt(torso_anim, legs_anim) && jka_taunt_cancel_input(buttons, upmove);
}
int jka_taunt_action_should_cancel(int buttons) {
    return jka_taunt_cancel_input(buttons, 0);
}

cgs_t cgs;
centity_t cg_entities[MAX_GENTITIES];
vmCvar_t bg_fighterAltControl;
static cgameImport_t imports;
cgameImport_t *trap = &imports;
cg_t cg;
vmCvar_t cp_pluginDisable, cg_jumpHeight, cg_legstuck, pmove_fixed;
int cg_dueltypes[MAX_CLIENTS];
static snapshot_t prediction_snapshot;
static playerState_t remote_players[MAX_GENTITIES];
static char legacy_fixes_string[32] = "0";
static uint32_t previous_legacy_fixes;
static int legacy_fixes_initialized;
static uint64_t next_entities_revision = 1;
static void configure_cgs(const jka_predict_settings *settings) {
    /* Server identity and native implementation are deliberately separate.
     * TaystJK uses this same BG/Pmove for Base, JA+ and jaPRO; the cgs values
     * select the exact compatibility branches inside the shared code. */
    switch (settings->server_mod) {
    case 1: cgs.serverMod = SVMOD_JAPRO; break;
    case 2: cgs.serverMod = SVMOD_JAPLUS; break;
    default: cgs.serverMod = SVMOD_BASEJKA; break;
    }
    cgs.gametype = settings->gametype;
    cgs.cinfo = settings->cinfo;
    cgs.jcinfo = settings->jcinfo;
    cgs.jcinfo2 = settings->jcinfo2;
    cgs.taystJKinfo = settings->taystjk_info;
    cgs.dmflags = settings->dmflags;
    cgs.hookpull = settings->hook_pull;
    cgs.restricts = settings->restricts;
    cgs.baseGame = settings->base_game ? qtrue : qfalse;
    cgs.legacyProtocol = qfalse;
    /* TaystJK GetFixRoll/GetFlipkick use this array, not jcinfo, for
     * jaPRO NF/FF duel overrides. Feed the real EV_PRIVATE_DUEL parameter.
     * Do not infer it from g_saberDuelSPDamage (not networked). */
    if (settings->duel_client >= 0 && settings->duel_client < MAX_CLIENTS) {
        cg_dueltypes[settings->duel_client] =
            settings->server_mod == 1 ? settings->duel_type : 0;
    }
    cp_pluginDisable.integer = settings->plugin_disable;
    /* BG_UnrestrainedPitchRoll / PM_UpdateViewAngles fighter controls. */
    bg_fighterAltControl.integer = settings->fighter_alt_control;
    pmove_fixed.integer = settings->pmove_fixed;
    cg.snap = &prediction_snapshot;
    if (!legacy_fixes_initialized || previous_legacy_fixes != settings->legacy_fixes) {
        snprintf(legacy_fixes_string, sizeof(legacy_fixes_string), "%u", settings->legacy_fixes);
        BG_FixSaberMoveData();
        BG_FixWeaponAttackAnim();
        previous_legacy_fixes = settings->legacy_fixes;
        legacy_fixes_initialized = 1;
    }
}
static jmp_buf error_target;
static char last_error[1024];
static const unsigned char *animation_file;
static int animation_length;
static jka_trace_fn trace_callback;
static jka_contents_fn contents_callback;
static void *callback_context;
int jka_contract(int index) {
    const int values[] = { sizeof(jka_cmd), sizeof(jka_trace), sizeof(jka_view), WP_SABER, PM_NOCLIP, PM_SPECTATOR,
        BUTTON_ATTACK, BUTTON_WALKING, BUTTON_ALT_ATTACK, ENTITYNUM_WORLD, ENTITYNUM_NONE, PMF_DUCKED, PMF_ROLLING, PMF_STUCK_TO_WALL,
        FP_SPEED, FP_RAGE, sizeof(jka_entity_view), sizeof(jka_player_angle_entity),
        sizeof(jka_player_angle_state), sizeof(jka_bone_angle_command), sizeof(jka_player_angle_result),
        sizeof(jka_saber_movement_info), sizeof(jka_predict_settings), sizeof(jka_prediction_entity), sizeof(jka_roll_debug),
        sizeof(jka_vehicle_setup), JKA_PS_VEHICLE_FIELD_COUNT, sizeof(jka_vehicle_event),
        sizeof(jka_vehicle_hud_info) };
    return index >= 0 && index < sizeof(values)/sizeof(values[0]) ? values[index] : -1;
}

static NORETURN void host_error(int level, const char *format, ...) {
    va_list args;
    va_start(args, format);
    vsnprintf(last_error, sizeof(last_error), format, args);
    va_end(args);
    longjmp(error_target, 1);
}
static void host_print(const char *format, ...) { (void)format; }
NORETURN_PTR void (*Com_Error)(int, const char *, ...) = host_error;
void (*Com_Printf)(const char *, ...) = host_print;

const char *CG_ConfigString(int index) {
    if (index == CS_LEGACY_FIXES) return legacy_fixes_string;
    return "0";
}
/* cg_view.c CG_GetVehicleCamPos: the previous frame's cg.refdef.vieworg,
 * supplied by the Rust camera with the vehicle setup. */
static const float *vehicle_cam_pos;
void CG_GetVehicleCamPos(vec3_t position) {
    if (vehicle_cam_pos) VectorCopy(vehicle_cam_pos, position);
    else VectorClear(position);
}
/* cg_main.c BG_GetTime: cg.time. */
int BG_GetTime(void) { return cg.time; }

/* trap->FS_* for the cgame's own reads: the stock humanoid animation.cfg,
 * plus (inside vehicle calls only) the VFS through the Rust file callbacks
 * for ext_data/vehicles, vehicle model headers and vehicle animation.cfg. */
static jka_file_fn file_callback;
static jka_list_fn list_callback;
static void *file_context;
typedef struct { const unsigned char *data; int length; int used; } host_file;
#define HOST_FILE_SLOTS 8
static host_file host_files[HOST_FILE_SLOTS];
static int animation_open(const char *name, fileHandle_t *handle, fsMode_t mode) {
    int slot;
    *handle = 0;
    if (mode != FS_READ) return -1;
    if (!strcmp(name, "models/players/_humanoid/animation.cfg")) {
        *handle = 1;
        return animation_length;
    }
    if (!file_callback) return -1;
    for (slot = 0; slot < HOST_FILE_SLOTS; ++slot) {
        const unsigned char *data = NULL;
        int32_t length = 0;
        if (host_files[slot].used) continue;
        if (!file_callback(file_context, name, &data, &length) || !data || length < 0) return -1;
        host_files[slot].data = data;
        host_files[slot].length = length;
        host_files[slot].used = 1;
        *handle = slot + 2;
        return length;
    }
    return -1;
}
static int animation_read(void *buffer, int length, fileHandle_t handle) {
    if (handle == 1) {
        if (length < 0 || length > animation_length) host_error(ERR_DROP, "Invalid animation read");
        memcpy(buffer, animation_file, length);
        return length;
    }
    if (handle < 2 || handle >= HOST_FILE_SLOTS + 2 || !host_files[handle - 2].used ||
        length < 0 || length > host_files[handle - 2].length)
        host_error(ERR_DROP, "Invalid host file read");
    memcpy(buffer, host_files[handle - 2].data, length);
    return length;
}
static void animation_close(fileHandle_t handle) {
    if (handle >= 2 && handle < HOST_FILE_SLOTS + 2) memset(&host_files[handle - 2], 0, sizeof(host_files[0]));
}
/* FS_GetFileList packing: NUL-separated names relative to the directory. */
static int host_file_list(const char *path, const char *extension, char *listbuf, int bufsize) {
    if (!list_callback || !listbuf || bufsize <= 0) return 0;
    return list_callback(file_context, path, extension, listbuf, bufsize);
}
static void begin_host_files(jka_file_fn read, jka_list_fn list, void *context) {
    file_callback = read; list_callback = list; file_context = context;
    memset(host_files, 0, sizeof(host_files));
}
static void end_host_files(void) {
    file_callback = NULL; list_callback = NULL; file_context = NULL;
    memset(host_files, 0, sizeof(host_files));
}
/* Renderer, sound and effect registration. Model/shader/skin handles have no
 * host meaning (the Rust renderer owns presentation). Effects and sounds keep
 * their registered names, because BG plays them from Pmove: the cgame branch
 * of PM_VehicleImpact (bg_slidemove.c) plays vehicleInfo iImpactFX on a hard
 * collision, and FighterNPC.c starts soundHyper. Both are VF_*_CLIENT fields
 * the server never registers, so only the predicting client presents them. */
#define HOST_NAMED_HANDLES 512
static char host_effect_names[HOST_NAMED_HANDLES][MAX_QPATH];
static int host_effect_count;
static char host_sound_names[HOST_NAMED_HANDLES][MAX_QPATH];
static int host_sound_count;
static int host_named_handle(char (*names)[MAX_QPATH], int *count, const char *name) {
    int i;
    if (!name || !name[0]) return 0;
    for (i = 0; i < *count; ++i)
        if (!Q_stricmp(names[i], name)) return i + 1;
    if (*count >= HOST_NAMED_HANDLES) return 0;
    Q_strncpyz(names[*count], name, MAX_QPATH);
    return ++*count;
}
static char host_shader_names[HOST_NAMED_HANDLES][MAX_QPATH];
static int host_shader_count;
static qhandle_t host_register_handle(const char *name) { (void)name; return 0; }
/* R_RegisterShader(NoMip): the vehicle HUD's radar/damage-indicator art. */
static qhandle_t host_register_shader(const char *name) {
    return host_named_handle(host_shader_names, &host_shader_count, name);
}
const char *jka_host_shader_name(int handle) {
    return handle > 0 && handle <= host_shader_count ? host_shader_names[handle - 1] : "";
}
static sfxHandle_t host_register_sound(const char *name) {
    return host_named_handle(host_sound_names, &host_sound_count, name);
}
static int host_register_effect(const char *name) {
    return host_named_handle(host_effect_names, &host_effect_count, name);
}
const char *jka_host_effect_name(int handle) {
    return handle > 0 && handle <= host_effect_count ? host_effect_names[handle - 1] : "";
}
const char *jka_host_sound_name(int handle) {
    return handle > 0 && handle <= host_sound_count ? host_sound_names[handle - 1] : "";
}
/* Requests BG makes during one predicting call, handed to the Rust presenters. */
static jka_vehicle_event *event_queue;
static int *event_queue_count;
static int event_queue_capacity;
static jka_vehicle_event *push_host_event(void) {
    jka_vehicle_event *event;
    if (!event_queue || *event_queue_count >= event_queue_capacity) return NULL;
    event = &event_queue[(*event_queue_count)++];
    memset(event, 0, sizeof(*event));
    return event;
}
static void host_start_sound(const vec3_t origin, int entnum, int channel, sfxHandle_t sfx) {
    jka_vehicle_event *event;
    if (sfx <= 0 || !(event = push_host_event())) return;
    event->kind = 2;
    event->handle = sfx;
    event->entity = entnum;
    event->channel = channel;
    if (origin) { event->has_origin = 1; VectorCopy(origin, event->origin); }
}
static void host_trap_print(const char *format, ...) { (void)format; }
static void host_play_effect_id(int id, vec3_t org, vec3_t fwd, int vol, int rad, qboolean isPortal) {
    jka_vehicle_event *event;
    (void)vol; (void)rad; (void)isPortal;
    if (id <= 0 || !(event = push_host_event())) return;
    event->kind = 1;
    event->handle = id;
    event->entity = ENTITYNUM_NONE;
    event->has_origin = 1;
    VectorCopy(org, event->origin);
    VectorCopy(fwd, event->dir);
}
static void host_malloc(void **p, int size) { *p = calloc(1, size); if (!*p) host_error(ERR_DROP, "Allocation failed"); }
static void host_free(void **p) { free(*p); *p = NULL; }
extern void Sys_SnapVector(float *v);

/* Use the engine's authoritative Sys_SnapVector for every pmove step.
 * Do not swap rounding implementations based on snapshot replay heuristics.
 */
static void host_snap_vector(float *v) { Sys_SnapVector(v); }

static void install_host_imports(void) {
    imports.FS_Open = animation_open;
    imports.FS_Read = animation_read;
    imports.FS_Close = animation_close;
    imports.FS_GetFileList = host_file_list;
    imports.TrueMalloc = host_malloc;
    imports.TrueFree = host_free;
    imports.SnapVector = host_snap_vector;
    imports.R_RegisterModel = host_register_handle;
    imports.R_RegisterShader = host_register_shader;
    imports.R_RegisterShaderNoMip = host_register_shader;
    imports.R_RegisterSkin = host_register_handle;
    imports.S_RegisterSound = host_register_sound;
    imports.FX_RegisterEffect = host_register_effect;
    imports.FX_PlayEffectID = host_play_effect_id;
    imports.S_StartSound = host_start_sound;
    imports.Print = host_trap_print;
}

/* Non-humanoid animation.cfg sets for vehicle skeletons. The cgame keeps them
 * in bgAllAnims from BG_Alloc; the host owns the storage instead, because
 * BG_InitAnimsets (reloading the humanoid set) clears bgAllAnims while the
 * movement contexts switch. Re-register the same slots after every clear. */
extern int bgNumAllAnims;
#define JKA_VEHICLE_ANIM_SLOTS 24
static struct {
    char path[MAX_QPATH];
    animation_t anims[MAX_TOTALANIMATIONS];
} vehicle_animsets[JKA_VEHICLE_ANIM_SLOTS];
static int vehicle_animset_count;
static void restore_vehicle_animsets(void) {
    int i;
    for (i = 2; i < MAX_ANIM_FILES; ++i) memset(&bgAllAnims[i], 0, sizeof(bgAllAnims[i]));
    for (i = 0; i < vehicle_animset_count; ++i) {
        bgAllAnims[2 + i].anims = vehicle_animsets[i].anims;
        Q_strncpyz(bgAllAnims[2 + i].filename, vehicle_animsets[i].path, sizeof(bgAllAnims[2 + i].filename));
    }
    bgNumAllAnims = 2 + vehicle_animset_count;
}

int jka_load_animations(const unsigned char *data, int length) {
    if (setjmp(error_target)) return 0;
    if (length <= 0 || length >= 59999) return 0;
    animation_file = data;
    animation_length = length;
    install_host_imports();
    BG_InitAnimsets();
    BGPAFtextLoaded = qfalse;
    if (BG_ParseAnimationFile("models/players/_humanoid/animation.cfg", bgHumanoidAnimations, qtrue) != 0)
        return 0;
    restore_vehicle_animsets();
    return 1;
}
const char *jka_movement_error(void) { return last_error; }
extern qboolean BG_SuperBreakWinAnim(int anim);

/* Read-only presentation queries from the exact vendored OpenJK gameplay data.
 * Keep saber trail timing/animation classification owned by the stock C tables
 * instead of copying those tables into the Rust renderer. */
int jka_saber_move_trail_length(int move) {
    if (move < LS_NONE || move >= LS_MOVE_MAX) return 0;
    return (int)saberMoveData[move].trailLength;
}
int jka_super_break_win_anim(int anim) {
    return BG_SuperBreakWinAnim(anim) ? 1 : 0;
}

typedef struct jka_player_s {
    playerState_t ps;
    pmove_t move;
    pmove_t move_vehicle; /* cg_vehPmove */
    /* gclient_t state needed by the lightweight local-server generic-command
     * path. These are intentionally server-side and are not transmitted. */
    int last_generic_cmd;
    int last_generic_cmd_time;
    int saber_cycle_queue;
    /* Last single-saber stance (sess.saberLevel): restored when the loadout
     * changes from dual/staff back to a single saber. */
    int saber_single_level;
    /* Per-player saberInfo_t state. Keep this on the player object rather than
     * permanently in global cgs.clientinfo so local and remote prediction
     * cannot contaminate each other through the _CGAME OpenJK host. */
    saberInfo_t saber[2];
    qboolean saber_present[2];
    /* Host-only presentation metadata. This deliberately does not live in
     * playerState_t because OpenJK does not network this fact. */
    qboolean view_forced;
    /* *l_leg_foot / *r_leg_foot bolt positions in Ghoul2 model space, taken from
     * the presenter's current pose. Stands in for pmove_t::ghoul2 so
     * PM_AdjustStandAnimForSlope (leg dangle) runs during prediction. */
    qboolean foot_valid;
    float foot_bolt[2][3];
    /* Last settings from jka_player_configure/jka_player_predict; the local
     * authority steps with these (zeroed-out defaults from jka_player_new). */
    jka_predict_settings settings;
    int local_force_jump_slope_fix;
    jka_roll_debug roll_debug;
    jka_prediction_entity entities[MAX_GENTITIES];
    int entity_count;
    uint64_t entities_revision;
    /* TaystJK CG_PredictPlayerState vehicle path: the ridden vehicle's
     * centity (currentState, m_pVehicle, localAnimIndex, modelScale, ghoul2)
     * and cg.predictedVehicleState. Keep it on the player object, not in
     * cg_entities, so the network and local hosts cannot share it. */
    struct {
        qboolean active;          /* ps.m_iVehicleNum names this entity */
        qboolean created;         /* vehicle_t exists for number/name/generation */
        qboolean piloting;        /* CG_Piloting: owner == predicted client */
        int number;
        char name[MAX_QPATH];     /* CS_MODELS vehicle type, '$' removed */
        int generation;           /* vehicle-extension load the object came from */
        int anim_index;           /* centity_t::localAnimIndex */
        entityState_t state;      /* centity_t::currentState from the snapshot */
        playerState_t ps;         /* cg.predictedVehicleState */
        Vehicle_t vehicle;        /* centity_t::m_pVehicle (persists like the cgame object) */
        vec3_t model_scale;
        qboolean driver_valid;    /* veh->ghoul2 stand-in: "*driver" known */
        float driver_bolt[3];
        vec3_t cam_pos;           /* CG_GetVehicleCamPos: cg.refdef.vieworg */
        int cg_time;              /* BG_GetTime: cg.time */
        /* CG_PredictPlayerState binds m_vOrientation to the predicted vps on
         * the first vehicle Pmove of a frame and restores it in revertES. */
        qboolean orientation_bound;
        /* trap->GetUserCmd(cmdNum, &m_ucmd): the vehicle receives the raw
         * usercmd, not cg_pmove.cmd after the pmove_fixed rounding. */
        int raw_command_time;
    } veh;
    /* FX_PlayEffectID / S_StartSound requests from predicted Pmove, until
     * the Rust predictor takes them (jka_player_take_vehicle_events). */
    jka_vehicle_event events[32];
    int event_count;
} jka_player;

static jka_roll_debug *roll_tracking;
int jka_roll_debug_enabled;
/* Called with the value returned by the actual GetFixRoll branch. Never recompute it. */
void jka_pmove_record_roll(playerState_t *ps, int mode) {
    int rolling;
    if (!roll_tracking) return;
    if (ps->clientNum < 0 || ps->clientNum >= MAX_CLIENTS) return;
    ++roll_tracking->queries;
    rolling = BG_InRoll(ps, ps->legsAnim) || (ps->pm_flags & PMF_ROLLING);
    if (!rolling && roll_tracking->roll_queries) return;
    if (rolling) ++roll_tracking->roll_queries;
    roll_tracking->mode = mode;
    roll_tracking->client_num = ps->clientNum;
    roll_tracking->duel_type = cg_dueltypes[ps->clientNum];
    roll_tracking->duel_in_progress = ps->duelInProgress;
    roll_tracking->command_time = ps->commandTime;
    roll_tracking->legs_anim = ps->legsAnim;
}
void jka_player_roll_debug(const void *player, jka_roll_debug *out) {
    const jka_player *p = player;
    memset(out, 0, sizeof(*out));
    if (p->settings.roll_debug) *out = p->roll_debug;
}

/* PM_SetPMViewAngle is OpenJK's authoritative "pmove owns the view" path.
 * Pmove may split one command into several PmoveSingle calls, so reset at the
 * start of every single step. The value left after Pmove returns therefore
 * describes the final step rather than OR-ing stale state from an earlier one. */
static playerState_t *view_tracking_ps;
static qboolean view_forced_for_current_single;

void jka_pmove_begin_view_tracking(playerState_t *ps) {
    if (ps == view_tracking_ps)
        view_forced_for_current_single = qfalse;
}

void jka_pmove_note_forced_view(playerState_t *ps) {
    if (ps == view_tracking_ps)
        view_forced_for_current_single = qtrue;
}

static void begin_pmove_view_tracking(playerState_t *ps) {
    view_tracking_ps = ps;
    view_forced_for_current_single = qfalse;
}

static qboolean end_pmove_view_tracking(void) {
    qboolean forced = view_forced_for_current_single;
    view_tracking_ps = NULL;
    view_forced_for_current_single = qfalse;
    return forced;
}

int jka_player_set_entities(void *player, const jka_prediction_entity *entities, int count) {
    jka_player *p = player;
    int i;
    if (count < 0 || count > MAX_GENTITIES) return 0;
    for (i = 0; i < count; ++i)
        if (entities[i].number < 0 || entities[i].number >= MAX_GENTITIES) return 0;
    memcpy(p->entities, entities, count * sizeof(*entities));
    p->entity_count = count;
    p->entities_revision = next_entities_revision++;
    return 1;
}

/* CG_ClipMoveToEntities' JAPRO prediction rules. PointContents deliberately
 * retains all inline models, as in the reference. */
int jka_player_clip_entity(const void *player, const jka_prediction_entity *ent) {
    const playerState_t *ps = &((const jka_player *)player)->ps;
    if (ent->entity_type == ET_SPECIAL && ent->model_index == HI_SHIELD) return 0;
    if (ps->duelInProgress) {
        if (ent->number != ps->duelIndex && ent->entity_type != ET_MOVER) return 0;
    } else {
        if (ent->bolt1 && ent->entity_type == ET_PLAYER) return 0;
        if (((const jka_player *)player)->settings.server_mod == 1 /* jaPRO */ && ps->stats[STAT_RACEMODE]) {
            /* A jaPRO server may still collide with moving func_train brushes.
             * Do not discard a server-solid ET_MOVER during prediction. */
            if (ent->entity_type != ET_MOVER) return 0;
            /* TaystJK trDelta filtering is only a fallback when BSP
             * classname is unknown; it confuses trains with race doors. */
            if (ent->mover_class == 1) return 1; /* func_train remains solid */
            if (ent->mover_class == 2) return 0; /* func_door / func_plat */
            if (ent->trajectory_type != TR_SINE &&
                (VectorLengthSquared(ent->velocity) || VectorLengthSquared(ent->angular_velocity))) return 0;
        }
    }
    return 1;
}

static void install_prediction_entities(const jka_player *p) {
    static const jka_player *installed_player;
    static uint64_t installed_revision;
    static int installed_numbers[MAX_GENTITIES + 1];
    static int installed_count;
    int i;
    if (installed_player == p && installed_revision == p->entities_revision) return;
    /* Reference CG_PredictPlayerState installs remote state once per replay,
     * not once per command. Clear only entries touched by the previous host. */
    for (i = 0; i < installed_count; ++i)
        memset(&cg_entities[installed_numbers[i]], 0, sizeof(cg_entities[0]));
    installed_count = 0;
    /* Duel type is connection state, not an entity state. Clearing it
     * when the visible entity list changes destroys the NF/FF override. */
    for (i = 0; i < p->entity_count; ++i) {
        const jka_prediction_entity *ent = &p->entities[i];
        playerState_t *ps = &remote_players[ent->number];
        centity_t *cent = &cg_entities[ent->number];
        installed_numbers[installed_count++] = ent->number;
        memset(ps, 0, sizeof(*ps));
        cent->currentState.number = ent->number;
        cent->currentState.eType = ent->entity_type;
        /* TaystJK's PM_CheckJump distinguishes brush contact using s.solid.
         * Preserve the wire value instead of classifying every traced mover
         * as a non-brush entity (which permits invalid wallruns). */
        cent->currentState.solid = ent->solid;
        cent->currentState.bolt1 = ent->bolt1;
        cent->currentState.NPC_class = ent->npc_class;
        cent->currentState.m_iVehicleNum = ent->vehicle_num;
        cent->currentState.owner = ent->owner;
        cent->currentState.clientNum = ent->client_num;
        if (ent->entity_type != ET_PLAYER && ent->entity_type != ET_NPC) continue;
        /* CG_PredictPlayerState's cgSendPS copy of currentState. */
        VectorCopy(ent->origin, ps->origin);
        VectorCopy(ent->velocity, ps->velocity);
        ps->saberLockFrame = ent->force_frame;
        ps->clientNum = ent->client_num;
        ps->legsAnim = ent->legs_anim;
        ps->torsoAnim = ent->torso_anim;
        ps->legsFlip = ent->legs_flip;
        ps->torsoFlip = ent->torso_flip;
        ps->saberMove = ent->saber_move;
        cent->playerState = ps;
    }
    if (p->ps.clientNum >= 0 && p->ps.clientNum < MAX_CLIENTS)
        installed_numbers[installed_count++] = p->ps.clientNum;
    installed_player = p;
    installed_revision = p->entities_revision;
}
extern stringID_table_t animTable[MAX_ANIMATIONS+1];
const char *jka_animation_name(int index) { return GetStringForID(animTable, index); }
void jka_player_jump_level(void *player, int level) {
    ((jka_player *)player)->ps.fd.forcePowerLevel[FP_LEVITATION] = level;
}
void jka_player_knockback(void *player, const float *velocity, int duration) {
    playerState_t *ps = &((jka_player *)player)->ps;
    VectorCopy(velocity, ps->velocity);
    ps->pm_time = duration;
    ps->pm_flags |= PMF_TIME_KNOCKBACK;
}
/* OpenJK codemp/game/g_misc.c TeleportPlayer(player, origin, angles, speed)
 * for the playerState_t owned by this host. The caller supplies the full
 * view angles (setviewpos passes pitch 0 and roll 0). SetClientViewAngle
 * stores delta_angles relative to the client's usercmd angles; the Rust host
 * rebases its usercmd accumulator on the new viewangles afterwards, so a
 * zero delta is the same final state. Temp events and G_KillBox belong to
 * the game module and have no equivalent in this single-client host. */
void jka_player_teleport(void *player, const float *origin, const float *angles, int speed) {
    playerState_t *ps = &((jka_player *)player)->ps;
    VectorCopy(origin, ps->origin);
    ps->origin[2] += 1;
    AngleVectors(angles, ps->velocity, NULL, NULL);
    VectorScale(ps->velocity, speed ? speed : 400, ps->velocity);
    ps->pm_time = 160;
    ps->pm_flags |= PMF_TIME_KNOCKBACK;
    ps->delta_angles[0] = 0;
    ps->delta_angles[1] = 0;
    ps->delta_angles[2] = 0;
    VectorCopy(angles, ps->viewangles);
    ps->eFlags ^= EF_TELEPORT_BIT;
}
void jka_player_set_noclip(void *player, int enabled) {
    playerState_t *ps = &((jka_player *)player)->ps;
    if (enabled) {
        if (ps->pm_type == PM_NORMAL || ps->pm_type == PM_NOCLIP)
            ps->pm_type = PM_NOCLIP;
    } else if (ps->pm_type == PM_NOCLIP) {
        ps->pm_type = PM_NORMAL;
    }
}

/* Effective playerState result of OpenJK codemp/game/g_cmds.c G_Give(..., "all", ...).
 * The real game module also owns gentity_t::health; this lightweight host has
 * only playerState_t, so STAT_HEALTH is updated directly to the value that
 * ClientThink would publish back to ps after G_Give changes ent->health. */
void jka_player_give_all(void *player) {
    playerState_t *ps = &((jka_player *)player)->ps;
    int i;
    for (i = 0; i < HI_NUM_HOLDABLE; i++)
        ps->stats[STAT_HOLDABLE_ITEMS] |= (1 << i);
    ps->stats[STAT_HEALTH] = ps->stats[STAT_MAX_HEALTH];
    ps->stats[STAT_ARMOR] = ps->stats[STAT_MAX_HEALTH];
    ps->fd.forcePower = ps->fd.forcePowerMax;
    ps->stats[STAT_WEAPONS] = (1 << (LAST_USEABLE_WEAPON + 1)) - (1 << WP_NONE);
    for (i = AMMO_BLASTER; i < AMMO_MAX; i++)
        ps->ammo[i] = 999;
}

static void copy_saber_movement_info(saberInfo_t *out, const jka_saber_movement_info *info) {
    memset(out, 0, sizeof(*out));
    if (!info || !info->present)
        return;

    /* BG_MySaber treats a non-empty model as ownership. The actual hilt model
     * remains renderer-owned; the native movement host only needs an equipped
     * saberInfo_t with the gameplay fields below. */
    Q_strncpyz(out->model, DEFAULT_SABER_MODEL, sizeof(out->model));
    out->numBlades = info->num_blades;
    out->stylesLearned = info->styles_learned;
    out->stylesForbidden = info->styles_forbidden;
    out->saberFlags = info->saber_flags;
    out->moveSpeedScale = info->move_speed_scale;
    out->animSpeedScale = info->anim_speed_scale;
    out->readyAnim = info->ready_anim;
    out->drawAnim = info->draw_anim;
    out->putawayAnim = info->putaway_anim;
    out->bladeStyle2Start = info->blade_style2_start;
    out->singleBladeStyle = (saber_styles_t)info->single_blade_style;
    if (info->no_manual_deactivate)
        out->saberFlags2 |= SFL2_NO_MANUAL_DEACTIVATE;
    if (info->no_manual_deactivate2)
        out->saberFlags2 |= SFL2_NO_MANUAL_DEACTIVATE2;
    out->kataMove = LS_INVALID;
    out->lungeAtkMove = LS_INVALID;
    out->jumpAtkUpMove = LS_INVALID;
    out->jumpAtkFwdMove = LS_INVALID;
    out->jumpAtkBackMove = LS_INVALID;
    out->jumpAtkRightMove = LS_INVALID;
    out->jumpAtkLeftMove = LS_INVALID;
}

/* --- Local-authority saber stance rules ------------------------------------
 * The local server has no gentity/gclient, so the game-side pieces that decide
 * fd.saberAnimLevel / saberHolstered are ported here against the same
 * saberInfo_t data Pmove sees. Sources: bg_saberLoad.c (WP_UseFirstValidSaberStyle,
 * WP_SaberStyleValidForSaber, WP_SaberCanTurnOffSomeBlades), g_cmds.c
 * (Cmd_SaberAttackCycle_f), g_active.c (ClientThink_real stance block) and
 * w_saber.c (WP_SaberPositionUpdate queue handling). The toggle sounds
 * (G_Sound soundOn/soundOff) need the local server's sound-event path. */
static qboolean local_saber_can_turn_off_some_blades(const saberInfo_t *saber) {
    if (saber->bladeStyle2Start > 0 && saber->numBlades > saber->bladeStyle2Start) {
        if ((saber->saberFlags2 & SFL2_NO_MANUAL_DEACTIVATE) &&
            (saber->saberFlags2 & SFL2_NO_MANUAL_DEACTIVATE2))
            return qfalse;
    } else if (saber->saberFlags2 & SFL2_NO_MANUAL_DEACTIVATE) {
        return qfalse;
    }
    return qtrue;
}

static void local_saber_active(const saberInfo_t *saber1, const saberInfo_t *saber2,
                               int holstered, qboolean *saber1_active, qboolean *saber2_active) {
    *saber1_active = *saber2_active = qfalse;
    if (saber2->model[0]) { /* dual */
        if (holstered > 1) {
            *saber1_active = *saber2_active = qfalse;
        } else if (holstered > 0) {
            *saber1_active = qtrue;
        } else {
            *saber1_active = *saber2_active = qtrue;
        }
    } else if (!saber1->model[0]) {
        *saber1_active = qfalse;
    } else if (saber1->numBlades > 1) { /* staff */
        *saber1_active = holstered > 1 ? qfalse : qtrue;
    } else { /* single */
        *saber1_active = holstered ? qfalse : qtrue;
    }
}

static qboolean local_saber_style_valid(const saberInfo_t *saber1, const saberInfo_t *saber2,
                                        int holstered, int level) {
    qboolean saber1_active, saber2_active;
    const qboolean dual = saber2->model[0] ? qtrue : qfalse;
    local_saber_active(saber1, saber2, holstered, &saber1_active, &saber2_active);

    if (saber1_active && saber1->model[0] && saber1->stylesForbidden &&
        (saber1->stylesForbidden & (1 << level)))
        return qfalse;
    if (dual && saber2_active) {
        if (saber2->stylesForbidden && (saber2->stylesForbidden & (1 << level)))
            return qfalse;
        /* Two sabers: only dual, or tavion when both learned it, are allowed. */
        if (level != SS_DUAL) {
            if (level != SS_TAVION)
                return qfalse;
            if (!(saber1_active && (saber1->stylesLearned & (1 << SS_TAVION))) ||
                !(saber2->stylesLearned & (1 << SS_TAVION)))
                return qfalse;
        }
    }
    return qtrue;
}

static void local_saber_use_first_valid_style(const saberInfo_t *saber1, const saberInfo_t *saber2,
                                              int holstered, int *level) {
    qboolean saber1_active, saber2_active, style_invalid = qfalse;
    const qboolean dual = saber2->model[0] ? qtrue : qfalse;
    int valid = (1 << SS_NUM_SABER_STYLES) - 2; /* mask off 1 << SS_NONE */
    int style;
    local_saber_active(saber1, saber2, holstered, &saber1_active, &saber2_active);

    if (saber1_active && saber1->model[0] && saber1->stylesForbidden &&
        (saber1->stylesForbidden & (1 << *level))) {
        style_invalid = qtrue;
        valid &= ~saber1->stylesForbidden;
    }
    if (dual && saber2_active && saber2->stylesForbidden &&
        (saber2->stylesForbidden & (1 << *level))) {
        style_invalid = qtrue;
        valid &= ~saber2->stylesForbidden;
    }
    if (!valid || !style_invalid)
        return;
    for (style = SS_FAST; style < SS_NUM_SABER_STYLES; ++style) {
        if (valid & (1 << style)) {
            *level = style;
            return;
        }
    }
}

/* OpenJK Cmd_ToggleSaber_f, reached from GENCMD_SABERSWITCH (weapon 1 while
 * the saber is already selected). The real game knocks a thrown saber down;
 * the lightweight authority has no gentity for that game-side operation, so a
 * saber in flight remains untouched. The ordinary idle holster/unholster path
 * is otherwise kept verbatim: saberHolstered 0/1 -> 2, 2 -> 0, with the stock
 * 400 ms post-holster weapon lockout. */
static void local_toggle_saber(jka_player *p) {
    playerState_t *ps = &p->ps;
    const int now = ps->commandTime;

    if (ps->fd.forceGripCripple && ps->saberHolstered)
        return;
    if (ps->saberInFlight)
        return;
    if (ps->forceHandExtend != HANDEXTEND_NONE)
        return;
    if (ps->weapon != WP_SABER)
        return;
    if (ps->duelTime >= now)
        return;
    if (ps->saberLockTime >= now)
        return;
    if (ps->weaponTime >= 1)
        return;

    if (ps->saberHolstered == 2) {
        ps->saberHolstered = 0;
    } else {
        ps->saberHolstered = 2;
        ps->weaponTime = 400;
    }
}

/* Cmd_SaberAttackCycle_f. Blade on/off toggling and stance changes are applied
 * immediately when idle; a swing in progress queues the new stance instead so
 * chaining is not reinterpreted halfway through the move. */
static void local_set_or_queue_saber_style(jka_player *p, int level) {
    if (p->ps.weaponTime <= 0)
        p->ps.fd.saberAnimLevel = level;
    else
        p->saber_cycle_queue = level;
}

static void local_saber_attack_cycle(jka_player *p) {
    playerState_t *ps = &p->ps;
    saberInfo_t *saber1 = &p->saber[0];
    saberInfo_t *saber2 = &p->saber[1];
    int select_level = 0;

    if (ps->stats[STAT_HEALTH] <= 0 || ps->pm_type != PM_NORMAL || ps->weapon != WP_SABER)
        return;

    if (saber1->model[0] && saber2->model[0]) { /* no style cycling for akimbo */
        if (local_saber_can_turn_off_some_blades(saber2)) {
            if (ps->saberHolstered == 1) { /* unholster the second saber */
                ps->saberHolstered = 0;
                ps->fd.saberAnimLevel = SS_DUAL;
            } else if (ps->saberHolstered == 0) {
                if ((saber2->saberFlags2 & SFL2_NO_MANUAL_DEACTIVATE) ||
                    (saber2->bladeStyle2Start > 0 &&
                     (saber2->saberFlags2 & SFL2_NO_MANUAL_DEACTIVATE2))) {
                    /* can't turn it off manually */
                } else {
                    ps->saberHolstered = 1;
                    ps->fd.saberAnimLevel = SS_FAST;
                }
            }
            return;
        }
    } else if (saber1->numBlades > 1 && local_saber_can_turn_off_some_blades(saber1)) {
        /* staff: toggle the second blade set */
        if (ps->saberHolstered == 1) {
            if (ps->saberInFlight) /* can't relight it while it's in the air */
                return;
            ps->saberHolstered = 0;
            if (saber1->stylesForbidden) { /* have a style we have to use */
                local_saber_use_first_valid_style(saber1, saber2, ps->saberHolstered, &select_level);
                local_set_or_queue_saber_style(p, select_level);
            }
        } else if (ps->saberHolstered == 0) {
            if ((saber1->saberFlags2 & SFL2_NO_MANUAL_DEACTIVATE) ||
                (saber1->bladeStyle2Start > 0 &&
                 (saber1->saberFlags2 & SFL2_NO_MANUAL_DEACTIVATE2))) {
                /* can't turn it off manually */
            } else {
                ps->saberHolstered = 1;
                if (saber1->singleBladeStyle != SS_NONE)
                    local_set_or_queue_saber_style(p, saber1->singleBladeStyle);
            }
        }
        return;
    }

    select_level = p->saber_cycle_queue ? p->saber_cycle_queue : ps->fd.saberAnimLevel;
    select_level++;
    if (select_level > ps->fd.forcePowerLevel[FP_SABER_OFFENSE])
        select_level = FORCE_LEVEL_1;
    local_saber_use_first_valid_style(saber1, saber2, ps->saberHolstered, &select_level);

    if (ps->weaponTime <= 0) {
        ps->fd.saberAnimLevelBase = ps->fd.saberAnimLevel = select_level;
    } else {
        ps->fd.saberAnimLevelBase = p->saber_cycle_queue = select_level;
    }
    if (select_level >= SS_FAST && select_level <= SS_STRONG)
        p->saber_single_level = select_level;
}

/* WP_SaberPositionUpdate: the HUD-facing draw level tracks the queued style
 * immediately, even while a swing keeps fd.saberAnimLevel deferred. The queue
 * is applied as soon as the player is no longer busy. */
static void local_apply_queued_saber_style(jka_player *p) {
    p->ps.fd.saberDrawAnimLevel = p->saber_cycle_queue ? p->saber_cycle_queue : p->ps.fd.saberAnimLevel;
    if (p->saber_cycle_queue && (p->ps.weaponTime <= 0 || p->ps.stats[STAT_HEALTH] < 1)) {
        p->ps.fd.saberAnimLevel = p->saber_cycle_queue;
        p->saber_cycle_queue = 0;
    }
}

/* ClientThink_real: keep saberAnimLevel/Base coherent with dual and staff
 * loadouts and with which blades are currently lit. Runs before Pmove, exactly
 * where the server does, so the stance Pmove reads is already settled. */
static void local_client_think_saber_style(jka_player *p) {
    playerState_t *ps = &p->ps;
    const saberInfo_t *saber1 = &p->saber[0];
    const saberInfo_t *saber2 = &p->saber[1];

    if (!saber1->model[0])
        return;

    if (saber2->model[0]) { /* with two sabers always use akimbo style */
        if (ps->saberHolstered == 1) {
            ps->fd.saberAnimLevelBase = SS_DUAL;
            ps->fd.saberAnimLevel = SS_FAST;
        } else if (!local_saber_style_valid(saber1, saber2, ps->saberHolstered, ps->fd.saberAnimLevel)) {
            ps->fd.saberAnimLevelBase = ps->fd.saberAnimLevel = SS_DUAL;
        }
        ps->fd.saberDrawAnimLevel = ps->fd.saberAnimLevel;
    } else {
        if (saber1->stylesLearned == (1 << SS_STAFF)) /* then *always* use the staff style */
            ps->fd.saberAnimLevelBase = SS_STAFF;
        if (ps->fd.saberAnimLevelBase == SS_STAFF) {
            if (ps->saberHolstered == 1 && saber1->singleBladeStyle != SS_NONE)
                ps->fd.saberAnimLevel = saber1->singleBladeStyle;
            else
                ps->fd.saberAnimLevel = SS_STAFF;
            ps->fd.saberDrawAnimLevel = ps->fd.saberAnimLevel;
        }
    }
    if (ps->fd.saberAnimLevel >= SS_FAST && ps->fd.saberAnimLevel <= SS_STRONG)
        p->saber_single_level = ps->fd.saberAnimLevel;
}

/* ClientSpawn / ClientUserinfoChanged "changedSaber": pick the stance that
 * belongs to a newly equipped loadout and make sure it is valid for it. */
static void local_saber_loadout_changed(jka_player *p) {
    playerState_t *ps = &p->ps;
    const saberInfo_t *saber1 = &p->saber[0];
    const saberInfo_t *saber2 = &p->saber[1];
    int level;

    if (!saber1->model[0])
        return;
    if (ps->fd.saberAnimLevel >= SS_FAST && ps->fd.saberAnimLevel <= SS_STRONG)
        p->saber_single_level = ps->fd.saberAnimLevel;
    if (ps->saberHolstered == 1) /* the old loadout's half-holstered state means nothing now */
        ps->saberHolstered = 0;
    p->saber_cycle_queue = 0;

    if (saber2->model[0]) { /* dual */
        ps->fd.saberAnimLevelBase = ps->fd.saberAnimLevel = ps->fd.saberDrawAnimLevel = SS_DUAL;
    } else if (saber1->saberFlags & SFL_TWO_HANDED) { /* staff */
        ps->fd.saberAnimLevel = ps->fd.saberDrawAnimLevel = SS_STAFF;
    } else {
        level = p->saber_single_level;
        if (level < SS_FAST) level = SS_FAST;
        if (level > SS_STRONG) level = SS_STRONG;
        if (level > ps->fd.forcePowerLevel[FP_SABER_OFFENSE])
            level = ps->fd.forcePowerLevel[FP_SABER_OFFENSE];
        ps->fd.saberAnimLevelBase = ps->fd.saberAnimLevel = ps->fd.saberDrawAnimLevel = level;
    }
    if (!local_saber_style_valid(saber1, saber2, ps->saberHolstered, ps->fd.saberAnimLevel)) {
        level = ps->fd.saberAnimLevel;
        local_saber_use_first_valid_style(saber1, saber2, ps->saberHolstered, &level);
        ps->fd.saberAnimLevelBase = ps->fd.saberAnimLevel = ps->fd.saberDrawAnimLevel = level;
    }
}

int jka_player_set_saber_movement_info(void *player, int saber_num,
                                       const jka_saber_movement_info *info) {
    jka_player *p = player;
    if (!p || !info || saber_num < 0 || saber_num >= 2 ||
        info->num_blades < 1 || info->num_blades > MAX_BLADES ||
        !isfinite(info->move_speed_scale) || !isfinite(info->anim_speed_scale))
        return 0;

    p->saber_present[saber_num] = info->present ? qtrue : qfalse;
    copy_saber_movement_info(&p->saber[saber_num], info);

    /* A real server keeps an attached saber as a separate non-zero entity.
     * The lightweight host reserves the first non-client slot as the ownership
     * token; attached sabers do not need a packet entity until thrown. */
    if (info->owns_entity_slot)
        p->ps.saberEntityNum = p->saber_present[0] ? MAX_CLIENTS : 0;
    /* The local authority owns the stance, so a new loadout picks a fitting
     * one (slot 1 is installed last). Network prediction keeps the snapshot's. */
    if (info->owns_entity_slot && saber_num == 1)
        local_saber_loadout_changed(p);
    return 1;
}

static int install_player_saber_info(jka_player *p) {
    const int client_num = p->ps.clientNum;
    clientInfo_t *ci;
    int saber_num;
    if (client_num < 0 || client_num >= MAX_CLIENTS)
        return -1;
    ci = &cgs.clientinfo[client_num];
    memset(ci, 0, sizeof(*ci));
    ci->infoValid = qtrue;
    for (saber_num = 0; saber_num < 2; ++saber_num) {
        if (p->saber_present[saber_num])
            memcpy(&ci->saber[saber_num], &p->saber[saber_num], sizeof(saberInfo_t));
    }
    return client_num;
}

static void clear_player_saber_info(int client_num) {
    if (client_num >= 0 && client_num < MAX_CLIENTS)
        memset(&cgs.clientinfo[client_num], 0, sizeof(cgs.clientinfo[client_num]));
}

/* Offline FFA host subset of WP_ForcePowerRun/Update/Regenerate in w_force.c.
 * This runs separately from Pmove: prediction must not regenerate server power. */
static void stop_offline_power(playerState_t *ps, int power, int time) {
    ps->fd.forcePowersActive &= ~(1 << power);
    if (power == FP_RAGE) ps->fd.forceRageRecoveryTime = time + 10000;
}
void jka_player_offline_force_tick(void *player, int time, int requested_power) {
    playerState_t *ps = &((jka_player *)player)->ps;
    configure_cgs(&((jka_player *)player)->settings);
    if (ps->pm_type != PM_NORMAL) return;
    // ForceSpeed / ForceRage, stock level-three FFA setup. Sound/entity services
    // do not alter these state transitions and are outside the offline host.
    if (requested_power == FP_SPEED || requested_power == FP_RAGE) {
        int power = requested_power;
        if ((ps->fd.forcePowersActive & (1 << power)) && ps->forceAllowDeactivateTime < time) {
            stop_offline_power(ps, power, time);
        } else if (!(ps->fd.forcePowersActive & (1 << power)) && ps->stats[STAT_HEALTH] > 0 &&
                   BG_CanUseFPNow(GT_FFA, ps, time, power) &&
                   ps->fd.forcePower >= forcePowerNeeded[ps->fd.forcePowerLevel[power]][power] &&
                   (power != FP_RAGE || (ps->stats[STAT_HEALTH] >= 10 && ps->fd.forceRageRecoveryTime < time))) {
            ps->forceAllowDeactivateTime = time + 1500;
            ps->fd.forcePowersActive |= (1 << power);
            ps->fd.forcePowerDuration[power] = time + 20000;
            ps->fd.forcePowerDebounce[power] = 0;
            BG_ForcePowerDrain(ps, power, 0);
        }
    }
    for (int power = FP_SPEED; power <= FP_RAGE; ++power) {
        if (ps->fd.forcePowerDuration[power] && ps->fd.forcePowerDuration[power] < time) {
            if (ps->fd.forcePowersActive & (1 << power)) stop_offline_power(ps, power, time);
            ps->fd.forcePowerDuration[power] = 0;
        }
    }
    if ((ps->fd.forcePowersActive & (1 << FP_RAGE)) && ps->forceRageDrainTime < time) {
        ps->stats[STAT_HEALTH] -= 2;
        ps->forceRageDrainTime = time + 450;
        if (ps->stats[STAT_HEALTH] < 1) { ps->stats[STAT_HEALTH] = 1; stop_offline_power(ps, FP_RAGE, time); }
    }
    if (ps->groundEntityNum != ENTITYNUM_NONE && !ps->fd.forceJumpZStart)
        ps->fd.forcePowersActive &= ~(1 << FP_LEVITATION);
    if ((!ps->fd.forcePowersActive || ps->fd.forcePowersActive == (1 << FP_DRAIN)) && !ps->saberInFlight &&
        (ps->weapon != WP_SABER || !BG_SaberInSpecial(ps->saberMove))) {
        while (ps->fd.forcePowerRegenDebounceTime < time) {
            if (ps->fd.forcePower < ps->fd.forcePowerMax) ps->fd.forcePower++;
            ps->fd.forcePowerRegenDebounceTime += 200; // stock g_forceRegenTime
        }
    } else ps->fd.forcePowerRegenDebounceTime = time;
}

/* pmove_t::ghoul2 stand-in: the only G2API_GetBoltMatrix caller in Pmove is
 * PM_FootSlopeTrace (bolt 0 = left foot, 1 = right), and it discards the bolt's
 * z. Place the model-space foot exactly as G2 would for angles = {0, yaw, 0}. */
static const jka_player *foot_bolt_player;
static qboolean host_g2_get_foot_bolt_matrix(void *ghoul2, const int modelIndex, const int boltIndex,
                                              mdxaBone_t *matrix, const vec3_t angles, const vec3_t position,
                                              const int frameNum, qhandle_t *modelList, vec3_t scale) {
    const jka_player *p = foot_bolt_player;
    (void)ghoul2; (void)modelIndex; (void)frameNum; (void)modelList; (void)scale;
    memset(matrix, 0, sizeof(*matrix));
    matrix->matrix[0][0] = matrix->matrix[1][1] = matrix->matrix[2][2] = 1.0f;
    if (!p || !p->foot_valid || boltIndex < 0 || boltIndex > 1) return qfalse;
    {
        const float yaw = DEG2RAD(angles[YAW]), s = sinf(yaw), c = cosf(yaw);
        const float *bolt = p->foot_bolt[boltIndex];
        matrix->matrix[0][3] = position[0] + c * bolt[0] - s * bolt[1];
        matrix->matrix[1][3] = position[1] + s * bolt[0] + c * bolt[1];
        matrix->matrix[2][3] = position[2] + bolt[2];
    }
    return qtrue;
}

/* Null bolts clear it (spectators, follow cam, no model yet). */
int jka_player_set_foot_bolts(void *player, const float *left, const float *right) {
    jka_player *p = player;
    int i;
    if (!p) return 0;
    if (!left || !right) { p->foot_valid = qfalse; return 1; }
    for (i = 0; i < 3; i++)
        if (!isfinite(left[i]) || !isfinite(right[i])) return 0;
    VectorCopy(left, p->foot_bolt[0]);
    VectorCopy(right, p->foot_bolt[1]);
    p->foot_valid = qtrue;
    return 1;
}

/* The ridden vehicle's ghoul2 stand-in is &p->veh. AttachRidersGeneric is its
 * only consumer: G2API_AddBolt("*driver") then G2API_GetBoltMatrix at
 * {0, yaw, 0}, using just the bolt origin. The Rust presenter supplies that
 * bolt from the vehicle's current pose in model space, model scale included. */
static qboolean host_g2_get_bolt_matrix(void *ghoul2, const int modelIndex, const int boltIndex,
                                        mdxaBone_t *matrix, const vec3_t angles, const vec3_t position,
                                        const int frameNum, qhandle_t *modelList, vec3_t scale) {
    const jka_player *p = foot_bolt_player;
    if (p && ghoul2 == (void *)&p->veh) {
        const float yaw = DEG2RAD(angles[YAW]), s = sinf(yaw), c = cosf(yaw);
        const float *bolt = p->veh.driver_bolt;
        (void)modelIndex; (void)frameNum; (void)modelList; (void)scale;
        memset(matrix, 0, sizeof(*matrix));
        matrix->matrix[0][0] = matrix->matrix[1][1] = matrix->matrix[2][2] = 1.0f;
        if (!p->veh.driver_valid || boltIndex != 0) return qfalse;
        matrix->matrix[0][3] = position[0] + c * bolt[0] - s * bolt[1];
        matrix->matrix[1][3] = position[1] + s * bolt[0] + c * bolt[1];
        matrix->matrix[2][3] = position[2] + bolt[2];
        return qtrue;
    }
    return host_g2_get_foot_bolt_matrix(ghoul2, modelIndex, boltIndex, matrix, angles, position,
                                        frameNum, modelList, scale);
}
static int host_g2_add_bolt(void *ghoul2, int modelIndex, const char *boneName) {
    const jka_player *p = foot_bolt_player;
    (void)modelIndex;
    if (p && ghoul2 == (void *)&p->veh && p->veh.driver_valid && !Q_stricmp(boneName, "*driver"))
        return 0;
    return -1;
}

/* Call around Pmove: the bolt host reads the player through a file-local pointer. */
static void begin_foot_bolts(jka_player *p) {
    p->move.g2Bolts_LFoot = 0;
    p->move.g2Bolts_RFoot = 1;
    p->move.ghoul2 = p->foot_valid && p->ps.persistant[PERS_TEAM] != TEAM_SPECTATOR ? (void *)p : NULL;
    foot_bolt_player = p;
    imports.G2API_GetBoltMatrix = host_g2_get_bolt_matrix;
    imports.G2API_AddBolt = host_g2_add_bolt;
}
static void end_foot_bolts(void) { foot_bolt_player = NULL; }

/* Mirrors Rust PredictSettings::default(): an OpenJK-style, non-fixed game. */
static const jka_predict_settings default_settings = {
    .pmove_msec = 8, .step_slide_fix = 1, .tracemask = 0x1111, .plugin_disable = 1536,
};

static int settings_valid(const jka_predict_settings *s) {
    if (s->server_mod < 0 || s->server_mod > 2) return 0;
    if (s->pmove_fixed && (s->pmove_msec < 1 || s->pmove_msec > 66)) return 0;
    return 1;
}

/* Configure before loading the authoritative snapshot and before fixed-step
 * view-angle updates. */
int jka_player_configure(void *player, const jka_predict_settings *settings) {
    jka_player *p = player;
    if (!p || !settings || !settings_valid(settings)) return 0;
    p->settings = *settings;
    configure_cgs(settings);
    return 1;
}

void jka_player_local_force_jump_slope_fix(void *player, int enabled) {
    ((jka_player *)player)->local_force_jump_slope_fix = enabled != 0;
}

void *jka_player_new(const float *origin, float yaw, int spectator) {
    jka_player *p = calloc(1, sizeof(*p));
    if (!p) return NULL;
    p->settings = default_settings;
    p->entities_revision = next_entities_revision++;
    playerState_t *ps = &p->ps;
    VectorCopy(origin, ps->origin);
    ps->viewangles[YAW] = yaw;
    ps->pm_type = spectator ? PM_SPECTATOR : PM_NORMAL;
    /* OpenJK ClientSpawn mirrors sess.sessionTeam into PERS_TEAM.  Free
     * spectators are a real TEAM_SPECTATOR playerState, not a normal player
     * whose model is merely hidden by the renderer. */
    ps->persistant[PERS_TEAM] = spectator ? TEAM_SPECTATOR : TEAM_FREE;
    ps->gravity = DEFAULT_GRAVITY;
    ps->speed = ps->basespeed = spectator ? 400 : 250;
    ps->groundEntityNum = ENTITYNUM_NONE;
    /* OpenJK g_client.c ClientSpawn: no seeker drone exists at spawn.
     * Zero means client/entity 0 is being targeted, not the disabled state. */
    ps->genericEnemyIndex = -1;
    ps->stats[STAT_HEALTH] = ps->stats[STAT_MAX_HEALTH] = 100;
    ps->stats[STAT_WEAPONS] = spectator ? 0 : (1 << WP_SABER);
    /* Stock local FFA starts with a saber; ownership metadata is attached by
     * jka_player_set_saber_movement_info after the player is created. */
    ps->weapon = WP_SABER;
    ps->saberMove = LS_READY;
    ps->fd.saberAnimLevel = SS_MEDIUM;
    ps->fd.saberAnimLevelBase = SS_MEDIUM;
    ps->fd.saberDrawAnimLevel = SS_MEDIUM;
    p->saber_single_level = SS_MEDIUM;
    ps->fd.forcePower = ps->fd.forcePowerMax = 100;
    ps->fd.forcePowersKnown = (1 << FP_LEVITATION) | (1 << FP_SABER_OFFENSE) | (1 << FP_SPEED) | (1 << FP_RAGE);
    ps->fd.forcePowerLevel[FP_LEVITATION] = FORCE_LEVEL_3;
    ps->fd.forcePowerLevel[FP_SABER_OFFENSE] = FORCE_LEVEL_3;
    ps->fd.forcePowerLevel[FP_SPEED] = FORCE_LEVEL_3;
    ps->fd.forcePowerLevel[FP_RAGE] = FORCE_LEVEL_3;
    ps->viewheight = DEFAULT_VIEWHEIGHT;
    ps->standheight = DEFAULT_MAXS_2;
    ps->crouchheight = CROUCH_MAXS_2;
    ps->legsAnim = BOTH_STAND1;
    ps->torsoAnim = BOTH_STAND1;
    VectorSet(p->move.mins, -15, -15, DEFAULT_MINS_2);
    VectorSet(p->move.maxs, 15, 15, DEFAULT_MAXS_2);
    return p;
}
void jka_player_free(void *player) { free(player); }
void *jka_player_clone(const void *player) {
    jka_player *p = malloc(sizeof(*p));
    if (p) memcpy(p, player, sizeof(*p));
    if (p) p->entities_revision = next_entities_revision++;
    return p;
}
static void host_trace(trace_t *result, const vec3_t start, const vec3_t mins, const vec3_t maxs,
                       const vec3_t end, int pass, int mask) {
    jka_trace t = {0};
    trace_callback(callback_context, &t, start, mins, maxs, end, pass, mask);
    memset(result, 0, sizeof(*result));
    result->fraction = t.fraction;
    VectorCopy(t.end, result->endpos);
    VectorCopy(t.normal, result->plane.normal);
    result->plane.dist = t.distance;
    SetPlaneSignbits(&result->plane);
    result->plane.type = PlaneTypeForNormal(result->plane.normal);
    result->surfaceFlags = t.surface_flags;
    result->contents = t.contents;
    result->entityNum = t.entity;
    result->allsolid = t.all_solid;
    result->startsolid = t.start_solid;
}
static int host_contents(const vec3_t point, int pass) { return contents_callback(callback_context, point, pass); }

/* Lightweight counterpart to the generic_cmd switch in OpenJK g_active.c.
 * Pmove intentionally does not execute these: on a real server they are
 * authoritative game-side commands processed after Pmove. Keep that same
 * ordering here and add cases as the local server grows. The saber stance
 * rules they drive (holster/unholster, dual, staff) live with the other
 * saberInfo_t helpers above jka_player_set_saber_movement_info. */
static void local_process_generic_cmd(jka_player *p, int generic_cmd) {
    const int now = p->ps.commandTime;
    if (!generic_cmd)
        return;

    /* g_active.c: allow a changed command immediately, otherwise apply the
     * stock 300 ms repeat debounce (push/pull are the exceptions there). */
    if (generic_cmd == p->last_generic_cmd && p->last_generic_cmd_time >= now)
        return;
    p->last_generic_cmd = generic_cmd;
    if (generic_cmd != GENCMD_FORCE_THROW && generic_cmd != GENCMD_FORCE_PULL)
        p->last_generic_cmd_time = now + 300;

    switch (generic_cmd) {
    case GENCMD_SABERSWITCH:
        local_toggle_saber(p);
        break;
    case GENCMD_SABERATTACKCYCLE:
        local_saber_attack_cycle(p);
        /* Show the result now rather than after the next WP_SaberPositionUpdate. */
        p->ps.fd.saberDrawAnimLevel = p->saber_cycle_queue ? p->saber_cycle_queue : p->ps.fd.saberAnimLevel;
        break;
    default:
        /* Other generic commands still require their corresponding game-side
         * authority (entities, Force targeting, holdables, taunts, etc.). */
        break;
    }
}

static int step_inner(void *player, const jka_cmd *input, int tick, jka_trace_fn trace,
                      jka_contents_fn contents, void *context) {
    if (setjmp(error_target)) return 0;
    jka_player *p = player;
    trace_callback = trace; contents_callback = contents; callback_context = context;
    memset(&cg_entities[0], 0, sizeof(cg_entities[0]));
    cg_entities[0].playerState = &p->ps;
    p->move.ps = &p->ps;
    p->move.baseEnt = (bgEntity_t *)cg_entities;
    p->move.entSize = sizeof(cg_entities[0]);
    p->move.animations = bgHumanoidAnimations;
    p->move.tracemask = MASK_PLAYERSOLID;
    p->move.trace = host_trace;
    p->move.pointcontents = host_contents;
    /* Local authority receives authored usercmd timestamps just like a real
     * server.  Leave Pmove non-fixed here so the command span itself drives
     * movement and Pmove performs its stock 66 ms chopping internally.  A
     * remote server that advertises pmove_fixed is handled by the prediction
     * path instead, with that server's pmove_msec. */
    p->move.pmove_fixed = 0;
    p->move.pmove_msec = tick; /* ignored while non-fixed */
    /* Some jaPRO compatibility branches consult the mirrored cvar directly
     * rather than pmove_t. Local play is the ordinary non-fixed regime. */
    pmove_fixed.integer = 0;
    p->move.pmove_float = 0;
    p->move.stepSlideFix = 1;
    p->move.gametype = GT_FFA;
    memset(&p->move.cmd, 0, sizeof(p->move.cmd));
    p->move.cmd.serverTime = input->time;
    memcpy(p->move.cmd.angles, input->angles, sizeof(input->angles));
    p->move.cmd.buttons = input->buttons;
    p->move.cmd.weapon = input->weapon;
    p->move.cmd.forcesel = input->force_selection;
    p->move.cmd.invensel = input->inventory_selection;
    p->move.cmd.generic_cmd = input->generic_command;
    p->move.cmd.forwardmove = input->forward;
    p->move.cmd.rightmove = input->right;
    p->move.cmd.upmove = input->up;
    local_client_think_saber_style(p);
    const int saber_client_num = install_player_saber_info(p);
    begin_foot_bolts(p);
    begin_pmove_view_tracking(p->move.ps);
    Pmove(&p->move);
    p->view_forced = end_pmove_view_tracking();
    end_foot_bolts();
    clear_player_saber_info(saber_client_num);
    local_apply_queued_saber_style(p);
    local_process_generic_cmd(p, input->generic_command);
    return 1;
}
int jka_player_step(void *player, const jka_cmd *input, int tick, jka_trace_fn trace,
                    jka_contents_fn contents, void *context) {
    jka_player *p = player;
    int result;
    configure_cgs(&p->settings);
    jka_force_jump_slope_enabled = p->local_force_jump_slope_fix;
    result = step_inner(player, input, tick, trace, contents, context);
    jka_force_jump_slope_enabled = 0;
    return result;
}

void jka_player_view(const void *player, jka_view *view) {
    const jka_player *p = player;
    const playerState_t *ps = &p->ps;
    memset(view, 0, sizeof(*view));
    VectorCopy(ps->origin, view->origin); VectorCopy(ps->velocity, view->velocity);
    VectorCopy(ps->viewangles, view->angles); VectorCopy(p->move.mins, view->mins); VectorCopy(p->move.maxs, view->maxs);
    view->time = ps->commandTime; view->pm_type = ps->pm_type; view->flags = ps->pm_flags;
    view->timer = ps->pm_time; view->ground_entity = ps->groundEntityNum; view->view_height = ps->viewheight; view->bob_cycle = ps->bobCycle;
    view->legs_anim = ps->legsAnim; view->legs_timer = ps->legsTimer;
    view->torso_anim = ps->torsoAnim; view->torso_timer = ps->torsoTimer;
    view->water_level = p->move.waterlevel; view->water_type = p->move.watertype;
    view->force_power = ps->fd.forcePower; view->force_jump_level = ps->fd.forcePowerLevel[FP_LEVITATION];
    view->event_sequence = ps->eventSequence;
    memcpy(view->events, ps->events, sizeof(view->events)); memcpy(view->event_parms, ps->eventParms, sizeof(view->event_parms));
    view->touch_count = p->move.numtouch; memcpy(view->touches, p->move.touchents, sizeof(view->touches));
    memcpy(view->delta_angles, ps->delta_angles, sizeof(view->delta_angles));
    view->health = ps->stats[STAT_HEALTH]; view->active_powers = ps->fd.forcePowersActive;
    view->rage_recovery = ps->fd.forceRageRecoveryTime;
    view->armor = ps->stats[STAT_ARMOR];
    view->max_health = ps->stats[STAT_MAX_HEALTH];
    view->force_power_max = ps->fd.forcePowerMax;
    view->weapon = ps->weapon;
    view->view_forced = p->view_forced ? 1 : 0;
    view->ammo = -1;
    if (ps->weapon >= 0 && ps->weapon < WP_NUM_WEAPONS) {
        const int ammo_index = weaponData[ps->weapon].ammoIndex;
        if (ammo_index > AMMO_NONE && ammo_index < MAX_AMMO) view->ammo = ps->ammo[ammo_index];
    }
}

void jka_player_entity_view(const void *player, jka_entity_view *view) {
    const jka_player *p = player;
    playerState_t ps = p->ps;
    entityState_t es;
    memset(&es, 0, sizeof(es));
    memset(view, 0, sizeof(*view));

    /* This is the actual OpenJK bridge used by client/server presentation.
     * Use a playerState copy because BG_PlayerStateToEntityState advances the
     * entity-event sequence; presentation must not mutate the offline host. */
    BG_PlayerStateToEntityState(&ps, &es, qfalse);

    view->number = es.number; view->e_type = es.eType; view->client_num = es.clientNum;
    VectorCopy(es.pos.trBase, view->origin); VectorCopy(es.pos.trDelta, view->velocity);
    VectorCopy(es.apos.trBase, view->angles); view->speed = es.speed; VectorCopy(es.origin2, view->origin2);
    view->trickedentindex = es.trickedentindex; view->trickedentindex2 = es.trickedentindex2;
    view->trickedentindex3 = es.trickedentindex3; view->trickedentindex4 = es.trickedentindex4;
    view->force_frame = es.forceFrame; view->emplaced_owner = es.emplacedOwner;
    view->generic_enemy_index = es.genericenemyindex; view->active_force_pass = es.activeForcePass;
    view->movement_dir = (int32_t)es.angles2[YAW]; view->legs_anim = es.legsAnim; view->torso_anim = es.torsoAnim;
    view->legs_flip = es.legsFlip; view->torso_flip = es.torsoFlip; view->e_flags = es.eFlags; view->e_flags2 = es.eFlags2;
    view->saber_in_flight = es.saberInFlight; view->saber_entity_num = es.saberEntityNum; view->saber_move = es.saberMove;
    view->force_powers_active = es.forcePowersActive; view->bolt1 = es.bolt1; view->other_entity_num2 = es.otherEntityNum2;
    view->saber_holstered = es.saberHolstered; view->event = es.event; view->event_parm = es.eventParm;
    view->weapon = es.weapon; view->ground_entity_num = es.groundEntityNum; view->powerups = es.powerups;
    view->loop_sound = es.loopSound; view->generic1 = es.generic1; view->modelindex2 = es.modelindex2;
    view->constant_light = es.constantLight; view->is_jedi_master = es.isJediMaster; view->time2 = es.time2; view->fireflag = es.fireflag;
    view->held_by_client = es.heldByClient; view->rag_attach = es.ragAttach; view->model_scale = es.iModelScale;
    view->broken_limbs = es.brokenLimbs; view->has_look_target = es.hasLookTarget; view->look_target = es.lookTarget;
    memcpy(view->custom_rgba, es.customRGBA, sizeof(view->custom_rgba)); view->vehicle_num = es.m_iVehicleNum;

    view->pm_type = p->ps.pm_type; view->view_height = p->ps.viewheight; view->health = p->ps.stats[STAT_HEALTH];
    view->dead_yaw = p->ps.stats[STAT_DEAD_YAW]; view->team = p->ps.persistant[PERS_TEAM]; view->zoom_mode = p->ps.zoomMode;
    view->emplaced_index = p->ps.emplacedIndex; view->force_hand_extend = p->ps.forceHandExtend;
    view->falling_to_death = p->ps.fallingToDeath;
}

/* BG_G2PlayerAngles bridge: execute the vendored OpenJK presentation math and
 * capture its Ghoul2 angle commands for the Rust Ghoul2 evaluator. */
static jka_player_angle_result *angle_result_target;
static mdxaBone_t angle_motion_matrix;
static qboolean angle_motion_matrix_valid;

static qboolean host_g2_set_bone_angles(void *ghoul2, int modelIndex, const char *boneName,
                                        const vec3_t angles, const int flags, const int up,
                                        const int right, const int forward, qhandle_t *modelList,
                                        int blendTime, int currentTime) {
    (void)ghoul2; (void)modelIndex; (void)modelList; (void)blendTime; (void)currentTime;
    if (!angle_result_target || angle_result_target->command_count >= JKA_MAX_BONE_ANGLE_COMMANDS) return qfalse;
    jka_bone_angle_command *cmd = &angle_result_target->commands[angle_result_target->command_count++];
    memset(cmd, 0, sizeof(*cmd));
    Q_strncpyz(cmd->bone_name, boneName, sizeof(cmd->bone_name));
    VectorCopy(angles, cmd->angles);
    cmd->flags = flags; cmd->up = up; cmd->right = right; cmd->forward = forward;
    return qtrue;
}

static qboolean host_g2_get_bolt_matrix_no_rec_no_rot(void *ghoul2, const int modelIndex,
                                                       const int boltIndex, mdxaBone_t *matrix,
                                                       const vec3_t angles, const vec3_t position,
                                                       const int frameNum, qhandle_t *modelList,
                                                       vec3_t scale) {
    (void)ghoul2; (void)modelIndex; (void)boltIndex; (void)angles; (void)position;
    (void)frameNum; (void)modelList; (void)scale;
    if (!matrix) return qfalse;
    if (angle_motion_matrix_valid) {
        memcpy(matrix, &angle_motion_matrix, sizeof(*matrix));
        return qtrue;
    }
    memset(matrix, 0, sizeof(*matrix));
    matrix->matrix[0][0] = matrix->matrix[1][1] = matrix->matrix[2][2] = 1.0f;
    return qfalse;
}

int jka_bg_g2_player_angles(const jka_player_angle_entity *input, int time,
                            const float *lerp_origin, const float *lerp_angles, int frametime,
                            const float *model_scale, int ci_legs, int ci_torso,
                            const float *look_angles, const float *motion_matrix,
                            jka_player_angle_state *state, jka_player_angle_result *result) {
    if (!input || !lerp_origin || !lerp_angles || !model_scale || !look_angles || !state || !result) return 0;
    if (setjmp(error_target)) {
        angle_result_target = NULL;
        angle_motion_matrix_valid = qfalse;
        return 0;
    }

    entityState_t cent;
    matrix3_t legs;
    vec3_t legsAngles, turAngles, lookAngles, scale;
    qboolean torsoYawing = state->torso_yawing ? qtrue : qfalse;
    qboolean torsoPitching = state->torso_pitching ? qtrue : qfalse;
    qboolean legsYawing = state->legs_yawing ? qtrue : qfalse;
    memset(&cent, 0, sizeof(cent));
    memset(result, 0, sizeof(*result));

    cent.number = input->number;
    cent.eType = input->entity_type;
    VectorCopy(input->velocity, cent.pos.trDelta);
    cent.angles2[YAW] = (float)input->movement_dir;
    cent.legsAnim = input->legs_anim;
    cent.torsoAnim = input->torso_anim;
    cent.eFlags = input->e_flags;
    cent.weapon = input->weapon;
    cent.groundEntityNum = input->ground_entity_num;
    cent.forceFrame = input->force_frame;
    cent.saberMove = input->saber_move;
    cent.m_iVehicleNum = input->vehicle_num;
    cent.heldByClient = input->held_by_client;
    cent.otherEntityNum2 = input->other_entity_num2;

    VectorCopy(look_angles, lookAngles);
    VectorCopy(model_scale, scale);
    angle_result_target = result;
    angle_motion_matrix_valid = motion_matrix ? qtrue : qfalse;
    if (motion_matrix) memcpy(&angle_motion_matrix.matrix[0][0], motion_matrix, sizeof(angle_motion_matrix.matrix));
    imports.G2API_SetBoneAngles = host_g2_set_bone_angles;
    imports.G2API_GetBoltMatrix_NoRecNoRot = host_g2_get_bolt_matrix_no_rec_no_rot;

    BG_G2PlayerAngles((void *)1, 0, &cent, time, (float *)lerp_origin, (float *)lerp_angles,
                      legs, legsAngles, &torsoYawing, &torsoPitching, &legsYawing,
                      &state->torso_yaw_angle, &state->torso_pitch_angle, &state->legs_yaw_angle,
                      frametime, turAngles, scale, ci_legs, ci_torso, &state->corr_time,
                      lookAngles, state->last_head_angles, state->look_time, NULL,
                      &state->super_smooth_time);

    state->torso_yawing = torsoYawing;
    state->torso_pitching = torsoPitching;
    state->legs_yawing = legsYawing;
    memcpy(result->legs_axis, legs, sizeof(result->legs_axis));
    VectorCopy(legsAngles, result->legs_angles);
    VectorCopy(turAngles, result->tur_angles);
    angle_result_target = NULL;
    angle_motion_matrix_valid = qfalse;
    return 1;
}

/* Read-only view of the pinned OpenJK bg_itemlist (immutable static data;
 * no host lock needed). Returns 0 for an out-of-range index. */
int jka_item_count(void) { return bg_numItems; }

int jka_item_info(int index, const char **classname, const char **world_model,
                  const char **world_model2, const char **view_model, int *type, int *tag, int *quantity) {
    const gitem_t *item;
    if (index < 0 || index >= bg_numItems) return 0;
    item = &bg_itemlist[index];
    *classname = item->classname ? item->classname : "";
    *world_model = item->world_model[0] ? item->world_model[0] : "";
    *world_model2 = item->world_model[1] ? item->world_model[1] : "";
    *view_model = item->view_model ? item->view_model : "";
    *type = (int)item->giType;
    *tag = item->giTag;
    *quantity = item->quantity;
    return 1;
}

/* `bg_itemlist[index].pickup_sound` (CG_EntityEvent EV_ITEM_PICKUP); "" if none. */
const char *jka_item_pickup_sound(int index) {
    if (index < 0 || index >= bg_numItems) return "";
    return bg_itemlist[index].pickup_sound ? bg_itemlist[index].pickup_sound : "";
}

/* `bg_itemlist[index].icon` (CG_DrawPickupItem); "" if none. */
const char *jka_item_icon(int index) {
    if (index < 0 || index >= bg_numItems) return "";
    return bg_itemlist[index].icon ? bg_itemlist[index].icon : "";
}

/* ---- Network prediction bridge (CG_PredictPlayerState's Pmove host) ----
 * The Rust CGame owns command selection and error decay; these entry points
 * only load a snapshot playerState into a real playerState_t, run the stock
 * PM_UpdateViewAngles / Pmove, and read the result back in wire order. */

int jka_ps_field_count(void) { return JKA_PS_FIELD_COUNT; }

/* MSG_ReadDeltaPlayerstate's view of the struct: every netfield is written as
 * a 4-byte int/float at its offset; the four arrays are copied separately. */
int jka_ps_vehicle_field_count(void) { return JKA_PS_VEHICLE_FIELD_COUNT; }

/* MSG_ReadDeltaPlayerstate into a whole playerState_t: the ordinary slots,
 * the optimized-schema vehicle slots (zero when vehicle_count is 0) and the
 * four arrays. Everything else is zero, as in a freshly decoded snapshot. */
static int load_network_ps(playerState_t *ps, const int32_t *fields, int count,
                           const int32_t *vehicle_fields, int vehicle_count, const int32_t *stats,
                           const int32_t *persistant, const int32_t *ammo, const int32_t *powerups) {
    int i;
    if (count != JKA_PS_FIELD_COUNT) return 0;
    if (vehicle_count != 0 && vehicle_count != JKA_PS_VEHICLE_FIELD_COUNT) return 0;
    memset(ps, 0, sizeof(*ps));
    for (i = 0; i < JKA_PS_FIELD_COUNT; i++)
        memcpy((byte *)ps + jka_ps_field_offsets[i], &fields[i], 4);
    for (i = 0; i < vehicle_count; i++)
        memcpy((byte *)ps + jka_ps_vehicle_field_offsets[i], &vehicle_fields[i], 4);
    memcpy(ps->stats, stats, sizeof(int32_t) * MAX_STATS);
    memcpy(ps->persistant, persistant, sizeof(int32_t) * MAX_PERSISTANT);
    memcpy(ps->ammo, ammo, sizeof(int32_t) * 16);
    memcpy(ps->powerups, powerups, sizeof(int32_t) * MAX_POWERUPS);
    return 1;
}
static int store_network_ps(const playerState_t *ps, int32_t *fields, int count,
                            int32_t *vehicle_fields, int vehicle_count, int32_t *stats,
                            int32_t *persistant, int32_t *ammo, int32_t *powerups) {
    int i;
    if (count != JKA_PS_FIELD_COUNT) return 0;
    if (vehicle_count != 0 && vehicle_count != JKA_PS_VEHICLE_FIELD_COUNT) return 0;
    for (i = 0; i < JKA_PS_FIELD_COUNT; i++)
        memcpy(&fields[i], (const byte *)ps + jka_ps_field_offsets[i], 4);
    for (i = 0; i < vehicle_count; i++)
        memcpy(&vehicle_fields[i], (const byte *)ps + jka_ps_vehicle_field_offsets[i], 4);
    memcpy(stats, ps->stats, sizeof(int32_t) * MAX_STATS);
    memcpy(persistant, ps->persistant, sizeof(int32_t) * MAX_PERSISTANT);
    memcpy(ammo, ps->ammo, sizeof(int32_t) * 16);
    memcpy(powerups, ps->powerups, sizeof(int32_t) * MAX_POWERUPS);
    return 1;
}

int jka_player_set_network(void *player, const int32_t *fields, int count,
                           const int32_t *vehicle_fields, int vehicle_count, const int32_t *stats,
                           const int32_t *persistant, const int32_t *ammo, const int32_t *powerups) {
    jka_player *p = player;
    /* cg_predict.c: slopeRecalcTime is "the only value we want to maintain
     * separately on server/client" - reloading the snapshot must not reset it. */
    const int slope_recalc_time = p->ps.slopeRecalcTime;
    if (!load_network_ps(&p->ps, fields, count, vehicle_fields, vehicle_count,
                         stats, persistant, ammo, powerups)) return 0;
    p->ps.slopeRecalcTime = slope_recalc_time;
    p->view_forced = qfalse;
    p->entities_revision = next_entities_revision++;
    return 1;
}

int jka_player_get_network(const void *player, int32_t *fields, int count,
                           int32_t *vehicle_fields, int vehicle_count, int32_t *stats,
                           int32_t *persistant, int32_t *ammo, int32_t *powerups) {
    const jka_player *p = player;
    return store_network_ps(&p->ps, fields, count, vehicle_fields, vehicle_count,
                            stats, persistant, ammo, powerups);
}

/* cg.predictedVehicleState = snap->vps. Called after jka_player_set_network
 * and jka_player_set_vehicle(piloting) for the same base snapshot. */
int jka_player_set_vehicle_network(void *player, const int32_t *fields, int count,
                                   const int32_t *vehicle_fields, int vehicle_count, const int32_t *stats,
                                   const int32_t *persistant, const int32_t *ammo, const int32_t *powerups) {
    jka_player *p = player;
    if (!p->veh.active || !p->veh.piloting) return 0;
    if (!load_network_ps(&p->veh.ps, fields, count, vehicle_fields, vehicle_count,
                         stats, persistant, ammo, powerups)) return 0;
    /* "use the player command time, because we are running with the player
     * cmds (this is even the case on the server)" */
    p->veh.ps.commandTime = p->ps.commandTime;
    return 1;
}

int jka_player_get_vehicle_network(const void *player, int32_t *fields, int count,
                                   int32_t *vehicle_fields, int vehicle_count, int32_t *stats,
                                   int32_t *persistant, int32_t *ammo, int32_t *powerups) {
    const jka_player *p = player;
    if (!p->veh.active || !p->veh.piloting) return 0;
    return store_network_ps(&p->veh.ps, fields, count, vehicle_fields, vehicle_count,
                            stats, persistant, ammo, powerups);
}

static void fill_cmd(usercmd_t *cmd, const jka_cmd *input) {
    memset(cmd, 0, sizeof(*cmd));
    cmd->serverTime = input->time;
    memcpy(cmd->angles, input->angles, sizeof(input->angles));
    cmd->buttons = input->buttons;
    cmd->weapon = input->weapon;
    cmd->forcesel = input->force_selection;
    cmd->invensel = input->inventory_selection;
    cmd->generic_cmd = input->generic_command;
    cmd->forwardmove = input->forward;
    cmd->rightmove = input->right;
    cmd->upmove = input->up;
}

/* cg_predict.c: "if ( cg_pmove.pmove_fixed ) PM_UpdateViewAngles( cg_pmove.ps, &cg_pmove.cmd );" */
void jka_player_update_view_angles(void *player, const jka_cmd *input) {
    jka_player *p = player;
    usercmd_t cmd;
    configure_cgs(&p->settings);
    fill_cmd(&cmd, input);
    p->move.ps = &p->ps;
    pm = &p->move;
    PM_UpdateViewAngles(&p->ps, &cmd);
}

/* ---- Vehicle prediction host (TaystJK CG_PredictPlayerState vehicle path) ----
 * The vehicle code is the vendored TaystJK bg_vehicleLoad.c plus the four
 * *NPC.c vehicle types compiled as _CGAME, exactly as the cgame module links
 * them. This section only supplies what the cgame would: loaded vehicle
 * extensions, the ridden centity and the cg_vehPmove context. */
#include "es_fields.inc"

extern void jka_bg_pool_reset(void);
extern void BG_VehicleLoadParms(void);
extern void BG_ClearVehicleParseParms(void);
extern void G_CreateAnimalNPC(Vehicle_t **pVeh, const char *strAnimalType);
extern void G_CreateSpeederNPC(Vehicle_t **pVeh, const char *strType);
extern void G_CreateWalkerNPC(Vehicle_t **pVeh, const char *strAnimalType);
extern void G_CreateFighterNPC(Vehicle_t **pVeh, const char *strType);
extern void BG_VehicleAdjustBBoxForOrientation(Vehicle_t *veh, vec3_t origin, vec3_t mins, vec3_t maxs,
    int clientNum, int tracemask,
    void (*localTrace)(trace_t *results, const vec3_t start, const vec3_t mins, const vec3_t maxs,
                       const vec3_t end, int passEntityNum, int contentMask));
static int vehicle_generation;

int jka_es_field_count(void) { return (int)JKA_ES_FIELD_COUNT; }

/* CG_Init BG_VehicleLoadParms: ext_data/vehicles/*.veh and weapons/*.vwp.
 * The cgame module (and its BG pool) starts fresh for every connection; the
 * linked host resets exactly that state before reloading. */
int jka_vehicle_load_parms(jka_file_fn read, jka_list_fn list, void *context) {
    if (setjmp(error_target)) { end_host_files(); return 0; }
    install_host_imports();
    begin_host_files(read, list, context);
    jka_bg_pool_reset();
    memset(g_vehicleInfo, 0, sizeof(g_vehicleInfo));
    memset(g_vehWeaponInfo, 0, sizeof(g_vehWeaponInfo));
    numVehicles = 0;
    numVehicleWeapons = 1;
    host_effect_count = 0;
    host_sound_count = 0;
    host_shader_count = 0;
    BG_ClearVehicleParseParms();
    vehicle_animset_count = 0;
    restore_vehicle_animsets();
    BG_VehicleLoadParms();
    ++vehicle_generation;
    end_host_files();
    return 1;
}

/* BG_ParseAnimationFile(GLAName/animation.cfg, NULL, qfalse) into a host slot. */
static int load_vehicle_animset(const char *path) {
    int i, index;
    for (i = 0; i < vehicle_animset_count; ++i)
        if (!Q_stricmp(vehicle_animsets[i].path, path)) return 2 + i;
    if (vehicle_animset_count >= JKA_VEHICLE_ANIM_SLOTS || 2 + vehicle_animset_count >= MAX_ANIM_FILES)
        host_error(ERR_DROP, "Too many vehicle animation sets");
    restore_vehicle_animsets();
    index = BG_ParseAnimationFile(path, vehicle_animsets[vehicle_animset_count].anims, qfalse);
    if (index < 0) {
        restore_vehicle_animsets();
        return -1;
    }
    Q_strncpyz(vehicle_animsets[vehicle_animset_count].path, path, sizeof(vehicle_animsets[0].path));
    ++vehicle_animset_count;
    restore_vehicle_animsets();
    return 2 + vehicle_animset_count - 1;
}

/* G2API_GetGLAName: mdxmHeader_t::animName of the vehicle's model.glm. */
static qboolean read_gla_name(const char *model, char *out, int size) {
    fileHandle_t f;
    char header[136];
    const char *path = va("models/players/%s/model.glm", model);
    int length = trap->FS_Open(path, &f, FS_READ);
    out[0] = 0;
    if (length < (int)sizeof(header)) {
        if (length >= 0) trap->FS_Close(f);
        return qfalse;
    }
    trap->FS_Read(header, sizeof(header), f);
    trap->FS_Close(f);
    if (memcmp(header, "2LGM", 4)) return qfalse;
    Q_strncpyz(out, header + 72, size < MAX_QPATH ? size : MAX_QPATH);
    return out[0] != 0;
}

/* The vehicle part of CG_G2AnimEntModelLoad: the vehicle_t object of the
 * right type, its parent link and the skeleton's animation index. */
static void prepare_vehicle_object(jka_player *p, const char *requested) {
    char name[MAX_QPATH], gla[MAX_QPATH];
    Vehicle_t *object = &p->veh.vehicle;
    int index;
    Q_strncpyz(name, requested, sizeof(name));
    index = BG_VehicleGetIndex(name);
    if (index == VEHICLE_NONE) { /* "Pre-empt a crash and just treat it as a swoop!" */
        Q_strncpyz(name, "swoop_mp", sizeof(name));
        index = BG_VehicleGetIndex(name);
    }
    if (index == VEHICLE_NONE) host_error(ERR_DROP, "Vehicle %s is not defined", requested);
    switch (g_vehicleInfo[index].type) {
    case VH_ANIMAL: G_CreateAnimalNPC(&object, name); break;
    case VH_SPEEDER: G_CreateSpeederNPC(&object, name); break;
    case VH_FIGHTER: G_CreateFighterNPC(&object, name); break;
    case VH_WALKER: G_CreateWalkerNPC(&object, name); break;
    default: host_error(ERR_DROP, "Vehicle %s has an unknown type", name);
    }
    /* No Ghoul2 instance is created here, so the bolt tags stay unset. */
    memset(object->m_iExhaustTag, -1, sizeof(object->m_iExhaustTag));
    memset(object->m_iMuzzleTag, -1, sizeof(object->m_iMuzzleTag));
    memset(object->m_iGunnerViewTag, -1, sizeof(object->m_iGunnerViewTag));
    object->m_iDroidUnitTag = -1;
    p->veh.anim_index = 0;
    if (read_gla_name(g_vehicleInfo[index].model, gla, sizeof(gla)) && !strstr(gla, "players/_humanoid/")) {
        char *slash = Q_strrchr(gla, '/');
        if (slash) {
            *slash = 0;
            p->veh.anim_index = load_vehicle_animset(va("%s/animation.cfg", gla));
        }
    }
    Q_strncpyz(p->veh.name, requested, sizeof(p->veh.name));
    p->veh.generation = vehicle_generation;
}

/* The ridden vehicle for the coming replay: its currentState (wire slots),
 * its centity metadata, and whether this client pilots it. NULL clears. */
int jka_player_set_vehicle(void *player, const jka_vehicle_setup *setup, int number,
                           const int32_t *entity_fields, int entity_count,
                           jka_file_fn read, void *context) {
    jka_player *p = player;
    int i;
    /* Not riding: like the centity's m_pVehicle, the object outlives the ride. */
    if (!setup) { p->veh.active = qfalse; p->veh.piloting = qfalse; return 1; }
    if (number < MAX_CLIENTS || number >= ENTITYNUM_WORLD || entity_count != (int)JKA_ES_FIELD_COUNT ||
        memchr(setup->name, 0, sizeof(setup->name)) == NULL || !setup->name[0])
        return 0;
    for (i = 0; i < 3; ++i)
        if (!isfinite(setup->driver_bolt[i]) || !isfinite(setup->model_scale[i]) || !isfinite(setup->cam_pos[i]))
            return 0;
    if (setjmp(error_target)) { end_host_files(); return 0; }
    install_host_imports();
    if (!p->veh.created || p->veh.number != number || Q_stricmp(p->veh.name, setup->name) ||
        p->veh.generation != vehicle_generation) {
        /* A different vehicle (or new extensions): the cgame re-runs
         * CG_G2AnimEntModelLoad, which creates a fresh vehicle_t. */
        memset(&p->veh.vehicle, 0, sizeof(p->veh.vehicle));
        memset(&p->veh.ps, 0, sizeof(p->veh.ps));
        p->veh.created = qfalse;
        begin_host_files(read, NULL, context);
        prepare_vehicle_object(p, setup->name);
        end_host_files();
        p->veh.number = number;
        p->veh.created = qtrue;
    }
    p->veh.active = qtrue;
    p->veh.number = number;
    p->veh.piloting = setup->piloting ? qtrue : qfalse;
    memset(&p->veh.state, 0, sizeof(p->veh.state));
    p->veh.state.number = number;
    for (i = 0; i < (int)JKA_ES_FIELD_COUNT; ++i)
        memcpy((byte *)&p->veh.state + jka_es_field_offsets[i], &entity_fields[i], 4);
    VectorCopy(setup->model_scale, p->veh.model_scale);
    p->veh.driver_valid = setup->driver_valid ? qtrue : qfalse;
    VectorCopy(setup->driver_bolt, p->veh.driver_bolt);
    VectorCopy(setup->cam_pos, p->veh.cam_pos);
    p->veh.cg_time = setup->cg_time;
    p->veh.orientation_bound = qfalse;
    p->veh.raw_command_time = 0;
    return 1;
}

/* CG_DrawVehicleHud's m_pVehicleInfo, resolved like CG_G2AnimEntModelLoad. */
int jka_vehicle_hud_query(const char *name, jka_vehicle_hud_info *out) {
    const vehicleInfo_t *info;
    int index, i;
    if (setjmp(error_target)) return 0;
    install_host_imports();
    index = BG_VehicleGetIndex(name);
    if (index == VEHICLE_NONE) index = BG_VehicleGetIndex("swoop_mp");
    if (index == VEHICLE_NONE) return 0;
    info = &g_vehicleInfo[index];
    memset(out, 0, sizeof(*out));
    out->type = info->type;
    out->hide_rider = info->hideRider ? 1 : 0;
    out->shields = info->shields;
    out->armor = info->armor;
    out->turbo_recharge = info->turboRecharge;
    out->speed_max = info->speedMax;
    for (i = 0; i < 2; ++i) {
        out->weapon_id[i] = info->weapon[i].ID;
        out->weapon_ammo_max[i] = info->weapon[i].ammoMax;
        out->weapon_linkable[i] = info->weapon[i].linkable;
    }
    out->dmg_frame = info->dmgIndicFrameHandle;
    out->dmg_shield = info->dmgIndicShieldHandle;
    out->dmg_background = info->dmgIndicBackgroundHandle;
    out->icon_front = info->iconFrontHandle;
    out->icon_back = info->iconBackHandle;
    out->icon_left = info->iconLeftHandle;
    out->icon_right = info->iconRightHandle;
    out->crosshair_shader = info->crosshairShaderHandle;
    out->height = info->height;
    out->max_passengers = info->maxPassengers;
    for (int i = 0; i < MAX_VEHICLE_TURRETS; ++i) {
        out->turret_ammo_max[i] = info->turret[i].iAmmoMax;
        out->turret_passenger[i] = info->turret[i].passengerNum;
        for (int j = 0; j < MAX_VEHICLE_TURRET_MUZZLES; ++j)
            out->turret_muzzles[i][j] = info->turret[i].iMuzzle[j];
    }
    return 1;
}

/* The predicted vehicle_t's m_iTurboTime / m_iGravTime (HUD recharge bars). */
int jka_player_vehicle_timers(const void *player, int32_t *turbo, int32_t *grav) {
    const jka_player *p = player;
    if (!p->veh.created) return 0;
    *turbo = p->veh.vehicle.m_iTurboTime;
    *grav = p->veh.vehicle.m_iGravTime;
    return 1;
}

int jka_player_take_vehicle_events(void *player, jka_vehicle_event *out, int max) {
    jka_player *p = player;
    int count = p->event_count < max ? p->event_count : max;
    if (count > 0) memcpy(out, p->events, sizeof(*out) * count);
    p->event_count = 0;
    return count;
}

void jka_player_set_vehicle_command_time(void *player, int raw_time) {
    ((jka_player *)player)->veh.raw_command_time = raw_time;
}

/* Install the ridden centity for one replay step. The rider's own centity is
 * set up by the caller; cg_entities[number].playerState is the predicted vps
 * while piloting, otherwise the cgSendPS copy from install_prediction_entities. */
static centity_t *install_vehicle_entity(jka_player *p) {
    centity_t *veh = &cg_entities[p->veh.number];
    veh->currentState = p->veh.state;
    veh->m_pVehicle = &p->veh.vehicle;
    veh->ghoul2 = p->veh.driver_valid ? (void *)&p->veh : NULL;
    veh->localAnimIndex = p->veh.anim_index;
    VectorCopy(p->veh.model_scale, veh->modelScale);
    veh->m_pVehicle->m_pParentEntity = (bgEntity_t *)veh;
    if (p->veh.piloting) {
        veh->playerState = &cg.predictedVehicleState;
        veh->m_pVehicle->m_vOrientation = p->veh.orientation_bound
            ? &cg.predictedVehicleState.vehOrientation[0]
            : &remote_players[p->veh.number].vehOrientation[0];
    } else {
        VectorCopy(p->veh.state.pos.trBase, remote_players[p->veh.number].origin);
        VectorCopy(p->veh.state.pos.trDelta, remote_players[p->veh.number].velocity);
        veh->playerState = &remote_players[p->veh.number];
        veh->m_pVehicle->m_vOrientation = &remote_players[p->veh.number].vehOrientation[0];
    }
    vehicle_cam_pos = p->veh.cam_pos;
    cg.time = p->veh.cg_time;
    return veh;
}

/* revertES: the vehicle centity no longer points at host-owned state. */
static void uninstall_vehicle_entity(jka_player *p) {
    centity_t *veh = &cg_entities[p->veh.number];
    veh->m_pVehicle = NULL;
    veh->ghoul2 = NULL;
    veh->playerState = &remote_players[p->veh.number];
    vehicle_cam_pos = NULL;
}

/* The "we're riding a vehicle, let's predict it" block of CG_PredictPlayerState,
 * run after the rider's Pmove for the same usercmd. */
static void predict_vehicle_command(jka_player *p, centity_t *veh, const jka_cmd *input,
                                    const jka_predict_settings *settings) {
    pmove_t *vmove = &p->move_vehicle;
    int x, zd, zu;
    if (!veh->m_pVehicle) return;
    /* make sure pointer is set up to go to our predicted state */
    veh->m_pVehicle->m_vOrientation = &cg.predictedVehicleState.vehOrientation[0];
    p->veh.orientation_bound = qtrue;
    /* keep this updated based on what the playerstate says */
    veh->m_pVehicle->m_iRemovedSurfaces = cg.predictedVehicleState.vehSurfaces;
    fill_cmd(&veh->m_pVehicle->m_ucmd, input);
    if (p->veh.raw_command_time) veh->m_pVehicle->m_ucmd.serverTime = p->veh.raw_command_time;
    if (veh->m_pVehicle->m_ucmd.buttons & BUTTON_TALK) { /* forced input if "chat bubble" is up */
        veh->m_pVehicle->m_ucmd.buttons = BUTTON_TALK;
        veh->m_pVehicle->m_ucmd.forwardmove = 0;
        veh->m_pVehicle->m_ucmd.rightmove = 0;
        veh->m_pVehicle->m_ucmd.upmove = 0;
    }
    vmove->ps = &cg.predictedVehicleState;
    vmove->animations = bgAllAnims[veh->localAnimIndex].anims;
    memcpy(&vmove->cmd, &veh->m_pVehicle->m_ucmd, sizeof(usercmd_t));
    vmove->gametype = settings->gametype;
    vmove->ghoul2 = veh->ghoul2;
    vmove->nonHumanoid = (veh->localAnimIndex > 0);
    /* "I think this was actually wrong.. just copy-pasted from id code." */
    x = (veh->currentState.solid) & 255;
    zd = (veh->currentState.solid >> 8) & 255;
    zu = (veh->currentState.solid >> 15) & 255;
    zu -= 32;
    zd = -zd;
    vmove->mins[0] = vmove->mins[1] = -x;
    vmove->maxs[0] = vmove->maxs[1] = x;
    vmove->mins[2] = zd;
    vmove->maxs[2] = zu;
    VectorCopy(veh->modelScale, vmove->modelScale);
    /* cg_vehPmoveSet one-time fields */
    vmove->trace = host_trace;
    vmove->pointcontents = host_contents;
    vmove->tracemask = MASK_PLAYERSOLID;
    vmove->debugLevel = 0;
    vmove->g2Bolts_LFoot = -1;
    vmove->g2Bolts_RFoot = -1;
    vmove->baseEnt = (bgEntity_t *)cg_entities;
    vmove->entSize = sizeof(centity_t);
    vmove->noFootsteps = settings->no_footsteps;
    vmove->pmove_fixed = settings->pmove_fixed;
    vmove->pmove_msec = settings->pmove_msec;
    cg_entities[cg.predictedPlayerState.clientNum].playerState = &cg.predictedPlayerState;
    veh->playerState = &cg.predictedVehicleState;
    /* update boarding value sent from server. boarding is not predicted */
    veh->m_pVehicle->m_iBoarding = cg.predictedVehicleState.vehBoarding;
    Pmove(vmove);
}

/* CG_ClipMoveToEntities: BG_VehicleAdjustBBoxForOrientation for a vehicle
 * NPC's packed bbox, with m_vOrientation temporarily the entity's lerpAngles
 * and no trace (the cgame passes NULL). Returns 0 when the vehicle type is
 * unknown, leaving the packed bbox untouched like a centity without m_pVehicle. */
int jka_vehicle_bbox(const char *name, const float *origin, const float *angles, float *mins, float *maxs) {
    Vehicle_t vehicle;
    vec3_t orientation, position;
    int index;
    if (setjmp(error_target)) return 0;
    install_host_imports();
    index = BG_VehicleGetIndex(name);
    if (index == VEHICLE_NONE) index = BG_VehicleGetIndex("swoop_mp");
    if (index == VEHICLE_NONE) return 0;
    memset(&vehicle, 0, sizeof(vehicle));
    vehicle.m_pVehicleInfo = &g_vehicleInfo[index];
    VectorCopy(angles, orientation);
    VectorCopy(origin, position);
    vehicle.m_vOrientation = orientation;
    BG_VehicleAdjustBBoxForOrientation(&vehicle, position, mins, maxs, ENTITYNUM_NONE, MASK_PLAYERSOLID, NULL);
    return 1;
}

/* One CG_PredictPlayerState replay step: stock Pmove (which itself chops the
 * command into PmoveSingle steps) with the server's pmove settings. */
static int predict_inner(void *player, const jka_cmd *input, const jka_predict_settings *settings,
                         jka_trace_fn trace, jka_contents_fn contents, void *context) {
    jka_player *p = player;
    int client;
    roll_tracking = NULL;
    jka_roll_debug_enabled = 0;
    if (setjmp(error_target)) {
        roll_tracking = NULL;
        jka_roll_debug_enabled = 0;
        event_queue = NULL;
        event_queue_count = NULL;
        return 0;
    }
    trace_callback = trace; contents_callback = contents; callback_context = context;
    client = p->ps.clientNum;
    /* User-selected scope: only jaPRO race prediction adopts the correction.
     * The authoritative jaPRO server must carry the matching movement patch. */
    jka_force_jump_slope_enabled = IsRacemode(&p->ps);
    if (p->ps.m_iVehicleNum && (!p->veh.active || p->veh.number != p->ps.m_iVehicleNum))
        host_error(ERR_DROP, "Riding vehicle %d without its entity", p->ps.m_iVehicleNum);
    install_prediction_entities(p);
    cg.clientNum = client;
    prediction_snapshot.ps = p->ps;
    cg.predictedPlayerState = p->ps;
    if (p->ps.m_iVehicleNum && p->veh.piloting) cg.predictedVehicleState = p->veh.ps;
    if (client < 0 || client >= MAX_CLIENTS) host_error(ERR_DROP, "Predicted clientNum %d out of range", client);
    memset(&cg_entities[client], 0, sizeof(cg_entities[client]));
    /* CG_AddPacketEntities: BG_PlayerStateToEntityState(predictedPlayerState,
     * &cg_entities[clientNum].currentState). The vehicle code reads the rider's
     * entityState (m_iVehicleNum, NPC_class); on foot the host keeps its
     * established minimal entry. A copy keeps the event sequence. */
    if (p->ps.m_iVehicleNum) {
        playerState_t entity_ps = p->ps;
        BG_PlayerStateToEntityState(&entity_ps, &cg_entities[client].currentState, qfalse);
    }
    cg_entities[client].currentState.number = client;
    cg_entities[client].currentState.eType = ET_PLAYER;
    cg_entities[client].playerState = &p->ps;
    if (p->ps.m_iVehicleNum) install_vehicle_entity(p);
    p->move.ps = &p->ps;
    /* The reference sometimes writes cg.predictedPlayerState directly. Keep
     * exactly that alias while Pmove runs, including SP/surf crouch jumps. */
    cg_entities[client].playerState = &cg.predictedPlayerState;
    p->move.ps = &cg.predictedPlayerState;
    VectorClear(p->move.modelScale);
    p->move.nonHumanoid = qfalse;
    p->move.baseEnt = (bgEntity_t *)cg_entities;
    p->move.entSize = sizeof(cg_entities[0]);
    p->move.animations = bgHumanoidAnimations;
    p->move.tracemask = settings->tracemask;
    p->move.noFootsteps = settings->no_footsteps;
    p->move.trace = host_trace;
    p->move.pointcontents = host_contents;
    p->move.pmove_fixed = settings->pmove_fixed;
    p->move.pmove_msec = settings->pmove_msec;
    p->move.pmove_float = settings->pmove_float;
    p->move.gametype = settings->gametype;
    p->move.debugMelee = settings->debug_melee;
    p->move.stepSlideFix = settings->step_slide_fix;
    p->move.noSpecMove = settings->no_spec_move;
    fill_cmd(&p->move.cmd, input);
    /* BG_MySaber reads cgs.clientinfo[].saber[] in the real cgame. Install the
     * predicted client's equipped sabers for exactly this Pmove. */
    const int saber_client_num = install_player_saber_info(p);
    /* cg_predict.c CG_PredictPlayerState ("THIS is pretty much bad, but..."):
     * fd.saberAnimLevelBase is not networked, so the client re-derives it before
     * every Pmove. Without it BG_SabersOff/PM_InSecondaryStyle treat a half-lit
     * staff or a single-mode dual saber (saberHolstered == 1) as "sabers off",
     * so prediction re-ignites the blades and picks the wrong swings, and skips
     * the BOTH_SABERPULL guiding pose while a thrown saber is out. */
    p->move.ps->fd.saberAnimLevelBase = p->move.ps->fd.saberAnimLevel;
    if (p->move.ps->saberHolstered == 1 && saber_client_num >= 0) {
        const clientInfo_t *ci = &cgs.clientinfo[saber_client_num];
        if (ci->saber[0].numBlades > 0)
            p->move.ps->fd.saberAnimLevelBase = SS_STAFF;
        else if (ci->saber[1].model[0])
            p->move.ps->fd.saberAnimLevelBase = SS_DUAL;
    }
    begin_foot_bolts(p);
    begin_pmove_view_tracking(p->move.ps);
    event_queue = p->events;
    event_queue_count = &p->event_count;
    event_queue_capacity = (int)(sizeof(p->events) / sizeof(p->events[0]));
    if (settings->roll_debug) memset(&p->roll_debug, 0, sizeof(p->roll_debug));
    roll_tracking = settings->roll_debug ? &p->roll_debug : NULL;
    jka_roll_debug_enabled = settings->roll_debug;
    Pmove(&p->move);
    roll_tracking = NULL;
    jka_roll_debug_enabled = 0;
    if (p->ps.m_iVehicleNum && p->veh.piloting && cg.predictedPlayerState.m_iVehicleNum == p->veh.number &&
        cg.predictedPlayerState.pm_type != PM_INTERMISSION) {
        /* we're riding a vehicle, let's predict it. Its PM_SetPMViewAngle on
         * the rider is part of the same command's view authority. */
        predict_vehicle_command(p, &cg_entities[p->veh.number], input, settings);
        p->veh.ps = cg.predictedVehicleState;
    }
    p->view_forced = end_pmove_view_tracking();
    event_queue = NULL;
    event_queue_count = NULL;
    if (p->ps.m_iVehicleNum) uninstall_vehicle_entity(p);
    end_foot_bolts();
    clear_player_saber_info(saber_client_num);
    p->ps = cg.predictedPlayerState;
    p->move.ps = &p->ps;
    cg_entities[client].playerState = &p->ps;
    return 1;
}

/* weaponData[] fields CG_WeaponSelectable consults. */
int jka_weapon_info(int weapon, int *ammo_index, int *energy_per_shot, int *alt_energy_per_shot) {
    if (weapon < 0 || weapon >= WP_NUM_WEAPONS) return 0;
    *ammo_index = weaponData[weapon].ammoIndex;
    *energy_per_shot = weaponData[weapon].energyPerShot;
    *alt_energy_per_shot = weaponData[weapon].altEnergyPerShot;
    return 1;
}

int jka_player_predict(void *player, const jka_cmd *input, const jka_predict_settings *settings,
                       jka_trace_fn trace, jka_contents_fn contents, void *context) {
    int result;
    /* predict_inner enables this only for IsJaPRO() && IsRacemode(ps). Other
     * servers and a subsequent local step must never inherit it. */
    jka_force_jump_slope_enabled = 0;
    if (!jka_player_configure(player, settings)) return 0;
    result = predict_inner(player, input, settings, trace, contents, context);
    jka_force_jump_slope_enabled = 0;
    return result;
}
