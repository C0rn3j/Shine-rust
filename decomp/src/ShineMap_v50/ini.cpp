typedef struct _iobuf FILE;

extern "C" {
extern FILE* fopen(const char*, const char*);
extern int fclose(FILE*);
extern char* fgets(char*, int, FILE*);
extern unsigned strlen(const char*);
extern char* strcpy(char*, const char*);
extern char* strcat(char*, const char*);
extern char* strncpy(char*, const char*, unsigned);
extern char* strchr(const char*, int);
extern char* strstr(const char*, const char*);
extern unsigned strspn(const char*, const char*);
extern char* _strdup(const char*);
extern void* memset(void*, int, unsigned);
extern void* memcpy(void*, const void*, unsigned);
#pragma intrinsic(strlen, strcpy, strcat, memset, memcpy)
extern int atexit(void (__cdecl *)());

extern void* AllocateCompilerMemory(unsigned);
extern void* ReallocateCompilerMemoryTracked(void*, int);
extern void FreeCompilerMemory(void*);
extern int CompareStringsIgnoreCase(const char*, const char*);

#ifdef SHINEMAP_V51
extern char g_szGamePath[];
#endif
}

class CCollection {
public:
    int m_count;
    int m_capacity;
    int m_growBy;
    void** m_items;

    CCollection(int capacity, int growBy);
    virtual ~CCollection();
    virtual void FreeItem(void* item);
    void SetCount(int newCount);

    void* operator[](int index) {
        if (index >= m_count) SetCount(index + 1);
        return m_items[index];
    }
    void SetAt(int index, void* value) {
        if (index >= m_count) SetCount(index + 1);
        m_items[index] = value;
    }
    void Add(void* value) {
        SetCount(m_count + 1);
        m_items[m_count - 1] = value;
    }
};

class CIniCollection : public CCollection {
public:
    CIniCollection() : CCollection(64, 64) {}
    virtual void FreeItem(void* item);
};

struct IniEntry {
    char type;
    char pad[3];
    CIniCollection* owner;
    char* name;
    union {
        CIniCollection* section;
        int valueLen;
    };
    char* value;
};

static const char* g_pszBase64Alphabet =
    "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

void CIniCollection::FreeItem(void* item) {
    IniEntry* entry = (IniEntry*)item;
    if (!entry) return;
    switch (entry->type) {
    case 1:
        if (entry->section) delete entry->section;
        FreeCompilerMemory(entry->name);
        break;
    case 3:
        FreeCompilerMemory(entry->name);
        break;
    }
    FreeCompilerMemory(entry);
}

extern "C" int __cdecl ReadTrimmedIniLine(void* stream, char* buf, unsigned maxLen) {
    if (!fgets(buf, maxLen, (FILE*)stream)) {
        return 0;
    }
    unsigned len = strlen(buf);
    if (len >= maxLen) len = maxLen - 1;
    while (len != 0 && buf[len - 1] < ' ') {
        len--;
    }
    buf[len] = 0;
    return 1;
}

class CIniFile {
public:
    CIniCollection m_sections;
    char m_commentChar;

    CIniFile(const char* filePath, char commentChar);
    virtual ~CIniFile();
    virtual int OnError(int line, const char* text, int col);
    int ParseStream(int (__cdecl *readLine)(void*, char*, unsigned), void* stream);
    const char* LookupIniString(const char* section, const char* key, const char* defaultValue);
};

CIniFile::CIniFile(const char* filePath, char commentChar) {
    m_commentChar = commentChar;
#ifdef SHINEMAP_V51
    char fullPath[1024];
    strcpy(fullPath, g_szGamePath);
    strcat(fullPath, filePath);
    FILE* f = fopen(fullPath, "r");
#else
    FILE* f = fopen(filePath, "r");
#endif
    if (f) {
        ParseStream(ReadTrimmedIniLine, f);
        fclose(f);
    }
}

CIniFile::~CIniFile() {
}

int CIniFile::OnError(int line, const char* text, int col) {
    return 0;
}

