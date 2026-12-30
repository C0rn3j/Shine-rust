#ifndef SHINE_DECOMP_OGL_MODEL_H
#define SHINE_DECOMP_OGL_MODEL_H

#include "ogl_runtime.h"

struct OGLSmdModelAnimState;
struct OGLSmdActionFrameEvent;
struct OGLTraceResult;
struct OGLTraceQuery;
typedef void (__cdecl *OGLActionCompletion)(void*);

// Base slots at 0x2008f784. Unidentified argument types follow stack cleanup.
struct OGLModelBase {
    OGLModelBase() {
        loaded = 0;
        needs_load = 1;
        model_type = 0;
        registry_index = 0;
    }
    OGLModelBase(int type) {
        loaded = 0;
        needs_load = 1;
        registry_index = 0;
        model_type = type;
    }
    OGLModelBase* LoadModelAndRelatedLods(int);
    virtual ~OGLModelBase() {}
    virtual void LoadModel() {}
    virtual void CullAndQueueInlineBrushModel() {}
    virtual void Slot0c(uint) {}
    virtual int StartSmdAnimationActionWithFrameRanges(OGLSmdModelAnimState*, char*, uint,
        int, int, int, int, OGLSmdActionFrameEvent*, OGLActionCompletion, float, int) { return 0; }
    virtual int UpdateSmdActionsWithoutEventTimingWrite(OGLSmdModelAnimState*, void*, float) { return 0; }
    virtual int UpdateSmdActionsWithEventTiming(OGLSmdModelAnimState*, void*, float) { return 0; }
    virtual int ClearSmdActionSlotsByMask(OGLSmdModelAnimState*, uint) { return 0; }
    virtual int SetSmdModelActionParameterByName(OGLSmdModelAnimState*, uint, char*, float) { return 0; }
    virtual int GetSmdBoneAttachmentWorldPosition(OGLSmdModelAnimState*, char*, float*) { return 0; }
    virtual int ApplySmdModelActionTracks(OGLSmdModelAnimState*, int) { return 0; }
    virtual int ApplySmdModelActionPose(OGLSmdModelAnimState*, int, float) { return 0; }
    virtual int SaveSmdModelActionSlotState(OGLSmdModelAnimState*, float) { return 0; }
    virtual int TraceAgainstAnimatedSmdBoneBounds(void*, OGLTraceResult*, OGLTraceQuery*, void*) { return 1; }
    virtual int ReturnOneSmdModelSlot(int, int, int, int) { return 1; }
    virtual float GetSmdBoneGroupDamageFactor(int) { return 1.0f; }
    virtual int AddAllSmdBoneGroupValues(void*, float, float, float) { return -1; }
    virtual uint AddSmdBoneGroupValue(void*, float, int, float, float) { return (uint)-1; }
    virtual int GetSmdBoneGroupIndex(int) { return 0; }
    virtual int GetSmdBoneGroupFlags(int) { return 0; }
    virtual void GetSmdBoneWorldPosition(int, char*, float*) {}
    virtual int GetSmdBoneCount() { return 0; }
    virtual int GetSmdBoneGroupCount() { return 0; }
    virtual int LookupSmdNamedBoneAliasIndex(char*) { return 0; }
    virtual void GetSmdBoneBounds(int, float*, float*) {}
    virtual int GetSmdBoneMaterialCount(int) { return 0; }
    char name[256];
    int registry_index;
    int needs_load, loaded, model_type, unknown_114;
    float bounds_min[3], bounds_max[3], radius;
};
typedef char CheckModelBase[sizeof(OGLModelBase) == 0x134 ? 1 : -1];

struct OGLInlineBrushModel : OGLModelBase {
    int first_surface, surface_count;
    uint submodel_data[4];
    OGLInlineBrushModel();
    ~OGLInlineBrushModel();
    void CullAndQueueInlineBrushModel();
};
typedef char CheckInlineBrushSize[sizeof(OGLInlineBrushModel) == 332 ? 1 : -1];

#endif
