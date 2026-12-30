#include "ogl_smd.h"

extern "C" {

extern uint g_render_key_queue_count;
extern uint g_aRender_key_queue[131072];

} // extern "C"

extern void __fastcall ResetSmdRenderElementBaseVtable(OGLRenderElementBase* self);

// 0x2001c320: OGLSmdModel::ReturnOneSmdModelSlot
int OGLSmdModel::ReturnOneSmdModelSlot(int arg1, int arg2, int arg3, int arg4) {
    return 1;
}

// 0x2001c330: OGLSmdModel::GetSmdBoneGroupDamageFactor
float OGLSmdModel::GetSmdBoneGroupDamageFactor(int bone_index) {
    if (bone_index < 0 || bone_index >= bones.count)
        return 1.0f;
    OGLSmdBone* bone = bones.data[bone_index];
    if (bone->nAlias_group_index < 0)
        return 1.0f;
    OGLSmdAliasGroup* ag = alias_groups.data[bone->nAlias_group_index];
    if (ag->take_damage == 0.0f)
        return 1.0f;
    return ag->take_damage;
}

// 0x2001c380: OGLSmdModel::GetSmdBoneGroupIndex
int OGLSmdModel::GetSmdBoneGroupIndex(int bone_index) {
    if (bone_index < 0 || bone_index >= bones.count)
        return -1;
    return (int)bones.data[bone_index]->nAlias_group_index;
}

// 0x2001c3b0: OGLSmdModel::AddSmdBoneGroupValue
uint OGLSmdModel::AddSmdBoneGroupValue(void* blend_state, float delta, int bone_index, float min_value, float max_value) {
    if (bone_index >= 0 && bone_index < bones.count) {
        OGLSmdBone* bone = bones.data[bone_index];
        short group = bone->nAlias_group_index;
        if (group >= 0) {
            float* pVal = (float*)((uchar*)blend_state + 0x208 + group * 0x14);
            float v = *pVal + delta;
            if (v < min_value)
                v = min_value;
            else if (v >= max_value)
                v = max_value;
            *pVal = v;
            int level;
            if (v < 30.0f)
                level = 0;
            else if (v < 50.0f)
                level = 1;
            else
                level = 2;
            ((uchar*)blend_state)[0x334 + bone->nAlias_group_index] = level;
            return (uint)((uchar*)blend_state)[0x33e];
        }
    }
    return 0xffffffffu;
}

// 0x2001c470: OGLSmdModel::AddAllSmdBoneGroupValues
int OGLSmdModel::AddAllSmdBoneGroupValues(void* blend_state, float delta, float min_value, float max_value) {
    // Fifteen 20-byte value records precede the per-group level bytes.
    uchar* levels = (uchar*)blend_state + 0x334;
    for (int i = 0; i < alias_groups.count; i++) {
        float* pVal = (float*)(levels - 15 * 0x14 + i * 0x14);
        float v = *pVal + delta;
        if (v < min_value)
            v = min_value;
        else if (v >= max_value)
            v = max_value;
        *pVal = v;
        int level;
        if (v < 30.0f)
            level = 0;
        else if (v < 50.0f)
            level = 1;
        else
            level = 2;
        ((uchar*)blend_state)[0x334 + i] = level;
    }
    return 0;
}

// 0x2001c500: OGLSmdModel::GetSmdBoneGroupFlags
int OGLSmdModel::GetSmdBoneGroupFlags(int bone_index) {
    if (bone_index < 0 || bone_index >= bones.count)
        return -1;
    OGLSmdBone* bone = bones.data[bone_index];
    if (bone->nAlias_group_index < 0)
        return -1;
    return alias_groups.data[bone->nAlias_group_index]->type;
}

// 0x2001c540: OGLSmdModel::GetSmdBoneMaterialCount
int OGLSmdModel::GetSmdBoneMaterialCount(int bone_index) {
    if (bone_index < 0 || bone_index >= bones.count)
        return 0;
    return bones.data[bone_index]->material_count;
}

static inline void* ReallocateMemory(void* ptr, int size, const char* tag) {
    return g_ppMemory_allocator->reallocate(ptr, size, tag);
}

// OGLTArray<T> method definitions
template <class T>
void OGLTArray<T>::Shrink() {
    if (count > 0) {
        if (capacity < count) {
            g_pEngine_import->methods->fatal(g_pEngine_import,
                "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d",
                "mnMax>=mnUse",
                "..\\..\\Shared/TArray.h",
                0x30);
        }
        if (capacity != count) {
            capacity = count;
            data = (T*)ReallocateMemory(data, capacity * (int)sizeof(T), "TArray");
        }
    }
}

template <class T>
void OGLTArray<T>::Realloc() {
    data = (T*)ReallocateMemory(data, capacity * (int)sizeof(T), "TArray");
}

