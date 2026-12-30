#include "ogl_smd.h"
#include "ogl_effector.h"
#include "ogl_renderer.h"
#include "ogl_shader_eval.h"

extern "C" {
extern OGLRenderer* g_pRenderer;
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)
}

static __forceinline void SelectBoneMaterial(OGLSmdBone* bone, int selection,
                                             OGLEffector*& fallback) {
    if (selection & 0x80) bone->flags |= 0x10;
    else if (selection & 0x40) bone->flags &= ~0x10;
    if (selection & 0x20) bone->material_index = selection & 31;
    if (bone->materials.Count() && bone->material_index < bone->materials.Count())
        bone->selected_material = bone->materials[bone->material_index];
    else {
        bone->material_index = 0;
        bone->selected_material = fallback;
    }
}

void OGLSmdModel::ApplySmdMaterialSelections(OGLSmdModelAnimState*, OGLModelEntityState* entity) {
    if (!default_effector) default_effector = g_pDefault_effector;
    if (entity->model_effect > 0 && entity->model_effect < 255 && default_effector != g_pDefault_effector) {
        char material[128];
        sprintf(material, "%s_%d", default_effector->name, entity->model_effect);
        active_effector = g_pRenderer->FindOrCreateEffectorVirtual(material, -1, 4, 0);
    } else active_effector = default_effector;

    uchar assigned[64];
    memset(assigned, 0, bones.Count());
    for (int i = 0; i < alias_groups.Count(); ++i) {
        OGLSmdAliasGroup* group = alias_groups[i];
        int selection = (entity->group_effects[i] + entity->skin_override) | 0x20;
        for (int j = 0; j < group->bone_indices.Count(); ++j) {
            int index = group->bone_indices[j];
            assigned[index] = 1;
            SelectBoneMaterial(bones[index], selection, active_effector);
        }
    }
    int selection = entity->skin_override | 0x20;
    for (i = 0; i < bones.Count(); ++i)
        if (!assigned[i]) SelectBoneMaterial(bones[i], selection, active_effector);
}
