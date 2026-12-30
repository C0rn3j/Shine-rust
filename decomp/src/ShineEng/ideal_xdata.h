#ifndef SHINE_ENGINE_IDEAL_XDATA_H
#define SHINE_ENGINE_IDEAL_XDATA_H

#include "ideal_object.h"

struct AssSoldier {
    CEntity* entity;
    int uniqueId;
    short number;
    bool flag;
    int role : 6;
    unsigned state : 1;
    int weapon : 6;
    unsigned targetNumber : 16;
    int targetId;
    CEntity* target;
};

struct CtfSoldier {
    CEntity* entity;
    int uniqueId;
    short number;
    signed char role, subRole;
    unsigned state : 1;
    unsigned flag : 1;
    int weapon : 6;
    unsigned targetNumber : 16;
    int targetId;
    CEntity* target;
};

struct DomSoldier {
    CEntity* entity;
    int uniqueId;
    short number, secondaryNumber;
    int secondaryId;
    CEntity* secondary;
    float value;
    CEntity* fallbackA;
    int fallbackAId;
    short fallbackANumber, fallbackBNumber;
    int fallbackBId;
    CEntity* fallbackB;
    unsigned role : 4;
    unsigned state : 2;
    unsigned flag : 1;
    int order : 4;
    unsigned useA : 1;
    unsigned targetNumber : 16;
    int targetId;
    CEntity* target;
};

#define XDATA_CLASS(T) \
    T(); \
    virtual ~T(); \
    virtual ShineClassHierarchyNode* GetNode(); \
    virtual void PrintHierarchy(_iobuf*); \
    virtual int GetClassSize(); \
    virtual void Save(char*); \
    virtual int Dispatch(int)

#define TEAM_COMMANDS \
    void UpdateEvent(); \
    void ReadSlot(); \
    void FindByRole(); \
    void Validate(int); \
    void WriteSlot()

struct CIdealXData_ASS_TeamInfo : CIdealExtendedData {
    XDATA_CLASS(CIdealXData_ASS_TeamInfo);
    TEAM_COMMANDS;
    void FindByWeapon();
    virtual void Load(char*);
    virtual void Slot08(int);
    int commander;
    AssSoldier soldiers[24];
};

struct CIdealXData_CTF_TeamInfo : CIdealExtendedData {
    XDATA_CLASS(CIdealXData_CTF_TeamInfo);
    TEAM_COMMANDS;
    void FindByWeapon();
    virtual void Slot08(int);
    int commander;
    CtfSoldier soldiers[24];
};

struct CIdealXData_DOM_TeamInfo : CIdealExtendedData {
    XDATA_CLASS(CIdealXData_DOM_TeamInfo);
    TEAM_COMMANDS;
    void SetTarget();
    void SetSecondary();
    void SetFallback();
    void FindByOrder();
    int commander;
    DomSoldier soldiers[24];
};

struct BotSayEntry : ShineIntrusiveLink {
    char *key, *value, *comment;
    float time;
    unsigned char hash, length, field1a, flags;
};

struct CIdealXData_BotSay : CIdealExtendedData {
    XDATA_CLASS(CIdealXData_BotSay);
    virtual void Load(char*);
    void LoadTable();
    void SelectMessage();
    BotSayEntry* AddEntry(char*, char*, char*);
    char *last, *previous;
    int entryCount;
    BotSayEntry* entries[4096];
    ShineIntrusiveLink buckets[256];
};

struct CIdealXData_EnemyPredict : CIdealExtendedData {
    XDATA_CLASS(CIdealXData_EnemyPredict);
    virtual void Load(char*);
    virtual void Slot08(int);
    void EvaluatePoint();
    float times[32], points[32][3];
    int pointCount;
    float startTime, startPoint[3];
};

#undef TEAM_COMMANDS
#undef XDATA_CLASS

typedef char CheckAssTeam[sizeof(CIdealXData_ASS_TeamInfo) == 0x2b4 ? 1 : -1];
typedef char CheckCtfTeam[sizeof(CIdealXData_CTF_TeamInfo) == 0x2b4 ? 1 : -1];
typedef char CheckDomTeam[sizeof(CIdealXData_DOM_TeamInfo) == 0x5b4 ? 1 : -1];
typedef char CheckBotSayEntry[sizeof(BotSayEntry) == 28 ? 1 : -1];
typedef char CheckBotSay[sizeof(CIdealXData_BotSay) == 0x487c ? 1 : -1];
typedef char CheckEnemyPredict[sizeof(CIdealXData_EnemyPredict) == 0x284 ? 1 : -1];

#endif
