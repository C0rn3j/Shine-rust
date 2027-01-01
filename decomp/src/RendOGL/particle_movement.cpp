#include "ogl_effector.h"
#include "ogl_script.h"
#include "ogl_particle.h"

extern "C" {
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*) throw();
void __cdecl ParseThreeFloats(const char*, float*);
void __cdecl ParseNamedOrNumericColor(const char*, float*);
int __cdecl ParseScriptInteger(const char*);
float __cdecl ParseScriptFloat(const char*);
// Three independent tables, despite the identical grammar.
OGLScriptKeyword DAT_2009ff60[] = {{1, "WaveForm"}, {0, 0}};
OGLScriptKeyword DAT_2009ff70[] = {{1, "WaveForm"}, {0, 0}};
OGLScriptKeyword DAT_2009ff80[] = {{1, "WaveForm"}, {0, 0}};
OGLScriptKeyword DAT_2009ff90[] = {{1, "Type"}, {2, "Dir"}, {3, "VarDir"}, {0, 0}};
OGLScriptKeyword DAT_2009ffb0[] = {
    {1, "PlaneAxis"}, {2, "PlaneOffs"}, {3, "Sparks"}, {4, "NumSparks"}, {0, 0}
};
OGLScriptKeyword DAT_2009ffd8[] = {
    {7, "Yaw"}, {8, "VarYaw"}, {9, "Pitch"}, {10, "VarPitch"}, {11, "Speed"},
    {12, "VarSpeed"}, {13, "Life"}, {14, "VarLife"}, {20, "Size"}, {21, "StartSize"},
    {22, "EndSize"}, {23, "VarStartSize"}, {24, "VarEndSize"}, {25, "SegmOffs"},
    {26, "SegmsMax"}, {2, "Points"}, {3, "Lines"}, {5, "Polygons"}, {4, "PolySegs"},
    {6, "Beam"}, {15, "StartColor"}, {16, "VarStartColor"}, {17, "EndColor"},
    {18, "VarEndColor"}, {19, "Force"}, {27, "Move"}, {28, "StackSize"},
    {29, "Squeeze"}, {0, 0}
};
OGLScriptKeyword DAT_200a00c0[] = {
    {2, "TotalParticles"}, {9, "AllowMerge"}, {3, "Emits"}, {4, "VarEmits"},
    {1, "Particle"}, {5, "StartPos"}, {6, "VarStartPos"}, {7, "Collide"}, {8, "Life"}, {0, 0}
};
}

static __forceinline void ParseMovement(OGLParticleMovementStage* stage, char** text,
                                        OGLScriptKeyword* keywords, char** name, char** value) {
    int token;
    while ((token = ParseScriptNamedToken(text, keywords, name, value)) > 0) {
        switch (token) {
        case 1:
            g_Effector_manager.ParseEffectorWaveform(&stage->waveform, *value);
            break;
        }
    }
}

int OGLParticleSpray::ParseParticleWaveMovement(OGLEffector*, OGLParticleMovementStage* stage, char* text) {
    char *name, *value;
    try {
        ParseMovement(stage, &text, DAT_2009ff60, &name, &value);
        return 1;
    } OGL_CATCH("CREParticleSpray::mfCompileMoveTypeWave")
}

int OGLParticleSpray::ParseParticleWhirlMovement(OGLEffector*, OGLParticleMovementStage* stage, char* text) {
    char *name, *value;
    try {
        ParseMovement(stage, &text, DAT_2009ff70, &name, &value);
        return 1;
    } OGL_CATCH("CREParticleSpray::mfCompileMoveTypeWhirl")
}

int OGLParticleSpray::ParseParticleSqueezeMovement(OGLEffector*, OGLParticleMovementStage* stage, char* text) {
    char *name, *value;
    try {
        ParseMovement(stage, &text, DAT_2009ff80, &name, &value);
        return 1;
    } OGL_CATCH("CREParticleSpray::mfCompileMoveTypeSqueeze")
}

int OGLParticleSpray::ParseParticleMovementStage(OGLEffector* effect, OGLParticleMovementStage* move,
                                                OGLParticleMotionConfig* config, char* text) {
    char *name, *value;
    try {
        int token;
        while ((token = ParseScriptNamedToken(&text, DAT_2009ff90, &name, &value)) > 0) {
            char* arg = 0;
            if (name) arg = name;
            else if (value) arg = value;
            switch (token) {
            case 1:
                if (!arg || !*arg) {
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing parameters for Move Type in Particle Client Effector '%s' (Skipping)\n", effect->name);
                    return 0;
                }
                if (!_stricmp(arg, "Wave")) {
                    if (!ParseParticleWaveMovement(effect, move, value)) return 0;
                    move->kind = 0;
                } else if (!_stricmp(arg, "Whirl")) {
                    if (!ParseParticleWhirlMovement(effect, move, value)) return 0;
                    move->kind = 1;
                } else if (!_stricmp(arg, "Squeeze")) {
                    if (!ParseParticleSqueezeMovement(effect, move, value)) return 0;
                    move->kind = 2;
                } else {
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "Unknown move type '%s' in Effector '%s' (skipping)\n", arg, effect->name);
                    return 0;
                }
                break;
            case 2: ParseThreeFloats(arg, config->axis); break;
            case 3: ParseThreeFloats(arg, config->axis_variation); break;
            }
        }
        return 1;
    } OGL_CATCH("CREParticleSpray::mfCompileMove")
}

