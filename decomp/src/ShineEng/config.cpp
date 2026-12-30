#include "config.h"
#include "eng_types.h"
#include "static_arrays.h"

struct _iobuf;
extern "C" {
extern ShineEngineHost* g_pEngineHost;
unsigned int __cdecl strlen(const char*);
char* __cdecl strcpy(char*, const char*);
void* __cdecl memcpy(void*, const void*, unsigned int);
void* __cdecl memset(void*, int, unsigned int);
__declspec(dllimport) _iobuf* __cdecl fopen(const char*, const char*);
__declspec(dllimport) int __cdecl fclose(_iobuf*);
__declspec(dllimport) char* __cdecl fgets(char*, int, _iobuf*);
__declspec(dllimport) int __cdecl fputs(const char*, _iobuf*);
__declspec(dllimport) unsigned int __cdecl fwrite(const void*, unsigned int, unsigned int, _iobuf*);
__declspec(dllimport) int __cdecl sscanf(const char*, const char*, ...);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl _strnicmp(const char*, const char*, unsigned int);
__declspec(dllimport) char* __cdecl _strdup(const char*);
__declspec(dllimport) char* __cdecl strchr(const char*, int);
__declspec(dllimport) char* __cdecl strncpy(char*, const char*, unsigned int);
__declspec(dllimport) char* __cdecl strstr(const char*, const char*);
__declspec(dllimport) unsigned int __cdecl strspn(const char*, const char*);
}

static inline void* Allocate(int bytes) {
    if (!bytes)
        return 0;
    return g_pMemoryAllocator->Allocate(bytes, (unsigned int)"malloc");
}

static inline void* Reallocate(void* data, unsigned int bytes) {
    return g_pMemoryAllocator->Reallocate(data, bytes, (unsigned int)"realloc");
}

