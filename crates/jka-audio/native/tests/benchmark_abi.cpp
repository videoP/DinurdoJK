#include <cstddef>
#include "eal_scene.h"
static_assert(sizeof(DjkEalVoice)==1152);
static_assert(sizeof(DjkEalFrame)==110640);
static_assert(sizeof(DjkEalStats)==72);
static_assert(sizeof(DjkEchoSlot)==108);
static_assert(sizeof(DjkEchoVoice)==80);
static_assert(sizeof(DjkEchoPath)==24);
static_assert(sizeof(DjkEchoFrame)==11216);
static_assert(sizeof(DjkEalDebugVoice)==120);
static_assert(sizeof(DjkEalDebugRoom)==76);
static_assert(sizeof(DjkEalDebugAperture)==28);
static_assert(sizeof(DjkEalDebug)==15424);
static_assert(offsetof(DjkEalDebugVoice, raw_valid)==76);
static_assert(offsetof(DjkEalDebugVoice, raw_virtual_position)==100);
int main() {}
