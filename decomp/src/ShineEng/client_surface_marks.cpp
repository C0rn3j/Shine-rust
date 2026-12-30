#include "client_entity_media.h"
#include "guard.h"

// VC6 copies these 32-bit values with integer MOVs. The float view keeps
// the closing delimiter and the mark handle in their stack slots.
template<class T>
static inline void CopyClientWord(T& dest, const T& src) {
    typedef char CheckWordSize[sizeof(T) == sizeof(float) ? 1 : -1];
    *(float*)&dest = *(const float*)&src;
}

static inline void ClearFrames(ShineArray& frames) {
    if (frames.data) {
        g_pMemoryAllocator->Free(frames.data);
        frames.data = 0;
    }
    frames.count = frames.capacity = 0;
}

extern "C" {
__declspec(dllimport) char* __cdecl strchr(const char*, int);
__declspec(dllimport) int __cdecl sscanf(const char*, const char*, ...);
}

static inline void* ResizeFrameStorage(void* p, unsigned size) {
    return g_pMemoryAllocator->Reallocate(p, size, (unsigned)"TArray");
}

static inline void ReserveFrames(ShineArray& f, int n) {
    void* data = f.data;
    f.capacity = n;
    f.data = ResizeFrameStorage(data, n * sizeof(EffectTint));
}

static inline void AppendFrame(ShineArray& f, EffectTint t) {
    int i = f.count++;
    if (f.count > f.capacity)
        ReserveFrames(f, f.count + (f.count >> 2) + 32);
    EffectTint* d = &((EffectTint*)f.data)[i];
    d->value[0] = t.value[0];
    d->value[1] = t.value[1];
    d->value[2] = t.value[2];
    d->value[3] = t.value[3];
}

void CClientGame::ParsePipeDelimitedFloatVectors(CLightStyle* style, char* spec) {
    EffectTint color;
    color.value[0] = 0;
    color.value[1] = 0;
    color.value[2] = 0;
    color.value[3] = 0;
    char text[64];
    ClearFrames(style->frames);
    int n = 0;

    while (1) {
        char* begin = strchr(spec, '|');
        if (!begin) break;
        char* end = strchr(begin + 1, '|');
        if (!end) break;
        // Preserve the original unchecked copy into the 64-byte buffer.
        strncpy(text, begin + 1, end - begin - 1);
        text[end - begin - 1] = 0;
        // The original retries the same field for all other conversion counts.
        switch (sscanf(text, "%f %f %f %f", &color.value[0], &color.value[1],
                       &color.value[2], &color.value[3])) {
        case 1:
            color.value[1] = color.value[2] = color.value[0];
            color.value[3] = 1;
            break;
        case 2:
            color.value[3] = color.value[2] = 1;
            break;
        case 3:
            color.value[3] = 1;
            break;
        default:
            continue;
        }
        AppendFrame(style->frames, color);
        ++n;
        CopyClientWord(spec, end);
    }

    if (style->frames.count > 0) {
        if (style->frames.capacity < style->frames.count)
            g_pEngineHost->ErrorFormatted("Assert: Shine fatal error <%s>. Module: <%s>. Line: %d",
                "mnMax>=mnUse", "F:\\prejects\\shine2\\Shared\\TArray.h", 48);
        if (style->frames.capacity != style->frames.count)
            ReserveFrames(style->frames, style->frames.count);
    }
    if (style->frames.count != n)
        g_pEngineHost->ErrorFormatted("Assert: Shine fatal error <%s>. Module: <%s>. Line: %d",
            "ls->map.Num() == n", "F:\\prejects\\shine2\\ShineDll\\engine\\client\\ClientGame\\CGLStyles.cpp", 72);
}

extern "C" int g_nNext_mark_group_id;
void VectorConstructPerpendicular(float*, const float*);
void RotatePointAroundAxisDegrees(float*, const float*, const float*, float);

static inline float MarkDot(const float* a, const float* b) {
    float x = b[0], y = b[1], z = b[2];
    return x * a[0] + y * a[1] + z * a[2];
}

static inline float NormalizeDirection(const float* in, float* out) {
    float z = in[2], y = in[1], x = in[0];
    float squared = x * x + y * y + z * z;
    float length = (float)sqrt(squared);
    if (!length) {
        out[0] = out[1] = out[2] = 0;
        return 0;
    }
    float scale = (float)(1.0 / length);
    out[0] = scale * in[0];
    out[1] = scale * in[1];
    out[2] = scale * in[2];
    return length;
}

