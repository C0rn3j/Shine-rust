#include "game_flags.h"
#include "network_schedule.h"
#include "server_trace.h"

extern CNet g_networkMessages;
extern ShineIntrusiveLink g_botList;
extern "C" {
extern int g_nServer_max_clients;
extern CClient* g_pServer_clients;
extern char* g_botNames[];
extern char g_szEmptyString[];
extern NetworkCvar g_cvar_ai_trace_stats;
extern int g_nBotVisibilityDebugLine;
void __cdecl BotGenerateRandomAimOffset(float*);
__declspec(dllimport) int __cdecl rand();
__declspec(dllimport) double __cdecl floor(double);
int __cdecl strcmp(const char*, const char*);
double __cdecl sqrt(double);
#pragma intrinsic(sqrt)
}

void RecordStringAndValueOccurrence(char*, int);
static inline void RecordBotTrace(int line) {
    if (g_cvar_ai_trace_stats.integerValue)
        RecordStringAndValueOccurrence(
            "F:\\prejects\\shine2\\ShineDll\\Engine\\Server\\Game\\GameObjects\\S_Bot_Object.cpp", line);
}

bool CSBotObject::TraceBotWeaponAimAndRecordHit(CEntity* target, int) {
    ServerTraceResult trace;
    float lower[3] = {-1, -1, -1}, upper[3] = {1, 1, 1};
    float start[3], offset[3], end[3];
    start[0] = origin[0];
    start[1] = origin[1];
    start[2] = origin[2];
    start[2] += playerState->viewHeight;
    BotGenerateRandomAimOffset(offset);
    end[0] = target->maxs[0] + target->mins[0];
    end[1] = target->maxs[1] + target->mins[1];
    end[2] = target->maxs[2] + target->mins[2];
    end[0] *= 0.5f;
    end[1] *= 0.5f;
    end[2] *= 0.5f;
    if (origin[2] + 64 < target->origin[2])
        offset[2] = offset[2] * 0.5 + 32.0;
    end[0] += target->origin[0];
    end[1] += target->origin[1];
    end[2] += target->origin[2];
    end[0] += offset[0];
    end[1] += offset[1];
    end[2] += offset[2];
    RecordBotTrace(204);
    trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, lower, upper, end, this, 0x103, 0);
    // Both exits in the original set AL to one, including an obstructed shot.
    if (trace.fraction == 1 || trace.hitObject == target)
        return true;
    return true;
}

bool CEntity::BotTraceVisibilityToObject(CEntity* target) {
    try {
        if (!target)
            return false;
        ServerTraceResult trace;
        float start[3], end[3], offset[3], upper[3], lower[3];
        lower[0] = -0.5f;
        lower[1] = -0.5f;
        lower[2] = -0.5f;
        upper[0] = 0.5f;
        upper[1] = 0.5f;
        upper[2] = 0.5f;
        g_nBotVisibilityDebugLine = 246;
        start[0] = origin[0];
        start[1] = origin[1];
        start[2] = origin[2];
        g_nBotVisibilityDebugLine = 247;
        start[2] += playerState->viewHeight;
        g_nBotVisibilityDebugLine = 248;
        BotGenerateRandomAimOffset(offset);
        g_nBotVisibilityDebugLine = 249;
        end[0] = target->maxs[0] + target->mins[0];
        end[1] = target->maxs[1] + target->mins[1];
        end[2] = target->maxs[2] + target->mins[2];
        end[0] *= 0.5f;
        end[1] *= 0.5f;
        end[2] *= 0.5f;
        g_nBotVisibilityDebugLine = 251;
        end[0] += target->origin[0];
        end[1] += target->origin[1];
        end[2] += target->origin[2];
        g_nBotVisibilityDebugLine = 252;
        end[0] += offset[0];
        end[1] += offset[1];
        end[2] += offset[2];
        RecordBotTrace(253);
        g_nBotVisibilityDebugLine = 254;
        trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, lower, upper, end, this,
                                                                      0x6000103, 0);
        g_nBotVisibilityDebugLine = 256;
        if (trace.fraction == 1 || trace.hitObject == target)
            return true;
    } catch (char* message) {
        throw message;
    } catch (...) {
        g_pEngineHost->ReportContext("%s at line %i", "CS_Bot_Object::mfBotCanSeeItem",
                                     g_nBotVisibilityDebugLine);
        throw;
    }
    return false;
}

