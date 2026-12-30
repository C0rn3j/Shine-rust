#ifndef SHINE_DECOMP_OGL_SMD_LOAD_H
#define SHINE_DECOMP_OGL_SMD_LOAD_H

#include "ogl_smd.h"

struct SmdDiskInfo {
    char name[64];
    int version;
    short vertices, texcoords, bones, faces, children, parents;
    short weights, unknown_52, joints, depends;
    uint commands;
    char material[64];
    short root_child, unknown_9e;
    float scale;
};
struct SmdDiskExtendedInfo : SmdDiskInfo {
    short bone_effectors, effector_names;
};
struct SmdDiskVertex {
    float position[3], normal[3];
    float unknown_18[3];
    uint flags;
};
struct SmdDiskWeight {
    short vertex, unknown;
    float weight;
};
struct SmdDiskJoint {
    float position[3];
    uchar bone[2];
    short first[2], count[2], unknown;
    uint flags[2];
};
struct SmdDiskFace { unsigned short vertices[3], texcoords[3]; uint flags; };
struct SmdDiskTexCoord { float u, v; };
struct SmdDiskDepend {
    short count, vertices[4];
    uchar bones[4];
};
typedef char CheckSmdDiskDepend[sizeof(SmdDiskDepend) == 14 ? 1 : -1];
struct SmdDiskBoneBase {
    char name[64];
    float offset[3];
    uchar pad_4c[0x24];
    float mins[3], maxs[3];
    uchar pad_88[0x34];
    uint flags;
};
struct SmdDiskBone11c : SmdDiskBoneBase {
    short face_count, first_face, parent_count, first_parent, child_count, first_child;
    short first_vertex, vertex_count, command_count, field_d2;
    int first_command;
    uint transform_flags;
    float matrix[16];
};
struct SmdDiskBone124 : SmdDiskBone11c {
    int effect_count, first_effect;
};
struct SmdDiskBone144 : SmdDiskBoneBase {
    uchar pad_c0[4];
    short face_count;
    uchar pad_c6[6];
    short first_face;
    uchar pad_ce[6];
    short parent_count, first_parent, child_count, first_child;
    short first_vertex, vertex_count, command_count;
    uchar pad_e2[6];
    int first_command;
    uchar pad_ec[12];
    uint transform_flags;
    float matrix[16];
    int effect_count, first_effect;
};
typedef char CheckSmdBone11c[sizeof(SmdDiskBone11c) == 0x11c ? 1 : -1];
typedef char CheckSmdBone124[sizeof(SmdDiskBone124) == 0x124 ? 1 : -1];
typedef char CheckSmdBone144[sizeof(SmdDiskBone144) == 0x144 ? 1 : -1];
typedef char SmdDiskName[64];
typedef char CheckSmdDiskInfo[sizeof(SmdDiskInfo) == 164 ? 1 : -1];
typedef char CheckSmdDiskExtended[sizeof(SmdDiskExtendedInfo) == 168 ? 1 : -1];
typedef char CheckSmdDiskJoint[sizeof(SmdDiskJoint) == 32 ? 1 : -1];
typedef char CheckSmdDiskVertex[sizeof(SmdDiskVertex) == 40 ? 1 : -1];
typedef char CheckSmdDiskWeight[sizeof(SmdDiskWeight) == 8 ? 1 : -1];

extern "C" {
extern int DAT_2017eaf0;
extern SmdDiskName* DAT_2017eaf4;
extern uchar* DAT_2017eaf8;
extern short* DAT_2017ec00;
extern SmdDiskDepend* DAT_2017ec04;
extern SmdDiskJoint* DAT_2017ec08;
extern short *DAT_2017ec0c, *DAT_2017ec10;
extern SmdDiskWeight* DAT_2017ec14;
extern SmdDiskFace* DAT_2017ec18;
extern SmdDiskBone144* DAT_2017ec1c;
extern SmdDiskBone124* DAT_2017ec20;
extern SmdDiskBone11c* DAT_2017ec24;
extern SmdDiskTexCoord* DAT_2017ec28;
extern SmdDiskVertex* DAT_2017ec2c;
extern void* DAT_2017ec30;
extern SmdDiskExtendedInfo* DAT_2017ec34;
extern SmdDiskInfo* DAT_2017ec38;
}

#endif
