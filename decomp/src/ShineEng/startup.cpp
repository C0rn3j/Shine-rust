#include "startup.h"

extern "C" char g_szEmptyString[];
extern "C" void* __cdecl memset(void*, int, unsigned);
#pragma intrinsic(memset)

CCommandBuffer::CCommandBuffer() {
    rawTail = 0;
    fallback = g_szEmptyString;
}

ShineCpuInfo::ShineCpuInfo() {
    vendor = 0;
    family = 0;
    features = 0;
    name = 0;
}

CConsole::CConsole() {
    initialized = 0;
    drawBackground = 1;
}

int CConsole::IsActive() {
    return active == 1;
}

CConsole::~CConsole() {}

EngineObjectTable::EngineObjectTable() {
    field04 = field08 = 0;
    field1410 = 0;
    memset(entries, 0, sizeof(entries));
    memset(slots, 0, sizeof(slots));
    field1414 = field1418 = 0;
}

EngineObjectTable::~EngineObjectTable() {}
inline EngineObjectBase::~EngineObjectBase() {}

UiOwnedList::UiOwnedList() {}
RuleCvarList::RuleCvarList() {}