void CSBotObject::BotUpdatePartialGroundFlag() {
    if (lastPartialGroundCheckTime == g_flServer_game_time)
        return;
    lastPartialGroundCheckTime = g_flServer_game_time;
    if (flags & 0x200) {
        ServerTraceResult trace;
        float high[3], low[3];
        float upper[3], lower[3];
        float start[3], end[3];
        lower[0] = -2;
        lower[1] = -2;
        lower[2] = -0.5f;
        upper[0] = 2;
        upper[1] = 2;
        upper[2] = 0.5f;
        start[0] = origin[0];
        start[1] = origin[1];
        start[2] = origin[2];
        end[0] = origin[0];
        end[1] = origin[1];
        end[2] = origin[2];
        start[2] += 1;
        end[2] -= 19;
        RecordBotTrace(801);
        trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, lower, upper, end, this,
                                                                      0x2010103, 0);
        if (trace.startSolid || trace.fraction == 1.0) {
            low[0] = mins[0] + origin[0];
            low[1] = mins[1] + origin[1];
            high[0] = maxs[0] + origin[0];
            high[1] = maxs[1] + origin[1];
            end[2] -= 24;
            for (int i = 0; i <= 1; ++i) {
                for (int j = 0; j <= 1; ++j) {
                    start[0] = end[0] = i ? high[0] : low[0];
                    start[1] = end[1] = j ? high[1] : low[1];
                    RecordBotTrace(816);
                    trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, lower, upper, end,
                                                                                  this, 0x2010103, 0);
                    if (!trace.startSolid && (trace.fraction == 1.0 || origin[2] - trace.endPosition[2] >
                                                                           trace.plane.normal[2] * 24 + 18)) {
                        flags |= 0x400;
                        return;
                    }
                }
            }
        }
    }
    flags &= ~0x400;
}

void CSBotObject::BotBroadcastPlayerInfo() {
    CClient* client = g_pServer_clients;
    for (int i = 0; i < g_nServer_max_clients; ++i, ++client) {
        if (!client->state)
            continue;
        int slot = botSlot + g_nServer_max_clients;
        g_networkMessages.NetworkMessageWriteByte(&client->connection->channel.queuedReliable, 8);
        g_networkMessages.NetworkMessageWriteByte(&client->connection->channel.queuedReliable, slot);
        g_networkMessages.NetworkMessageWriteString(&client->connection->channel.queuedReliable,
                                                    playerState->netName);
        g_networkMessages.NetworkMessageWriteByte(&client->connection->channel.queuedReliable, 15);
        g_networkMessages.NetworkMessageWriteByte(&client->connection->channel.queuedReliable, slot);
        g_networkMessages.NetworkMessageWriteByte(&client->connection->channel.queuedReliable, teamNumber);
        g_networkMessages.NetworkMessageWrite16Bits(&client->connection->channel.queuedReliable, number);
    }
}

void CSBotObject::BotBroadcastRemovalMessages() {
    if (botSlot < 0)
        return;
    CClient* client = g_pServer_clients;
    for (int i = 0; i < g_nServer_max_clients; ++i, ++client) {
        if (!client->state)
            continue;
        int slot = botSlot + g_nServer_max_clients;
        g_networkMessages.NetworkMessageWriteByte(&client->connection->channel.queuedReliable, 8);
        g_networkMessages.NetworkMessageWriteByte(&client->connection->channel.queuedReliable, slot);
        g_networkMessages.NetworkMessageWriteString(&client->connection->channel.queuedReliable,
                                                    g_szEmptyString);
        g_networkMessages.NetworkMessageWriteByte(&client->connection->channel.queuedReliable, 15);
        g_networkMessages.NetworkMessageWriteByte(&client->connection->channel.queuedReliable, slot);
        g_networkMessages.NetworkMessageWriteByte(&client->connection->channel.queuedReliable, teamNumber);
        g_networkMessages.NetworkMessageWrite16Bits(&client->connection->channel.queuedReliable, number);
    }
}

void CSBotObject::UpdateEntityTimedThink() {
    nextThinkTime = g_flServer_game_time + 0.1;
    if (health > 0) {
        if (playerState->ammo[0] >= 1 && (playerState->stats[7] & 4))
            weapon = 2;
        else
            weapon = 0;
        if (enemy) {
            float hit = (unsigned char)TraceBotWeaponAimAndRecordHit(enemy, 0);
            if (!hit)
                SlotB8((int)enemy);
            else if (enemy && enemy->health > 0 && mode == 1)
                return;
        }
        if (!SlotB4())
            SlotB0(0);
    }
}

