#define SHINEMAP_V51
#include "../ShineMap/sma.h"

extern "C" {
uint g_nSmaTextFlags;
SmaKeyPose g_smaTextPose;
EffectorKeyword g_smaParamKeywords[] = {{1, "Var"}, {0, 0}};
EffectorKeyword g_smaKeyFrameKeywords[] = {
    {2, "RotX"}, {3, "RotY"}, {4, "RotZ"}, {5, "Rot"},
    {6, "TransX"}, {7, "TransY"}, {8, "TransZ"}, {9, "Trans"},
    {10, "Spline"}, {11, "Smooth"}, {12, "Disable"}, {13, "Enable"},
    {14, "EffectorNum"}, {15, "EffectorName"}, {0, 0}
};
EffectorKeyword g_smaTrackKeywords[] = {{1, "KeyFrame"}, {0, 0}};
EffectorKeyword g_smaActionBodyKeywords[] = {{1, "Input"}, {2, "Bone"}, {0, 0}};
EffectorKeyword g_smaAliasesKeywords[] = {{1, "Alias"}, {2, "Group"}, {0, 0}};
EffectorKeyword g_smaAliasGroupKeywords[] = {
    {1, "Alias"}, {2, "Bone"}, {3, "TakeDamage"}, {4, "Type"}, {0, 0}
};
EffectorKeyword g_smaScriptKeywords[] = {
    {1, ".StartScript"}, {2, ".EndScript"}, {3, ".Action"},
    {4, "Version"}, {5, "Aliases"}, {0, 0}
};
}

