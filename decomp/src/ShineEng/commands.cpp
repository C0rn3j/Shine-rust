#include "commands.h"
#include "guard.h"
#include "static_arrays.h"

struct CommandEntry {
    CommandEntry* next;
    char* name;
    void (__cdecl* handler)();
};

struct CommandAlias {
    CommandAlias* next;
    char* name;
    char* value;
};

struct ClientRuntime;
extern ClientRuntime g_clientRuntime;
extern CNet g_networkMessages;

extern "C" {
extern char g_szEmptyString[];
extern int g_nArgc;
extern char** g_ppArgv;
extern char g_szParsed_text_token[1024];
extern int g_nDemo_playing;
extern ShineSizeBuffer g_sClientMsgBuffer;
void __cdecl SizeBufferInitialize(ShineSizeBuffer*, int);
void __cdecl SizeBufferResetExtended(ShineSizeBuffer*);
void __cdecl SizeBufferWrite(ShineSizeBuffer*, const void*, int);
void __cdecl SizeBufferAppendCString(ShineSizeBuffer*, const char*);
int __cdecl FileLoadAllocatedNullTerminated(char*, void**);
char* __cdecl ParseNextTextToken(char*);
char* __cdecl ConsoleVariableGetStringByName(char*);
int __cdecl ConsoleVariableHandleCommand();
void* __cdecl memcpy(void*, const void*, unsigned);
unsigned __cdecl strlen(const char*);
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
__declspec(dllimport) int __cdecl _strnicmp(const char*, const char*, unsigned);
}

CommandEntry* g_commandPrefixMatch;
int g_commandWait;
CommandAlias* g_commandAliases;
CommandEntry* g_commandList;
int g_commandLineNumber;

static inline void* Allocate(unsigned bytes) {
    if (!bytes)
        return 0;
    return g_pMemoryAllocator->Allocate(bytes, (unsigned)"malloc");
}

static inline void Free(void* data) {
    if (data)
        g_pMemoryAllocator->Free(data);
}

static inline void CopyBytes(void* dest, const void* src, int size) {
    if (!(((unsigned)dest | (unsigned)src | size) & 3)) {
        size >>= 2;
        for (int i = 0; i < size; ++i)
            ((int*)dest)[i] = ((const int*)src)[i];
    } else {
        for (int i = 0; i < size; ++i)
            ((char*)dest)[i] = ((const char*)src)[i];
    }
}

static inline int TextLength(const char* text) {
    int length = 0;
    while (text[length])
        ++length;
    return length;
}

static inline void CopyText(char* dest, const char* src) {
    while (*src)
        *dest++ = *src++;
    *dest = 0;
}

static inline void AppendText(char* dest, const char* src) {
    CopyText(dest + TextLength(dest), src);
}

// Registration is case-sensitive. Dispatch folds ASCII letters to upper case.
static inline int StringsEqual(const char* a, const char* b) {
    while (1) {
        if (*a != *b)
            return 0;
        if (!*a)
            return 1;
        ++a;
        ++b;
    }
}

static inline int CompareCommand(const char* a, const char* b, int limit) {
    int c1, c2;
    do {
        c1 = *a++;
        c2 = *b++;
        if (!limit--)
            return 0;
        if (c1 != c2) {
            if (c1 >= 'a' && c1 <= 'z')
                c1 -= 'a' - 'A';
            if (c2 >= 'a' && c2 <= 'z')
                c2 -= 'a' - 'A';
            if (c1 != c2)
                return -1;
        }
    } while (c1);
    return 0;
}

void HandleWaitCommand() {
    g_commandWait = 1;
}

void CCommandBuffer::CommandBufferAppendText(char* input) {
    if (!input)
        return;
    int length = TextLength(input);
    if (text.used + length >= text.capacity) {
        g_pEngineHost->PrintFormatted(5, "CCmd::mfAddText: overflow\n");
        return;
    }
    SizeBufferWrite(&text, input, TextLength(input));
}

void CCommandBuffer::CommandBufferPrependText(char* input) {
    int length = text.used;
    char* saved;
    if (length) {
        saved = (char*)Allocate(length);
        CopyBytes(saved, text.data, length);
        SizeBufferResetExtended(&text);
    } else {
        saved = 0;
    }
    CommandBufferAppendText(input);
    if (length) {
        SizeBufferWrite(&text, saved, length);
        Free(saved);
    }
}

