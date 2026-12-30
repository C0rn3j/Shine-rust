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
    writeIndex = readIndex = 0;
    lastKey = 0;
    memset(events, 0, sizeof(events));
    memset(keyDown, 0, sizeof(keyDown));
    field1414 = field1418 = 0;
}

EngineObjectTable::~EngineObjectTable() {}

UiOwnedList::UiOwnedList() {}
RuleCvarList::RuleCvarList() {}
