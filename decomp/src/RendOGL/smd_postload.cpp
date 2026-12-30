#include "ogl_animation.h"
#include "ogl_scene_entry.h"
#include "ogl_smd_load.h"

extern "C" {
extern int g_nUpdate_bone_matrices, g_nApply_entity_world_matrix;
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)
}

// The temporary action state also reserves eight bone rotation overrides.
struct SmdInitialPose {
    OGLSmdModelAnimState actions;
    uchar overrides[8][20];
};

static __forceinline void ScaleTriple(float* v, float scale) {
    v[0] *= scale;
    v[1] *= scale;
    v[2] *= scale;
}

#pragma inline_depth(1)
void OGLSmdModel::BuildSmdModelFromSections() {
    try {
        scale = DAT_2017ec38->scale;
        if (scale == 0.0f) scale = 1.0f;
        LoadSmdDefaultMaterial();
        AppendSmdSectionStride32Records();
        {
            OGLSmdTexCoord uv;
            for (int i = 0; i < DAT_2017ec38->texcoords; ++i) {
                uv.u = DAT_2017ec28[i].u;
                uv.v = DAT_2017ec28[i].v;
                texcoords.Append(uv);
            }
        }
        if (!DAT_2017eaf0) LoadSmdBonesRecord11c();
        else if (DAT_2017eaf0 == 1) LoadSmdBonesRecord124();
        else LoadSmdBonesRecord144();

        short* first = &DAT_2017ec10[DAT_2017ec38->root_child];
        OGLSmdBoneLink* link = root = new OGLSmdBoneLink;
        link->source_index = (short*)-1;
        link->bone = bones[*first];
        LinkSmdBoneHierarchy();
        LoadSmdJointsAndWeights();
        if (DAT_2017ec04) {
            for (int i = 0; i < DAT_2017ec38->depends; ++i) {
                SmdDiskDepend* src = &DAT_2017ec04[i];
                OGLStride14 dep;
                dep.count = src->count;
                for (int j = 0; j < src->count; ++j) {
                    dep.vertices[j] = src->vertices[j];
                    dep.bones[j] = src->bones[j];
                }
                depends[depends.AddOne()] = dep;
            }
        }
        LoadSmdAnimationScript();
        PrepareSmdBoneGeometry();
        FinalizeSmdModelCoordinates();
        if (bones.Count() > 64) {
            bones.count = 64;
            g_pEngine_import->methods->log(g_pEngine_import, 3, "Model '%s' has to many bones\n", name);
        }
        SmdInitialPose pose;
        OGLModelEntityState entity;
        memset(&pose, 0, sizeof(pose));
        memset(&entity, 0, sizeof(entity));
        ApplySmdMaterialSelections(&pose.actions, &entity);
        if (scale != 1.0f) {
            float factor = scale;
            for (int i = 0; i < vertices.Count(); ++i)
                ScaleTriple(&vertices[i].position.flX, factor);
            for (i = 0; i < bones.Count(); ++i) {
                OGLSmdBone* bone = bones[i];
                ScaleTriple(bone->center, factor);
                ScaleTriple(bone->base_translation, factor);
                ScaleTriple(bone->bounds_min, factor);
                ScaleTriple(bone->bounds_max, factor);
                ScaleTriple(bone->position, factor);
                ScaleTriple(bone->bind_matrix + 12, factor);
                ScaleTriple(bone->translation_1a0, factor);
            }
        }
        bounds_min[0] = bounds_min[1] = bounds_min[2] = 99999.0f;
        bounds_max[0] = bounds_max[1] = bounds_max[2] = -99999.0f;
        g_nUpdate_bone_matrices = g_nApply_entity_world_matrix = 0;
        ApplySmdModelActionTracks(&pose.actions, 1);
        float identity[16];
        memset(identity, 0, sizeof(identity));
        identity[0] = identity[5] = identity[10] = identity[15] = 1;
        UpdateSmdBoneHierarchyTransforms(root, identity);
        for (int i = 0; i < bones.Count(); ++i) {
            OGLSmdBone* bone = bones[i];
            if (bone->flags & 1) continue;
            OGLSmdVertex* v = &vertices[bone->first_vertex];
            int count = bone->vertex_count;
            for (int j = 0; j < count; ++j, ++v) {
                float p[3];
                float* m = bone->hierarchy_matrix;
                float x = v->position.flX, y = v->position.flY, z = v->position.flZ;
                p[0] = x*m[0] + y*m[4] + z*m[8] + m[12];
                p[1] = x*m[1] + y*m[5] + z*m[9] + m[13];
                p[2] = x*m[2] + y*m[6] + z*m[10] + m[14];
                for (int k = 0; k < 3; ++k) {
                    float value = p[k];
                    if (value < bounds_min[k]) bounds_min[k] = value;
                    if (value > bounds_max[k]) bounds_max[k] = value;
                }
            }
        }
    } OGL_CATCH("CRModelMotion::mfPostLoad")
}