// @va v51=0x00456b00 name=Sma_ParseActionParams
int SmaAnimation::ParseSmdActionParameters(SmaAction* action, char* text) {
    char *key, *value;
    int token;
    while ((token = ReadEffectorDirective(&text, g_smaParamKeywords, &key, &value)) > 0) {
        switch (token) {
        case 1:
            SmaActionParameter param;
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
                    char* copy = (char*)AllocateCompilerMemory(len);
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

// @va v51=0x00456d60 name=SmaModel::Sma_ParseBoneKeyFrames
int SmaAnimation::ParseSmdBoneKeyFrame(SmaBoneTrack* track, int index, char* text) {
    CSmdBoneEx* bone = (CSmdBoneEx*)owner->bones[track->bone_index];
    char *key, *value;
    int token;
    float v[3];
    while ((token = ReadEffectorDirective(&text, g_smaKeyFrameKeywords, &key, &value)) > 0) {
        switch (token) {
        case 2: g_smaTextPose.rotation[0] = -ParseEffectorFloat(value); break;
        case 3: g_smaTextPose.rotation[1] = ParseEffectorFloat(value); break;
        case 4: g_smaTextPose.rotation[2] = -ParseEffectorFloat(value); break;
        case 5:
            ParseEffectorVec3(value, v);
            g_smaTextPose.rotation[0] = -v[0];
            g_smaTextPose.rotation[1] = v[1];
            g_smaTextPose.rotation[2] = -v[2];
            break;
        case 6: g_smaTextPose.position[1] = -ParseEffectorFloat(value) * scale; break;
        case 7: g_smaTextPose.position[2] = ParseEffectorFloat(value) * scale; break;
        case 8: g_smaTextPose.position[0] = -ParseEffectorFloat(value) * scale; break;
        case 9:
            ParseEffectorVec3(value, v);
            g_smaTextPose.position[1] = -v[0] * scale;
            g_smaTextPose.position[2] = v[1] * scale;
            g_smaTextPose.position[0] = -v[2] * scale;
            break;
        case 10:
            if (Sma_ParseBoneFlag(value)) g_nSmaTextFlags |= 0x100;
            else g_nSmaTextFlags &= ~0x100;
            break;
        case 11:
            if (Sma_ParseBoneFlag(value)) g_nSmaTextFlags |= 0x200;
            else g_nSmaTextFlags &= ~0x200;
            break;
        case 12: g_nSmaTextFlags |= 0x800; break;
        case 13: g_nSmaTextFlags &= ~0x800; break;
        case 14:
            if (value && *value) g_nSmaTextFlags |= ParseEffectorInteger(value) & 255;
            else PrintCompilerDiagnostic(3,
                "Missing EffectorNum argument for animation script\n");
            break;
        case 15:
            if (value && *value) {
                int material = bone->FindBoneMaterialIndexByName(value);
                if (material == -1)
                    PrintCompilerDiagnostic(3,
                        "Can't find Effector '%s' for bone '%s' in animation script\n", value, bone->name);
                else g_nSmaTextFlags |= material & 255;
            } else PrintCompilerDiagnostic(3,
                "Missing EffectorName argument for bone '%s' in animation script\n", bone->name);
            break;
        }
    }
    g_nSmaTextFlags |= 0x400;
    SmaKeyFrame frame;
    frame.frame_index = index;
    frame.flags = g_nSmaTextFlags;
    frame.pose = g_smaTextPose;
    if (index < track->keys.count) {
        SmaKeyFrame* dest = &track->keys[index];
        if (track->keys[index].flags & 0x400) {
            PrintCompilerDiagnostic(5,
                "Duplicate KeyFrame %i for bone '%s'", index, owner->bones[track->bone_index]->name);
            return 0;
        }
        *dest = frame;
    } else {
        SmaKeyFrame empty;
        memset(&empty, 0, sizeof(empty));
        while (track->keys.count < index) track->keys.Append(empty);
        track->keys.Append(frame);
    }
    return 1;
}

// @va v51=0x00457170 name=Sma_ParseActionBones
int SmaAnimation::ParseSmdActionBoneTrack(SmaAction* action, char* name, char* text) {
    int index;
    SmaBoneTrack* track = new SmaBoneTrack;
    CSmdBone* bone = owner->FindSmdBoneByBaseName(name);
    if (!bone) {
        PrintCompilerDiagnostic(5,
            "Bone <%s> not found (Model: %s, Action: %s)\n", name, owner->name, action->name);
        return 0;
    }
    track->bone_index = bone->index;
    while (action->tracks.count <= bone->index) action->tracks.Grow(1);
    action->tracks[bone->index] = track;
    memset(&g_smaTextPose, 0, sizeof(g_smaTextPose));
    g_nSmaTextFlags = 0;
    char *key, *value;
    int token;
    while ((token = ReadEffectorDirective(&text, g_smaTrackKeywords, &key, &value)) > 0) {
        switch (token) {
        case 1:
            sscanf(key, "%i", &index);
            ParseSmdBoneKeyFrame(track, index, value);
            break;
        }
    }
    if (!track->keys.count) return 1;
    SmaKeyFrame previous;
    memset(&previous, 0, sizeof(previous));
    for (int i = 0; i < track->keys.count; ++i) {
        SmaKeyFrame* frame = &track->keys[i];
        if (frame->flags & 0x400) previous = *frame;
        else *frame = previous;
    }
    previous.pose = track->keys[track->keys.count - 1].pose;
    previous.flags |= 0x400;
    track->keys.Append(previous);
    return 1;
}

// @va v51=0x00457380 name=SmaModel::Sma_ParseAliasGroup
int SmaAnimation::ParseSmdBoneAliases(char* text) {
    char *key, *value;
    int token;
    while ((token = ReadEffectorDirective(&text, g_smaAliasesKeywords, &key, &value)) > 0) {
        switch (token) {
        case 1: {
            if (!value || !key) {
                PrintCompilerDiagnostic(3,
                    "Missing alias parameters in script for model <%s>\n", owner->name);
                return 0;
            }
            CSmdBone* bone = owner->FindSmdBoneByBaseName(value);
            if (!bone) {
                PrintCompilerDiagnostic(3,
                    "Can't find bone '%s' for alias '%s' (Model: '%s')\n", value, key, owner->name);
                return 0;
            }
            SmdAlias alias;
            strcpy(alias.name, key);
            alias.bone_index = bone->index;
            owner->aliases.Append(alias);
            break;
        }
        case 2:
            if (!value) {
                PrintCompilerDiagnostic(3,
                    "Missing Group parameters in script for model <%s>\n", owner->name);
                return 0;
            }
            ParseSmdBoneAliasGroup(value);
            break;
        }
    }
    return 1;
}

// @va v51=0x00457530 name=SmaModel::Sma_ParseAliasParams
int SmaAnimation::ParseSmdBoneAliasGroup(char* text) {
    SmdAliasGroup* group = new SmdAliasGroup;
    char *key, *value;
    int token;
    while ((token = ReadEffectorDirective(&text, g_smaAliasGroupKeywords, &key, &value)) > 0) {
        switch (token) {
        case 1:
            if (!value || !*value) {
                PrintCompilerDiagnostic(3,
                    "Missing 'alias name' parameters in script for model <%s>\n", owner->name);
                delete group;
                return 0;
            }
            strcpy(group->name, value);
            break;
        case 2: {
            if (!value || !*value) {
                PrintCompilerDiagnostic(3,
                    "Missing 'bone name' parameters in script for model <%s>\n", owner->name);
                delete group;
                return 0;
            }
            CSmdBone* bone = owner->FindSmdBoneByBaseName(value);
            if (!bone) {
                PrintCompilerDiagnostic(3,
                    "Can't find bone '%s'(Model: '%s')\n", value, owner->name);
                delete group;
                return 0;
            }
            group->bone_indices.Append(bone->index);
            break;
        }
        case 3:
            if (!value || !*value) {
                PrintCompilerDiagnostic(3,
                    "Missing 'TakeDamage' parameters in script for model <%s>\n", owner->name);
                delete group;
                return 0;
            }
            group->take_damage = ParseEffectorFloat(value);
            break;
        case 4:
            if (!value || !*value) {
                PrintCompilerDiagnostic(3,
                    "Missing 'Type' parameters in script for model <%s>\n", owner->name);
                delete group;
                return 0;
            }
            if (!CompareStringPrefixIgnoreCase(value, "Leg", 3)) group->type = 2;
            else if (!CompareStringPrefixIgnoreCase(value, "Hand", 4)) group->type = 1;
            else if (!CompareStringPrefixIgnoreCase(value, "Head", 4)) group->type = 3;
            else if (!CompareStringsIgnoreCase(value, "Body")) group->type = 0;
            else group->type = -1;
            break;
        }
    }
    owner->alias_groups.Append(group);
    return 1;
}

static inline void ParseActionBody(SmaAnimation* resource, SmaAction* action, char* body) {
    char *name, *params;
    int sub;
    while ((sub = ReadEffectorDirective(&body, g_smaActionBodyKeywords, &name, &params)) > 0) {
        switch (sub) {
        case 1: resource->ParseSmdActionParameters(action, params); break;
        case 2: resource->ParseSmdActionBoneTrack(action, name, params); break;
        }
    }
}

// @va v51=0x00457830 name=SmaModel::Sma_ParseAnimScript
int SmaAnimation::ParseSmdAnimationText(char* text) {
    int started = 0;
    char *key, *value;
    int token;
    while ((token = ReadEffectorDirective(&text, g_smaScriptKeywords, &key, &value)) >= 0) {
        if (!started && token != 1) continue;
        switch (token) {
        case 1: started = 1; break;
        case 2: return 1;
        case 5: ParseSmdBoneAliases(value); break;
        case 4: {
            float version = ParseEffectorFloat(value);
            if (version != 1.0) {
                PrintCompilerDiagnostic(5,
                    "Anim Script version (%f) must be %f\n", version, 1.0);
                return 0;
            }
            break;
        }
        case 3: {
            SmaAction* action = new SmaAction(key);
            int index = actions.count;
            action->index = index;
            actions.Append(action);
            ParseActionBody(this, action, value);
            break;
        }
        }
    }
    return 1;
}
