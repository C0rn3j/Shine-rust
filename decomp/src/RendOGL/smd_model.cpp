#include "ogl_smd_load.h"
#include "ogl_resfile.h"

extern "C" {
int DAT_2017eaf0;
SmdDiskName* DAT_2017eaf4;
uchar* DAT_2017eaf8;
short* DAT_2017ec00;
SmdDiskDepend* DAT_2017ec04;
SmdDiskJoint* DAT_2017ec08;
short *DAT_2017ec0c, *DAT_2017ec10;
SmdDiskWeight* DAT_2017ec14;
SmdDiskFace* DAT_2017ec18;
SmdDiskBone144* DAT_2017ec1c;
SmdDiskBone124* DAT_2017ec20;
SmdDiskBone11c* DAT_2017ec24;
SmdDiskTexCoord* DAT_2017ec28;
SmdDiskVertex* DAT_2017ec2c;
void* DAT_2017ec30;
SmdDiskExtendedInfo* DAT_2017ec34;
SmdDiskInfo* DAT_2017ec38;
}

#define READ_SECTION(key, type, dst) \
    size = g_pModel_resource->LoadResourceEntryByName(key); \
    dst = (type*)g_pModel_resource->GetCachedResourceEntryBufferByName(key)
#define LOAD_SECTION(key, type, dst, count, label) \
    READ_SECTION(key, type, dst); \
    if (size / sizeof(type) != count) { \
        g_pEngine_import->methods->log(g_pEngine_import, 3, \
            "Incorrect size of " label " in file <%s>\n", name); \
        return; \
    }

void OGLSmdModel::LoadModel() {
    try {
        DAT_2017eaf0 = 0;
        DAT_2017ec38 = 0;
        DAT_2017ec34 = 0;
        DAT_2017ec30 = 0;
        DAT_2017ec2c = 0;
        DAT_2017ec28 = 0;
        DAT_2017ec24 = 0;
        DAT_2017ec20 = 0;
        DAT_2017ec1c = 0;
        DAT_2017ec18 = 0;
        DAT_2017ec14 = 0;
        DAT_2017ec10 = 0;
        DAT_2017ec0c = 0;
        DAT_2017ec08 = 0;
        DAT_2017ec04 = 0;
        DAT_2017ec00 = 0;

        uint size;
        READ_SECTION("MModelInfo", SmdDiskInfo, DAT_2017ec38);
        if (size == sizeof(SmdDiskInfo) && DAT_2017ec38->version == 1) {
            // The original header uses the initial 0x11c bone layout.
        } else if (size == sizeof(SmdDiskExtendedInfo) && DAT_2017ec38->version == 1) {
            DAT_2017ec34 = (SmdDiskExtendedInfo*)DAT_2017ec38;
            DAT_2017eaf0 = 1;
        } else {
            g_pEngine_import->methods->log(g_pEngine_import, 3, "Incorrect SMD file <%s>", name);
            return;
        }
        LOAD_SECTION("MVertexes", SmdDiskVertex, DAT_2017ec2c, DAT_2017ec38->vertices, "Vertexes");
        LOAD_SECTION("MTexCoords", SmdDiskTexCoord, DAT_2017ec28, DAT_2017ec38->texcoords, "TexCoords");
        if (!DAT_2017eaf0) {
            LOAD_SECTION("MBones", SmdDiskBone11c, DAT_2017ec24, DAT_2017ec38->bones, "Bones");
        } else {
            READ_SECTION("MBones", SmdDiskBone124, DAT_2017ec20);
            DAT_2017ec24 = (SmdDiskBone11c*)DAT_2017ec20;
            // Only the two extended bone layouts require an exact multiple.
            if (size / sizeof(SmdDiskBone124) != DAT_2017ec38->bones || size % sizeof(SmdDiskBone124)) {
                if (size / sizeof(SmdDiskBone144) != DAT_2017ec38->bones || size % sizeof(SmdDiskBone144)) {
                    g_pEngine_import->methods->log(g_pEngine_import, 3, "Incorrect size of Bones in file <%s>\n", name);
                    return;
                }
                DAT_2017ec1c = (SmdDiskBone144*)DAT_2017ec20;
                DAT_2017eaf0 = 2;
            }
            LOAD_SECTION("MBoneEffectors", uchar, DAT_2017eaf8, DAT_2017ec34->bone_effectors, "Bone Effectors");
            LOAD_SECTION("MNameEffectors", SmdDiskName, DAT_2017eaf4, DAT_2017ec34->effector_names, "Bone Effector Names");
        }
        LOAD_SECTION("MFaces", SmdDiskFace, DAT_2017ec18, DAT_2017ec38->faces, "Faces");
        LOAD_SECTION("MChilds", short, DAT_2017ec10, DAT_2017ec38->children, "Childs");
        LOAD_SECTION("MParents", short, DAT_2017ec0c, DAT_2017ec38->parents, "Parents");
        LOAD_SECTION("MWeights", SmdDiskWeight, DAT_2017ec14, DAT_2017ec38->weights, "Weights");
        LOAD_SECTION("MJoints", SmdDiskJoint, DAT_2017ec08, DAT_2017ec38->joints, "Joints");
        LOAD_SECTION("MRendCmds", short, DAT_2017ec00, DAT_2017ec38->commands, "RendCmds");
        LOAD_SECTION("MDepends", SmdDiskDepend, DAT_2017ec04, DAT_2017ec38->depends, "Depends");
        BuildSmdModelFromSections();
        loaded = 1;
    } OGL_CATCH("CRModelMotion::mfLoadModel")
}
#undef LOAD_SECTION
#undef READ_SECTION
