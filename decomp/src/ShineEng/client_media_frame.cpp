#include "client_entity_media.h"
#include "guard.h"

static inline void ClearFrames(ShineArray& frames) {
    if (frames.data) {
        g_pMemoryAllocator->Free(frames.data);
        frames.data = 0;
    }
    frames.count = frames.capacity = 0;
}

void ClientEntityMedia::ClientRenderAndExpireMarks() {
    float remaining;
    if (g_cvar_cg_NoMarks.integerValue) return;
    SurfaceMark* head = (SurfaceMark*)&active;
    SurfaceMark* mark = active.next;
    SurfaceMark* next;
    while (mark != head) {
        next = mark->next;
        if (mark->spawnTime + g_cvar_cg_MarkTime.numericValue < time) {
            ClientFreeMarkObject(mark);
            mark = next;
            continue;
        }
        if ((mark->flags & 2) && !ClientIsClusterMarkedVisible(mark->cluster)) {
            mark = next;
            continue;
        }
        if ((remaining = mark->spawnTime + g_cvar_cg_MarkTime.numericValue - time) < 4) {
            int fade = (int)(remaining * 63.75f);
            if (mark->flags & 1) {
                for (int i = 0; i < mark->vertexCount; ++i) mark->vertices[i].color.a = fade;
            } else {
                for (int j = 0; j < mark->vertexCount; ++j) {
                    mark->vertices[j].color.r = fade;
                    mark->vertices[j].color.g = fade;
                    mark->vertices[j].color.b = fade;
                }
            }
        }
        ((RibbonDisplay*)g_pIRender3D)->QueueIndexedEffectorTriangleFan(
            mark->handle, mark->vertexCount, mark->vertices);
        mark = next;
    }
}

#include "cycle_timer.h"
#include "sound_dispatch.h"

extern "C" {
extern int g_clientSignonStage;
extern NetworkCvar g_cvar_cl_Stereo_Separation;
}
extern int g_nDebug_key_pressed;
void ClientWriteFormattedDebugLog(const char*, ...);

// This call site passes the client in ECX even though the console update
// uses only globals. Camera setup takes the same client and one eye offset.
struct FrameClient : ClientEntityMedia {
    void ClientQueueModifiedConsoleVariables();
};
struct FrameScreen {
    void RenderFrameLayers(int, float);
};
extern FrameScreen g_frameScreen;

#define READ_TIME(stamp) \
    if (g_gameLog) { \
        unsigned lo, hi; \
        __asm { SHINE_READ_COUNTER(lo, hi) } \
        stamp = (float)SHINE_COUNTER_SECONDS(lo, hi); \
    } else stamp = 0

#define LOG_TIME(fmt) \
    { \
        float now; \
        READ_TIME(now); \
        ClientWriteFormattedDebugLog(fmt, now - start); \
    }

static inline int FrameCount(const ShineArray& list) {
    return list.count;
}

void CClientGame::ClientGameUpdateFrame(float time) {
    SHINE_GUARD("CClientGame::mfFrame") {
        FrameClient* game = (FrameClient*)this;
        game->time = time;
        game->gameActive = g_worldCollision.bsp && g_clientSignonStage == 4 &&
                           g_clientRuntime.enabled == 2;
        if (game->gameActive) {
            game->ClientAdvanceSnapshotsForTime();
            if (!game->snap) game->gameActive = 0;
            else {
                game->ClientQueueModifiedConsoleVariables();
                ((ClientModels*)this)->ClientPredictPlayerStateFromCommands();
            }
        }
        if (!game->gameActive && g_clientRuntime.enabled == 2 && g_nDebug_key_pressed == 27) {
            g_nDebug_key_pressed = 0;
            g_commandBuffer.CommandBufferAppendText("disconnect\n");
        }
        float offset[2], start;
        int eyes;
        if (g_cvar_cl_Stereo_Separation.integerValue) {
            offset[0] = g_cvar_cl_Stereo_Separation.numericValue * 0.5f;
            offset[1] = g_cvar_cl_Stereo_Separation.numericValue * -0.5f;
            eyes = 2;
        } else {
            offset[0] = 0;
            eyes = 1;
        }
        for (int i = 0; i < eyes; ++i) {
            if (game->gameActive) {
                READ_TIME(start);
                game->ResetClientFrameStateAndNotifyRenderer();
                game->ClientBuildCameraView(offset[i]);
                if (!i)
                    g_sound.DispatchClientSubObjectAction14(g_viewFrame.origin,
                        game->predictedState.velocity, game->predictedState.viewAngles);
                game->ClientGameUpdateScene();
                LOG_TIME("Update Client game: %f sec\n");
            } else if (!i) {
                float distant[3];
                distant[0] = distant[1] = distant[2] = 200000;
                g_sound.DispatchClientSubObjectAction14(distant,
                    game->predictedState.velocity, game->predictedState.viewAngles);
            }
            READ_TIME(start);
            g_viewFrame.sceneCount = FrameCount(sceneEntities);
            g_viewFrame.spriteCount = FrameCount(renderSprites);
            g_viewFrame.lightCount = FrameCount(dynamicLights);
            int layers = -1;
            if (!game->gameActive) layers = -2;
            g_frameScreen.RenderFrameLayers(layers, offset[i]);
            LOG_TIME("Update Screen time: %f sec\n");
        }
        if (!g_cvar_cg_NoSound.integerValue) {
            READ_TIME(start);
            g_sound.InvokeClientSubObjectSlot10IfActive();
            LOG_TIME("Update Sound time: %f sec\n");
        }
        game->oldTime = game->time;
        ++game->clientFrame;
    } SHINE_UNGUARD
}

