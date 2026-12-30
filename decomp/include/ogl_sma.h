#ifndef SHINE_DECOMP_OGL_SMA_H
#define SHINE_DECOMP_OGL_SMA_H

#include "ogl_animation.h"

struct SmaHeader {
    char description[16];
    float version;
};
struct SmaDiskAction40 {
    char name[32];
    short track_count, first_track, parameter_count, first_parameter;
};
struct SmaDiskBoneTrack6 {
    short bone_name_index, key_count, first_key;
};
struct SmaDiskKeyFrame32 {
    short frame_index, reserved;
    uint flags;
    float rotation[3], translation[3];
};
struct SmaDiskParameter72 {
    char name[32];
    uchar value_type, reserved[3];
    int data_offset;
    char extra[32];
};
struct SmaDiskAlias {
    short bone_name_index;
    char name[32];
};
struct SmaDiskAliasGroup {
    char name[64];
    short bone_names[32];
    float take_damage;
    char type[64];
};
typedef char SmaBoneName[32];
typedef char CheckSmaDiskSizes[
    sizeof(SmaHeader) == 20 && sizeof(SmaDiskAction40) == 40 &&
    sizeof(SmaDiskBoneTrack6) == 6 && sizeof(SmaDiskKeyFrame32) == 32 &&
    sizeof(SmaDiskParameter72) == 72 && sizeof(SmaDiskAlias) == 34 &&
    sizeof(SmaDiskAliasGroup) == 196 ? 1 : -1];

extern "C" {
extern SmaDiskAliasGroup* DAT_202144ec;
extern SmaDiskAlias* DAT_202144f8;
extern char* DAT_202144fc;
extern SmaDiskParameter72* DAT_20214500;
extern SmaBoneName* DAT_20214504;
extern SmaDiskKeyFrame32* DAT_20214508;
extern SmaDiskBoneTrack6* DAT_2021450c;
extern SmaDiskAction40* DAT_20214514;
char* __cdecl strcpy(char*, const char*);
#pragma intrinsic(strcpy)
}

#endif
