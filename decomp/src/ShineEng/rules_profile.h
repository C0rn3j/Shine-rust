#ifndef SHINE_ENGINE_RULES_PROFILE_H
#define SHINE_ENGINE_RULES_PROFILE_H

#include "eng_types.h"
#include "static_arrays.h"
#include "server_services.h"
#include "world_events.h"
#include "server_trace.h"

enum RuleGameType {
    RulesNone, RulesSingle, RulesDeathmatch, RulesCTF, RulesTeam, RulesDomination, RulesAssault
};

struct RuleCvarPair {
    char* name;
    char* value;
};

struct RulePairs : ShineArray {
    ~RulePairs() { GameRulesFreeConsoleVariablePairs(); }
    void GameRulesFreeConsoleVariablePairs();
    RuleCvarPair& operator[](int i) { return ((RuleCvarPair*)data)[i]; }
};

struct RulePointers {
    void* data;
    int count, capacity;
    RulePointers() { data = 0; count = capacity = 0; }
    ~RulePointers() { Clear(); }
    int Count() const { return count; }
    void Extend(int n);
    void AppendPointer(void*);
    void Clear();
};

struct CRuleProfile {
    char name[64];
    int index;
    RulePairs vars;
    int tactical;

    void* operator new(unsigned);
    CRuleProfile(char*, int);
    ~CRuleProfile();
    int RuleProfileParse(char*);
};

struct CRuleTask {
    char name[64];
    int index, type;
    char *description, *historicDescription, *winText;
    RulePointers profiles, easy, medium, hard;
    char map[64], mapDescription[64];

    void* operator new(unsigned);
    CRuleTask(char*, int);
    ~CRuleTask();
    int RuleTaskParse(char*);
};

struct CServerRules {
    int gameType, flags;
    char scriptName[64];
    CRuleProfile* settings;
    CRuleTask* task;
    RulePointers profiles, tasks;
    RulePairs modeVars[2];

    void* operator new(unsigned);
    CServerRules(int);
    void GameRulesSetCustomArcadeOrTactical();
    CRuleProfile* ServerRulesFindProfile(char*);
    void GameRulesSelectProfile(char*);
    void GameRulesSelectTaskByName(char*);
    void GameRulesSelectTaskByIndex(int);
    void ServerRulesLoadScript();
    void ServerRulesParseModeStringPairs(int, char*);
    int ServerRulesParseScript(char*);
};

struct SMapsLoop {
    RulePairs vars;
    char map[64];
    RulePointers bots;
    char gameType[64], profile[64];
    void* operator new(unsigned);
    ~SMapsLoop();
};

// WorldState begins eight bytes into the server. Its last array owns the map list.
struct CClient;
struct RuleWorldState {
    int maxClients, field04;
    CClient* clients;
    char field0c[8];
    ShineArray freeIndices;
    ShineIntrusiveLink buckets[256];
    ShineArray array820;
    int freeCursor;
    ShineArray objects;
    CServerRules *deathmatch, *ctf, *team, *single, *domination, *assault, *active;
    RulePointers maps;
    int mapIndex, taskState, result;
    char* endMessage;
    char snapshotData[0x8487c - 0x874];
    CWorldEventHeap events;
};

// Keep the destructor implicit: VC6 emits the deleting destructor in slot 20.
struct RuleServer : CShineObject {
    RuleServer();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    int nextUniqueId;
    RuleWorldState state;
    char field848bc[8];
    CWorld world;
    char field8fe6c[0x8fe80 - 0x8fe6c];
    float time, queuedTime, intermissionTime;
    int readyToExit;
    float exitTime;
    int serverId, serverId1, lastCheck;
    double lastCheckTime;
    char tail[0x9514c - 0x8fea8];
    void InitializeServerRuleSets();
    void GameRulesSelectGameTypeAndTask();
    void GameRulesApplyProfileAndAnnounceMode();
    void GameRulesLoadMapsLoopScript(char*);
    char* GameRulesApplyCurrentMapsLoopEntry();
    void GameRulesClearMapsLoop();
    void GameRulesFinishIntermission();
    void GameRulesBeginMatchEndAnnouncement(int, char*, ...);
    void GameRulesUpdateIntermissionReadiness();
    void GameRulesStartIntermission();
};

typedef char CheckRuleProfile[sizeof(CRuleProfile) == 0x54 ? 1 : -1];
typedef char CheckRuleTask[sizeof(CRuleTask) == 0x104 ? 1 : -1];
typedef char CheckServerRules[sizeof(CServerRules) == 0x80 ? 1 : -1];
typedef char CheckMapsLoop[sizeof(SMapsLoop) == 0xd8 ? 1 : -1];
typedef char CheckRuleWorldState[sizeof(RuleWorldState) == 0x848b4 ? 1 : -1];
typedef char CheckRuleServer[sizeof(RuleServer) == 0x95150 ? 1 : -1];

#endif
