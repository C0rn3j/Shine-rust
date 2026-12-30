#include "ogl_sma.h"
#include "ogl_resfile.h"

extern "C" {
SmaDiskAliasGroup* DAT_202144ec;
int DAT_202144f0, DAT_202144f4;
SmaDiskAlias* DAT_202144f8;
char* DAT_202144fc;
SmaDiskParameter72* DAT_20214500;
SmaBoneName* DAT_20214504;
SmaDiskKeyFrame32* DAT_20214508;
SmaDiskBoneTrack6* DAT_2021450c;
int DAT_20214510;
SmaDiskAction40* DAT_20214514;
SmaHeader* DAT_20214518;
}

int OGLSmdAnimationResource::LoadSmaAnimationSections(char* file_name) {
    OGLResourceFileHandle* file = new OGLResourceFileHandle(file_name);
    file->OpenResourceFile(1);
    if (file->GetResourceFileError()) {
        delete file;
        return 0;
    }

    uint bytes;
    int i;
#define LOAD_SECTION(label, dest, type) \
    bytes = file->LoadResourceEntryByName(label); \
    dest = (type*)file->GetCachedResourceEntryBufferByName(label)
#define CHECK_SECTION(label, type) \
    if (bytes % sizeof(type)) { \
        g_pEngine_import->methods->log(g_pEngine_import, 3, \
            "Incorrect size of " label " in file <%s>\n", file_name); \
        delete file; \
        return 0; \
    }

    LOAD_SECTION("MAHeader", DAT_20214518, SmaHeader);
    if (bytes != sizeof(SmaHeader) || DAT_20214518->version != 1.0) {
        g_pEngine_import->methods->log(g_pEngine_import, 3, "Incorrect SMA file <%s>", file_name);
        delete file;
        return 0;
    }
    LOAD_SECTION("MAActions", DAT_20214514, SmaDiskAction40);
    DAT_20214510 = bytes / sizeof(SmaDiskAction40);
    CHECK_SECTION("Actions", SmaDiskAction40)
    LOAD_SECTION("MABones", DAT_2021450c, SmaDiskBoneTrack6);
    CHECK_SECTION("Bones", SmaDiskBoneTrack6)
    LOAD_SECTION("MAKeyFrames", DAT_20214508, SmaDiskKeyFrame32);
    CHECK_SECTION("Key Frames", SmaDiskKeyFrame32)
    LOAD_SECTION("MABoneNames", DAT_20214504, SmaBoneName);
    CHECK_SECTION("Bone Names", SmaBoneName)
    LOAD_SECTION("MAParams", DAT_20214500, SmaDiskParameter72);
    CHECK_SECTION("Params", SmaDiskParameter72)
    LOAD_SECTION("MAParamData", DAT_202144fc, char);
    LOAD_SECTION("MAAliases", DAT_202144f8, SmaDiskAlias);
    DAT_202144f4 = bytes / sizeof(SmaDiskAlias);
    CHECK_SECTION("Aliases", SmaDiskAlias)
    LOAD_SECTION("MAAliasGroups", DAT_202144ec, SmaDiskAliasGroup);
    DAT_202144f0 = bytes / sizeof(SmaDiskAliasGroup);
    CHECK_SECTION("AliasGroups", SmaDiskAliasGroup)
#undef LOAD_SECTION
#undef CHECK_SECTION

    // The original releases the handle before consuming the cached sections.
    delete file;
    for (i = 0; i < DAT_20214510; ++i) LoadSmaAnimationAction(i);
    for (i = 0; i < DAT_202144f4; ++i) {
        SmaDiskAlias* disk = &DAT_202144f8[i];
        OGLSmdBone* bone = owner->FindSmdBoneByBaseName(DAT_20214504[disk->bone_name_index]);
        if (!bone) {
            g_pEngine_import->methods->log(g_pEngine_import, 3,
                "Can't find bone '%s' for alias '%s' (Model: '%s')\n",
                DAT_20214504[disk->bone_name_index], disk->name, owner->name);
            continue;
        }
        OGLSmdAlias alias;
        strcpy(alias.name, disk->name);
        alias.bone_index = bone->index;
        owner->aliases.Append(alias);
    }
    for (i = 0; i < DAT_202144f0; ++i) LoadSmaBoneAliasGroup(i);
    return 1;
}
