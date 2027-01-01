#include "bot_path.h"
#include "ideal_xdata.h"
#include "ideal_actor_callbacks.h"
#include "entity_client.h"
#include "waypoint_triggers.h"

extern CReferenceMap g_sBotWaypointGraph;
extern int g_nWaypoint_search_gen;

extern "C" {
double __cdecl fabs(double);
#pragma intrinsic(fabs)

static inline float InverseLength(float square) {
    float half = square * 0.5f;
    unsigned bits = 0x5f3759df - (*(unsigned*)&square >> 1);
    float scale = *(float*)&bits;
    return scale * (1.5f - half * scale * scale);
}

static inline void Normalize(float* dir) {
    float scale = InverseLength(dir[2]*dir[2] + dir[1]*dir[1] + dir[0]*dir[0]);
    if (scale != 0) {
        dir[0] = scale * dir[0];
        dir[1] = scale * dir[1];
        dir[2] = scale * dir[2];
    }
}

static inline bool WithinRadius(float* a, float* b, float radius) {
    float x = a[0] - b[0];
    if (fabs(x) > radius) return false;
    float y = a[1] - b[1];
    if (fabs(y) > radius) return false;
    float z = a[2] - b[2];
    if (fabs(z) > radius) return false;
    if (z*z + y*y + x*x > radius*radius) return false;
    return true;
}

static inline void CopyPosition(float* dst, float* src) {
    dst[0] = src[0];
    dst[1] = src[1];
    dst[2] = src[2];
}

static inline float PointDistance(float* a, float* b) {
    float x = a[0] - b[0], y = a[1] - b[1], z = a[2] - b[2];
    float square = z*z + y*y + x*x;
    unsigned& bits = *(unsigned*)&square;
    if (!bits) return 0;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return *(float*)&bits;
}

static inline float ApproxLength(float* vector) {
    float square = (double)(vector[0]*vector[0] + vector[1]*vector[1]) + vector[2]*vector[2];
    unsigned& bits = *(unsigned*)&square;
    if (!bits) return 0;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return *(float*)&bits;
}

static inline float NormalizeAndGetLength(float* dir) {
    float square = dir[2]*dir[2] + dir[1]*dir[1] + dir[0]*dir[0];
    unsigned& bits = *(unsigned*)&square;
    float length;
    if (!bits) goto zero;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    length = *(float*)&bits;
    if (length == 0) {
    zero:
        return 0;
    }
    float scale = 1 / length;
    dir[0] *= scale;
    dir[1] *= scale;
    dir[2] *= scale;
    return length;
}

// Keep the products in the scoring expression so VC6 retains the x87 evaluation order.
#define PREDICT_DOT(a, b) ((a)[2]*(b)[2] + (a)[1]*(b)[1] + (a)[0]*(b)[0])

// 0x100adea0
void AICallback_C_EnemyPredict(CIdealCircumstance* obj) {
    if (obj->type != 5) return;
    if (!obj->key) {
        obj->lastValue = 0;
        return;
    }
    CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance(
        "C_EnemyState", (CEntity*)obj->key);
    CEntity* target = (CEntity*)obj->key;
    if (!state || !target) return;

    float origin[3];
    CopyPosition(origin, state->points[0]);
    origin[2] += 30;
    CWaypointNode* node;
    unsigned char env;
    if ((int)state->lastValue == 1) {
        node = target->currentWaypoint;
        env = target->waypointEnvironment;
    } else {
        node = (CWaypointNode*)state->ReadDword(15);
        env = (unsigned char)state->GetStorageWord0(14);
    }
    node = g_sBotWaypointGraph.SearchIdealWaypointGraph(
        origin, node, node ? node->groundObject : g_ppServer_entities[0], &env, 0);
    state->WriteDword(15, (unsigned)node);
    state->SetStorageWord0(14, env);
    if (!node) return;

    CIdealXData_EnemyPredict* data = (CIdealXData_EnemyPredict*)obj->extended;
    if (!data || data->GetClassSize() != sizeof(*data)) return;
    float seen = state->ReadFloat(11);
    if (data->pointCount > 0) {
        if (seen <= data->times[0]) return;
        data->values[0] = seen;
        data->Dispatch(0);
        float predicted[3];
        CopyPosition(predicted, data->vectors[0]);
        if (WithinRadius(predicted, state->points[0], 64)) return;
    }

    // Displacements from the three stored positions complement the last velocity.
    float position[3], velocity[3], recent[3], prior[3], older[3];
    CopyPosition(position, state->points[0]);
    recent[0] = position[0] - state->points[2][0];
    recent[1] = position[1] - state->points[2][1];
    recent[2] = position[2] - state->points[2][2];
    prior[0] = position[0] - state->points[3][0];
    prior[1] = position[1] - state->points[3][1];
    prior[2] = position[2] - state->points[3][2];
    older[0] = position[0] - state->points[4][0];
    older[1] = position[1] - state->points[4][1];
    older[2] = position[2] - state->points[4][2];
    velocity[0] = state->points[1][0];
    velocity[1] = state->points[1][1];
    velocity[2] = state->points[1][2];

    velocity[2] *= 0.25;
    float speed = NormalizeAndGetLength(velocity);
    recent[2] *= 0.25;
    Normalize(recent);
    prior[2] *= 0.25;
    Normalize(prior);
    older[2] *= 0.25;
    Normalize(older);
    CopyPosition(data->startPoint, state->points[0]);

    int skill = obj->world->GetIndexedClampedDigitFromAIString(1) + 1;
    int limit = (int)(skill * skill * 0.3 + 1.0);
    if (limit > 32) limit = 32;
    float remaining = limit * 0.6;
    float last = remaining;
    float time = state->ReadFloat(11);
    data->startTime = time;

    CWaypointNode* current = node;
    node->searchGeneration = ++g_nWaypoint_search_gen;
    float distance = PointDistance(node->origin, position);
    float first = distance * 0.003125;
    remaining -= first;
    time += first;

    int count = 0;
    CWaypointNode* history[4];
    for (int q = 0; q < 4; ++q) history[q] = 0;
    float start[3];
    CopyPosition(start, node->origin);
    static const float weights[4] = {0.5f, 1, 0.75f, 0.5f};

    while (remaining > 0) {
        speed = (speed + 368.0) * 0.5;
        int examined = 0;
        int best = -1;
        float score = -1000000;
        float here[3];
        CopyPosition(here, current->origin);
        for (int i = 0; i < current->neighborCount; ++i) {
            current->searchGeneration = g_nWaypoint_search_gen;
            CWaypointNode* next = current->neighbors[i];
            float value = 0;
            if (next->searchGeneration != g_nWaypoint_search_gen) value = 12;
            ++examined;

            // Score both the next step and the direction from the starting waypoint.
            float there[3];
            CopyPosition(there, next->origin);
            float step[3], delta[3];
            step[0] = there[0] - here[0];
            step[1] = there[1] - here[1];
            step[2] = (there[2] - here[2]) * 0.25;
            Normalize(step);
            delta[0] = there[0] - start[0];
            delta[1] = there[1] - start[1];
            delta[2] = (there[2] - start[2]) * 0.25;
            float length = NormalizeAndGetLength(delta);
            value += (float)(length * 0.015);
            value += ((double)PREDICT_DOT(step, velocity) + (double)PREDICT_DOT(step, recent)) * 1.2 +
                     (double)PREDICT_DOT(step, older) + (double)PREDICT_DOT(step, prior);
            value += (PREDICT_DOT(delta, velocity) + PREDICT_DOT(delta, recent) +
                      (double)PREDICT_DOT(delta, older) + (double)PREDICT_DOT(delta, prior)) * 0.5;

            for (int j = 0; j < 4 && history[j]; ++j) {
                float x = history[j]->origin[0] - there[0];
                float y = history[j]->origin[1] - there[1];
                float z = history[j]->origin[2] - there[2];
                float d = (z*z + y*y + x*x) * 0.005;
                if (d > 200) d = (d - 200) * 0.25 + 200.0;
                if (d > 350) d = (d - 350) * 0.25 + 350.0;
                value += (double)d * weights[j] * 0.001;
            }
            value *= g_aFastRandTable256[g_byFastRandIndex++] + 5.5;
            if (value > score) {
                best = i;
                score = value;
            }
        }

        if (!examined || best == -1) break;
        CWaypointNode* next = current->neighbors[best];
        if (current == next) break;
        float offset[3];
        offset[0] = here[0] - next->origin[0];
        offset[1] = here[1] - next->origin[1];
        offset[2] = here[2] - next->origin[2];
        for (int j = 3; j > 0; --j) history[j] = history[j-1];
        history[0] = current;
        current = current->neighbors[best];

        distance = ApproxLength(offset);
        float duration = distance / speed;
        if (duration < 0.1) duration = 0.1f;
        if (current->triggerCount > 0) {
            CEntity* trigger = current->triggers[0];
            if (trigger->entityType == ENT_TELEPORT) duration = 0;
            if (trigger->entityType == ENT_JUMP_PAD) {
                duration = distance / trigger->speed;
                if (duration < 0.1) duration = 0.1f;
            }
        }

        time += duration;
        remaining -= duration;
        if (last - remaining > 0.6) {
            last = remaining;
            data->points[count][0] = current->origin[0];
            data->points[count][1] = current->origin[1];
            data->points[count][2] = current->origin[2] - 31;
            data->times[count] = time;
            ++count;
        }
        if (count >= limit) break;
    }
    data->pointCount = count;
}

#undef PREDICT_DOT

} // extern "C"