void OGLParticleSpray::ParseParticleCollisionParameters(OGLEffector* effect, OGLParticleSprayData* spray,
                                                       char* text, char* type) {
    char *name, *value;
    try {
        if (!_stricmp(type, "True")) spray->collision_mode = 1;
        else if (!_stricmp(type, "Plane")) spray->collision_mode = 2;
        else {
            g_pEngine_import->methods->log(g_pEngine_import, 3,
                "Can't determine collision type '%s' in Effector '%s' (skipping)\n", type, effect->name);
            spray->collision_mode = 0;
            return;
        }
        spray->secondary_multiplier = 4;
        spray->plane_axis[0] = 0;
        spray->plane_axis[1] = 0;
        spray->plane_axis[2] = -1;
        spray->plane_offset[0] = spray->plane_offset[1] = spray->plane_offset[2] = 0;
        int token;
        while ((token = ParseScriptNamedToken(&text, DAT_2009ffb0, &name, &value)) > 0) {
            char* arg = 0;
            if (name) arg = name;
            else if (value) arg = value;
            switch (token) {
            case 1:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing parameters for PlaneAxis in Particle Client Effector '%s' (Use default)\n", effect->name);
                else ParseThreeFloats(arg, spray->plane_axis);
                break;
            case 2:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing parameters for PlaneOffs in Particle Client Effector '%s' (Use default)\n", effect->name);
                else ParseThreeFloats(arg, spray->plane_offset);
                break;
            case 3: ParseParticleStageParameters(effect, &spray->secondary, value); break;
            case 4: spray->secondary_multiplier = ParseScriptInteger(arg); break;
            }
        }
    } OGL_CATCH("CREParticleSpray::mfCompileCollision")
}

void OGLParticleSpray::ParseParticleStageParameters(OGLEffector* effect, OGLParticleMotionConfig* stage,
                                                   char* text) {
    char *name, *value;
    try {
        stage->movement_count = 0;
        stage->stack_size = 1;
        stage->life_position_scale = 0;
        int token;
        while ((token = ParseScriptNamedToken(&text, DAT_2009ffd8, &name, &value)) > 0) {
            char* arg = 0;
            if (name) arg = name;
            else if (value) arg = value;
            switch (token) {
            case 1: stage->flags |= 1; break; // No corresponding keyword in this table.
            case 2: stage->mode = 0; break;
            case 3: stage->mode = 1; break;
            case 5: stage->mode = 3; break;
            case 4: stage->mode = 2; break;
            case 6: stage->mode = 4; break;
            case 7: stage->yaw = ParseScriptFloat(arg); break;
            case 8: stage->yaw_variation = ParseScriptFloat(arg); break;
            case 9: stage->pitch = ParseScriptFloat(arg); break;
            case 10: stage->pitch_variation = ParseScriptFloat(arg); break;
            case 11: stage->speed = ParseScriptFloat(arg); break;
            case 12: stage->speed_variation = ParseScriptFloat(arg); break;
            case 29: stage->life_position_scale = ParseScriptFloat(arg); break;
            case 13: stage->lifetime = ParseScriptInteger(arg); break;
            case 14: stage->lifetime_variation = ParseScriptInteger(arg); break;
            case 15: ParseNamedOrNumericColor(arg, stage->color); break;
            case 16: ParseNamedOrNumericColor(arg, stage->color_variation); break;
            case 17: ParseNamedOrNumericColor(arg, stage->target); break;
            case 18: ParseNamedOrNumericColor(arg, stage->target_variation); break;
            case 19: ParseThreeFloats(arg, stage->velocity_increment); break;
            case 20:
                stage->size = ParseScriptFloat(arg);
                stage->target_size = stage->size;
                stage->size_variation = stage->target_size_variation = 0;
                break;
            case 21: stage->size = ParseScriptFloat(arg); break;
            case 22: stage->target_size = ParseScriptFloat(arg); break;
            case 23: stage->size_variation = ParseScriptFloat(arg); break;
            case 24: stage->target_size_variation = ParseScriptFloat(arg); break;
            case 25: stage->segment_offset = ParseScriptFloat(arg); break;
            case 26: stage->segment_max = ParseScriptInteger(arg); break;
            case 28: stage->stack_size = ParseScriptInteger(arg); break;
            case 27:
                if (stage->movement_count == 4)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "MAX_PART_MOVE_STAGES hit in Effector '%s'\n", effect->name);
                else if (ParseParticleMovementStage(effect, stage->movement + stage->movement_count, stage, value))
                    ++stage->movement_count;
                break;
            }
        }
    } OGL_CATCH("CREParticleSpray::mfCompileParticleInfo")
}

int OGLParticleSpray::ParseParameters(OGLEffector* effect, char* text) {
    char *name, *value;
    try {
        OGLParticleSprayData* spray = &data;
        int token;
        while ((token = ParseScriptNamedToken(&text, DAT_200a00c0, &name, &value)) > 0) {
            char* arg = 0;
            if (name) arg = name;
            else if (value) arg = value;
            switch (token) {
            case 2: spray->capacity = ParseScriptInteger(arg); break;
            case 9: active &= ~1; break;
            case 3: spray->emits = ParseScriptInteger(arg); break;
            case 4: spray->variation = ParseScriptInteger(arg); break;
            case 5: ParseThreeFloats(arg, spray->position); break;
            case 6: ParseThreeFloats(arg, spray->position_variation); break;
            case 8: spray->duration = ParseScriptFloat(arg); break;
            case 1: ParseParticleStageParameters(effect, &spray->primary, value); break;
            case 7:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "Missing Collide arg in Particle Effector '%s'\n", effect->name);
                else ParseParticleCollisionParameters(effect, spray, value, arg);
                break;
            }
        }
        InitializeParticleSprayPools();
        return 1;
    } OGL_CATCH("CREParticleSpray::mfCompile")
}
