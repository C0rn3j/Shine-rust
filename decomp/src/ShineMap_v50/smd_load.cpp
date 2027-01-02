#define SMD_EXTERN_APPEND
#define SMD_EXTERN_REALLOC
#include "../ShineMap/smd.h"

template<class T>
static __forceinline void TrimArray(TArray<T>& array) {
    if (array.count > 0) {
        if (array.capacity < array.count) {
            AbortCompiler(
                "Assert: ShineMap fatal error <%s>. Module: <%s>. Line: %d",
                "mnMax>=mnUse",
                "I:\\MyProj\\Engine3D\\Shine\\Utils\\SMap\\Models\\../sbsp/../Effectors/TArray.h",
                0x30);
        }
        if (array.capacity != array.count) {
            array.capacity = array.count;
            array.Realloc();
        }
    }
}

struct BakeEffectorManager {
    BakeEffector* ResolveBakeEffector(const char* name, int arg1, int arg2, int arg3);
};

extern "C" {
extern SmdDiskInfo* g_pSmdInfo;
extern SmdDiskVertex* g_pSmdVertices;
extern SmdDiskTexCoord* g_pSmdTexCoords;
extern SmdDiskFace* g_pSmdFaces;
extern short* g_pSmdChildren;
extern SmdDiskWeight* g_pSmdWeights;
extern SmdDiskJoint* g_pSmdJoints;
extern BakeEffectorManager g_effectorManager;
extern BakeEffector* g_pDefaultEffector;

int __cdecl sprintf(char*, const char*, ...);
void __cdecl ConvertSmdVecToShine(float* vec);
void __cdecl ConvertSmdVecAltToShine(float* vec);
void __cdecl NormalizeSmdBoneBounds(float* minBounds, float* maxBounds);
void __cdecl SetMatrix4x4Identity(float* mat);
void __cdecl TranslateMatrix4x4(float* mat, float* offset);
void __cdecl RotateMatrix4x4X(float* mat, float angle);
void __cdecl RotateMatrix4x4Y(float* mat, float angle);
void __cdecl RotateMatrix4x4Z(float* mat, float angle);

static inline void ConvertSmdVecInline(float* v) {
    float x = v[0], y = v[1];
    v[0] = -v[2];
    v[1] = -x;
    v[2] = y;
}

static inline void RotateX(float* m, float angle) {
    if (angle) RotateMatrix4x4X(m, angle);
}
static inline void RotateZ(float* m, float angle) {
    if (angle) RotateMatrix4x4Z(m, angle);
}
static inline void RotateY(float* m, float angle) {
    if (angle) RotateMatrix4x4Y(m, angle);
}

void __fastcall LoadSmdNodes(CSmdModel* model) {
    SmdVertex vertex;
    for (int i = 0; i < g_pSmdInfo->vertices; ++i) {
        SmdDiskVertex* src = &g_pSmdVertices[i];
        vertex.position[0] = src->position[0];
        vertex.position[1] = src->position[1];
        vertex.position[2] = src->position[2];
        vertex.normal[0] = src->normal[0];
        vertex.normal[1] = src->normal[1];
        vertex.normal[2] = src->normal[2];
        model->vertices.Append(vertex);
    }
}

void __fastcall LoadSmdLinks(CSmdModel* model) {
    SmdTexCoord uv;
    for (int i = 0; i < g_pSmdInfo->texcoords; ++i) {
        uv.u = g_pSmdTexCoords[i].u;
        uv.v = g_pSmdTexCoords[i].v;
        model->texcoords.Append(uv);
    }
}

void __cdecl LoadSmdBoneFaces(CSmdBone* bone, int first_face, int face_count) {
    for (int j = 0; j < face_count; ++j) {
        SmdFace face;
        SmdDiskFace* in = &g_pSmdFaces[first_face + j];
        memset(&face, 0, sizeof(face));
        for (int k = 0; k < 3; ++k) {
            face.vertices[k] = in->vertices[k];
            face.texcoords[k] = in->texcoords[k];
        }
        face.flags = in->flags;
        bone->faces.Append(face);
    }
}

void __fastcall ResolveSmdRootBone(CSmdModel* model) {
    short* first = &g_pSmdChildren[g_pSmdInfo->root_child];
    CSmdBoneLink* link = model->root = new CSmdBoneLink;
    link->source_index = (short*)-1;
    link->bone = model->bones[*first];
}

void __fastcall InitializeSmdBoneArrays(CSmdModel* model) {
    for (int i = 0; i < g_pSmdInfo->joints; ++i) {
        CSmdJoint* joint = new CSmdJoint;
        SmdDiskJoint* src = &g_pSmdJoints[i];
        memset(joint, 0, sizeof(*joint));
        joint->position[0] = src->position[0];
        joint->position[1] = src->position[1];
        joint->position[2] = src->position[2];
        joint->bone_index[0] = src->bone[0];
        joint->bone_index[1] = src->bone[1];
        joint->endpoint_flags[0] = src->flags[0];
        joint->endpoint_flags[1] = src->flags[1];
        int count = src->count[0];
        SmdDiskWeight* in = &g_pSmdWeights[src->first[0]];
        for (int j = 0; j < count; ++j, ++in) {
            SmdWeight weight;
            weight.vertex = in->vertex;
            weight.weight = in->weight;
            joint->weights[0].Append(weight);
        }
        count = src->count[1];
        in = &g_pSmdWeights[src->first[1]];
        for (j = 0; j < count; ++j, ++in) {
            SmdWeight weight;
            weight.vertex = in->vertex;
            weight.weight = in->weight;
            joint->weights[1].Append(weight);
        }
        model->joints.Append(joint);
    }
}

void __fastcall LinkSmdBoneParentsAndChildren(CSmdModel* model) {
    for (int i = 0; i < model->bones.Count(); ++i) {
        CSmdBone* bone = model->bones[i];
        bone->index = i;
        for (int j = 0; j < bone->children.Count(); ++j) {
            CSmdBoneLink* link = bone->children[j];
            short* index = link->source_index;
            link->source_index = (short*)-1;
            link->bone = model->bones[*index];
        }
        for (j = 0; j < bone->parents.Count(); ++j) {
            CSmdBoneLink* link = bone->parents[j];
            short* index = link->source_index;
            link->source_index = (short*)-1;
            link->bone = model->bones[*index];
        }
    }
}

#pragma inline_depth(1)
void __fastcall ConvertSmdSpaceAndMatrices(CSmdModel* model) {
    TrimArray(model->texcoords);
    TrimArray(model->vertices);
    TrimArray(model->bones);
    TrimArray(model->joints);
    TrimArray(model->depends);
    TrimArray(model->aliases);
    TrimArray(model->alias_groups);
    for (int i = 0; i < model->texcoords.Count(); ++i)
        model->texcoords[i].v = 1.0 - model->texcoords[i].v;
    for (i = 0; i < model->vertices.Count(); ++i) {
        ConvertSmdVecInline(model->vertices[i].position);
        ConvertSmdVecInline(model->vertices[i].normal);
    }
    for (i = 0; i < model->bones.Count(); ++i) {
        CSmdBone* bone = model->bones[i];
        TrimArray(bone->faces);
        TrimArray(bone->children);
        TrimArray(bone->parents);
        TrimArray(bone->materials);
        TrimArray(bone->influences);
        TrimArray(bone->depend_groups);
        ConvertSmdVecToShine(bone->bounds_min);
        ConvertSmdVecToShine(bone->bounds_max);
        ConvertSmdVecToShine(bone->base_translation);
        ConvertSmdVecToShine(bone->bounds2_min);
        ConvertSmdVecToShine(bone->bounds2_max);
        ConvertSmdVecToShine(bone->center);
        NormalizeSmdBoneBounds(bone->bounds_min, bone->bounds_max);
        NormalizeSmdBoneBounds(bone->bounds2_min, bone->bounds2_max);
        ConvertSmdVecAltToShine(bone->base_rotation);
        float* m = bone->bind_matrix;
        SetMatrix4x4Identity(m);
        TranslateMatrix4x4(m, bone->base_translation);
        RotateX(m, bone->base_rotation[2]);
        RotateZ(m, bone->base_rotation[1]);
        RotateY(m, bone->base_rotation[0]);
    }
    for (i = 0; i < model->aliases.Count(); ++i)
        model->bones[model->aliases[i].bone_index]->alias_index = (short)i;
    for (i = 0; i < model->alias_groups.Count(); ++i) {
        SmdAliasGroup* group = model->alias_groups[i];
        for (int j = 0; j < group->bone_indices.Count(); ++j)
            model->bones[group->bone_indices[j]]->alias_group_index = (short)i;
    }
}
#pragma inline_depth()

} // extern "C"

void CSmdModel::BindSmdModelSkin(uint skinIndex) {
    char name[128];
    if (!default_effector)
        default_effector = g_pDefaultEffector;
    if ((int)skinIndex <= 0 || (int)skinIndex >= 255 || default_effector == g_pDefaultEffector) {
        active_effector = default_effector;
    } else {
        sprintf(name, "%s_%d", (const char*)default_effector, skinIndex);
        active_effector = g_effectorManager.ResolveBakeEffector(name, -1, 3, 0);
    }
    for (int i = 0; i < bones.Count(); ++i) {
        CSmdBone* bone = bones[i];
        bone->material_index = skinIndex & 0x1f;
        if (bone->materials.Count() == 0 || bone->material_index >= bone->materials.Count()) {
            bone->material_index = 0;
            bone->selected_material = active_effector;
        } else {
            bone->selected_material = bone->materials[bone->material_index];
        }
    }
}
