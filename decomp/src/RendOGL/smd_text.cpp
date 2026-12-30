#include "ogl_action_init.h"
#include "ogl_script.h"

extern "C" {
__declspec(dllimport) int __cdecl sscanf(const char*, const char*, ...);
__declspec(dllimport) char* __cdecl strchr(const char*, int);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl _strnicmp(const char*, const char*, uint);
uint __cdecl strlen(const char*);
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(strlen, memset)
float __cdecl ParseScriptFloat(const char*);
int __cdecl ParseScriptInteger(const char*);
int __cdecl IsTrueScriptString(const char*);
void __cdecl ParseThreeFloats(const char*, float*);

uint DAT_2021449c;
OGLSmdKeyPose DAT_202144a0;
OGLScriptKeyword DAT_2009efa0[] = {{1, "Var"}, {0, 0}};
OGLScriptKeyword DAT_2009efb0[] = {
    {2, "RotX"}, {3, "RotY"}, {4, "RotZ"}, {5, "Rot"},
    {6, "TransX"}, {7, "TransY"}, {8, "TransZ"}, {9, "Trans"},
    {10, "Spline"}, {11, "Smooth"}, {12, "Disable"}, {13, "Enable"},
    {14, "EffectorNum"}, {15, "EffectorName"}, {0, 0}
};
OGLScriptKeyword DAT_2009f028[] = {{1, "KeyFrame"}, {0, 0}};
OGLScriptKeyword DAT_2009f038[] = {{1, "Input"}, {2, "Bone"}, {0, 0}};
OGLScriptKeyword DAT_2009f050[] = {{1, "Alias"}, {2, "Group"}, {0, 0}};
OGLScriptKeyword DAT_2009f068[] = {
    {1, "Alias"}, {2, "Bone"}, {3, "TakeDamage"}, {4, "Type"}, {0, 0}
};
OGLScriptKeyword DAT_2009f090[] = {
    {1, ".StartScript"}, {2, ".EndScript"}, {3, ".Action"},
    {4, "Version"}, {5, "Aliases"}, {0, 0}
};
}

int OGLSmdAnimationResource::ParseSmdActionParameters(OGLSmdAction* action, char* text) {
    char *key, *value;
    int token;
    while ((token = ParseScriptNamedToken(&text, DAT_2009efa0, &key, &value)) > 0) {
        switch (token) {
        case 1:
            OGLSmdActionParameter param;
            char arg[32], secondary[32];
            strcpy(param.name, key);
            strcpy(param.secondary_name, key);
            param.default_value = 0;
            int count = sscanf(value, "%s %s", arg, secondary);
            if (count == 2) strcpy(param.secondary_name, secondary);
            if (count >= 1) {
                if (*arg == '"') {
                    param.type = 2;
                    int len = strlen(arg + 1);
                    char* copy = AllocateParameterText(len);
                    strcpy(copy, arg + 1);
                    copy[len - 1] = 0;
                    param.default_text = copy;
                } else if (strchr(arg, '.')) {
                    param.type = 0;
                    sscanf(arg, "%f", &param.default_float);
                } else if (strchr(arg, 'x')) {
                    param.type = 1;
                    sscanf(arg, "%x", &param.default_value);
                } else {
                    param.type = 1;
                    sscanf(arg, "%d", &param.default_value);
                }
            }
            action->parameters.Append(param);
            break;
        }
    }
    return 1;
}

