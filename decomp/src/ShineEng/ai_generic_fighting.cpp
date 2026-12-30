#include "ideal_actor_callbacks.h"
#include "entity_client.h"
#include "factories/server_objects.h"
#include "item_defs.h"

struct OperationKind {
    unsigned flags : 9;
    signed subtype : 8;
    signed objectType : 8;
    unsigned intervals : 7;
};

extern "C" {
float EvaluateEnemyThreatPower(CIdealObject*, float*);

void AICallback_R_Fighting(CIdealRule* obj) {
    if (!obj) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)obj->field74;
    if (!op) return;
    CEntity* bot = obj->world->owner;
    if (!bot) return;
    CEntity* enemy = bot->enemy;
    CPlayerState* ps = bot->playerState;
    CIdealCircumstance* current = 0;
    if (enemy) current = (CIdealCircumstance*)obj->GetCircumstance("C_EnemyState", enemy);
    CIdealObjective* goal = (CIdealObjective*)obj->parent;
    float elapsed = 0;
    if (goal) elapsed = g_flServer_game_time - (goal->time - 35);
    OperationKind kind = *(OperationKind*)((char*)op->prototype + 0x38);
    switch (kind.objectType) {
    case 6:
        if (!op->target || op->target->entityType != 55) return;
        switch (op->target->spawnParam) {
        case 14: case 15: case 17: case 18: case 20: case 22: case 25:
            if (!ps->stats[7]) op->score += 250;
            else {
                unsigned flags = ps->stats[7];
                float ammo =
                    (float)((int)((flags >> 3) & 1) * ps->ammo[4] * 7 +
                            (int)((flags >> 4) & 1) * ps->ammo[5] * 8 +
                            (int)((flags >> 5) & 1) * ps->ammo[1] * 10 +
                            (int)((flags >> 6) & 1) * ps->ammo[2] + (int)((flags >> 1) & 1) * ps->ammo[3] +
                            (int)((flags >> 2) & 1) * ps->ammo[0]);
                if (ammo < 120) op->score += 120 - ammo;
            }
            break;
        case 5:
            if (ps->stats[2] == 1 && ps->ammo[3] < 80) op->score += 80 - ps->ammo[3];
            break;
        case 6:
            if (ps->stats[2] == 2 && ps->ammo[0] < 10) op->score += (10 - ps->ammo[0]) * 4;
            break;
        case 7:
            if (ps->stats[2] == 5 && ps->ammo[1] < 17) op->score += (17 - ps->ammo[1]) * 10;
            break;
        case 8:
            if (ps->stats[2] == 3 && ps->ammo[4] < 7) op->score += (7 - ps->ammo[4]) * 10;
            break;
        case 9:
            if (ps->stats[2] == 6 && ps->ammo[2] < 120) op->score += (120 - ps->ammo[2]) * 2;
            break;
        case 10:
            if (ps->stats[2] == 4 && ps->ammo[5] < 5) op->score += (5 - ps->ammo[5]) * 10;
            break;
        case 11:
            if (ps->stats[2] == 7 && ps->ammo[6] < 75) op->score += (75 - ps->ammo[6]) * 10;
            break;
        }
        break;
    case 2:
        op->score -= 400;
        break;
    case 1:
        if (kind.subtype == 1) {
            op->score -= 200;
            if (op->target == enemy) op->score += 300;
            else if (elapsed < 2) op->score -= (2 - elapsed) * 2600;
        }
        CEntity* target = op->target;
        if (!target || target == enemy) return;
        CIdealCircumstance* candidate = (CIdealCircumstance*)obj->GetCircumstance("C_EnemyState", target);
        if (!candidate || !current || !candidate->key || !current->key) return;
        int currentVisible = (int)current->lastValue;
        int candidateVisible = (int)candidate->lastValue;
        if (!candidateVisible) op->score -= 250;
        int skill = obj->world->GetIndexedClampedDigitFromAIString(1);
        if (target->entityType != 41 && enemy->entityType == 41) op->score += skill * 150 - 200;
        CEntity* candidateAim = (CEntity*)candidate->ReadDword(8);
        CEntity* currentAim = (CEntity*)current->ReadDword(8);
        float a[3], b[3];
        float x = candidate->points[0][0];
        // VC6 8-byte copy preserves [esp+0x30]/[esp+0x34] slot placement and ordering.
        *(double*)&a[1] = *(double*)&candidate->points[0][1];
        b[0] = current->points[0][0];
        b[1] = current->points[0][1];
        b[2] = current->points[0][2];
        a[0] = x - bot->origin[0];
        a[1] -= bot->origin[1];
        a[2] -= bot->origin[2];
        b[0] -= bot->origin[0];
        b[1] -= bot->origin[1];
        b[2] -= bot->origin[2];
        float oldSq = b[0]*b[0] + b[1]*b[1] + b[2]*b[2];
        float newSq = a[0]*a[0] + a[1]*a[1] + a[2]*a[2];
        if (oldSq > newSq * 1.5) op->score = op->score + oldSq * 0.2 / (newSq + 1000) + 100.0;
        else if (oldSq * 1.5 < newSq) op->score -= newSq * 0.2 / (oldSq + 1000) + 100.0;
        if (!currentVisible && candidateVisible == 1) {
            op->score += 250;
            if (newSq < 200000) op->score += (200000 - newSq) * 0.003;
        }
        float ratio = newSq / oldSq;
        if (ratio > 10) ratio = 10;
        else if (ratio < 0.1) ratio = 0.1f;
        if (candidateAim == bot) {
            op->score += ratio * 20;
            if (currentAim != bot) op->score += 50;
        }
        float oldPower = EvaluateEnemyThreatPower(current, b);
        float newPower = EvaluateEnemyThreatPower(candidate, a);
        if (newPower > oldPower * 1.2) {
            float factor = newPower * ratio / oldPower;
            if (factor > 6) factor = 6;
            op->score += factor * 30;
        } else if (newPower * 1.2 < oldPower) {
            float factor = oldPower * ratio / newPower;
            if (factor > 6) factor = 6;
            op->score -= factor * 30;
        }
    }
}
}