int CIniFile::ParseStream(int (__cdecl *readLine)(void*, char*, unsigned), void* stream) {
    char line[1024];
    char tmp[1024];
    CIniCollection* pendingComments = 0;
    CIniCollection* currentSection = 0;
    int lineNum = 0;
    int expectMultiline = 0;
    int inBase64 = 0;
    int b64Reset = 1;
    int bitPos = 0;
    unsigned char carry = 0;
    int wasMultiline;
    char* eq;

    while (readLine(stream, line, 1024)) {
        lineNum++;
        unsigned skip = strspn(line, " \t");
        char* p = line + skip;

        if (inBase64) {
            int done = 0;
            unsigned len = strlen(p);
            while ((int)len > 0 && p[len - 1] == '=') {
                len--;
                done = 1;
            }
            p[len] = 0;
            int valid = 1;
            for (int i = 0; i < (int)len; i++) {
                if (!strchr(g_pszBase64Alphabet, p[i])) {
                    valid = 0;
                    break;
                }
            }
            if (valid) {
                if (!currentSection) {
                    goto parse_error;
                }
                if (b64Reset) {
                    bitPos = 0;
                    carry = 0;
                    b64Reset = 0;
                }
                memset(tmp, 0, 1024);
                tmp[0] = (char)carry;
                while (*p) {
                    int val = (strchr(g_pszBase64Alphabet, *p) - g_pszBase64Alphabet) * 4;
                    int byteIdx = bitPos / 8;
                    int bitOff = bitPos & 7;
                    tmp[byteIdx] |= (char)(val >> bitOff);
                    tmp[byteIdx + 1] |= (char)(val << (8 - bitOff));
                    bitPos += 6;
                    p++;
                }
                int bytes = bitPos / 8;
                bitPos &= 7;
                carry = (unsigned char)tmp[bytes];
                IniEntry* entry = (IniEntry*)(*currentSection)[currentSection->m_count - 1];
                int oldLen = entry->valueLen;
                entry->valueLen = oldLen + bytes;
                entry->value = (char*)ReallocateCompilerMemoryTracked(entry->value, entry->valueLen + 1);
                memcpy(entry->value + oldLen, tmp, bytes);
                entry->value[entry->valueLen] = 0;
                if (done) {
                    b64Reset = 1;
                    inBase64 = 0;
                }
                continue;
            }
        }

        wasMultiline = expectMultiline;
        expectMultiline = 0;

        if (*p == 0 || *p == m_commentChar) {
            if (wasMultiline && currentSection) {
                IniEntry* prev = (IniEntry*)(*currentSection)[currentSection->m_count - 1];
                if (prev->type == 2 && strstr(p, prev->name)) {
                    continue;
                }
            }
            IniEntry* entry = new IniEntry;
            entry->type = 3;
            entry->name = *p ? _strdup(p) : 0;
            if (!pendingComments) {
                pendingComments = new CIniCollection();
            }
            pendingComments->Add(entry);
        } else if (*p == '[') {
            p++;
            p += strspn(p, " \t");
            char* end = strchr(p, ']');
            if (!end) {
                goto parse_error;
            }
            unsigned nameLen = end - p;
            strncpy(tmp, p, nameLen);
            while (nameLen != 0 && strchr(" \t", tmp[nameLen - 1])) nameLen--;
            tmp[nameLen] = 0;
            IniEntry* entry = new IniEntry;
            entry->type = 1;
            entry->owner = pendingComments;
            entry->name = _strdup(tmp);
            currentSection = new CIniCollection();
            entry->section = currentSection;
            m_sections.Add(entry);
            pendingComments = 0;
        } else {
            eq = strchr(p, '=');
            if (!eq || !currentSection) {
parse_error:
                if (!OnError(lineNum, line, p - line)) break;
                continue;
            }
            unsigned keyLen = eq - p;
            strncpy(tmp, p, keyLen);
            while (keyLen != 0 && strchr(" \t", tmp[keyLen - 1])) keyLen--;
            tmp[keyLen] = 0;
            IniEntry* entry = new IniEntry;
            entry->type = 2;
            entry->owner = pendingComments;
            entry->name = _strdup(tmp);
            char* valStart = eq + 1;
            valStart += strspn(valStart, " \t");
            strcpy(tmp, valStart);
            int valLen = strlen(valStart);
            if (valLen == 0) {
                entry->valueLen = 0;
                entry->value = 0;
                inBase64 = 1;
                expectMultiline = 1;
            } else {
                while (valLen != 0 && strchr(" \t", tmp[valLen - 1])) valLen--;
                tmp[valLen] = 0;
                entry->valueLen = valLen;
                entry->value = (char*)AllocateCompilerMemory(valLen + 1);
                strcpy(entry->value, tmp);
            }
            currentSection->Add(entry);
            pendingComments = 0;
        }
    }

    if (pendingComments) {
        for (int i = 0; i < pendingComments->m_count; i++) {
            m_sections.Add((*pendingComments)[i]);
        }
        delete pendingComments;
    }
    return 1;
}

const char* CIniFile::LookupIniString(const char* section, const char* key, const char* defaultValue) {
    CIniCollection* col;
    if (!section) {
        col = &m_sections;
    } else {
        int count = m_sections.m_count;
        int i;
        for (i = 0; i < count; i++) {
            IniEntry* entry = (IniEntry*)m_sections[i];
            if (entry->type == 1 && CompareStringsIgnoreCase(section, entry->name) == 0) {
                col = entry->section;
                goto found_section;
            }
        }
        return defaultValue;
    }
found_section:
    if (col) {
        int count = col->m_count;
        for (int i = 0; i < count; i++) {
            IniEntry* entry = (IniEntry*)(*col)[i];
            if (entry->type == 2 && CompareStringsIgnoreCase(key, entry->name) == 0) {
                if (entry->value) return entry->value;
                return defaultValue;
            }
        }
    }
    return defaultValue;
}

#ifndef SHINEMAP_V51
CIniFile g_GlobalIniFile("ShineMap.ini", ';');
#endif
