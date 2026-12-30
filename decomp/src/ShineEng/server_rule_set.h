#ifndef SHINE_ENGINE_SERVER_RULE_SET_H
#define SHINE_ENGINE_SERVER_RULE_SET_H

#include "startup.h"
#include "rules_profile.h"

// ServerSpawnMap passes the server in ECX at 1005601e. The callee
// operates on global state, so its body alone cannot identify the receiver.
struct MapServer : CServer {
    void ServerBroadcastReconnectCommand();
};

// These views retain the RuleCvarList member destructors used during unwinding.
struct ServerRuleProfile {
    char name[64];
    int index;
    RuleCvarList vars;
    int tactical;
    ~ServerRuleProfile();
};

struct ServerRuleSet {
    int gameType, flags;
    char scriptName[64];
    ServerRuleProfile* settings;
    CRuleTask* task;
    RulePointers profiles, tasks;
    RuleCvarList modeVars[2];
    ~ServerRuleSet();
};

typedef char CheckRuleSetSize[sizeof(ServerRuleSet) == sizeof(CServerRules) ? 1 : -1];
typedef char CheckProfileSize[sizeof(ServerRuleProfile) == sizeof(CRuleProfile) ? 1 : -1];

#endif