int OGLSmdAnimationResource::ParseSmdBoneKeyFrame(OGLSmdBoneTrack* track, int index, char* text) {
    OGLSmdBone* bone = owner->bones[track->bone_index];
    char *key, *value;
    int token;
    float v[3];
    while ((token = ParseScriptNamedToken(&text, DAT_2009efb0, &key, &value)) > 0) {
        switch (token) {
        case 2: DAT_202144a0.rotation[0] = -ParseScriptFloat(value); break;
        case 3: DAT_202144a0.rotation[1] = ParseScriptFloat(value); break;
        case 4: DAT_202144a0.rotation[2] = -ParseScriptFloat(value); break;
        case 5:
            ParseThreeFloats(value, v);
            DAT_202144a0.rotation[0] = -v[0];
            DAT_202144a0.rotation[1] = v[1];
            DAT_202144a0.rotation[2] = -v[2];
            break;
        case 6: DAT_202144a0.position[1] = -ParseScriptFloat(value) * scale; break;
        case 7: DAT_202144a0.position[2] = ParseScriptFloat(value) * scale; break;
        case 8: DAT_202144a0.position[0] = -ParseScriptFloat(value) * scale; break;
        case 9:
            ParseThreeFloats(value, v);
            DAT_202144a0.position[1] = -v[0] * scale;
            DAT_202144a0.position[2] = v[1] * scale;
            DAT_202144a0.position[0] = -v[2] * scale;
            break;
        case 10:
            if (IsTrueScriptString(value)) DAT_2021449c |= 0x100;
            else DAT_2021449c &= ~0x100;
            break;
        case 11:
            if (IsTrueScriptString(value)) DAT_2021449c |= 0x200;
            else DAT_2021449c &= ~0x200;
            break;
        case 12: DAT_2021449c |= 0x800; break;
        case 13: DAT_2021449c &= ~0x800; break;
        case 14:
            if (value && *value) DAT_2021449c |= ParseScriptInteger(value) & 255;
            else g_pEngine_import->methods->log(g_pEngine_import, 3,
                "Missing EffectorNum argument for animation script\n");
            break;
        case 15:
            if (value && *value) {
                int material = bone->FindBoneMaterialIndexByName(value);
                if (material == -1)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "Can't find Effector '%s' for bone '%s' in animation script\n", value, bone->name);
                else DAT_2021449c |= material & 255;
            } else g_pEngine_import->methods->log(g_pEngine_import, 3,
                "Missing EffectorName argument for bone '%s' in animation script\n", bone->name);
            break;
        }
    }
    DAT_2021449c |= 0x400;
    OGLSmdKeyFrame frame;
    frame.frame_index = index;
    frame.flags = DAT_2021449c;
    frame.pose = DAT_202144a0;
    if (index < track->keys.count) {
        OGLSmdKeyFrame* dest = &track->keys[index];
        if (track->keys[index].flags & 0x400) {
            g_pEngine_import->methods->log(g_pEngine_import, 5,
                "Duplicate KeyFrame %i for bone '%s'", index, owner->bones[track->bone_index]->name);
            return 0;
        }
        *dest = frame;
    } else {
        OGLSmdKeyFrame empty;
        memset(&empty, 0, sizeof(empty));
        while (track->keys.count < index) track->keys.Append(empty);
        track->keys.Append(frame);
    }
    return 1;
}

int OGLSmdAnimationResource::ParseSmdActionBoneTrack(OGLSmdAction* action, char* name, char* text) {
    int index;
    OGLSmdBoneTrack* track = new OGLSmdBoneTrack;
    OGLSmdBone* bone = owner->FindSmdBoneByBaseName(name);
    if (!bone) {
        g_pEngine_import->methods->log(g_pEngine_import, 5,
            "Bone <%s> not found (Model: %s, Action: %s)\n", name, owner->name, action->name);
        return 0;
    }
    track->bone_index = bone->index;
    while (action->tracks.count <= bone->index) action->tracks.Grow(1);
    action->tracks[bone->index] = track;
    memset(&DAT_202144a0, 0, sizeof(DAT_202144a0));
    DAT_2021449c = 0;
    char *key, *value;
    int token;
    while ((token = ParseScriptNamedToken(&text, DAT_2009f028, &key, &value)) > 0) {
        switch (token) {
        case 1:
            sscanf(key, "%i", &index);
            ParseSmdBoneKeyFrame(track, index, value);
            break;
        }
    }
    if (!track->keys.count) return 1;
    OGLSmdKeyFrame previous;
    memset(&previous, 0, sizeof(previous));
    for (int i = 0; i < track->keys.count; ++i) {
        OGLSmdKeyFrame* frame = &track->keys[i];
        if (frame->flags & 0x400) previous = *frame;
        else *frame = previous;
    }
    previous.pose = track->keys[track->keys.count - 1].pose;
    previous.flags |= 0x400;
    track->keys.Append(previous);
    return 1;
}

