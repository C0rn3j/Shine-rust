#include "ogl_smd.h"

// Each end retains its own weights, even when it is the parent.
#define COPY_ENDPOINT(side, other) \
    OGLSmdJointInfluence influence; \
    influence.child = (joint->endpoint_flags[side] & 1) != 0; \
    influence.count = joint->weights[side].Count(); \
    if (!influence.count) { \
        if (influence.child) \
            g_pEngine_import->methods->log(g_pEngine_import, 8, \
                "Child '%s' hasn't weighted vertexes with parent '%s' (model: %s)\n", \
                bones[joint->bone_index[side]]->name, bones[joint->bone_index[other]]->name, name); \
        else \
            g_pEngine_import->methods->log(g_pEngine_import, 8, \
                "Parent '%s' hasn't weighted vertexes with child '%s' (model: %s)\n", \
                bones[joint->bone_index[side]]->name, bones[joint->bone_index[other]]->name, name); \
        continue; \
    } \
    influence.other_bone = joint->bone_index[other]; \
    influence.weights = new OGLSmdWeight[influence.count]; \
    for (int j = 0; j < influence.count; ++j) { \
        influence.weights[j].weight = joint->weights[side][j].weight; \
        influence.weights[j].vertex = joint->weights[side][j].vertex; \
    } \
    bone->influences.Append(influence)

void OGLSmdModel::BuildSmdBoneJointInfluences(int index, OGLSmdBone* bone, uchar* warned) {
    for (int i = 0; i < joints.Count(); ++i) {
        OGLSmdJoint* joint = joints[i];
        if ((joint->endpoint_flags[0] & 1) && (joint->endpoint_flags[1] & 1)) {
            if (!(warned[i] & 1)) {
                g_pEngine_import->methods->log(g_pEngine_import, 8,
                    "Joint %d ('%s'<->'%s') has two childs (model: %s)\n", i,
                    bones[joint->bone_index[0]]->name, bones[joint->bone_index[1]]->name, name);
                warned[i] |= 1;
            }
            continue;
        }
        if (!(joint->endpoint_flags[0] & 1) && !(joint->endpoint_flags[1] & 1)) {
            if (!(warned[i] & 2)) {
                g_pEngine_import->methods->log(g_pEngine_import, 8,
                    "Joint %d ('%s'<->'%s') is empty (model: %s)\n", i,
                    bones[joint->bone_index[0]]->name, bones[joint->bone_index[1]]->name, name);
                warned[i] |= 2;
            }
            continue;
        }
        if (index == joint->bone_index[0] && index == joint->bone_index[1]) {
            if (!(warned[i] & 4)) {
                g_pEngine_import->methods->log(g_pEngine_import, 8,
                    "Joint %d has two the same bones '%s' (model: %s)\n", i,
                    bones[index]->name, name);
                warned[i] |= 4;
            }
            continue;
        }
        if (index == joint->bone_index[0]) {
            COPY_ENDPOINT(0, 1);
        } else if (index == joint->bone_index[1]) {
            COPY_ENDPOINT(1, 0);
        }
    }
    for (i = 0; i < depends.Count(); ++i) {
        OGLStride14* dep = &depends[i];
        OGLSmdDependencyGroup group;
        for (int j = 0; j < dep->count; ++j) {
            if (dep->bones[j] == index) {
                group.vertex = dep->vertices[j];
                break;
            }
        }
        if (j == dep->count) continue;
        group.count = dep->count - 1;
        int k = 0;
        for (j = 0; j < dep->count; ++j) {
            if (dep->bones[j] != index) {
                group.bones[k] = dep->bones[j];
                group.vertices[k++] = dep->vertices[j];
            }
        }
        bone->depend_groups.Append(group);
    }
}
#undef COPY_ENDPOINT
