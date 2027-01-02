#include "ideal_actor_callbacks.h"
#include "ideal_event_types.h"
#include "class_metadata.h"
#include "entity_client.h"
#include "server_services.h"

extern "C" {
extern NetworkCvar g_cvar_TeamPlay;
extern char g_szEmptyString[];
__declspec(dllimport) int __cdecl rand();
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
unsigned __cdecl strlen(const char*);
#pragma intrinsic(strcpy, strcat, strlen)

void AICallback_Say_Init(CIdealObject* obj) {
    if (!obj) return;
    CIdealObject* say = obj->GetCircumstance("C_BotSay", 0);
    if (!say || !say->extended) return;
    CIdealExtendedData* chat = say->extended;
    chat->pointers[0] = obj->world->owner->playerState->netName;
    chat->pointers[1] = obj->world->aiFile;
    chat->Dispatch(1);
}

char* SelectValueWithRandomProbability(float threshold, char* code) {
    if ((rand() & 0x7fff) * (1.0f / 32767) > threshold) return code;
    return 0;
}

char* SelectBotChatMessageForEvent(CIdealObject* obj, IdealEventRecord* event, CIdealObject*) {
    CEntity* bot = obj->world->owner;
    if (!event) return 0;
    CEntity* target = event->target;
    CEntity* source = event->source;
    char* code = 0;
    if (!target || !source || event->type != AI_EVT_KILL) return 0;
    bool team = false;
    if (g_cvar_TeamPlay.integerValue || g_serverServices.GameRulesGetCurrentType() > 2)
        team = true;
    if (target == bot) {
        if (source == bot) {
            if (event->subtype == 1) code = SelectValueWithRandomProbability(0.5f, "KSUG");
            else code = SelectValueWithRandomProbability(0.8f, "KSU");
        } else if (team && source->teamNumber == bot->teamNumber)
            code = SelectValueWithRandomProbability(0.5f, "KFF");
        else code = SelectValueWithRandomProbability(0.5f, "KB");
    } else if (target->playerState) {
        if (source == bot) {
            if (team && target->teamNumber == bot->teamNumber)
                code = SelectValueWithRandomProbability(0.3f, "KSS");
            else code = SelectValueWithRandomProbability(0.2f, "KIC");
        } else if (team) {
            if (target->teamNumber == bot->teamNumber) {
                if (source->teamNumber == bot->teamNumber) {
                    if (target == source) code = SelectValueWithRandomProbability(0.75f, "KS");
                    else code = SelectValueWithRandomProbability(0.75f, "KB2");
                } else code = SelectValueWithRandomProbability(0.9f, "KC");
            } else if (source->teamNumber == bot->teamNumber)
                code = SelectValueWithRandomProbability(0.9f, "KE");
        } else if (target != source) code = SelectValueWithRandomProbability(0.9f, "KE2");
        else code = SelectValueWithRandomProbability(0.9f, "KA");
    } else if (target->entityType == 42 && source != bot) {
        if ((CEntity*)event->param == bot) code = SelectValueWithRandomProbability(0.9f, "KM");
        else code = SelectValueWithRandomProbability(0.98f, "KP");
    }
    return code;
}

char* ReturnZeroBotChatStubA(CIdealObject*, IdealEventRecord* event, CIdealObject*) {
    if (!event || !event->target || !event->source) return 0;
    return 0;
}

char* ReturnZeroBotChatStubB(CIdealObject*, IdealEventRecord* event, CIdealObject*) {
    if (!event) return 0;
    if (!event->target) return 0;
    return 0;
}

void FormatBotChatTemplateString(char* text, CIdealObject* obj, IdealEventRecord* event, char* out) {
    if (!out) return;
    if (!event && !obj) {
        strcpy(out, text);
        return;
    }
    char* actor = g_szEmptyString;
    char* owner = g_szEmptyString;
    char* bot = g_szEmptyString;
    char* level = g_szEmptyString;
    if (event) {
        if (event->target && event->target->playerState)
            actor = event->target->playerState->netName;
        if (event->source && event->source->playerState)
            owner = event->source->playerState->netName;
    }
    if (obj && obj->world && obj->world->owner && obj->world->owner->playerState)
        bot = obj->world->owner->playerState->netName;
    if (g_ppServer_entities[0] && g_ppServer_entities[0]->message)
        level = g_ppServer_entities[0]->message;
    out[0] = 0;
    int i = 0, j = 0;
    char c;
    do {
        c = text[i];
        if (c != '%') {
            out[j] = c;
            ++i;
            ++j;
        } else {
            char* value = 0;
            if (text[i+1] == 'A' && text[i+2] == 'C' && text[i+3] == 'T') value = actor;
            else if (text[i+1] == 'O' && text[i+2] == 'W' && text[i+3] == 'N') value = owner;
            else if (text[i+1] == 'B' && text[i+2] == 'O' && text[i+3] == 'T') value = bot;
            else if (text[i+1] == 'L' && text[i+2] == 'E' && text[i+3] == 'V') value = level;
            if (value) {
                out[j] = 0;
                strcat(out, value);
                j = strlen(out);
                i += 4;
            } else {
                out[j] = '%';
                ++i;
                ++j;
            }
        }
    } while (c);
}

void AICallback_Say_event_entry(CIdealObject* obj, void* data) {
    IdealEventRecord* event = (IdealEventRecord*)data;
    if (!event) return;
    float start = (int)obj->GetStorageDword(0) * 0.1;
    int count = obj->GetStorageDword(1);
    if (start + 5 > g_flServer_game_time && count > 2) return;
    if (start + 5 <= g_flServer_game_time) count = 0;
    CIdealObject* say = obj->GetCircumstance("C_BotSay", 0);
    char* code = 0;
    switch (event->type) {
    case 3: code = ReturnZeroBotChatStubB(obj, event, say); break;
    case 5: code = ReturnZeroBotChatStubA(obj, event, say); break;
    case 6: code = SelectBotChatMessageForEvent(obj, event, say); break;
    case 39:
        if (event->subtype == 5) code = SelectValueWithRandomProbability(0.9f, "FUCKME");
        break;
    }
    if (!code || !say || !say->extended) return;
    CIdealExtendedData* chat = say->extended;
    chat->pointers[0] = code;
    chat->Dispatch(2);
    char* text = (char*)chat->pointers[1];
    if (!text) return;
    char* sound = (char*)chat->pointers[2];
    if (!count) obj->SetStorageDword(0, (int)(g_flServer_game_time * 10));
    obj->SetStorageDword(1, count + 1);
    char message[1024];
    FormatBotChatTemplateString(text, obj, event, message);
    obj->world->ForwardToFunc100f8020(message, 0);
    if (sound)
        obj->world->owner->ServerCreatePositionalSoundEvent(2, sound, obj->world->owner->origin, 0);
}

void AICallback_C_BotSay_Init(CIdealObject* obj) {
    if (obj->type != IdealKind::Circumstance) return;
    obj->extended = (CIdealExtendedData*)CIdealExtendedDataMetadata::registry.Create(
        "BotSay", (int*)0, (int*)0);
    if (obj->extended) obj->extended->owner = obj;
}
}
