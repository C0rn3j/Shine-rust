#include "ogl_smd_load.h"

extern "C" void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)

void OGLSmdModel::LoadSmdJointsAndWeights() {
    for (int i = 0; i < DAT_2017ec38->joints; ++i) {
        OGLSmdJoint* joint = new OGLSmdJoint;
        SmdDiskJoint* src = &DAT_2017ec08[i];
        memset(joint, 0, sizeof(*joint));
        joint->position[0] = src->position[0];
        joint->position[1] = src->position[1];
        joint->position[2] = src->position[2];
        joint->bone_index[0] = src->bone[0];
        joint->bone_index[1] = src->bone[1];
        joint->endpoint_flags[0] = src->flags[0];
        joint->endpoint_flags[1] = src->flags[1];
        int count = src->count[0];
        SmdDiskWeight* in = &DAT_2017ec14[src->first[0]];
        for (int j = 0; j < count; ++j, ++in) {
            OGLSmdWeight weight;
            weight.vertex = in->vertex;
            weight.weight = in->weight;
            joint->weights[0].Append(weight);
        }
        count = src->count[1];
        in = &DAT_2017ec14[src->first[1]];
        for (j = 0; j < count; ++j, ++in) {
            OGLSmdWeight weight;
            weight.vertex = in->vertex;
            weight.weight = in->weight;
            joint->weights[1].Append(weight);
        }
        joints.Append(joint);
    }
}
