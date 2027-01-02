#define SHINEMAP_V51
#include "../ShineMap/sma.h"

extern "C" {
uint g_nSmaRecFlags;
SmaKeyPose g_smaRecPose;
SmaDiskAliasGroup* g_pSmaAliasGroups;
int g_nSmaAliasGroupCount, g_nSmaAliasCount;
SmaDiskAlias* g_pSmaAliases;
char* g_pSmaParamData;
SmaDiskParameter72* g_pSmaParams;
SmaBoneName* g_pSmaBoneNames;
SmaDiskKeyFrame32* g_pSmaKeyFrames;
SmaDiskBoneTrack6* g_pSmaBones;
int g_nSmaActionCount;
SmaDiskAction40* g_pSmaActions;
SmaHeader* g_pSmaHeader;
}

// @va v51=0x00458dd0 name=Sma_LoadActionParams
void SmaAnimation::LoadSmaActionParameter(int index, SmaAction* action) {
    SmaDiskParameter72* disk = &g_pSmaParams[index];
    SmaActionParameter param;
    memset(&param, 0, sizeof(param));
    strcpy(param.name, disk->name);
    strcpy(param.secondary_name, disk->extra);
    switch (disk->value_type) {
    case 0:
        param.default_float = *(float*)(g_pSmaParamData + disk->data_offset);
        break;
    case 1:
        param.default_value = *(int*)(g_pSmaParamData + disk->data_offset);
        break;
    case 2: {
        char* text = &g_pSmaParamData[disk->data_offset];
        param.default_text = (char*)AllocateCompilerMemory(strlen(text) + 1);
        strcpy(param.default_text, text);
        break;
    }
    }
    action->parameters.Append(param);
}

// @va v51=0x00458f10 name=Sma_LoadBoneKeyFrames
void SmaAnimation::LoadSmaBoneKeyFrame(int index, SmaBoneTrack* track, SmaAction*) {
    SmaDiskKeyFrame32* disk = &g_pSmaKeyFrames[index];
    g_smaRecPose.rotation[0] = -disk->rotation[0];
    g_smaRecPose.rotation[1] = disk->rotation[1];
    g_smaRecPose.rotation[2] = -disk->rotation[2];
    g_smaRecPose.position[1] = -disk->translation[0] * scale;
    g_smaRecPose.position[2] = disk->translation[1] * scale;
    g_smaRecPose.position[0] = -disk->translation[2] * scale;
    g_nSmaRecFlags = disk->flags | 0x400;
    SmaKeyFrame key;
    key.flags = g_nSmaRecFlags;
    key.frame_index = disk->frame_index;
    key.pose = g_smaRecPose;
    if (disk->frame_index < track->keys.count) {
        SmaKeyFrame* dest = &track->keys[disk->frame_index];
        if (track->keys[disk->frame_index].flags & 0x400) {
            PrintCompilerDiagnostic(3,
                "Duplicate KeyFrame %i for bone '%s'", disk->frame_index,
                owner->bones[track->bone_index]->name);
            return;
        }
        *dest = key;
    } else {
        SmaKeyFrame empty;
        memset(&empty, 0, sizeof(empty));
        while (track->keys.count < disk->frame_index) track->keys.Append(empty);
        track->keys.Append(key);
    }
}

// @va v51=0x004590a0 name=Sma_LoadActionBones
void SmaAnimation::LoadSmaActionBoneTrack(int index, SmaAction* action) {
    SmaDiskBoneTrack6* disk = &g_pSmaBones[index];
    SmaBoneTrack* track = new SmaBoneTrack;
    CSmdBone* bone = owner->FindSmdBoneByBaseName(g_pSmaBoneNames[disk->bone_name_index]);
    if (!bone) {
        PrintCompilerDiagnostic(5,
            "Bone <%s> not found (Model: %s, Action: %s)\n",
            g_pSmaBoneNames[disk->bone_name_index], owner->name, action->name);
        return;
    }
    track->bone_index = bone->index;
    memset(&g_smaRecPose, 0, sizeof(g_smaRecPose));
    g_nSmaRecFlags = 0;
    while (action->tracks.count <= bone->index) action->tracks.Grow(1);
    action->tracks[bone->index] = track;
    for (int i = 0; i < disk->key_count; ++i)
        LoadSmaBoneKeyFrame(disk->first_key + i, track, action);
    if (!track->keys.count) return;
    SmaKeyFrame previous;
    memset(&previous, 0, sizeof(previous));
    for (i = 0; i < track->keys.count; ++i) {
        SmaKeyFrame* frame = &track->keys[i];
        if (frame->flags & 0x400) previous = *frame;
        else *frame = previous;
    }
    previous.pose = track->keys[track->keys.count - 1].pose;
    previous.flags |= 0x400;
    track->keys.Append(previous);
}

// @va v51=0x00459290 name=SmaModel::Sma_LoadActions
void SmaAnimation::LoadSmaAnimationAction(int index) {
    SmaDiskAction40* disk = &g_pSmaActions[index];
    SmaAction* action = new SmaAction(disk->name);
    action->index = actions.count;
    actions.Append(action);
    for (int i = 0; i < disk->parameter_count; ++i)
        LoadSmaActionParameter(disk->first_parameter + i, action);
    for (i = 0; i < disk->track_count; ++i)
        LoadSmaActionBoneTrack(disk->first_track + i, action);
}

