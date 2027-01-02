#ifndef SHINEMAP_SMA_H
#define SHINEMAP_SMA_H

#include "smd.h"

struct SmaHeader {
    char description[16];
    float version;
};
struct SmaDiskAction40 {
    char name[32];
    short track_count, first_track, parameter_count, first_parameter;
};
struct SmaDiskBoneTrack6 {
    short bone_name_index, key_count, first_key;
};
struct SmaDiskKeyFrame32 {
    short frame_index, reserved;
    uint flags;
    float rotation[3], translation[3];
};
struct SmaDiskParameter72 {
    char name[32];
    uchar value_type, reserved[3];
    int data_offset;
    char extra[32];
};
struct SmaDiskAlias {
    short bone_name_index;
    char name[32];
};
struct SmaDiskAliasGroup {
    char name[64];
    short bone_names[32];
    float take_damage;
    char type[64];
};
typedef char SmaBoneName[32];
typedef char CheckSmaDiskSizes[
    sizeof(SmaHeader) == 20 && sizeof(SmaDiskAction40) == 40 &&
    sizeof(SmaDiskBoneTrack6) == 6 && sizeof(SmaDiskKeyFrame32) == 32 &&
    sizeof(SmaDiskParameter72) == 72 && sizeof(SmaDiskAlias) == 34 &&
    sizeof(SmaDiskAliasGroup) == 196 ? 1 : -1];

typedef void (__cdecl *SmaActionCompletion)(void*);

struct SmaActionFrameEvent {
    int first, last;
    void (__cdecl *move)(void*, float*);
    void (__cdecl *event)(void*);
};

struct SmaActionSlot {
    int action_id, current_frame, next_frame;
    uint flags;
    int range_start, range_end, loop_start, loop_end;
    float frame_time, start_time, current_key_time, next_key_time, blend_time;
    SmaActionFrameEvent* events;
    SmaActionCompletion completion;
    int blend_mode;
};

struct SmaModelAnimState {
    void* reserved;
    uint combined_flags;
    float position[3];
    SmaActionSlot slots[4];
};

struct SmaKeyPose {
    float rotation[3], position[3];
};

struct SmaKeyFrame {
    int frame_index;
    SmaKeyPose pose;
    uint flags;
};

struct SmaBoneTrack {
    int bone_index, current_frame;
    SmaKeyFrame *current_key, *next_key;
    float current_time, next_time;
    TArray<SmaKeyFrame> keys;
    ~SmaBoneTrack();
    void* DeleteSmdAnimationBoneTrack(uchar);
};

struct SmaActionParameter {
    char name[16], secondary_name[16];
    int type;
    union {
        int value;
        float float_value;
    };
    union {
        int default_value;
        float default_float;
        char* default_text;
    };
};

struct SmaAction {
    int index;
    char name[32];
    uint flags;
    TArray<SmaActionParameter> parameters;
    TArray<SmaBoneTrack*> tracks;
    SmaAction(const char* action_name) {
        strcpy(name, action_name);
        flags = 0;
    }
    ~SmaAction();
};

struct CSmdAnimModel;

struct SmaAnimation {
    SmaAnimation() : owner(0), loaded(0) {}
    ~SmaAnimation();
    static TArray<SmaAnimation*> registry;
    TArray<SmaAction*> actions;
    SmaModelAnimState* active_state;
    float current_time;
    SmaActionSlot* active_slot;
    int active_slot_index;
    void* active_owner;
    float blend_time;
    CSmdAnimModel* owner;
    float scale;
    char name[256];
    int registry_index, loaded;