void CCommandBuffer::CommandBufferExecutePending() {
    char line[1024];
    while (text.used) {
        char* pending = (char*)text.data;
        int quotes = 0;
        for (int i = 0; i < text.used; ++i) {
            if (pending[i] == '"')
                ++quotes;
            if (!(quotes & 1) && pending[i] == ';')
                break;
            if (pending[i] == '\n')
                break;
        }
        memcpy(line, pending, i);
        line[i] = 0;
        if (i == text.used) {
            text.used = 0;
        } else {
            ++i;
            text.used -= i;
            CopyBytes(pending, pending + i, text.used);
        }
        // Remove the line before dispatch: callbacks can prepend more text.
        CommandExecuteText(line, 1);
        if (g_commandWait) {
            g_commandWait = 0;
            break;
        }
    }
}

void ParseCommandLinePlusCommands() {
    if (g_commandBuffer.CommandArgumentsGetCount() != 1) {
        g_pEngineHost->PrintFormatted(5, "ParseCommandLine: execute command line parameters\n");
        return;
    }
    int length = 0;
    for (int i = 1; i < g_nArgc; ++i)
        if (g_ppArgv[i])
            length += TextLength(g_ppArgv[i]) + 1;
    if (!length)
        return;
    char* text = (char*)Allocate(length + 1);
    text[0] = 0;
    for (i = 1; i < g_nArgc; ++i) {
        if (g_ppArgv[i]) {
            AppendText(text, g_ppArgv[i]);
            if (i != g_nArgc - 1)
                AppendText(text, " ");
        }
    }
    char* commands = (char*)Allocate(length + 1);
    commands[0] = 0;
    for (i = 0; i < length - 1; ++i) {
        if (text[i] == '+') {
            ++i;
            int j = i;
            while (text[j] != '+' && text[j] != '-' && text[j])
                ++j;
            char save = text[j];
            text[j] = 0;
            AppendText(commands, text + i);
            AppendText(commands, "\n");
            text[j] = save;
            i = j - 1;
        }
    }
    if (commands[0])
        g_commandBuffer.CommandBufferPrependText(commands);
    Free(text);
    Free(commands);
}

void ExecuteConfigScriptCommand() {
    if (g_commandBuffer.CommandArgumentsGetCount() != 2) {
        g_pEngineHost->PrintFormatted(5, "exec <filename> : execute a script file\n");
        return;
    }
    void* file = 0;
    FileLoadAllocatedNullTerminated(g_commandBuffer.CommandArgumentsGetByIndex(1), &file);
    if (!file) {
        // The original diagnostic passes the failed load's null buffer.
        g_pEngineHost->PrintFormatted(5, "couldn't exec %s\n", file);
        return;
    }
    g_pEngineHost->PrintFormatted(5, "execing %s\n", g_commandBuffer.CommandArgumentsGetByIndex(1));
    g_commandBuffer.CommandBufferPrependText((char*)file);
    Free(file);
}

void HandleEchoCommand() {
    for (int i = 1; i < g_commandBuffer.CommandArgumentsGetCount(); ++i)
        g_pEngineHost->PrintFormatted(5, "%s ", g_commandBuffer.CommandArgumentsGetByIndex(i));
    g_pEngineHost->PrintFormatted(5, "\n");
}

char* DuplicateStringWithEngineMalloc(char* src) {
    char* copy = (char*)Allocate(strlen(src) + 1);
    strcpy(copy, src);
    return copy;
}

void HandleAliasCommand() {
    char value[1024];
    CommandAlias* alias = (CommandAlias*)Allocate(sizeof(CommandAlias));
    alias->next = g_commandAliases;
    g_commandAliases = alias;
    alias->name = DuplicateStringWithEngineMalloc(g_commandBuffer.CommandArgumentsGetByIndex(1));
    value[0] = 0;
    int count = g_commandBuffer.CommandArgumentsGetCount();
    for (int i = 2; i < count; ++i) {
        strcat(value, g_commandBuffer.CommandArgumentsGetByIndex(i));
        // The original includes a space after the last argument too.
        if (i != count)
            strcat(value, " ");
    }
    strcat(value, "\n");
    alias->value = DuplicateStringWithEngineMalloc(value);
}

void CommandForwardToServer();

void CCommandBuffer::CommandSystemInitialize() {
    SizeBufferInitialize(&text, 8192);
    CommandRegister("ParseCommandLine", ParseCommandLinePlusCommands);
    CommandRegister("exec", ExecuteConfigScriptCommand);
    CommandRegister("echo", HandleEchoCommand);
    CommandRegister("alias", HandleAliasCommand);
    CommandRegister("cmd", CommandForwardToServer);
    CommandRegister("wait", HandleWaitCommand);
}

int CCommandBuffer::CommandArgumentsGetCount() {
    return count;
}

char* CCommandBuffer::CommandArgumentsGetByIndex(int index) {
    if ((unsigned)index >= (unsigned)count)
        return fallback;
    return argv[index];
}