char g_configAlphabet[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
char* g_configDigits = g_configAlphabet;
char g_configEquals[] = { 0, 3, 2, 1 };

static int __cdecl ReadTrimmedConfigLine(void*, char*, unsigned int);

void ConfigArray::FreeElement(void* node) {
    ConfigEntry* entry = (ConfigEntry*)node;
    if (!entry)
        return;
    switch (entry->type) {
    case ConfigEntry::Section:
        delete entry->entries;
        if (entry->name)
            g_pMemoryAllocator->Free(entry->name);
        break;
    case ConfigEntry::Comment:
        if (entry->name)
            g_pMemoryAllocator->Free(entry->name);
        break;
    }
    g_pMemoryAllocator->Free(entry);
}

CConfigFile::CConfigFile(const char* name, char comment) {
    commentChar = comment;
    Load(name);
}

CConfigFile::~CConfigFile() {}

int CConfigFile::Load(const char* name) {
    strcpy(filename, name);
    _iobuf* file = fopen(name, "r");
    if (!file)
        return 0;
    int result = ParseLines(ReadTrimmedConfigLine, file);
    fclose(file);
    return result;
}

static int __cdecl ReadTrimmedConfigLine(void* context, char* buffer, unsigned int limit) {
    if (!fgets(buffer, limit, (_iobuf*)context))
        return 0;
    unsigned int length = strlen(buffer);
    if (length >= limit)
        length = limit - 1;
    while (length && (unsigned char)buffer[length - 1] < ' ')
        --length;
    buffer[length] = 0;
    return 1;
}

int CConfigFile::ParseLines(ConfigReadLine readLine, void* context) {
    char line[1024], text[1024];
    int number = 0;
    ConfigArray* array = 0;
    ConfigArray* comments = 0;
    int afterEmpty = 0, encoded = 0, first = 1;
    int bits = 0;
    unsigned char carry = 0;
    while (readLine(context, line, sizeof(line))) {
        ++number;
        int wasEmpty;
        unsigned int length;
        char* equals;
        ConfigEntry* key;
        char* p = line + strspn(line, " \t");
        // An empty value can introduce a series of Base64 lines.
        if (encoded) {
            int last = 0;
            int i = strlen(p);
            while (i > 0 && p[i - 1] == '=') {
                last = 1;
                --i;
            }
            p[i] = 0;
            int digits = i;
            for (i = 0; i < digits; ++i)
                if (!strchr(g_configDigits, p[i]))
                    goto plain;
            if (!array)
                goto error;
            if (first) {
                bits = 0;
                carry = 0;
                first = 0;
            }
            memset(text, 0, sizeof(text));
            text[0] = carry;
            while (*p) {
                char* found = strchr(g_configDigits, *p);
                int digit = (found - g_configDigits) << 2;
                int shift = bits & 7;
                int offset = bits / 8;
                text[offset] |= digit >> shift;
                text[offset + 1] |= digit << (8 - shift);
                bits += 6;
                ++p;
            }
            int bytes = bits / 8;
            bits &= 7;
            carry = text[bytes];
            ConfigEntry* item = (*array)[array->count - 1];
            unsigned int start = item->length;
            item->length += bytes;
            item->value = (char*)Reallocate(item->value, item->length + 1);
            memcpy(item->value + start, text, bytes);
            item->value[item->length] = 0;
            if (last) {
                first = 1;
                encoded = 0;
            }
            continue;
        }
plain:
        wasEmpty = afterEmpty;
        afterEmpty = 0;
        if (!*p || *p == commentChar) {
            if (wasEmpty && array) {
                ConfigEntry* item = (*array)[array->count - 1];
                if (item->type == ConfigEntry::Key && strstr(p, item->name))
                    continue;
            }
            ConfigEntry* comment = new ConfigEntry;
            comment->type = ConfigEntry::Comment;
            if (*p)
                comment->name = _strdup(p + 1);
            else
                comment->name = 0;
            if (!comments)
                comments = new ConfigArray;
            comments->Append(comment);
            continue;
        }
        if (*p == '[') {
            ++p;
            p += strspn(p, " \t");
            char* end = strchr(p, ']');
            if (!end)
                goto error;
            unsigned int length = end - p;
            strncpy(text, p, length);
            while (length && strchr(" \t", text[length - 1]))
                --length;
            text[length] = 0;
            ConfigEntry* section = new ConfigEntry;
            section->type = ConfigEntry::Section;
            section->comments = comments;
            section->name = _strdup(text);
            section->entries = array = new ConfigArray;
            sections.Append(section);
            comments = 0;
            continue;
        }
        equals = strchr(p, '=');
        if (!equals || !array)
            goto error;
        length = equals - p;
        strncpy(text, p, length);
        while (length && strchr(" \t", text[length - 1]))
            --length;
        text[length] = 0;
        key = new ConfigEntry;
        key->type = ConfigEntry::Key;
        key->comments = comments;
        key->name = _strdup(text);
        p = equals + 1;
        p += strspn(p, " \t");
        strcpy(text, p);
        length = strlen(p);
        if (length) {
            while (length && strchr(" \t", text[length - 1]))
                --length;
            text[length] = 0;
            key->length = length;
            key->value = (char*)Allocate(length + 1);
            strcpy(key->value, text);
        } else {
            key->length = 0;
            key->value = 0;
            afterEmpty = encoded = 1;
        }
        array->Append(key);
        comments = 0;
        continue;
error:
        if (LogError(number, line, p - line))
            break;
    }
    // Keep trailing comments even when there is no following section or key.
    if (comments) {
        for (int i = 0; i < comments->count; ++i)
            sections.Append((*comments)[i]);
        delete comments;
    }
    return 1;
}

struct ConfigWriter {
    CConfigFile* config;
    _iobuf* file;
    char* section;
};

int g_writingSection;

int __cdecl ConfigWriteSectionEntryCallback(void* context, char* comment) {
    ConfigWriter* writer = (ConfigWriter*)context;
    if (comment) {
        fwrite(&writer->config->commentChar, 1, 1, writer->file);
        fputs(comment, writer->file);
    }
    fputs("\n", writer->file);
    return 0;
}

int __cdecl ConfigWriteSectionCallback(void* context, char* key, unsigned int length, char* value) {
    ConfigWriter* writer = (ConfigWriter*)context;
    unsigned char* src = (unsigned char*)value;
    writer->config->ForEachComment(writer->section, key, ConfigWriteSectionEntryCallback, writer);
    fputs(key, writer->file);
    fputs(" = ", writer->file);
    if (value && length) {
        int binary = 0;
        if (value[0] <= ' ' || value[length - 1] <= ' ')
            binary = 1;
        else {
            for (unsigned int i = 0; i < length; ++i) {
                if (value[i] < ' ' || value[i] > 127) {
                    binary = 1;
                    break;
                }
            }
        }
        if (binary) {
            unsigned int bits = 0, used = 0, total = 0;
            unsigned char digit = 0;
            char end[3];
            end[0] = writer->config->commentChar;
            end[1] = '/';
            end[2] = 0;
            char line[76];
            memset(line, 0, sizeof(line));
            while (length) {
                unsigned int available = 8;
                unsigned char byte = *src++;
                while (bits + available >= 6) {
                    if (used >= sizeof(line)) {
                        fputs("\n", writer->file);
                        fwrite(line, 1, used, writer->file);
                        memset(line, 0, sizeof(line));
                        used = 0;
                    }
                    digit |= byte >> (bits + 2);
                    byte <<= 6 - bits;
                    available -= 6 - bits;
                    line[used++] = g_configDigits[digit];
                    ++total;
                    bits = 0;
                    digit = 0;
                }
                digit = byte >> 2;
                bits = available;
                --length;
            }
            if (used || bits) {
                if (bits) {
                    line[used++] = g_configDigits[digit];
                    ++total;
                }
                fputs("\n", writer->file);
                fwrite(line, 1, used, writer->file);
                fwrite("===", 1, g_configEquals[total % 4], writer->file);
            }
            fputs("\n", writer->file);
            fputs(end, writer->file);
            fputs(key, writer->file);
        } else {
            fwrite(value, 1, length, writer->file);
        }
    }
    fputs("\n", writer->file);
    return 0;
}

int __cdecl SaveIniCallback(void* context, char* section) {
    ConfigWriter* writer = (ConfigWriter*)context;
    g_writingSection = 1;
    writer->section = section;
    writer->config->ForEachComment(section, 0, ConfigWriteSectionEntryCallback, writer);
    fputs("[", writer->file);
    fputs(section, writer->file);
    fputs("]\n", writer->file);
    writer->config->ForEachKey(section, ConfigWriteSectionCallback, writer);
    return 0;
}

int CConfigFile::Save(const char* name) {
    g_writingSection = 0;
    ConfigWriter writer = { this };
    writer.file = fopen(name, "w");
    if (!writer.file)
        return 0;
    writer.config->ForEachSection(0, SaveIniCallback, &writer);
    fclose(writer.file);
    return 1;
}

int CConfigFile::LogError(int line, const char* message, int position) {
    g_pEngineHost->PrintFormatted(3,
        "Error in INI file '%s': Line: %d, Pos: %d (%s)\n", filename, line, position, message);
    return 0;
}

int CConfigFile::ForEachSection(const char* section, ConfigVisitName visit, void* context) {
    ConfigArray* array = FindSection(section);
    if (!array)
        return 0;
    int count = array->count;
    for (int i = 0; i < count; ++i) {
        ConfigEntry* entry = (*array)[i];
        if (entry->type == ConfigEntry::Section && visit(context, entry->name))
            break;
    }
    return 1;
}

int CConfigFile::ForEachKey(const char* section, ConfigVisitKey visit, void* context) {
    ConfigArray* array = FindSection(section);
    if (!array)
        return 0;
    int count = array->count;
    for (int i = 0; i < count; ++i) {
        ConfigEntry* entry = (*array)[i];
        if (entry->type == ConfigEntry::Key && visit(context, entry->name, entry->length, entry->value))
            break;
    }
    return 1;
}

int CConfigFile::ForEachComment(const char* section, const char* key, ConfigVisitName visit, void* context) {
    ConfigArray* comments = 0;
    if (key) {
        ConfigArray* array = FindSection(section);
        if (!array)
            return 0;
        int count = array->count;
        for (int i = 0; i < count; ++i) {
            ConfigEntry* entry = (*array)[i];
            if (entry->type == ConfigEntry::Key && !_stricmp(key, entry->name)) {
                comments = entry->comments;
                break;
            }
        }
    } else {
        int count = sections.count;
        for (int i = 0; i < count; ++i) {
            ConfigEntry* entry = sections[i];
            if (entry->type == ConfigEntry::Section && !_stricmp(section, entry->name)) {
                comments = entry->comments;
                break;
            }
        }
    }
    if (!comments)
        return 0;
    int count = comments->count;
    for (int i = 0; i < count; ++i) {
        ConfigEntry* entry = (*comments)[i];
        if (entry->type == ConfigEntry::Comment && visit(context, entry->name))
            break;
    }
    return 1;
}

ConfigArray* CConfigFile::FindSection(const char* section) {
    if (!section)
        return &sections;
    int count = sections.count;
    for (int i = 0; i < count; ++i) {
        ConfigEntry* entry = sections[i];
        if (entry->type == ConfigEntry::Section && !_stricmp(section, entry->name))
            return entry->entries;
    }
    return 0;
}

int CConfigFile::FindKey(const char* section, const char* key, char** value, unsigned int* length) {
    ConfigArray* array = FindSection(section);
    *value = 0;
    *length = 0;
    if (array) {
        int count = array->count;
        for (int i = 0; i < count; ++i) {
            ConfigEntry* entry = (*array)[i];
            if (entry->type == ConfigEntry::Key && !_stricmp(key, entry->name)) {
                *value = entry->value;
                *length = entry->length;
                return 1;
            }
        }
    }
    return 0;
}

int CConfigFile::SetBytes(const char* section, const char* key, const void* data, unsigned int length) {
    ConfigArray* array = FindSection(section);
    ConfigEntry* entry;
    if (!array) {
        entry = new ConfigEntry;
        entry->type = ConfigEntry::Section;
        entry->comments = 0;
        entry->name = _strdup(section);
        entry->entries = array = new ConfigArray;
        sections.Append(entry);
        if (sections.count > 1)
            AddComment(section, 0, 0);
    }
    int count = array->count;
    for (int i = 0; i < count; ++i) {
        entry = (*array)[i];
        if (entry->type == ConfigEntry::Key && !_stricmp(key, entry->name)) {
            if (!data || !length) {
                array->RemoveAt(i);
                return 1;
            }
            if (entry->value)
                g_pMemoryAllocator->Free(entry->value);
            goto copyValue;
        }
    }
    // Missing keys take the creation path even for a zero-length value.
    entry = new ConfigEntry;
    array->Append(entry);
    entry->type = ConfigEntry::Key;
    entry->comments = 0;
    entry->name = _strdup(key);
copyValue:
    entry->value = (char*)Allocate(length + 1);
    entry->length = length;
    memcpy(entry->value, data, length);
    entry->value[length] = 0;
    return 1;
}

int CConfigFile::SetString(const char* section, const char* key, const char* value) {
    return SetBytes(section, key, value, strlen(value));
}

int CConfigFile::AddComment(const char* section, const char* key, const char* comment) {
    ConfigArray** comments = 0;
    if (key) {
        ConfigArray* array = FindSection(section);
        if (!array)
            return 0;
        int count = array->count;
        for (int i = 0; i < count; ++i) {
            ConfigEntry* entry = (*array)[i];
            if (entry->type == ConfigEntry::Key && !_stricmp(key, entry->name)) {
                comments = &entry->comments;
                break;
            }
        }
    } else {
        int count = sections.count;
        for (int i = 0; i < count; ++i) {
            ConfigEntry* entry = sections[i];
            if (entry->type == ConfigEntry::Section && !_stricmp(section, entry->name)) {
                comments = &entry->comments;
                break;
            }
        }
    }
    if (!comments)
        return 0;
    if (!*comments)
        *comments = new ConfigArray;
    ConfigEntry* entry = new ConfigEntry;
    entry->type = ConfigEntry::Comment;
    entry->comments = 0;
    if (comment)
        entry->name = _strdup(comment);
    else
        entry->name = 0;
    (*comments)->Append(entry);
    return 1;
}

void CConfigFile::ClearEntry(const char* section, const char* key) {
    SetBytes(section, key, 0, 0);
}

const char* CConfigFile::GetString(const char* section, const char* key, const char* fallback) {
    char* value;
    unsigned int length;
    FindKey(section, key, &value, &length);
    return value ? value : fallback;
}

// The numeric getters use the fallback only when the key is absent. VC6
// reuses the key argument's stack slot for the unchecked sscanf result.
float CConfigFile::GetFloat(const char* section, const char* key, float fallback) {
    const char* value = GetString(section, key, 0);
    if (!value)
        return fallback;
    float result;
    sscanf(value, "%f", &result);
    return result;
}

int CConfigFile::GetInteger(const char* section, const char* key, int fallback) {
    const char* value = GetString(section, key, 0);
    if (!value)
        return fallback;
    int result;
    sscanf(value, "%d", &result);
    return result;
}

struct ScriptToken {
    int id;
    const char* name;
};

const char* g_scriptWhitespace = " ";
int g_scriptCommentDepth;
const char* g_scriptContext;

void ScriptSkipWhitespaceAndChars(char**, const char*);
char* ScriptExtractDelimitedText(char**, char, char);
char* ScriptExtractAssignmentValue(char**);

void ScriptSkipComments(char** cursor) {
    for (;;) {
        int kind;
        if (**cursor == ';')
            kind = 1;
        else if (**cursor == '/' && (*cursor)[1] == '/')
            kind = 2;
        else if (**cursor == '/' && (*cursor)[1] == '*')
            kind = 3;
        else
            return;
        switch (kind) {
        case 1:
            *cursor = strchr(*cursor, '\n');
            ScriptSkipWhitespaceAndChars(cursor, g_scriptWhitespace);
            break;
        case 2:
            *cursor = strchr(*cursor, '\n');
            ScriptSkipWhitespaceAndChars(cursor, g_scriptWhitespace);
            break;
        case 3:
            g_scriptCommentDepth = 0;
            while ((*cursor = strchr(*cursor, '*')) != 0) {
                if ((*cursor)[-1] == '/') {
                    ++*cursor;
                    ++g_scriptCommentDepth;
                } else if ((*cursor)[1] == '/') {
                    *cursor += 2;
                    --g_scriptCommentDepth;
                } else {
                    ++*cursor;
                }
                if (!g_scriptCommentDepth)
                    break;
            }
            ScriptSkipWhitespaceAndChars(cursor, g_scriptWhitespace);
            break;
        }
    }
}

int ScriptReadNamedToken(char** cursor, ScriptToken* token, char** name, char** value) {
    ScriptSkipWhitespaceAndChars(cursor, g_scriptWhitespace);
    ScriptSkipComments(cursor);
    if (!**cursor)
        return -2;
    ScriptToken* tokens = token;
    while (token->id) {
        if (!_strnicmp(token->name, *cursor, strlen(token->name)))
            break;
        ++token;
    }
    if (!token->id) {
        char text[65];
        char* end = strchr(*cursor, '\n');
        strncpy(text, *cursor, end - *cursor);
        text[end - *cursor] = 0;
        *cursor = end;
        if (g_scriptContext)
            g_pEngineHost->PrintFormatted(17, g_scriptContext);
        g_pEngineHost->PrintFormatted(3,
            "Found token '%s' which was not one of the list (Skipping).\n", text);
        for (; tokens->id; ++tokens)
            g_pEngineHost->PrintFormatted(16, "    %s\n", tokens->name);
        return 0;
    }
    *cursor += strlen(token->name);
    ScriptSkipWhitespaceAndChars(cursor, g_scriptWhitespace);
    *name = ScriptExtractDelimitedText(cursor, '\'', '\'');
    ScriptSkipWhitespaceAndChars(cursor, g_scriptWhitespace);
    if (**cursor == '=')
        *value = ScriptExtractAssignmentValue(cursor);
    else {
        *value = ScriptExtractDelimitedText(cursor, '(', ')');
        if (!*value)
            *value = ScriptExtractDelimitedText(cursor, '{', '}');
    }
    return token->id;
}

void ScriptSkipWhitespaceAndChars(char** cursor, const char* chars) {
    char ch;
    while ((ch = **cursor) != 0) {
        if (ch >= ' ') {
            const char* p = chars;
            while (*p && ch != *p)
                ++p;
            if (!*p)
                break;
        }
        ++*cursor;
    }
}

char* ScriptExtractDelimitedText(char** cursor, char open, char close) {
    if (**cursor && **cursor == open) {
        char* text = ++*cursor;
        int depth = 1;
        if (open == close)
            open = 0;
        while (**cursor) {
            if (**cursor == open)
                ++depth;
            if (**cursor == close && !--depth) {
                **cursor = 0;
                ++*cursor;
                break;
            }
            ++*cursor;
        }
        return text;
    }
    return 0;
}

char* ScriptExtractAssignmentValue(char** cursor) {
    ++*cursor;
    ScriptSkipWhitespaceAndChars(cursor, g_scriptWhitespace);
    bool quoted = false;
    if (**cursor == '"') {
        ++*cursor;
        quoted = true;
    }
    char* value = *cursor;
    char last;
    while ((last = **cursor) != 0) {
        if (quoted) {
            if (**cursor == '"' || **cursor == '\n' || !**cursor)
                break;
        } else if (last <= ' ')
            break;
        ++*cursor;
    }
    **cursor = 0;
    if (last)
        ++*cursor;
    return value;
}

float ParseFloatFromString(const char* text) {
    float result;
    sscanf(text, "%f", &result);
    return result;
}
