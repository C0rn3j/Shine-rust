#include "ogl_smd.h"
#include "ogl_shader_eval.h"

OGLSmdModel::OGLSmdModel() : OGLModelBase(4) {
    next_lod = 0;
    scale = 0;
    default_effector = 0;
    no_joints_or_depends = 1;
    no_geometry = 1;
    animation = 0;
}

OGLSmdModel::~OGLSmdModel() {
    if (loaded) {
        ReleaseSmdBoneRenderData();
        for (int i = 0; i < bones.Count(); ++i)
            delete bones[i];
        for (i = 0; i < joints.Count(); ++i)
            delete joints[i];
        for (i = 0; i < alias_groups.Count(); ++i) {
            OGLSmdAliasGroup* group = alias_groups[i];
            group->bone_indices.Free();
            delete group;
        }
        if (root) delete root;
        joints.Free();
        bones.Free();
        vertices.Free();
        depends.Free();
        texcoords.Free();
        alias_groups.Free();
        aliases.Free();
        animation = 0;
    }
}

OGLSmdBone::~OGLSmdBone() {
    for (int i = 0; i < parents.Count(); ++i)
        if (parents[i]) delete parents[i];
    for (i = 0; i < children.Count(); ++i)
        if (children[i]) delete children[i];
    for (i = 0; i < influences.Count(); ++i)
        if (influences[i].weights) delete[] influences[i].weights;
    influences.Free();
    depend_groups.Free();
    parents.Free();
    children.Free();
    render_items.Free();
    faces.Free();
    materials.Free();
}

OGLSmdJoint::~OGLSmdJoint() {
    weights[0].Free();
    weights[1].Free();
}

void OGLSmdModel::ReleaseSmdBoneRenderData() {
    int count = bones.Count();
    if (!count) return;
    for (int i = 0; i < count; ++i) {
        OGLSmdBone* bone = bones[i];
        delete bone->mesh;
        delete bone->shadow;
        bone->shadow_edges.Free();
        bone->shadow_faces.Free();
    }
}
