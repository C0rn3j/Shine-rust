// Leave the two array cleanups out of line in the nested profile destructor.
#pragma inline_depth(3)
#include "rules_profile.h"
#include "guard.h"
#include "path_host.h"

extern "C" {
extern char g_szScripts_resource_path[];
void* __cdecl AllocateAviObject(unsigned);
void __cdecl EngineFreeIfNonNull(void*);
char* __cdecl strcpy(char*, const char*);
struct _iobuf;
long __cdecl FileGetLengthPreservePosition(_iobuf*);
__declspec(dllimport) _iobuf* __cdecl fopen(const char*, const char*) throw();
__declspec(dllimport) int __cdecl fclose(_iobuf*) throw();
__declspec(dllimport) unsigned __cdecl fread(void*, unsigned, unsigned, _iobuf*);
}
extern CServerRules* g_pRulesBeingParsed;

inline void FreeRuleString(char* text) { EngineFreeIfNonNull(text); }
inline char* AllocateRuleString(unsigned size) { return (char*)AllocateAviObject(size); }

inline void RulePointers::Clear() {
    if (data) {
        g_pMemoryAllocator->Free(data);
        data = 0;
    }
    count = capacity = 0;
}
// The profile clears its pairs explicitly, then the member destructor clears
// them again. Keep the two loops distinct for VC6's unwind and inlining choices.
struct LoadVariables : RulePointers {
    ~LoadVariables();
    void ClearPairs();
};

inline void LoadVariables::ClearPairs() {
    for (int i = 0; i < count; ++i) {
        char* value = ((RuleCvarPair*)data)[i].value;
        EngineFreeIfNonNull(value);
        char* key = ((RuleCvarPair*)data)[i].name;
        EngineFreeIfNonNull(key);
    }
    if (data) {
        void* buffer = data;
        if (buffer)
            g_pMemoryAllocator->Free(buffer);
        data = 0;
    }
    count = capacity = 0;
}

inline LoadVariables::~LoadVariables() {
    for (int i = 0; i < count; ++i) {
        char* value = ((RuleCvarPair*)data)[i].value;
        EngineFreeIfNonNull(value);
        char* key = ((RuleCvarPair*)data)[i].name;
        EngineFreeIfNonNull(key);
    }
    Clear();
}

struct LoadProfile {
    char name[64];
    int index;
    LoadVariables vars;
    int tactical;
    ~LoadProfile() { vars.ClearPairs(); }
};

typedef char CheckLoadProfile[sizeof(LoadProfile) == sizeof(CRuleProfile) ? 1 : -1];

void CServerRules::ServerRulesLoadScript() {
    SHINE_GUARD("CServerRules::mfInit") {
        char path[128];
        char* fileName;
        switch (gameType) {
        case RulesCTF:
        case RulesDomination:
        case RulesAssault: fileName = "CTFRules.scr"; break;
        case RulesTeam: fileName = "TeamRules.scr"; break;
        case RulesDeathmatch: fileName = "DMRules.scr"; break;
        case RulesSingle: fileName = "SingleRules.scr"; break;
        default: g_pEngineHost->ErrorFormatted("Unknown server rules %d\n", gameType);
        }
        g_pRulesBeingParsed = this;
        g_pRealShineApp->BuildPath(fileName, g_szScripts_resource_path, path);
        _iobuf* file = fopen(path, "rb");
        if (!file) {
            g_pEngineHost->PrintFormatted(3, "Can't open server rule script file '%s'\n", fileName);
            return;
        }
        unsigned length = FileGetLengthPreservePosition(file);
        char* script = AllocateRuleString(length + 1);
        if (!script) {
            g_pEngineHost->PrintFormatted(3, "Can't allocate buffer for rule script file '%s'\n", fileName);
            return;
        }
        // VC6 keeps the stream on the stack across the allocation.
        if (fread(script, 1, length, *(_iobuf* volatile*)&file) != length) {
            g_pEngineHost->PrintFormatted(3, "Can't load rule script file '%s'\n", fileName);
            FreeRuleString(script);
            fclose(file);
            return;
        }
        script[length] = 0;
        fclose(file);
        strcpy(scriptName, fileName);
        g_pEngineHost->PrintFormatted(4, "    Compile server rule script '%s'\n", scriptName);
        int success = ServerRulesParseScript(script);
        FreeRuleString(script);
        if (!success) {
            for (int i = 0; i < profiles.count; ++i) {
                // VC6 folds this repeated lookup and shares the null register
                // with both array resets. The profile is saved for unwinding.
                LoadProfile* profile = ((LoadProfile**)profiles.data)[i];
                if (profile)
                    profile = ((LoadProfile**)profiles.data)[i];
                delete profile;
            }
            profiles.Clear();
        }
    } SHINE_UNGUARD
}