template <class T>
void OGLTArray<T>::Grow(int additional_count) {
    count += additional_count;
    if (count > capacity) {
        capacity = count + (count >> 2) + 0x20;
        data = (T*)ReallocateMemory(data, capacity * (int)sizeof(T), "TArray");
    }
}

template <class T>
void OGLTArray<T>::Append(T item) {
    int index = count++;
    if (count > capacity) {
        capacity = count + (count >> 2) + 0x20;
        data = (T*)ReallocateMemory(data, capacity * (int)sizeof(T), "TArray");
    }
    data[index] = item;
}

// Explicit template instantiations for SMD, procedural mesh and loader arrays.
template struct OGLTArray<OGLStride2>;
template struct OGLTArray<OGLStride4>;
template struct OGLTArray<OGLStride8>;
template struct OGLTArray<OGLStride12>;
template struct OGLTArray<OGLStride14>;
template struct OGLTArray<OGLStride16>;
template struct OGLTArray<OGLStride32>;
template struct OGLTArray<OGLStride44>;
template struct OGLTArray<OGLStride68>;
template struct OGLTArray<OGLStride24>;
template struct OGLTArray<OGLStride56>;
template struct OGLTArray<uint>;
template struct OGLTArray<OGLVec3>;
template struct OGLTArray<OGLSmdVertex>;
template struct OGLTArray<OGLSmdTexCoord>;

// 0x2001c820: InitializeSmdRenderElementBase
OGLRenderElementBase::OGLRenderElementBase() {
    field_04 = 0;
    field_08 = 0;
    field_0c = 0;
}

// 0x2001ca50: OGLRenderElementBase::DeleteSmdRenderElementBase
void* OGLRenderElementBase::DeleteSmdRenderElementBase(uchar flags) {
    ResetSmdRenderElementBaseVtable(this);
    if ((flags & 1) != 0)
        RendererFreeIfNonNull(this);
    return this;
}

// 0x2001cb10: RenderElementNoOp
void OGLRenderElementBase::RenderElementNoOp() {
}

// 0x2001cbf0: OGLSmdModel::GetSmdBoneCount
int OGLSmdModel::GetSmdBoneCount() {
    return bones.count;
}

// 0x2001cc00: OGLSmdModel::GetSmdBoneGroupCount
int OGLSmdModel::GetSmdBoneGroupCount() {
    return alias_groups.count;
}

extern "C" {

static inline void EnqueueRenderEntry(uint render_element, int render_index, OGLSmdShaderRef* key_source, uint key_flags) {
    uint idx = g_render_key_queue_count & 0xffffu;
    g_render_key_queue_count++;
    g_aRender_key_queue[idx * 2] = (((uint)render_index << 0x11) | key_flags) << 1 | key_source->sort_bits;
    g_aRender_key_queue[idx * 2 + 1] = render_element;
}

// 0x2001c8c0: QueuePackedRenderEntry
void __cdecl QueuePackedRenderEntry(uint render_element, int render_index, OGLSmdShaderRef* key_source, uint key_flags) {
    EnqueueRenderEntry(render_element, render_index, key_source, key_flags);
}

// 0x2001caa0: ConvertSmdVectorCoordinates
void __cdecl ConvertSmdVectorCoordinates(float* vector) {
    float x = vector[0];
    float y = vector[1];
    vector[0] = -vector[2];
    vector[1] = -x;
    vector[2] = y;
}

// 0x2001cac0: NegateVector3XZ
void __cdecl NegateVector3XZ(float* vector) {
    // The original round-trips Y through the x87 stack before negating X/Z.
    double y = vector[1];
    vector[1] = (float)y;
    vector[0] = -vector[0];
    vector[2] = -vector[2];
}

// 0x2001cae0: OrderVector3Bounds
void __cdecl OrderVector3Bounds(float* minimum, float* maximum) {
    for (int i = 0; i < 3; i++) {
        if (minimum[i] > maximum[i]) {
            float tmp = minimum[i];
            minimum[i] = maximum[i];
            maximum[i] = tmp;
        }
    }
}

// 0x2001cb20: QueueSmdBoneSelectedRenderEntry
void __stdcall QueueSmdBoneSelectedRenderEntry(OGLSmdBoneRenderData* bone, int render_index, OGLSmdGeometryBone* geometry_bone) {
    if (bone->use_geom_bone == 0) {
        OGLSmdShaderRef* shader = bone->shader;
        if (shader && shader->render_element)
            EnqueueRenderEntry(shader->render_element, render_index, shader, bone->key_flags);
    } else {
        if (geometry_bone->primary_element)
            EnqueueRenderEntry(geometry_bone->primary_element, render_index, bone->shader, bone->key_flags);
        else if (geometry_bone->fallback_element)
            EnqueueRenderEntry(geometry_bone->fallback_element, render_index, bone->shader, bone->key_flags);
    }
}

} // extern "C"
