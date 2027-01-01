#include "client_entity_media.h"

static inline void CopyVector(const float* in, float* out) {
    out[0] = in[0];
    out[1] = in[1];
    out[2] = in[2];
}

static inline void Advance(const float* base, float distance, const float* dir, float* out) {
    out[0] = base[0] + distance * dir[0];
    out[1] = base[1] + distance * dir[1];
    out[2] = base[2] + distance * dir[2];
}

#define CHECK_MEDIA(condition, expression, line) \
    if (!(condition)) g_pEngineHost->ErrorFormatted("Assert: Shine fatal error <%s>. Module: <%s>. Line: %d", \
        expression, "F:\\prejects\\shine2\\ShineDll\\engine\\client\\ClientGame\\CGWeaponEfs.cpp", line)

static inline void ScaleVector(float* v, float scale) {
    v[0] *= scale;
    v[1] *= scale;
    v[2] *= scale;
}

struct EffectVertex {
    float position[3];
    EffectRGBA color;
    float uv[2];
};

typedef char CheckEffectVertex[sizeof(EffectVertex) == 24 ? 1 : -1];

struct FanDisplay : EffectDisplay {
    virtual void Slotf8() = 0;
    virtual void Slotfc() = 0;
    virtual void Slot100() = 0;
    virtual void Slot104() = 0;
    virtual void QueueFan(int, int, EffectVertex*) = 0; // 0x108
};

// Inferred 16-pair storage through the next string. Only the 14 rim
// vertices have coordinates here; vertex 0 is the center and 15 closes the fan.
float g_effectRing[16][2] = {
    {0,1}, {.43388f,.901f}, {.78183f,.6235f}, {.97493f,.2225f},
    {.97493f,-.2225f}, {.78183f,-.6235f}, {.43388f,-.901f}, {0,-1},
    {-.43388f,-.901f}, {-.78183f,-.6235f}, {-.97493f,-.2225f},
    {-.97493f,.2225f}, {-.78183f,.6235f}, {-.43388f,.901f}
};

static inline void Translate(float* v, float* offset) {
    v[0] += offset[0];
    v[1] += offset[1];
    v[2] += offset[2];
}

void EffectObject::ClientDrawObjectRadialEffect() {
    float forward[3], right[3], up[3];
    EffectVertex fan[32];
    AnglesToForwardRightUpVectors(renderAngles, forward, right, up);
    float age = g_clientEffects.time - born;
    float alpha = 128 - age * 128;
    if (alpha < 0) alpha = 0;
    float edge = alpha * 0.8 - 64.0;
    if (edge < 0) edge = 0;
    float radius;
    if (age > 1)
        radius = 0;
    else {
        float t = (age + 1) * age * 0.5 - 0.5;
        radius = (0.25 - t * t) * 1000.0;
    }
    float offset = (bounces + 1) * 0.05;
    if (offset > 0.25) offset = 0.25f;
    offset *= radius;
    fan[0].position[0] = forward[0] * offset;
    fan[0].position[1] = forward[1] * offset;
    fan[0].position[2] = forward[2] * offset;
    Translate(fan[0].position, pose.origin);
    fan[0].uv[0] = 0;
    fan[0].uv[1] = 0;
    fan[0].color.r = 255;
    fan[0].color.g = 255;
    fan[0].color.b = 255;
    unsigned char centerAlpha = (unsigned char)alpha;
    fan[0].color.a = centerAlpha;
    unsigned char edgeAlpha = (unsigned char)edge;
    for (int i = 1; i < 15; ++i) {
        fan[i].position[0] = fan[i].position[1] = fan[i].position[2] = 0;
        Advance(fan[i].position, g_effectRing[i - 1][0], right, fan[i].position);
        Advance(fan[i].position, g_effectRing[i - 1][1], up, fan[i].position);
        fan[i].uv[0] = g_effectRing[i - 1][0];
        fan[i].uv[1] = g_effectRing[i - 1][1];
        fan[i].color.r = 255;
        fan[i].color.g = 255;
        fan[i].color.b = 255;
        // The original writes the center alpha here and restores it after the loop.
        fan[0].color.a = edgeAlpha;
        ScaleVector(fan[i].position, radius);
        fan[i].position[0] += pose.origin[0];
        fan[i].position[1] += pose.origin[1];
        fan[i].position[2] += pose.origin[2];
    }
    CopyVector(fan[1].position, fan[15].position);
    fan[15].uv[0] = g_effectRing[0][0];
    fan[15].uv[1] = g_effectRing[0][1];
    fan[15].color.r = 255;
    fan[15].color.g = 255;
    fan[15].color.b = 255;
    fan[0].color.a = centerAlpha;
    static_cast<FanDisplay*>(g_pIRender3D)->QueueFan(storedEffector, 16, fan);
}

void EffectObject::ClientDrawProjectileRadialEffect() {
    EffectMedia* media = g_clientEffects.ClientLookupMedia(77, -1, 0, 1);
    CHECK_MEDIA(media, "Media", 946);
    CHECK_MEDIA(media->type == 1, "Media->MediaType == eMT_Effector", 947);
    int handle = media->handle;
    float right[3], up[3], forward[3];
    EffectVertex fan[32];
    AnglesToForwardRightUpVectors(renderAngles, forward, right, up);
    float scale = (g_clientEffects.time - angleStart) * 40 - 2;
    if (scale > 15) scale = 15;
    else if (scale < 0.1) scale = 0.1f;
    CopyVector(pose.origin, fan[0].position);
    fan[0].color.r = 128;
    fan[0].color.g = 255;
    fan[0].color.b = 200;
    fan[0].color.a = 255;
    fan[0].uv[0] = pose.origin[0];
    fan[0].uv[1] = pose.origin[1];
    for (int i = 1; i < 15; ++i) {
        fan[i].position[0] = fan[i].position[1] = fan[i].position[2] = 0;
        Advance(fan[i].position, g_effectRing[i - 1][0], right, fan[i].position);
        Advance(fan[i].position, g_effectRing[i - 1][1], up, fan[i].position);
        Advance(fan[i].position, -15, forward, fan[i].position);
        fan[i].color.r = 128;
        fan[i].color.g = 255;
        fan[i].color.b = 200;
        fan[i].uv[0] = g_effectRing[i - 1][0];
        fan[i].uv[1] = g_effectRing[i - 1][1];
        fan[i].color.a = 0;
        ScaleVector(fan[i].position, scale);
        fan[i].position[0] += pose.origin[0];
        fan[i].position[1] += pose.origin[1];
        fan[i].position[2] += pose.origin[2];
    }
    fan[15].position[0] = fan[1].position[0];
    fan[15].position[1] = fan[1].position[1];
    fan[15].position[2] = fan[1].position[2];
    fan[15].uv[0] = g_effectRing[0][0];
    fan[15].uv[1] = g_effectRing[0][1];
    fan[15].color.r = 128;
    fan[15].color.g = 255;
    fan[15].color.b = 200;
    fan[15].color.a = 0;
    static_cast<FanDisplay*>(g_pIRender3D)->QueueFan(handle, 16, fan);
}
