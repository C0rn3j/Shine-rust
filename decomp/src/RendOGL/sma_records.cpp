#include "ogl_sma.h"
#include "ogl_action_init.h"
#include "ogl_resfile.h"

extern "C" {
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl _strnicmp(const char*, const char*, uint);
uint __cdecl strlen(const char*);
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(strlen, memset)
uint DAT_202144d0;
OGLSmdKeyPose DAT_202144d4;
SmaDiskAliasGroup* DAT_202144ec;
int DAT_202144f0, DAT_202144f4;
SmaDiskAlias* DAT_202144f8;
char* DAT_202144fc;
SmaDiskParameter72* DAT_20214500;
SmaBoneName* DAT_20214504;
SmaDiskKeyFrame32* DAT_20214508;
SmaDiskBoneTrack6* DAT_2021450c;
int DAT_20214510;
SmaDiskAction40* DAT_20214514;
SmaHeader* DAT_20214518;
}

void OGLSmdAnimationResource::LoadSmaActionParameter(int index, OGLSmdAction* action) {
    SmaDiskParameter72* disk = &DAT_20214500[index];
    OGLSmdActionParameter param;
    memset(&param, 0, sizeof(param));
    strcpy(param.name, disk->name);
    strcpy(param.secondary_name, disk->extra);
    switch (disk->value_type) {
    case 0:
        param.default_float = *(float*)(DAT_202144fc + disk->data_offset);
        break;
    case 1:
        param.default_value = *(int*)(DAT_202144fc + disk->data_offset);
        break;
    case 2: {
        char* text = DAT_202144fc + disk->data_offset;
        param.default_text = AllocateParameterText(strlen(text) + 1);
        strcpy(param.default_text, text);
        break;
    }
    }
    action->parameters.Append(param);
}

void OGLSmdAnimationResource::LoadSmaBoneKeyFrame(int index, OGLSmdBoneTrack* track,
                                                OGLSmdAction*) {
    SmaDiskKeyFrame32* disk = &DAT_20214508[index];
    DAT_202144d4.rotation[0] = -disk->rotation[0];
    DAT_202144d4.rotation[1] = disk->rotation[1];
    DAT_202144d4.rotation[2] = -disk->rotation[2];
    DAT_202144d4.position[1] = -disk->translation[0] * scale;
    DAT_202144d4.position[2] = disk->translation[1] * scale;
    DAT_202144d4.position[0] = -disk->translation[2] * scale;
    DAT_202144d0 = disk->flags | 0x400;
    OGLSmdKeyFrame key;
    key.flags = DAT_202144d0;
    key.frame_index = disk->frame_index;
    key.pose = DAT_202144d4;
    if (disk->frame_index < track->keys.count) {
        OGLSmdKeyFrame* dest = &track->keys[disk->frame_index];
        if (track->keys[disk->frame_index].flags & 0x400) {
            g_pEngine_import->methods->log(g_pEngine_import, 3,
                "Duplicate KeyFrame %i for bone '%s'", disk->frame_index,
                owner->bones[track->bone_index]->name);
            return;
        }
        *dest = key;
    } else {
        OGLSmdKeyFrame empty;
        memset(&empty, 0, sizeof(empty));
        while (track->keys.count < disk->frame_index) track->keys.Append(empty);
        track->keys.Append(key);
    }
}

void OGLSmdAnimationResource::LoadSmaActionBoneTrack(int index, OGLSmdAction* action) {
    SmaDiskBoneTrack6* disk = &DAT_2021450c[index];
    OGLSmdBoneTrack* track = new OGLSmdBoneTrack;
    OGLSmdBone* bone = owner->FindSmdBoneByBaseName(DAT_20214504[disk->bone_name_index]);
    if (!bone) {
        g_pEngine_import->methods->log(g_pEngine_import, 5,
            "Bone <%s> not found (Model: %s, Action: %s)\n",
            DAT_20214504[disk->bone_name_index], owner->name, action->name);
        return;
    }
    track->bone_index = bone->index;
    memset(&DAT_202144d4, 0, sizeof(DAT_202144d4));
    DAT_202144d0 = 0;
    while (action->tracks.count <= bone->index) action->tracks.Grow(1);
    action->tracks[bone->index] = track;
    for (int i = 0; i < disk->key_count; ++i)
        LoadSmaBoneKeyFrame(disk->first_key + i, track, action);
    if (!track->keys.count) return;
    OGLSmdKeyFrame previous;
    memset(&previous, 0, sizeof(previous));
    for (i = 0; i < track->keys.count; ++i) {
        OGLSmdKeyFrame* frame = &track->keys[i];
        if (frame->flags & 0x400) previous = *frame;
        else *frame = previous;
    }
    previous.pose = track->keys[track->keys.count - 1].pose;
    previous.flags |= 0x400;
    track->keys.Append(previous);
}

void OGLSmdAnimationResource::LoadSmaAnimationAction(int index) {
    SmaDiskAction40* disk = &DAT_20214514[index];
    OGLSmdAction* action = new OGLSmdAction(disk->name);
    action->index = actions.count;
    actions.Append(action);
    for (int i = 0; i < disk->parameter_count; ++i)
        LoadSmaActionParameter(disk->first_parameter + i, action);
    for (i = 0; i < disk->track_count; ++i)
        LoadSmaActionBoneTrack(disk->first_track + i, action);
}