// Unmatched draft: CServer::GameRulesUpdateMatchStateAndLimits (100516a0).
#include "startup.h"
#include "console_variables.h"
#include "network_schedule.h"
#include "entity_client.h"

extern CNet g_networkMessages;
extern "C" {
extern NetworkCvar g_cvar_FragLimit, g_cvar_TimeLimit;
extern NetworkCvar g_cvar_sv_ScoreBlue, g_cvar_sv_ScoreRed, g_cvar_sv_DomPoints;
extern int g_nServer_max_clients;
extern CClient* g_pServer_clients;
extern char g_szEmptyString[];
extern float g_flServer_game_time, g_flMatch_start_time;
void __cdecl ServerBroadcastFormattedPrint(CServer*, int, int, const char*, ...);
extern NetworkCvar g_cvar_CaptureLimit, g_cvar_PointsOfVictory;
extern float g_flServer_sim_time;
extern float g_flComment_one_left_blue_timer, g_flComment_one_left_red_timer;
extern float g_flComment_blue_leads_timer, g_flComment_red_leads_timer, g_flComment_tie_nowin_timer;
extern unsigned g_nLocalizationTokenCursor;
extern char g_szLocalizationTokenRing[16][64];
char* __cdecl FormatSharedBuffer(char*, ...);
void __cdecl ServerCreateGlobalSoundEvent(int, char*, float);
__declspec(dllimport) int __cdecl rand();
char* __cdecl strcat(char*, const char*);
}
extern ShineIntrusiveLink g_botList;
extern "C" void InitializePlayerModelAndRespawnState(CEntity*);
extern "C" char* g_matchStartSounds[3];

struct RuleLocalizedText {
    int fields00[3];
    char* text;
};

inline char* RuleLocalized(NameHandle name) {
    RuleLocalizedText* entry;
    if (name.index < Localization::overrides.count &&
        (entry = ((RuleLocalizedText**)Localization::overrides.data)[name.index]) != 0)
        return entry->text;
    return (char*)name.Text();
}

inline char* RuleToken(char* key) {
    unsigned index = g_nLocalizationTokenCursor & 15;
    g_szLocalizationTokenRing[index][0] = '$';
    strcpy(g_szLocalizationTokenRing[index] + 1, key);
    strcat(g_szLocalizationTokenRing[index], "$");
    ++g_nLocalizationTokenCursor;
    return g_szLocalizationTokenRing[index];
}

inline CSBotObject* NextRuleBot(ShineIntrusiveLink*& link) {
    CSBotObject* bot = (CSBotObject*)((char*)link - 0x4f4);
    link = link->next;
    return bot;
}

#define RULE_ONE_LEFT(remaining, bit, timer, sound, label)                      \
    if ((remaining) <= 1 && !(announcementFlags & bit)) {                       \
        if (timer == 0) timer = matchTime + 2;                                  \
        else if (g_flServer_sim_time > timer) {                                 \
            announcementFlags |= bit;                                           \
            ServerCreateGlobalSoundEvent(-1, sound, 0);                         \
            ServerBroadcastFormattedPrint((CServer*)&g_serverServices, 1, 20,   \
                "\n\n\n\n\n\n%s", RuleToken(label));                            \
        }                                                                       \
    } else timer = 0

#define RULE_LEAD(condition, timer, clearBits, setBits, sound)                  \
    if (condition) {                                                            \
        if (timer == 0) timer = matchTime + 2;                                  \
        else if (g_flServer_sim_time > timer) {                                 \
            announcementFlags &= ~clearBits;                                    \
            announcementFlags |= setBits;                                       \
            ServerCreateGlobalSoundEvent(-1, sound, 0);                         \
        }                                                                       \
    } else timer = 0

