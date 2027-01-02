#ifndef SHINE_ENGINE_BOT_COMBAT_SELECTION_H
#define SHINE_ENGINE_BOT_COMBAT_SELECTION_H

#include "ideal_classes.h"
#include "entity_client.h"
#include "console_variables.h"

extern "C" {
extern float g_flServer_game_time;
extern NetworkCvar g_cvar_w_max_lead_dist, g_cvar_w_pistol_hspread, g_cvar_w_pistol_vspread;
}

// Return visibility. Prediction can replace the last sighting without making the enemy visible.
static __forceinline bool GetCombatPosition(CIdealObjective* goal, CEntity* enemy, float* position) {
    CIdealCircumstance* state = (CIdealCircumstance*)goal->GetCircumstance("C_EnemyState", enemy);
    CIdealCircumstance* prediction = (CIdealCircumstance*)goal->GetCircumstance("C_EnemyPredict", enemy);
    // The DLL leaves position unset when neither state nor prediction supplies a point.
    bool visible = false;
    if (state && state->key) {
        if (state->lastValue != 0) {
            visible = true;
            position[0] = enemy->origin[0];
            position[1] = enemy->origin[1];
            position[2] = enemy->origin[2];
        } else {
            position[0] = state->points[0][0];
            position[1] = state->points[0][1];
            position[2] = state->points[0][2];
            visible = false;
        }
    }
    if (!visible && prediction && prediction->extended) {
        CIdealExtendedData* ext = prediction->extended;
        ext->values[0] = g_flServer_game_time;
        ext->Dispatch(0);
        position[0] = ext->vectors[0][0];
        position[1] = ext->vectors[0][1];
        position[2] = ext->vectors[0][2];
    }
    return visible;
}

static inline void SetPistolBaseline(float distance, float& score) {
    if (g_cvar_w_max_lead_dist.numericValue < distance) {
        score = -10000.0f;
    } else {
        score =
            2048.0 / ((float)((g_cvar_w_pistol_vspread.numericValue * g_cvar_w_pistol_hspread.numericValue) *
                              (distance * 4.0f) * 0.0001220703125) +
                      1.0f);
        if (score > 1.0f) {
            score = 1.0f;
        }
        float limit = g_cvar_w_max_lead_dist.numericValue;
        float value = 1.0f - distance / limit;
        score = value * value * score * -2000.0f;
    }
    score -= 300.0f;
}

// The score outputs receive the mode biases used in the comparisons.
static inline void WriteCombatChoice(int* outWeapon, int* outScore, int weapon, int bias) {
    if (outWeapon) *outWeapon = weapon;
    if (outScore) *outScore = bias;
}

#endif
