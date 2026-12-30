#ifndef SHINE_DECOMP_OGL_ANIMATION_H
#define SHINE_DECOMP_OGL_ANIMATION_H

#include "ogl_smd.h"

struct OGLSmdActionFrameEvent {
    int first, last;
    void (__cdecl *move)(void*, float*);
    void (__cdecl *event)(void*);
};

struct OGLSmdActionSlot {
    int action_id, current_frame, next_frame;
    uint flags;
    int range_start, range_end, loop_start, loop_end;
    float frame_time, start_time, current_key_time, next_key_time, blend_time;
    OGLSmdActionFrameEvent* events;
    OGLActionCompletion completion;
    int blend_mode;
};

struct OGLSmdModelAnimState {
    void* reserved;
    uint combined_flags;
    float position[3];
    OGLSmdActionSlot slots[4];
};

struct OGLSmdKeyPose {
    float rotation[3], position[3];
};

struct OGLSmdKeyFrame {
    int frame_index;
    OGLSmdKeyPose pose;
    uint flags;
};

struct OGLSmdBoneTrack {
    int bone_index, current_frame;
    OGLSmdKeyFrame *current_key, *next_key;
    float current_time, next_time;
    OGLTArray<OGLSmdKeyFrame> keys;
    ~OGLSmdBoneTrack();
    void* DeleteSmdAnimationBoneTrack(uchar);
};

struct OGLSmdActionParameter {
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

struct OGLSmdAction {
    int index;
    char name[32];
    uint flags;
    OGLTArray<OGLSmdActionParameter> parameters;
    OGLTArray<OGLSmdBoneTrack*> tracks;
    OGLSmdAction(const char*);
    ~OGLSmdAction();
};

struct OGLSmdAnimationResource {
    OGLSmdAnimationResource() : owner(0), loaded(0) {}
    ~OGLSmdAnimationResource();
    static OGLTArray<OGLSmdAnimationResource*> registry;
    OGLTArray<OGLSmdAction*> actions;
    OGLSmdModelAnimState* active_state;
    float current_time;
    OGLSmdActionSlot* active_slot;
    int active_slot_index;
    void* active_owner;
    float blend_time;
    OGLSmdModel* owner;
    float scale;
    char name[256];
    int registry_index, loaded;

    void BlendSmdBoneKeyFrames(OGLSmdBoneTrack*, float, int, int);
    void InterpolateSmdRootTranslation(OGLSmdBoneTrack*, float, int);
    int DispatchSmdActionFrameEvents(int, float*);
    OGLSmdActionSlot* OpenSmdAnimationAction(char*, uint, int);
    int AdvanceSmdActionForward(OGLSmdBoneTrack*, float*);
    int AdvanceSmdActionReverse(OGLSmdBoneTrack*, float*);
    int UpdateSmdAnimationActionSlots(float, void*, float*);
    int ClearSmdAnimationActionSlots();
    int SetSmdActionParameterByName(OGLSmdActionParameter*, OGLSmdActionSlot*);
    int InitializeSmdActionFrameRange(float*, int);
    int StartSmdAnimationActionSlot(float*, OGLSmdActionSlot*, float);
    void ApplySmdActionBoneTracks();
    void ApplySmdActionTracksAndClearUnanimatedBones();
    int SaveSmdActionSlotState(OGLSmdModelAnimState*, float);
    int BindSmdActionSlotsAndApplyTracks(OGLSmdModelAnimState*, int);
    int BindSmdActionSlotsAndApplyPose(OGLSmdModelAnimState*, int, float);
    void LoadSmaActionParameter(int, OGLSmdAction*);
    void LoadSmaBoneKeyFrame(int, OGLSmdBoneTrack*, OGLSmdAction*);
    void LoadSmaActionBoneTrack(int, OGLSmdAction*);
    void LoadSmaAnimationAction(int);
    void LoadSmaBoneAliasGroup(int);
    int LoadSmaAnimationSections(char*);
    int ParseSmdActionParameters(OGLSmdAction*, char*);
    int ParseSmdBoneKeyFrame(OGLSmdBoneTrack*, int, char*);
    int ParseSmdActionBoneTrack(OGLSmdAction*, char*, char*);
    int ParseSmdBoneAliases(char*);
    int ParseSmdBoneAliasGroup(char*);
    int ParseSmdAnimationText(char*);
};

typedef char CheckSmdKeyFrame[sizeof(OGLSmdKeyFrame) == 32 ? 1 : -1];
typedef char CheckSmdActionParameter[sizeof(OGLSmdActionParameter) == 44 ? 1 : -1];
typedef char CheckSmdActionSlot[sizeof(OGLSmdActionSlot) == 64 ? 1 : -1];
typedef char CheckSmdAnimState[sizeof(OGLSmdModelAnimState) == 276 ? 1 : -1];
typedef char CheckSmdAction[sizeof(OGLSmdAction) == 64 ? 1 : -1];
typedef char CheckSmdTrack[sizeof(OGLSmdBoneTrack) == 36 ? 1 : -1];
typedef char CheckSmdResource[sizeof(OGLSmdAnimationResource) == 308 ? 1 : -1];

#endif