    void BlendSmdBoneKeyFrames(SmaBoneTrack*, float, int, int);
    void InterpolateSmdRootTranslation(SmaBoneTrack*, float, int);
    int DispatchSmdActionFrameEvents(int, float*);
    SmaActionSlot* OpenSmdAnimationAction(char*, uint, int);
    int AdvanceSmdActionForward(SmaBoneTrack*, float*);
    int AdvanceSmdActionReverse(SmaBoneTrack*, float*);
    int UpdateSmdAnimationActionSlots(float, void*, float*);
    int ClearSmdAnimationActionSlots();
    int SetSmdActionParameterByName(SmaActionParameter*, SmaActionSlot*);
    int InitializeSmdActionFrameRange(float*, int);
    int StartSmdAnimationActionSlot(float*, SmaActionSlot*, float);
    void ApplySmdActionBoneTracks();
    void ApplySmdActionTracksAndClearUnanimatedBones();
    int SaveSmdActionSlotState(SmaModelAnimState*, float);
    int BindSmdActionSlotsAndApplyTracks(SmaModelAnimState*, int);
    int BindSmdActionSlotsAndApplyPose(SmaModelAnimState*, int, float);
    void LoadSmaActionParameter(int, SmaAction*);
    void LoadSmaBoneKeyFrame(int, SmaBoneTrack*, SmaAction*);
    void LoadSmaActionBoneTrack(int, SmaAction*);
    void LoadSmaAnimationAction(int);
    void LoadSmaBoneAliasGroup(int);
    int LoadSmaAnimationSections(char*);
    int ParseSmdActionParameters(SmaAction*, char*);
    int ParseSmdBoneKeyFrame(SmaBoneTrack*, int, char*);
    int ParseSmdActionBoneTrack(SmaAction*, char*, char*);
    int ParseSmdBoneAliases(char*);
    int ParseSmdBoneAliasGroup(char*);
    int ParseSmdAnimationText(char*);
};

struct CSmdBoneEx : CSmdBone {
    int FindBoneMaterialIndexByName(char* name);
};

struct CSmdAnimModel : CSmdModel {
    SmaAnimation* animation;

    CSmdBone* FindSmdBoneByBaseName(char* base_name);
    void LoadTemporarySmdAnimationResource(char* path);
    int StartSmdAnimationActionWithFrameRanges(
        SmaModelAnimState* state, char* action_name, uint flags, int start, int end,
        int loop_start, int loop_end, SmaActionFrameEvent* events,
        SmaActionCompletion completion, float time, int slot_index);
    int SaveSmdModelActionSlotState(SmaModelAnimState* state, float time);
    int ApplySmdModelActionTracks(SmaModelAnimState* state, int apply);
};

struct CResFile {
    uchar data[0x818];
    CResFile(const char* name);
    ~CResFile();
    int mfOpen(int mode);
    const char* mfGetError();
    uint mfFileRead(const char* name);
    void* mfFileGetBuf(const char* name);
};

typedef char CheckSmaKeyFrame[sizeof(SmaKeyFrame) == 32 ? 1 : -1];
typedef char CheckSmaActionParameter[sizeof(SmaActionParameter) == 44 ? 1 : -1];
typedef char CheckSmaActionSlot[sizeof(SmaActionSlot) == 64 ? 1 : -1];
typedef char CheckSmaAnimState[sizeof(SmaModelAnimState) == 276 ? 1 : -1];
typedef char CheckSmaAction[sizeof(SmaAction) == 64 ? 1 : -1];
typedef char CheckSmaTrack[sizeof(SmaBoneTrack) == 36 ? 1 : -1];
typedef char CheckSmaAnimation[sizeof(SmaAnimation) == 308 ? 1 : -1];
typedef char CheckCResFileSize[sizeof(CResFile) == 0x818 ? 1 : -1];

struct EffectorKeyword {
    int id;
    const char* text;
};

struct _iobuf;
extern "C" {
int __cdecl CompareStringsIgnoreCase(const char*, const char*);
int __cdecl CompareStringPrefixIgnoreCase(const char*, const char*, int);
int __cdecl ReadEffectorDirective(char** cursor, EffectorKeyword* table, char** outName, char** outValue);
float __cdecl ParseEffectorFloat(const char*);
int __cdecl ParseEffectorInteger(const char*);
void __cdecl ParseEffectorVec3(const char*, float*);
int __cdecl Sma_ParseBoneFlag(const char*);
void __cdecl StripFileExtension(const char*, char*);
void __cdecl SetDefaultFileExtension(char*, const char*);
long __cdecl GetFileLengthPreservePosition(_iobuf*);
_iobuf* __cdecl fopen(const char*, const char*);
int __cdecl fclose(_iobuf*);
uint __cdecl fread(void*, uint, uint, _iobuf*);
int __cdecl fprintf(_iobuf*, const char*, ...);
int __cdecl sscanf(const char*, const char*, ...);
char* __cdecl strchr(const char*, int);
int __cdecl toupper(int);
uint __cdecl strlen(const char*);
int __cdecl memcmp(const void*, const void*, uint);
#pragma intrinsic(strlen, memcmp)
}

#endif
