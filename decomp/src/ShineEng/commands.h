#ifndef SHINE_ENGINE_COMMANDS_H
#define SHINE_ENGINE_COMMANDS_H

#include "eng_types.h"

struct CommandEntry {
    CommandEntry* next;
    char* name;
    void (__cdecl* handler)();
};

struct CCommandBuffer {
    CCommandBuffer();
    int source, count;
    char* argv[80];
    char* fallback;
    char* rawTail;
    ShineSizeBuffer text;

    void CommandBufferAppendText(char*);
    void CommandBufferPrependText(char*);
    void CommandBufferExecutePending();
    void CommandSystemInitialize();
    int CommandArgumentsGetCount();
    char* CommandArgumentsGetByIndex(int);
    char* CommandArgumentsGetRawTail();
    void CommandArgumentsTokenize(char*);
    void CommandRegister(char*, void (__cdecl*)());
    int CommandNameExists(char*);
    void CommandExecuteText(char*, int);
};

extern CCommandBuffer g_commandBuffer;
char* __cdecl CommandFindNextPrefixMatch(char*);

#endif