int OGLSmdAnimationResource::ParseSmdBoneAliases(char* text) {
    char *key, *value;
    int token;
    while ((token = ParseScriptNamedToken(&text, DAT_2009f050, &key, &value)) > 0) {
        switch (token) {
        case 1: {
            if (!value || !key) {
                g_pEngine_import->methods->log(g_pEngine_import, 3,
                    "Missing alias parameters in script for model <%s>\n", owner->name);
                return 0;
            }
            OGLSmdBone* bone = owner->FindSmdBoneByBaseName(value);
            if (!bone) {
                g_pEngine_import->methods->log(g_pEngine_import, 3,
                    "Can't find bone '%s' for alias '%s' (Model: '%s')\n", value, key, owner->name);
                return 0;
            }
            OGLSmdAlias alias;
            strcpy(alias.name, key);
            alias.bone_index = bone->index;
            owner->aliases.Append(alias);
            break;
        }
        case 2:
            if (!value) {
                g_pEngine_import->methods->log(g_pEngine_import, 3,
                    "Missing Group parameters in script for model <%s>\n", owner->name);
                return 0;
            }
            ParseSmdBoneAliasGroup(value);
            break;
        }
    }
    return 1;
}

int OGLSmdAnimationResource::ParseSmdBoneAliasGroup(char* text) {
    OGLSmdAliasGroup* group = new OGLSmdAliasGroup;
    char *key, *value;
    int token;
    while ((token = ParseScriptNamedToken(&text, DAT_2009f068, &key, &value)) > 0) {
        switch (token) {
        case 1:
            if (!value || !*value) {
                g_pEngine_import->methods->log(g_pEngine_import, 3,
                    "Missing 'alias name' parameters in script for model <%s>\n", owner->name);
                delete group;
                return 0;
            }
            strcpy(group->name, value);
            break;
        case 2: {
            if (!value || !*value) {
                g_pEngine_import->methods->log(g_pEngine_import, 3,
                    "Missing 'bone name' parameters in script for model <%s>\n", owner->name);
                delete group;
                return 0;
            }
            OGLSmdBone* bone = owner->FindSmdBoneByBaseName(value);
            if (!bone) {
                g_pEngine_import->methods->log(g_pEngine_import, 3,
                    "Can't find bone '%s'(Model: '%s')\n", value, owner->name);
                delete group;
                return 0;
            }
            group->bone_indices.Append(bone->index);
            break;
        }
        case 3:
            if (!value || !*value) {
                g_pEngine_import->methods->log(g_pEngine_import, 3,
                    "Missing 'TakeDamage' parameters in script for model <%s>\n", owner->name);
                delete group;
                return 0;
            }
            group->take_damage = ParseScriptFloat(value);
            break;
        case 4:
            if (!value || !*value) {
                g_pEngine_import->methods->log(g_pEngine_import, 3,
                    "Missing 'Type' parameters in script for model <%s>\n", owner->name);
                delete group;
                return 0;
            }
            if (!_strnicmp(value, "Leg", 3)) group->type = 2;
            else if (!_strnicmp(value, "Hand", 4)) group->type = 1;
            else if (!_strnicmp(value, "Head", 4)) group->type = 3;
            else if (!_stricmp(value, "Body")) group->type = 0;
            else group->type = -1;
            break;
        }
    }
    owner->alias_groups.Append(group);
    return 1;
}