void ClientEffects::ClientProjectSurfaceMark(int handle, float* origin, float* direction,
        float roll, float* color, int flags, float radius, int temporary) {
    SHINE_GUARD("CClientGame::mfImpactMark") {
        if (g_cvar_cg_NoMarks.integerValue) return;
        if (!(radius > 0))
            g_pEngineHost->ErrorFormatted("Assert: Shine fatal error <%s>. Module: <%s>. Line: %d",
                "radius > 0", "F:\\prejects\\shine2\\ShineDll\\engine\\client\\ClientGame\\CGMarks.cpp", 140);
        if (handle <= 0)
            g_pEngineHost->ErrorFormatted("Assert: Shine fatal error <%s>. Module: <%s>. Line: %d",
                "NumEf > 0", "F:\\prejects\\shine2\\ShineDll\\engine\\client\\ClientGame\\CGMarks.cpp", 141);
        Vector3 axis[3], corners[4], projection, points[384];
        SurfaceHit fragments[128];
        RibbonVertex vertices[32];
        NormalizeDirection(direction, axis[0]);
        VectorConstructPerpendicular(axis[1], axis[0]);
        RotatePointAroundAxisDegrees(axis[2], axis[0], axis[1], roll);
        float* normal = axis[0];
        axis[1][0] = axis[2][2] * normal[1] - axis[2][1] * normal[2];
        axis[1][1] = axis[2][0] * normal[2] - axis[2][2] * normal[0];
        axis[1][2] = axis[2][1] * normal[0] - axis[2][0] * normal[1];

        float scale = 0.5f / radius;
        for (int j = 0; j < 3; ++j) {
            corners[0][j] = origin[j] - radius * axis[1][j] - radius * axis[2][j];
            corners[1][j] = origin[j] + radius * axis[1][j] - radius * axis[2][j];
            corners[2][j] = origin[j] + radius * (axis[1][j] + axis[2][j]);
            corners[3][j] = origin[j] - radius * axis[1][j] + radius * axis[2][j];
        }
        projection[0] = -20 * direction[0];
        projection[1] = -20 * direction[1];
        projection[2] = -20 * direction[2];
        // SurfaceHit is the client view of the 16-byte DecalFragment records.
        int count = g_worldCollision.ProjectClippedDecalOntoWorld(
            4, corners, projection, 384, points, 128, (DecalFragment*)fragments);

        EffectRGBA packed;
        packed.r = (unsigned char)(color[0] * 255);
        packed.g = (unsigned char)(color[1] * 255);
        packed.b = (unsigned char)(color[2] * 255);
        packed.a = (unsigned char)(color[3] * 255);

        ClientEntityMedia* game = (ClientEntityMedia*)this;
        SurfaceHit* frag;
        int i;
        for (i = 0, frag = fragments; i < count; ++i, ++frag) {
            if (frag->count > 10) frag->count = 10;
            int k;
            for (k = 0; k < frag->count; ++k) {
                float* pt = points[frag->first + k];
                vertices[k].position[0] = pt[0];
                vertices[k].position[1] = pt[1];
                vertices[k].position[2] = pt[2];
                vertices[k].color = packed;
                float delta[3] = {pt[0] - origin[0], pt[1] - origin[1], pt[2] - origin[2]};
                vertices[k].u = 0.5f + scale * MarkDot(delta, axis[1]);
                vertices[k].v = 0.5f + scale * MarkDot(delta, axis[2]);
            }

            if (temporary) {
                ((RibbonDisplay*)g_pIRender3D)->QueueIndexedEffectorTriangleFan(handle, frag->count, vertices);
                continue;
            }

            SurfaceMark* mark = game->ClientAllocateMarkObject();
            mark->batch = g_nNext_mark_group_id;
            mark->spawnTime = time;
            mark->flags = flags;
            CopyClientWord(mark->handle, handle);
            mark->vertexCount = frag->count;
            memcpy(mark->vertices, vertices, frag->count * sizeof(RibbonVertex));

            float center[3];
            center[0] = center[1] = center[2] = 0;
            for (k = 0; k < frag->count; ++k) {
                center[0] += mark->vertices[k].position[0];
                center[1] += mark->vertices[k].position[1];
                center[2] += mark->vertices[k].position[2];
            }
            float inv = 1.0f / frag->count;
            center[0] *= inv;
            center[1] *= inv;
            center[2] *= inv;
            center[0] += direction[0];
            center[1] += direction[1];
            center[2] += direction[2];
            if (flags & 2)
                mark->cluster = g_worldCollision.WorldGetLeafCluster(g_worldCollision.WorldFindPointLeaf(center));
            if (flags & 16) game->ClientTriggerSurfaceEffectAtPoint(frag, center, radius);
        }
        ++g_nNext_mark_group_id;
    } SHINE_UNGUARD
}
