#include "ogl_smd_load.h"
#include "ogl_effector.h"
#include "ogl_renderer.h"

extern "C" OGLRenderer* g_pRenderer;

void OGLSmdModel::AppendSmdSectionStride32Records() {
    OGLSmdVertex vertex;
    for (int i = 0; i < DAT_2017ec38->vertices; ++i) {
        SmdDiskVertex* src = &DAT_2017ec2c[i];
        vertex.position.flX = src->position[0];
        vertex.position.flY = src->position[1];
        vertex.position.flZ = src->position[2];
        vertex.normal.flX = src->normal[0];
        vertex.normal.flY = src->normal[1];
        vertex.normal.flZ = src->normal[2];
        vertex.flags = (src->flags >> 5) & 1;
        vertices.Append(vertex);
    }
}

void OGLSmdModel::LinkSmdBoneHierarchy() {
    for (int i = 0; i < bones.Count(); ++i) {
        OGLSmdBone* bone = bones[i];
        bone->index = i;
        for (int j = 0; j < bone->children.Count(); ++j) {
            OGLSmdBoneLink* link = bone->children[j];
            short* index = link->source_index;
            link->source_index = (short*)-1;
            link->bone = bones[*index];
        }
        for (j = 0; j < bone->parents.Count(); ++j) {
            OGLSmdBoneLink* link = bone->parents[j];
            short* index = link->source_index;
            link->source_index = (short*)-1;
            link->bone = bones[*index];
        }
    }
}

void OGLSmdModel::LoadSmdDefaultMaterial() {
    try {
        if (!DAT_2017ec38->material[0])
            default_effector = g_pDefault_effector;
        else
            default_effector = g_pRenderer->FindOrCreateEffectorVirtual(DAT_2017ec38->material, -1, 5, 0);
        if (default_effector == g_pMissing_effector) default_effector = g_pDefault_effector;
    } OGL_CATCH("CRModelMotion::mfLoadDefaultEffector")
}
