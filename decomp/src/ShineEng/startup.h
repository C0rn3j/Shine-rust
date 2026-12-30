#ifndef SHINE_ENGINE_STARTUP_H
#define SHINE_ENGINE_STARTUP_H

#include "eng_types.h"
#include "registry.h"
#include "static_arrays.h"

// Storage for the global objects whose out-of-line methods are still
// being recovered. Only fields used by the reconstructed code are named.
struct CClientGame {
    CClientGame();
    ~CClientGame();
    unsigned char state[0x42a80];
};

struct CEntity {
    CEntity();
    virtual ~CEntity();
    unsigned char state[0x464];
};

struct RenderEffectParams {
    RenderEffectParams();
    ~RenderEffectParams();
    unsigned char state[0x68];
};

struct ClientRuntime {
    ClientRuntime();
    ~ClientRuntime();
    unsigned char state[0x93478];
    RenderEffectParams first, second, third;
    unsigned char snapshots[0xa41f8 - 0x935b0];
    RenderEffectParams fourth, fifth;
};

struct UiContainer {
    UiContainer();
    ~UiContainer();
    unsigned char state[0x224];
};

struct UiComposite {
    UiComposite();
    virtual ~UiComposite();
    int fields04[3];
    UiContainer first, second;
    int field458, field45c;
};

struct UiOwnedList {
    UiOwnedList();
    virtual ~UiOwnedList();
    struct List* list;
};

struct CWorldEventHeap {
    CWorldEventHeap();
    ~CWorldEventHeap();
    unsigned char state[0x38];
};

struct WorldState {
    WorldState();
    ~WorldState();
    int fields00[5];
    ShineArray objects;
    ShineIntrusiveLink buckets[256];
    ShineArray array820;
    int field82c;
    ShineArray array830;
    int fields83c[7];
    ShineArray array858;
    unsigned char worldData[0x8487c - 0x864];
    CWorldEventHeap events;
};

struct CServer {
    CServer();
    virtual ~CServer();
    unsigned char state[0x95148];
};

struct RuleCvarList : ShineArray {
    RuleCvarList();
    ~RuleCvarList();
};

struct EngineObjectBase {
    virtual ~EngineObjectBase();
};

struct EngineObjectTable : EngineObjectBase {
    EngineObjectTable();
    virtual ~EngineObjectTable();
    int field04, field08;
    unsigned char fields0c[0x400];
    void* slots[1024];
    int field140c, field1410, field1414, field1418;
    void* entries[1024];
};

struct CCommandBuffer {
    CCommandBuffer();
    int source, count;
    char* argv[80];
    char* fallback;
    char* rawTail;
    ShineSizeBuffer text;
};

struct CConsole {
    CConsole();
    virtual void ActivateInput();
    virtual void ClearAndInitialize();
    virtual void Initialize();
    virtual void AppendFormatted(const char*, ...);
    virtual void Execute(char*);
    virtual void Draw();
    virtual int IsActive();
    virtual void ResetViewport();
    virtual ~CConsole();

    int fields04[10];
    int active, font, initialized, drawBackground;
    unsigned char fields3c[0x74];
};

struct ShineCpuInfo {
    ShineCpuInfo();
    int vendor, family;
    unsigned int features;
    const char* name;
};

#endif