// @va v51=0x004593a0 name=SmaModel::Sma_LoadAliasGroups
void SmaAnimation::LoadSmaBoneAliasGroup(int index) {
    SmaDiskAliasGroup* disk = &g_pSmaAliasGroups[index];
    int i = 0;
    SmdAliasGroup* group = new SmdAliasGroup;
    for (; disk->bone_names[i] >= 0; ++i) {
        CSmdBone* bone = owner->FindSmdBoneByBaseName(g_pSmaBoneNames[disk->bone_names[i]]);
        if (!bone) {
            PrintCompilerDiagnostic(3,
                "Can't find bone '%s' for alias '%s' (Model: '%s')\n",
                g_pSmaBoneNames[disk->bone_names[i]], disk->name, owner->name);
            delete group;
            return;
        }
        group->bone_indices.Append(bone->index);
    }
    strcpy(group->name, disk->name);
    group->take_damage = disk->take_damage;
    if (!CompareStringPrefixIgnoreCase(disk->type, "Leg", 3)) group->type = 2;
    else if (!CompareStringPrefixIgnoreCase(disk->type, "Hand", 4)) group->type = 1;
    else if (!CompareStringPrefixIgnoreCase(disk->type, "Head", 4)) group->type = 3;
    else if (!CompareStringsIgnoreCase(disk->type, "Body")) group->type = 0;
    else group->type = -1;
    owner->alias_groups.Append(group);
}

// @va v51=0x004595d0 name=SmaModel::Sma_LoadArchive
int SmaAnimation::LoadSmaAnimationSections(char* file_name) {
    CResFile* file = new CResFile(file_name);
    file->mfOpen(1);
    if (file->mfGetError()) {
        delete file;
        return 0;
    }

    uint bytes;
    int i;
#define LOAD_SECTION(label, dest, type) \
    bytes = file->mfFileRead(label); \
    dest = (type*)file->mfFileGetBuf(label)
#define CHECK_SECTION(label, type) \
    if (bytes % sizeof(type)) { \
        PrintCompilerDiagnostic(3, \
            "Incorrect size of " label " in file <%s>\n", file_name); \
        delete file; \
        return 0; \
    }

    LOAD_SECTION("MAHeader", g_pSmaHeader, SmaHeader);
    if (bytes != sizeof(SmaHeader) || g_pSmaHeader->version != 1.0) {
        PrintCompilerDiagnostic(3, "Incorrect SMA file <%s>", file_name);
        delete file;
        return 0;
    }
    LOAD_SECTION("MAActions", g_pSmaActions, SmaDiskAction40);
    g_nSmaActionCount = bytes / sizeof(SmaDiskAction40);
    CHECK_SECTION("Actions", SmaDiskAction40)
    LOAD_SECTION("MABones", g_pSmaBones, SmaDiskBoneTrack6);
    CHECK_SECTION("Bones", SmaDiskBoneTrack6)
    LOAD_SECTION("MAKeyFrames", g_pSmaKeyFrames, SmaDiskKeyFrame32);
    CHECK_SECTION("Key Frames", SmaDiskKeyFrame32)
    LOAD_SECTION("MABoneNames", g_pSmaBoneNames, SmaBoneName);
    CHECK_SECTION("Bone Names", SmaBoneName)
    LOAD_SECTION("MAParams", g_pSmaParams, SmaDiskParameter72);
    CHECK_SECTION("Params", SmaDiskParameter72)
    LOAD_SECTION("MAParamData", g_pSmaParamData, char);
    LOAD_SECTION("MAAliases", g_pSmaAliases, SmaDiskAlias);
    g_nSmaAliasCount = bytes / sizeof(SmaDiskAlias);
    CHECK_SECTION("Aliases", SmaDiskAlias)
    LOAD_SECTION("MAAliasGroups", g_pSmaAliasGroups, SmaDiskAliasGroup);
    g_nSmaAliasGroupCount = bytes / sizeof(SmaDiskAliasGroup);
    CHECK_SECTION("AliasGroups", SmaDiskAliasGroup)
#undef LOAD_SECTION
#undef CHECK_SECTION

    for (i = 0; i < g_nSmaActionCount; ++i)
        LoadSmaAnimationAction(i);
    for (i = 0; i < g_nSmaAliasCount; ++i) {
        SmaDiskAlias* disk = &g_pSmaAliases[i];
        CSmdBone* bone = owner->FindSmdBoneByBaseName(g_pSmaBoneNames[disk->bone_name_index]);
        if (!bone) {
            PrintCompilerDiagnostic(3,
                "Can't find bone '%s' for alias '%s' (Model: '%s')\n",
                g_pSmaBoneNames[disk->bone_name_index], disk->name, owner->name);
            continue;
        }
        SmdAlias alias;
        strcpy(alias.name, disk->name);
        alias.bone_index = bone->index;
        owner->aliases.Append(alias);
    }
    for (i = 0; i < g_nSmaAliasGroupCount; ++i)
        LoadSmaBoneAliasGroup(i);
    delete file;
    return 1;
}