void OGLSmdAnimationResource::LoadSmaBoneAliasGroup(int index) {
    SmaDiskAliasGroup* disk = &DAT_202144ec[index];
    int i = 0;
    OGLSmdAliasGroup* group = new OGLSmdAliasGroup;
    for (; disk->bone_names[i] >= 0; ++i) {
        OGLSmdBone* bone = owner->FindSmdBoneByBaseName(DAT_20214504[disk->bone_names[i]]);
        if (!bone) {
            g_pEngine_import->methods->log(g_pEngine_import, 3,
                "Can't find bone '%s' for alias '%s' (Model: '%s')\n",
                DAT_20214504[disk->bone_names[i]], disk->name, owner->name);
            delete group;
            return;
        }
        group->bone_indices.Append(bone->index);
    }
    strcpy(group->name, disk->name);
    group->take_damage = disk->take_damage;
    if (!_strnicmp(disk->type, "Leg", 3)) group->type = 2;
    else if (!_strnicmp(disk->type, "Hand", 4)) group->type = 1;
    else if (!_strnicmp(disk->type, "Head", 4)) group->type = 3;
    else if (!_stricmp(disk->type, "Body")) group->type = 0;
    else group->type = -1;
    owner->alias_groups.Append(group);
}

// Keep this after LoadSmaBoneAliasGroup so VC6 shares the EH epilogue.
int OGLSmdAnimationResource::LoadSmaAnimationSections(char* file_name) {
    OGLResourceFileHandle* file = new OGLResourceFileHandle(file_name);
    file->OpenResourceFile(1);
    if (file->GetResourceFileError()) {
        delete file;
        return 0;
    }

    uint bytes;
    int i;
#define LOAD_SECTION(label, dest, type) \
    bytes = file->LoadResourceEntryByName(label); \
    dest = (type*)file->GetCachedResourceEntryBufferByName(label)
#define CHECK_SECTION(label, type) \
    if (bytes % sizeof(type)) { \
        g_pEngine_import->methods->log(g_pEngine_import, 3, \
            "Incorrect size of " label " in file <%s>\n", file_name); \
        delete file; \
        return 0; \
    }

    LOAD_SECTION("MAHeader", DAT_20214518, SmaHeader);
    if (bytes != sizeof(SmaHeader) || DAT_20214518->version != 1.0) {
        g_pEngine_import->methods->log(g_pEngine_import, 3, "Incorrect SMA file <%s>", file_name);
        delete file;
        return 0;
    }
    LOAD_SECTION("MAActions", DAT_20214514, SmaDiskAction40);
    DAT_20214510 = bytes / sizeof(SmaDiskAction40);
    CHECK_SECTION("Actions", SmaDiskAction40)
    LOAD_SECTION("MABones", DAT_2021450c, SmaDiskBoneTrack6);
    CHECK_SECTION("Bones", SmaDiskBoneTrack6)
    LOAD_SECTION("MAKeyFrames", DAT_20214508, SmaDiskKeyFrame32);
    CHECK_SECTION("Key Frames", SmaDiskKeyFrame32)
    LOAD_SECTION("MABoneNames", DAT_20214504, SmaBoneName);
    CHECK_SECTION("Bone Names", SmaBoneName)
    LOAD_SECTION("MAParams", DAT_20214500, SmaDiskParameter72);
    CHECK_SECTION("Params", SmaDiskParameter72)
    LOAD_SECTION("MAParamData", DAT_202144fc, char);
    LOAD_SECTION("MAAliases", DAT_202144f8, SmaDiskAlias);
    DAT_202144f4 = bytes / sizeof(SmaDiskAlias);
    CHECK_SECTION("Aliases", SmaDiskAlias)
    LOAD_SECTION("MAAliasGroups", DAT_202144ec, SmaDiskAliasGroup);
    DAT_202144f0 = bytes / sizeof(SmaDiskAliasGroup);
    CHECK_SECTION("AliasGroups", SmaDiskAliasGroup)
#undef LOAD_SECTION
#undef CHECK_SECTION

    // The original releases the handle before consuming the cached sections.
    delete file;
    for (i = 0; i < DAT_20214510; ++i) LoadSmaAnimationAction(i);
    for (i = 0; i < DAT_202144f4; ++i) {
        SmaDiskAlias* disk = &DAT_202144f8[i];
        OGLSmdBone* bone = owner->FindSmdBoneByBaseName(DAT_20214504[disk->bone_name_index]);
        if (!bone) {
            g_pEngine_import->methods->log(g_pEngine_import, 3,
                "Can't find bone '%s' for alias '%s' (Model: '%s')\n",
                DAT_20214504[disk->bone_name_index], disk->name, owner->name);
            continue;
        }
        OGLSmdAlias alias;
        strcpy(alias.name, disk->name);
        alias.bone_index = bone->index;
        owner->aliases.Append(alias);
    }
    for (i = 0; i < DAT_202144f0; ++i) LoadSmaBoneAliasGroup(i);
    return 1;
}
