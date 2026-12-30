#include "bot_path.h"
#include "ideal_actor_callbacks.h"
#include "entity_client.h"
#include "guard.h"

extern "C" {
extern NetworkCvar g_cvar_sv_GameType, g_cvar_Developer;
extern int g_eeMainLine;
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
double __cdecl fabs(double);
#pragma intrinsic(fabs)

void MarkBotCombatObjectivesInactive(CIdealObject*);
void MarkBotWomanObjectivesInactive(CIdealObject*);
int CheckBotPlayerWomanModelAndMarkObjectives(CIdealObject*);
void GrantPlayerFullWeaponsAndAmmo(CEntity*);

void AICallback_EE_Main_Think(CIdealObject* obj) {
    SHINE_GUARD("AIF_OBJ_EE_Main_Think") {
        if (!_stricmp(g_cvar_sv_GameType.stringValue, "sex") &&
            fabs(g_cvar_Developer.numericValue - 3.141592653589793) < 0.0001) {
            MarkBotCombatObjectivesInactive(obj);
            int model = CheckBotPlayerWomanModelAndMarkObjectives(obj);
            char* name = "EE_OB_MAN_Control";
            if (model == 1) name = "EE_OB_WOMAN_Control";
            obj->SetStorageDword(0, model);
            CIdealWorld* world = obj->world;
            GrantPlayerFullWeaponsAndAmmo(world->owner);
            if (!obj->LookupIdealObjectInBucket(name, 0, 3, true)) {
                CIdealObjective* goal = obj->world->AIFindOrCreateObjective(name, 1, 0, obj);
                if (goal) goal->ScheduleNextThink(g_flServer_game_time + 0.05);
            }
            float delay = obj->GetIndexedFloat(0);
            obj->nextThink = g_flServer_game_time + delay;
        } else {
            MarkBotWomanObjectivesInactive(obj);
            if (!obj->LookupIdealObjectInBucket("OB_Fighting_Control", 0, 3, true)) {
                CIdealObjective* goal = obj->world->AIFindOrCreateObjective("OB_Fighting_Control", 1, 0, 0);
                if (goal) goal->ScheduleNextThink(g_flServer_game_time + 0.05);
            }
            float delay = obj->GetIndexedFloat(0);
            obj->nextThink = g_flServer_game_time + delay;
        }
    } catch (char* message) {
        throw message;
    } catch (...) {
        g_pEngineHost->ReportContext("%s at line %i", functionName, g_eeMainLine);
        throw;
    }
}
}
