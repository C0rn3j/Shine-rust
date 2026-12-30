#include "startup.h"

CClientGame::~CClientGame() {}
CClientGame::CClientGame() {}

ClientRuntime::~ClientRuntime() {}
ClientRuntime::ClientRuntime() {}

UiComposite::UiComposite() {
    field45c = 0;
}

UiComposite::~UiComposite() {
    field45c = 0;
}

WorldState::~WorldState() {}
WorldState::WorldState() {}

struct RuleCvarPair {
    char* name;
    char* value;
};

extern "C" void __cdecl EngineFreeIfNonNull(void*);

static inline void FreeString(char* text) {
    EngineFreeIfNonNull(text);
}

RuleCvarList::~RuleCvarList() {
    for (int i = 0; i < count; ++i) {
        FreeString(((RuleCvarPair*)data)[i].value);
        FreeString(((RuleCvarPair*)data)[i].name);
    }
    if (data) {
        g_pMemoryAllocator->Free(data);
        data = 0;
    }
    count = capacity = 0;
}