#undef LOG_TIME
#undef READ_TIME

void CClientGame::ClientFreeGameArraysAndObjects() {
    ClientEntityMedia* game = (ClientEntityMedia*)this;
    ClearFrames(sceneEntities);
    ClearFrames(renderSprites);
    int i, j;
    i = 0;
    while (i < game->objectLimit) {
        EffectObject* obj = game->objects[i];
        if (!obj) {
            ++i;
            continue;
        }
        delete obj;
        ++i;
    }
    ClearFrames(clientObjects);
    j = 0;
    while (j < 1024) {
        EffectObject* obj = game->visible[j];
        if (!obj) {
            ++j;
            continue;
        }
        delete obj;
        ++j;
    }
    ClearFrames(visibleObjects);
    ClearFrames(dynamicLights);
    ClearFrames(trailNodes);
    ClearFrames(lightStyles);
    if (game->scores) EngineFreeIfNonNull(game->scores);
    if (game->view) delete game->view;
}

extern "C" {
extern short g_hudStats[];
extern float g_playerHullMins[3], g_playerHullMaxs[3];
}
struct StepMaterial {
    int fields00[18], left, right;
};

static inline void AddPoint(float* out, const float* a, const float* b) {
    out[0] = a[0] + b[0];
    out[1] = a[1] + b[1];
    out[2] = a[2] + b[2];
}

extern "C" void __fastcall ClientUpdateMovementSurfaceSounds(EffectObject* obj) {
    SHINE_GUARD("CCObject::mfUpdateStepSound") {
        if (g_hudStats[0] <= 0 || g_cvar_cg_NoStepSounds.integerValue) return;
        if (g_viewFrame.contents & 32) {
            if (obj->updatedAt < g_clientEffects.time) {
                g_clientEffects.ClientPlaySound(-1, obj->id, 61, 0);
                obj->updatedAt = g_clientEffects.time + 12;
            }
            return;
        }
        if (g_clientEffects.time <= obj->stepTime) return;

        float water[3], low[3], velocity[3], middle[3], end[3];
        float mins[3], maxs[3];
        AddPoint(mins, obj->pose.origin, g_playerHullMins);
        float bottom = mins[2];
        AddPoint(maxs, obj->pose.origin, g_playerHullMaxs);
        // The player uses the saved-model slot to alternate feet.
        obj->savedModel ^= 1;
        velocity[0] = obj->velocityHistory[0];
        velocity[1] = obj->velocityHistory[1];
        velocity[2] = obj->velocityHistory[2];
        float speed = (float)sqrt(velocity[0] * velocity[0] + velocity[1] * velocity[1] +
                                  velocity[2] * velocity[2]);
        if (!g_clientPredictedGrounded || (speed < 120 && obj->stepTime)) return;
        int walking = speed < 210;

        AddPoint(middle, maxs, mins);
        middle[0] *= 0.5f;
        middle[1] *= 0.5f;
        water[0] = middle[0];
        water[1] = middle[1];
        low[0] = middle[0];
        low[1] = middle[1];
        water[2] = (float)(bottom + (maxs[2] - bottom) * 0.2);
        low[2] = bottom;

        int handle;
        float volume;
        float& nextStep = obj->stepTime;
        if (ClientPointContents(water) & 32) {
            handle = g_entityMedia.ClientMediaGetVariant(36, -1, 1, 1)->handle;
            volume = 0.8f;
            nextStep = (float)(g_clientEffects.time + 0.6);
        } else if (ClientPointContents(low) & 32) {
            handle = g_entityMedia.ClientMediaGetVariant(37, -1, 1, 1)->handle;
            volume = (float)(walking ? 0.7 : 0.9);
            nextStep = (float)(walking ? g_clientEffects.time + 0.4 : g_clientEffects.time + 0.3);
        } else {
            float high[3];
            high[0] = obj->pose.origin[0];
            high[1] = obj->pose.origin[1];
            high[2] = obj->pose.origin[2] + 20;
            end[0] = high[0];
            end[1] = high[1];
            end[2] = high[2] - 120;
            StepMaterial* m = (StepMaterial*)obj->ClientTraceHitSurfaceMaterial(
                high, end, g_playerHullMins, g_playerHullMaxs);
            if (!m) return;
            handle = m->left;
            if (obj->savedModel && m->right) handle = m->right;
            volume = (float)(walking ? 0.64 : 0.8);
            nextStep = (float)(walking ? g_clientEffects.time + 0.5 : g_clientEffects.time + 0.3);
        }
        // The original writes the selected time back again before dispatch.
        obj->stepTime = nextStep;
        if (handle >= 0)
            ((SnapshotAudio*)&g_sound)->SoundDispatchLoadedEntryToBackend(
                handle, 0, obj->id, 35, low, velocity, g_vectorOrigin, 0, (int)(volume * 255));
    } SHINE_UNGUARD
}
