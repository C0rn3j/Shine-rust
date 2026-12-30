#include "ogl_animation.h"

extern "C" {
void __cdecl ConvertSmdVectorCoordinates(float*);
void __cdecl OrderVector3Bounds(float*, float*);
void __cdecl NegateVector3XZ(float*);
void __cdecl SetMatrix4x4IdentitySmd(float*);
void __cdecl MultiplyMatrix4x4TranslationSmd(float*, const float*);
void __cdecl MultiplyMatrix4x4RotateX_Smd(float*, float);
void __cdecl MultiplyMatrix4x4RotateY_Smd(float*, float);
void __cdecl MultiplyMatrix4x4RotateZ_Smd(float*, float);
void __cdecl ExtractMatrix4x4AffineColumnsSmd(float*, const float*);
}

// VC6 inlines the capacity checks through the parent links. Later arrays
// call the complete stride-specific Shrink routines.
template<class T>
static __forceinline void TrimArray(OGLTArray<T>& array) {
    if (array.count > 0) {
        if (array.capacity < array.count)
            g_pEngine_import->methods->fatal(g_pEngine_import,
                "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d",
                "mnMax>=mnUse", "..\\..\\Shared/TArray.h", 0x30);
        if (array.capacity != array.count) {
            array.capacity = array.count;
            array.Realloc();
        }
    }
}

static __forceinline void ConvertVector(float* v) {
    float x = v[0], y = v[1];
    v[0] = -v[2];
    v[1] = -x;
    v[2] = y;
}

template<class T>
static __forceinline void FinishArray(OGLTArray<T>& array) { array.Shrink(); }

static __forceinline void RotateX(float* m, float angle) {
    if (angle) MultiplyMatrix4x4RotateX_Smd(m, angle);
}
static __forceinline void RotateZ(float* m, float angle) {
    if (angle) MultiplyMatrix4x4RotateZ_Smd(m, angle);
}
static __forceinline void RotateY(float* m, float angle) {
    if (angle) MultiplyMatrix4x4RotateY_Smd(m, angle);
}

#pragma inline_depth(1)
void OGLSmdModel::FinalizeSmdModelCoordinates() {
    try {
        TrimArray(texcoords);
        TrimArray(vertices);
        TrimArray(bones);
        TrimArray(joints);
        TrimArray(depends);
        TrimArray(aliases);
        TrimArray(alias_groups);
        if (animation && animation->actions.Count()) {
            TrimArray(animation->actions);
            for (int i = 0; i < animation->actions.Count(); ++i) {
                OGLSmdAction* action = animation->actions[i];
                TrimArray(action->parameters);
                TrimArray(action->tracks);
                for (int j = 0; j < action->tracks.Count(); ++j) {
                    OGLSmdBoneTrack* track = action->tracks[j];
                    TrimArray(track->keys);
                }
            }
        }
        for (int i = 0; i < texcoords.Count(); ++i)
            texcoords[i].v = (float)(1.0 - texcoords[i].v);
        for (i = 0; i < vertices.Count(); ++i) {
            ConvertVector(&vertices[i].position.flX);
            ConvertVector(&vertices[i].normal.flX);
        }
        for (i = 0; i < bones.Count(); ++i) {
            OGLSmdBone* bone = bones[i];
            TrimArray(bone->faces);
            TrimArray(bone->shadow_edges);
            TrimArray(bone->shadow_faces);
            TrimArray(bone->children);
            TrimArray(bone->parents);
            FinishArray(bone->materials);
            FinishArray(bone->influences);
            FinishArray(bone->depend_groups);
            ConvertVector(bone->bounds_min);
            ConvertSmdVectorCoordinates(bone->bounds_max);
            ConvertSmdVectorCoordinates(bone->base_translation);
            ConvertSmdVectorCoordinates(bone->center);
            OrderVector3Bounds(bone->bounds_min, bone->bounds_max);
            NegateVector3XZ(bone->base_rotation);
            float* m = bone->bind_matrix;
            SetMatrix4x4IdentitySmd(m);
            MultiplyMatrix4x4TranslationSmd(m, bone->base_translation);
            RotateX(m, bone->base_rotation[2]);
            RotateZ(m, bone->base_rotation[1]);
            RotateY(m, bone->base_rotation[0]);
            ExtractMatrix4x4AffineColumnsSmd(bone->translation_1a0, m);
        }
        for (i = 0; i < aliases.Count(); ++i)
            bones[aliases[i].bone_index]->field_144 = (short)i;
        for (i = 0; i < alias_groups.Count(); ++i) {
            OGLSmdAliasGroup* group = alias_groups[i];
            for (int j = 0; j < group->bone_indices.Count(); ++j)
                bones[group->bone_indices[j]]->nAlias_group_index = (short)i;
        }
    } OGL_CATCH("CRModelMotion::mfOptimize")
}
