#ifndef SHINE_ENGINE_CONSOLE_VARIABLES_H
#define SHINE_ENGINE_CONSOLE_VARIABLES_H

// Links point into the owning variable; each list has its own circular sentinel.
struct CvarLink {
    CvarLink *prev, *next;

    void Reset() {
        prev = next = this;
    }

    void Detach() {
        next->prev = prev;
        prev->next = next;
    }

    void InsertAfter(CvarLink* head) {
        next = head->next;
        prev = head;
        head->next = this;
        next->prev = this;
    }
};

struct NetworkCvar {
    char *name, *defaultValue;
    int flags;
    float numericValue;
    int integerValue;
    char* stringValue;
    CvarLink registry, modified;

    int GetInteger() const { return integerValue; }
    void ConsoleVariableRegister();
    void ConsoleVariableSetFloatValue(float);
    void ConsoleVariableSetStringValue(char*);
    void ConsoleVariableMarkModified();
    void ConsoleVariableUnlinkFromLists();
    bool ConsoleVariableHasListLinks();
};

typedef char CheckNetworkCvar[sizeof(NetworkCvar) == 40 ? 1 : -1];

extern "C" NetworkCvar* __cdecl ConsoleVariableFindByName(char*);

#endif