char* CCommandBuffer::CommandArgumentsGetRawTail() {
    return rawTail;
}

void CCommandBuffer::CommandArgumentsTokenize(char* input) {
    for (int i = 0; i < count; ++i)
        Free(argv[i]);
    count = 0;
    rawTail = 0;
    while (1) {
        while (*input && (unsigned char)*input <= ' ')
            ++input;
        if (*input == '\n' || !*input)
            return;
        if (count == 1)
            rawTail = input;
        input = ParseNextTextToken(input);
        if (!input)
            return;
        if (count < 80) {
            argv[count] = (char*)Allocate(TextLength(g_szParsed_text_token) + 1);
            CopyText(argv[count], g_szParsed_text_token);
            ++count;
        }
    }
}

void CCommandBuffer::CommandRegister(char* name, void (__cdecl* handler)()) {
    if (*ConsoleVariableGetStringByName(name)) {
        g_pEngineHost->PrintFormatted(5, "CCmd::mfAddCommand: %s already defined as a var\n", name);
        return;
    }
    for (CommandEntry* cmd = g_commandList; cmd; cmd = cmd->next) {
        if (StringsEqual(name, cmd->name)) {
            g_pEngineHost->PrintFormatted(5, "CCmd::mfAddCommand: %s already defined\n", name);
            return;
        }
    }
    cmd = (CommandEntry*)Allocate(sizeof(CommandEntry));
    cmd->name = name;
    cmd->handler = handler;
    cmd->next = g_commandList;
    g_commandList = cmd;
}

int CCommandBuffer::CommandNameExists(char* name) {
    for (CommandEntry* cmd = g_commandList; cmd; cmd = cmd->next)
        if (StringsEqual(name, cmd->name))
            return 1;
    return 0;
}

char* CommandFindNextPrefixMatch(char* prefix) {
    int length = TextLength(prefix);
    if (!length)
        return 0;
    CommandEntry* cmd = g_commandList;
    if (g_commandPrefixMatch)
        cmd = g_commandPrefixMatch->next;
    for (; cmd; cmd = cmd->next) {
        if (!_strnicmp(prefix, cmd->name, length)) {
            g_commandPrefixMatch = cmd;
            return cmd->name;
        }
    }
    return 0;
}

// Command dispatch reports the source line and the active command on failure.
#define SHINE_COMMAND_UNGUARD                                                 \
    catch (char* message) { throw message; }                                 \
    catch (...) {                                                            \
        g_pEngineHost->ReportContext("%s at line %i", functionName, g_commandLineNumber); \
        g_pEngineHost->ReportContext("Command: %s; func_name: %s", input, active); \
        throw;                                                               \
    }

void CCommandBuffer::CommandExecuteText(char* input, int commandSource) {
    char* active = g_szEmptyString;
    SHINE_GUARD("CCmd::mfExecuteString") {
        source = commandSource;
        CommandArgumentsTokenize(input);
        g_commandLineNumber = 578;
        if (!CommandArgumentsGetCount())
            return;
        for (CommandEntry* cmd = g_commandList; cmd; cmd = cmd->next) {
            if (!CompareCommand(argv[0], cmd->name, 99999)) {
                active = cmd->name;
                g_commandLineNumber = 587;
                cmd->handler();
                return;
            }
        }
        for (CommandAlias* alias = g_commandAliases; alias; alias = alias->next) {
            if (!CompareCommand(argv[0], alias->name, 99999)) {
                g_commandLineNumber = 597;
                CommandBufferPrependText(alias->value);
                return;
            }
        }
        g_commandLineNumber = 603;
        if (ConsoleVariableHandleCommand())
            return;
        g_pEngineHost->PrintFormatted(5, "Unknown command \"%s\"\n", CommandArgumentsGetByIndex(0));
    } SHINE_COMMAND_UNGUARD
}

void CommandForwardToServer() {
    if (*reinterpret_cast<int*>(&g_clientRuntime) != 2) {
        g_pEngineHost->PrintFormatted(5, "Can't \"%s\", not connected\n",
                                      g_commandBuffer.CommandArgumentsGetByIndex(0));
        return;
    }
    if (g_nDemo_playing)
        return;
    g_networkMessages.NetworkMessageWriteByte(&g_sClientMsgBuffer, 5);
    SizeBufferAppendCString(&g_sClientMsgBuffer, g_commandBuffer.CommandArgumentsGetByIndex(0));
    if (g_commandBuffer.CommandArgumentsGetCount() > 1) {
        SizeBufferAppendCString(&g_sClientMsgBuffer, " ");
        SizeBufferAppendCString(&g_sClientMsgBuffer, g_commandBuffer.CommandArgumentsGetRawTail());
    }
}