void CSBotObject::OnSpawn() {
    strcpy(playerState->netName, BotChooseRandomUnusedName());
    inWater = 0;
    playerState->viewHeight = 48;
    playerState->clientEntityIndex = number;
    health = 100;
    maxHealth = 100;
    playerState->frags = 0;
    takeDamage = 2;
    enemy = 0;
    playerState->stats[7] = 1;
    weapon = 0;
    playerState->ammo[0] = 25;
    playerState->ammo[5] = 0;
    playerState->ammo[1] = 0;
    playerState->ammo[2] = 0;
    playerState->stats[4] = 50;
    state = 1;
    param4fc = 1;
    if (!teamNumber)
        teamNumber = TEAM_RED;
    touchDebounceTime = 2;
    mode = 2;
    thinkFunctionId = 1;
    float delay = (rand() & 32767) * (1.0f / 32767) * 0.1 + g_flServer_game_time;
    nextThinkTime = delay + 0.1;
    flags |= 0x4000;
    className = "bot";
    movementType = 4;
    solidType = 3;
    ServerObjectSetModelByName("Security.smd");
    mins[0] = -16;
    mins[1] = -16;
    mins[2] = 0;
    maxs[0] = 16;
    maxs[1] = 16;
    maxs[2] = 48;
    mass = 100;
    die = (void(__cdecl*)(void*, void*, void*, void*, void*))PlayerDie;
    LinkToWorld();
    gibHealth = -50;
}

char* CSBotObject::BotChooseRandomUnusedName() {
    int count = 0, retries = 0;
    while (g_botNames[count])
        ++count;
    float range = count - 0.15;
retry:
    int index = (int)floor(range * ((rand() & 32767) * (1.0f / 32767)));
    char* name = g_botNames[index];
    ShineIntrusiveLink* link = g_botList.next;
    while (link != &g_botList) {
        CSBotObject* bot = (CSBotObject*)((char*)link - (int)&((CSBotObject*)0)->botLink);
        link = link->next;
        if (bot != this && !strcmp(bot->playerState->netName, name) && retries < 4) {
            ++retries;
            goto retry;
        }
    }
    return g_botNames[index];
}

// Keep this declaration identical to server_client_move.cpp.
struct PhysicsMover : CSMovedObject {
    void ServerPhysicsIntegrateVelocityAndDamping(float);
    void ComputeRotatedEntityVectorsAndAngles(void*, Vector3*, Vector3*, float*, float*, float);
    void ComputeRotatedBasisAndWrapAngles(void*, float*, float*, float*, float*, float, int);
    void ServerObjectBakeRotationIntoBaseAngles();
    void ServerObjectUpdateAnglesFromAxisRotation();
};

void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);
void RotatePointAroundAxisDegrees(float*, const float*, const float*, float);
void ComputeAxisAngleBetweenVectors(const float*, const float*, float*);
void NormalizeThreeAngles(float*);

static inline float VectorLength(const float* v) {
    return (float)sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
}

static inline void NormalizeAxis(const float* v, float* out) {
    float length = VectorLength(v);
    if (!length)
        out[0] = out[1] = out[2] = 0;
    else {
        float scale = 1.0 / length;
        out[0] = v[0] * scale;
        out[1] = v[1] * scale;
        out[2] = v[2] * scale;
    }
}

static inline void NormalizeVector(float* v) {
    float length = VectorLength(v);
    if (length) {
        float scale = 1.0f / length;
        v[0] *= scale;
        v[1] *= scale;
        v[2] *= scale;
    }
}

static __forceinline void RotateMoverAxes(PhysicsMover* mover, bool bake) {
    float right[3], up[3], forward[3], axis[3], rotatedForward[3], rotatedUp[3];
    AnglesToForwardRightUpVectors(mover->baseAngles, forward, right, up);
    NormalizeAxis(mover->rotationAxis, axis);
    RotatePointAroundAxisDegrees(rotatedForward, axis, forward, mover->rotationAngle);
    NormalizeVector(rotatedForward);
    RotatePointAroundAxisDegrees(rotatedUp, axis, up, mover->rotationAngle);
    NormalizeVector(rotatedUp);
    if (bake)
        mover->rotationAngle = 0;
    float* dest = bake ? mover->baseAngles : mover->angles;
    ComputeAxisAngleBetweenVectors(rotatedForward, rotatedUp, dest);
    NormalizeThreeAngles(dest);
    if (bake) {
        mover->angles[0] = mover->baseAngles[0];
        mover->angles[1] = mover->baseAngles[1];
        mover->angles[2] = mover->baseAngles[2];
    }
}

void PhysicsMover::ServerObjectBakeRotationIntoBaseAngles() {
    RotateMoverAxes(this, true);
}
void PhysicsMover::ServerObjectUpdateAnglesFromAxisRotation() {
    RotateMoverAxes(this, false);
}