#define RULE_DELAYED_LEAD()                                                     \
    RULE_LEAD(blue > red && !(announcementFlags & 256), g_flComment_blue_leads_timer, 512, 256, "coment/blueleads.wav"); \
    RULE_LEAD(blue < red && !(announcementFlags & 512), g_flComment_red_leads_timer, 256, 512, "coment/redleads.wav"); \
    RULE_LEAD(blue == red && (announcementFlags & 768), g_flComment_tie_nowin_timer, 768, 0, "coment/nowin.wav")

void CServer::GameRulesUpdateMatchStateAndLimits() {
    RuleWorldState& state = ((RuleServer*)this)->state;
    int blueFrags = 0, redFrags = 0;
    int i, frags = 0;
    CClient* client;
    // A briefing freezes active clients until one signals readiness.
    if (state.taskState == 1) {
        int i;
        if (!state.active)
            return;
        char* description = state.active->task->description;
        if (!description) {
            state.taskState = 0;
            return;
        }
        client = g_pServer_clients;
        for (i = 0; i < g_nServer_max_clients; ++i, ++client) {
            if (!client->state || !client->active)
                continue;
            CPlayerState* ps = client->playerState;
            ps->movementType = 2;
            ShineSizeBuffer* msg = &client->connection->channel.queuedReliable;
            g_networkMessages.NetworkMessageWriteByte(msg, 22);
            g_networkMessages.NetworkMessageWriteString(msg, description);
            g_networkMessages.NetworkMessageWrite16Bits(msg, 14);
            state.taskState = 2;
        }
    } else if (state.taskState == 2) {
        int i;
        client = g_pServer_clients;
        for (i = 0; i < g_nServer_max_clients; ++i, ++client)
            if (client->state && client->active && client->playerState->intermissionReady)
                break;
        if (i != g_nServer_max_clients) {
            client = g_pServer_clients;
            for (i = 0; i < g_nServer_max_clients; ++i, ++client) {
                if (!client->state || !client->active)
                    continue;
                client->playerState->intermissionReady = 0;
                client->playerState->movementType = 0;
                ShineSizeBuffer* msg = &client->connection->channel.queuedReliable;
                g_networkMessages.NetworkMessageWriteByte(msg, 22);
                g_networkMessages.NetworkMessageWriteString(msg, g_szEmptyString);
                g_networkMessages.NetworkMessageWrite16Bits(msg, 0);
                ((CEntity**)state.objects.data)[client->playerState->clientEntityIndex]->modelIndex = 0;
                InitializePlayerModelAndRespawnState(((CEntity**)state.objects.data)[client->playerState->clientEntityIndex]);
            }
            state.taskState = 0;
            int cue = rand() % 3;
            ServerCreateGlobalSoundEvent(-1, g_matchStartSounds[cue], 0);
        }
    }
    if (intermissionTime) {
        ((RuleServer*)this)->GameRulesUpdateIntermissionReadiness();
        return;
    }
    if (intermissionQueuedTime) {
        if (matchTime - intermissionQueuedTime >= 1) {
            intermissionQueuedTime = 0;
            ((RuleServer*)this)->GameRulesStartIntermission();
        }
        return;
    }
    if (!state.active)
        return;
    int mode = state.active->gameType;
    CRuleTask* task = state.active->task;
    timeLimitHit = 0;
    scoreLimitHit = 0;
    if (task) {
        if (task->type == RulesDeathmatch) mode = RulesDeathmatch;
        else if (task->type == RulesTeam) mode = RulesTeam;
        else if (task->type == RulesCTF) mode = RulesCTF;
        else if (task->type == RulesDomination) mode = RulesDomination;
        else if (task->type == RulesAssault) mode = RulesAssault;
        else return;
    }
    for (i = 0; i < state.maxClients; ++i)
        if (state.clients[i].state && state.clients[i].active)
            break;
    int teamNum = (i == state.maxClients || !state.clients[i].playerState) ? 0 : state.clients[i].playerState->persistent[1];
    ShineIntrusiveLink* link;
    CSBotObject* bot;
    int& blue = g_cvar_sv_ScoreBlue.integerValue;
    int& red = g_cvar_sv_ScoreRed.integerValue;
    int& limit = g_cvar_FragLimit.integerValue;
    if (mode == RulesDeathmatch) {
        // The score display uses DomPoints even in deathmatch.
        int high = -99999;
        for (i = 0; i < state.maxClients; ++i) {
            if (state.clients[i].state && state.clients[i].active) {
                frags = state.clients[i].playerState->frags;
                if (frags > high) high = frags;
            }
        }
        for (link = g_botList.next; link != &g_botList; ) {
            bot = NextRuleBot(link);
            frags = bot->playerState->frags;
            if (frags > high) high = frags;
        }
        if (g_cvar_sv_DomPoints.integerValue != high)
            g_cvar_sv_DomPoints.ConsoleVariableSetFloatValue((float)high);
        if (limit) {
            for (i = 0; i < state.maxClients; ++i) {
                if (!state.clients[i].state || !state.clients[i].active)
                    continue;
                CPlayerState* ps = state.clients[i].playerState;
                frags = ps->frags;
                if (frags >= limit) {
                    scoreLimitHit = 1;
                    ((RuleServer*)this)->GameRulesBeginMatchEndAnnouncement(1, FormatSharedBuffer("%s\n",
                        RuleLocalized(NameHandle("FragHit", 0))), clients[i].playerState->netName);
                }
                RULE_ONE_LEFT(limit - frags, 32, g_flComment_one_left_blue_timer, "coment/1frag.wav", "1frag");
            }
            for (link = g_botList.next; link != &g_botList; ) {
                bot = NextRuleBot(link);
                frags = bot->playerState->frags;
                if (frags >= limit) {
                    scoreLimitHit = 1;
                    ((RuleServer*)this)->GameRulesBeginMatchEndAnnouncement(0, FormatSharedBuffer("%s\n",
                        RuleLocalized(NameHandle("FragHit", 0))), bot->playerState->netName);
                }
                if (limit - frags <= 1 && !(announcementFlags & 64)) {
                    announcementFlags |= 64;
                    ServerCreateGlobalSoundEvent(-1, "coment/1frag.wav", 0);
                    ServerBroadcastFormattedPrint((CServer*)&g_serverServices, 1, 20, "\n\n\n\n\n\n%s", RuleToken("1frag"));
                }
            }
        }
    } else if (mode == RulesTeam) {
        for (i = 0; i < state.maxClients; ++i) {
            if (!state.clients[i].state || !state.clients[i].active)
                continue;
            CPlayerState* ps = state.clients[i].playerState;
            if (ps->persistent[1] == 1) blueFrags += ps->frags;
            else if (ps->persistent[1] == 2) redFrags += ps->frags;
        }
        for (link = g_botList.next; link != &g_botList; ) {
            bot = NextRuleBot(link);
            frags = bot->playerState->frags;
            if (bot->playerState->persistent[1] == 1) blueFrags += frags;
            else if (bot->playerState->persistent[1] == 2) redFrags += frags;
        }
        if (blue != blueFrags) g_cvar_sv_ScoreBlue.ConsoleVariableSetFloatValue((float)blueFrags);
        if (red != redFrags) g_cvar_sv_ScoreRed.ConsoleVariableSetFloatValue((float)redFrags);
        if (blue > red && !(announcementFlags & 256)) {
            announcementFlags &= ~512;
            announcementFlags |= 256;
            ServerCreateGlobalSoundEvent(-1, "coment/blueleads.wav", 0);
        } else if (blue < red && !(announcementFlags & 512)) {
            announcementFlags &= ~256;
            announcementFlags |= 512;
            ServerCreateGlobalSoundEvent(-1, "coment/redleads.wav", 0);
        } else if (blue == red && (announcementFlags & 768)) {
            announcementFlags &= ~768;
            ServerCreateGlobalSoundEvent(-1, "coment/nowin.wav", 0);
        }
        if (limit) {
            if (blue >= limit) {
                scoreLimitHit = 1;
                ((RuleServer*)this)->GameRulesBeginMatchEndAnnouncement((unsigned char)(teamNum == 1), FormatSharedBuffer("%s\n", RuleToken("BlueHit")));
                return;
            }
            if (red >= limit) {
                scoreLimitHit = 1;
                ((RuleServer*)this)->GameRulesBeginMatchEndAnnouncement((unsigned char)(teamNum == 2), FormatSharedBuffer("%s\n", RuleToken("RedHit")));
                return;
            }
            RULE_ONE_LEFT(limit - blue, 2, g_flComment_one_left_blue_timer, "coment/1frag.wav", "1frag");
            RULE_ONE_LEFT(limit - red, 4, g_flComment_one_left_red_timer, "coment/1frag.wav", "1frag");
        }
    } else if (mode == RulesCTF) {
        RULE_DELAYED_LEAD();
        int& captures = g_cvar_CaptureLimit.integerValue;
        if (captures) {
            if (blue >= captures) {
                scoreLimitHit = 1;
                ((RuleServer*)this)->GameRulesBeginMatchEndAnnouncement((unsigned char)(teamNum == 1), FormatSharedBuffer("%s\n", RuleToken("BlueCaptureHit")));
                return;
            }
            if (red >= captures) {
                scoreLimitHit = 1;
                ((RuleServer*)this)->GameRulesBeginMatchEndAnnouncement((unsigned char)(teamNum == 2), FormatSharedBuffer("%s\n", RuleToken("RedCaptureHit")));
                return;
            }
            RULE_ONE_LEFT(captures - blue, 8, g_flComment_one_left_blue_timer, "coment/1flag.wav", "1flag");
            RULE_ONE_LEFT(captures - red, 16, g_flComment_one_left_red_timer, "coment/1flag.wav", "1flag");
        }
    } else if (mode == RulesDomination || mode == RulesAssault) {
        RULE_DELAYED_LEAD();
        int& points = g_cvar_PointsOfVictory.integerValue;
        if (points) {
            if (blue >= points) {
                scoreLimitHit = 1;
                ((RuleServer*)this)->GameRulesBeginMatchEndAnnouncement((unsigned char)(teamNum == 1), FormatSharedBuffer("%s\n", RuleToken("BlueCaptureHit")));
                return;
            }
            if (red >= points) {
                scoreLimitHit = 1;
                ((RuleServer*)this)->GameRulesBeginMatchEndAnnouncement((unsigned char)(teamNum == 2), FormatSharedBuffer("%s\n", RuleToken("RedCaptureHit")));
                return;
            }
        }
    }
    if (!g_cvar_TimeLimit.numericValue || g_flServer_game_time - g_flMatch_start_time < g_cvar_TimeLimit.numericValue * 60)
        return;
    timeLimitHit = 1;
    switch (mode) {
    case RulesDeathmatch: {
        // If no client is active here, retain the previous frag count.
        for (i = 0; i < state.maxClients; ++i) {
            if (state.clients[i].state && state.clients[i].active) {
                frags = state.clients[i].playerState->frags;
                break;
            }
        }
        for (link = g_botList.next; link != &g_botList; ) {
            bot = NextRuleBot(link);
            if (frags < bot->playerState->frags) {
                ((RuleServer*)this)->GameRulesBeginMatchEndAnnouncement(0, FormatSharedBuffer("%s\n", RuleToken("TimeLimitHit")));
                return;
            }
        }
        ((RuleServer*)this)->GameRulesBeginMatchEndAnnouncement(1, FormatSharedBuffer("%s\n", RuleToken("TimeLimitHit")));
        break;
    }
    case RulesCTF:
    case RulesTeam:
    case RulesDomination:
    case RulesAssault: {
        if (blue > red)
            ((RuleServer*)this)->GameRulesBeginMatchEndAnnouncement((unsigned char)(teamNum == 1), FormatSharedBuffer("%s\n", RuleToken("TimeLimitHit")));
        else if (red > blue)
            ((RuleServer*)this)->GameRulesBeginMatchEndAnnouncement((unsigned char)(teamNum == 2), FormatSharedBuffer("%s\n", RuleToken("TimeLimitHit")));
        else
            ((RuleServer*)this)->GameRulesBeginMatchEndAnnouncement(0, FormatSharedBuffer("%s\n", RuleToken("TimeLimitHit")));
    }
    }
}
#undef RULE_DELAYED_LEAD
#undef RULE_LEAD
#undef RULE_ONE_LEFT
