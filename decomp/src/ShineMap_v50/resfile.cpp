typedef struct _iobuf FILE;

extern "C" {
extern FILE* fopen(const char*, const char*);
extern int fclose(FILE*);
extern int fseek(FILE*, long, int);
extern long ftell(FILE*);
extern unsigned fread(void*, unsigned, unsigned, FILE*);
extern unsigned fwrite(const void*, unsigned, unsigned, FILE*);
extern int sprintf(char*, const char*, ...);
extern char* strcpy(char*, const char*);
extern void* memcpy(void*, const void*, unsigned);
#pragma intrinsic(strcpy, memcpy)

extern void* AllocateCompilerMemory(unsigned);
extern void* ReallocateCompilerMemory(void*, unsigned, const char*);
extern void FreeCompilerMemory(void*);
extern int CompareStringsIgnoreCase(const char*, const char*);
}

#define N 4096
#define F 18
#define THRESHOLD 2
#define NIL N

static unsigned long textsize = 0;
static unsigned long codesize = 0;
static unsigned char text_buf[N + F - 1];
static int match_position;
static int match_length;
static int lson[N + 1];
static int rson[N + 257];
static int dad[N + 1];

static int g_inPos;
static int g_inSize;
static unsigned char* g_inBuf;
static unsigned char* g_outBuf;

static inline int LzssGetByte() {
    if (g_inPos++ >= g_inSize) {
        return -1;
    }
    return *g_inBuf++;
}

static inline void LzssPutByte(int c) {
    *g_outBuf++ = (unsigned char)c;
}

static inline void InitTree() {
    int i;
    for (i = N + 1; i <= N + 256; i++) {
        rson[i] = NIL;
    }
    for (i = 0; i < N; i++) {
        dad[i] = NIL;
    }
}

extern "C" void __cdecl LzssInsertNode(int r) {
    int i, p, cmp;
    unsigned char* key;

    cmp = 1;
    key = &text_buf[r];
    p = N + 1 + key[0];
    rson[r] = lson[r] = NIL;
    match_length = 0;
    for (;;) {
        if (cmp >= 0) {
            if (rson[p] != NIL) {
                p = rson[p];
            } else {
                rson[p] = r;
                dad[r] = p;
                return;
            }
        } else {
            if (lson[p] != NIL) {
                p = lson[p];
            } else {
                lson[p] = r;
                dad[r] = p;
                return;
            }
        }
        for (i = 1; i < F; i++) {
            if ((cmp = key[i] - text_buf[p + i]) != 0) {
                break;
            }
        }
        if (i > match_length) {
            match_position = p;
            if ((match_length = i) >= F) {
                break;
            }
        }
    }
    dad[r] = dad[p];
    lson[r] = lson[p];
    rson[r] = rson[p];
    dad[lson[p]] = r;
    dad[rson[p]] = r;
    if (rson[dad[p]] == p) {
        rson[dad[p]] = r;
    } else {
        lson[dad[p]] = r;
    }
    dad[p] = NIL;
}

extern "C" void __cdecl LzssDeleteNode(int p) {
    int q;

    if (dad[p] == NIL) {
        return;
    }
    if (rson[p] == NIL) {
        q = lson[p];
    } else if (lson[p] == NIL) {
        q = rson[p];
    } else {
        q = lson[p];
        if (rson[q] != NIL) {
            do {
                q = rson[q];
            } while (rson[q] != NIL);
            rson[dad[q]] = lson[q];
            dad[lson[q]] = dad[q];
            lson[q] = lson[p];
            dad[lson[p]] = q;
        }
        rson[q] = rson[p];
        dad[rson[p]] = q;
    }
    dad[q] = dad[p];
    if (rson[dad[p]] == p) {
        rson[dad[p]] = q;
    } else {
        lson[dad[p]] = q;
    }
    dad[p] = NIL;
}

extern "C" void __cdecl CResFile_BuildDirectoryTable() {
    int i, c, len, r, s, last_match_length, code_buf_ptr;
    unsigned char code_buf[17], mask;

    InitTree();
    codesize = 0;
    code_buf[0] = 0;
    code_buf_ptr = mask = 1;
    s = 0;
    r = N - F;
    for (i = s; i < r; i++) {
        text_buf[i] = ' ';
    }
    for (len = 0; len < F && (c = LzssGetByte()) != -1; len++) {
        text_buf[r + len] = (unsigned char)c;
    }
    if ((textsize = len) == 0) {
        return;
    }
    for (i = 1; i <= F; i++) {
        LzssInsertNode(r - i);
    }
    LzssInsertNode(r);
    do {
        if (match_length > len) {
            match_length = len;
        }
        if (match_length <= THRESHOLD) {
            match_length = 1;
            code_buf[0] |= mask;
            code_buf[code_buf_ptr++] = text_buf[r];
        } else {
            code_buf[code_buf_ptr++] = (unsigned char)match_position;
            code_buf[code_buf_ptr++] =
                (unsigned char)(((match_position >> 4) & 0xf0) | (match_length - (THRESHOLD + 1)));
        }
        if ((mask <<= 1) == 0) {
            for (i = 0; i < code_buf_ptr; i++) {
                LzssPutByte(code_buf[i]);
            }
            codesize += code_buf_ptr;
            code_buf[0] = 0;
            mask = 1;
            code_buf_ptr = 1;
        }
        last_match_length = match_length;
        for (i = 0; i < last_match_length && (c = LzssGetByte()) != -1; i++) {
            LzssDeleteNode(s);
            text_buf[s] = (unsigned char)c;
            if (s < F - 1) {
                text_buf[s + N] = (unsigned char)c;
            }
            s = (s + 1) & (N - 1);
            r = (r + 1) & (N - 1);
            LzssInsertNode(r);
        }
        textsize += i;
        while (i++ < last_match_length) {
            LzssDeleteNode(s);
            s = (s + 1) & (N - 1);
            r = (r + 1) & (N - 1);
            if (--len) {
                LzssInsertNode(r);
            }
        }
    } while (len > 0);
    if (code_buf_ptr > 1) {
        for (i = 0; i < code_buf_ptr; i++) {
            LzssPutByte(code_buf[i]);
        }
        codesize += code_buf_ptr;
    }
}

extern "C" void __cdecl CResFile_DecompressEntryData() {
    int i, j, k, r, c;
    unsigned int flags;

    for (i = 0; i < N - F; i++) {
        text_buf[i] = ' ';
    }
    r = N - F;
    flags = 0;
    for (;;) {
        if (((flags >>= 1) & 0x100) == 0) {
            if ((c = LzssGetByte()) == -1) {
                break;
            }
            flags = c | 0xff00;
        }
        if (flags & 1) {
            if ((c = LzssGetByte()) == -1) {
                break;
            }
            LzssPutByte(c);
            text_buf[r++] = (unsigned char)c;
            r &= (N - 1);
        } else {
            if ((i = LzssGetByte()) == -1) {
                break;
            }
            if ((j = LzssGetByte()) == -1) {
                break;
            }
            i |= ((j & 0xf0) << 4);
            j = (j & 0x0f) + THRESHOLD;
            for (k = 0; k <= j; k++) {
                c = text_buf[(i + k) & (N - 1)];
                LzssPutByte(c);
                text_buf[r++] = (unsigned char)c;
                r &= (N - 1);
            }
        }
    }
}

static inline void Encrunch(unsigned char* src, unsigned char* dst, int size) {
    g_inBuf = src;
    g_outBuf = dst;
    g_inSize = size;
    g_inPos = 0;
    CResFile_BuildDirectoryTable();
}

static inline void Decrunch(unsigned char* src, unsigned char* dst, int size) {
    g_inBuf = src;
    g_outBuf = dst;
    g_inSize = size;
    g_inPos = 0;
    CResFile_DecompressEntryData();
}

struct SDirEntry {
    char name[64];
    unsigned int size;
    int offset;
    int curseek;
    int user;
    int earc;
    void* data;
    int flags;
};

struct SFileResHeader {
    int hid;
    int ver;
    int reserved;
    int num_files;
    int ofs_first;
};

struct SFileDirEntry {
    char name[64];
    unsigned int size;
    int offset;
    int offnext;
    int offprev;
    int user;
    int earc;
};

template <class T>
class TArray {
public:
    T* m_pElements;
    int m_nCount;
    int m_nAllocatedCount;

    TArray() {
        m_pElements = 0;
        m_nAllocatedCount = 0;
        m_nCount = 0;
    }

    ~TArray() {
        if (m_pElements) {
            FreeCompilerMemory(m_pElements);
            m_pElements = 0;
        }
        m_nAllocatedCount = 0;
        m_nCount = 0;
    }

    void Alloc(int n) {
        m_pElements = 0;
        m_nAllocatedCount = m_nCount = n;
        m_pElements = (T*)ReallocateCompilerMemory(0, n * sizeof(T), "TArray");
    }

    void AddElem(T elem) {
        int oldCount = m_nCount;
        int newCount = oldCount + 1;
        m_nCount = newCount;
        if (newCount > m_nAllocatedCount) {
            m_nAllocatedCount = newCount + (newCount >> 2) + 32;
            m_pElements = (T*)ReallocateCompilerMemory(m_pElements, m_nAllocatedCount * sizeof(T), "TArray");
        }
        m_pElements[oldCount] = elem;
    }

    T& operator[](int i) {
        return m_pElements[i];
    }
};

class CResFile {
public:
    char m_Name[1024];
    FILE* m_File;
    TArray<SDirEntry> m_Dir;
    int m_nTypeAccess;
    int m_nUnused;
    char m_Error[256];

    CResFile(const char* name);
    ~CResFile();
    const char* mfGetError();
    int mfOpen(int mode);
    int mfClose();
    int mfFileGetNum(const char* name);
    int mfFileRead(int num);
    int mfFileRead(const char* name);
    int mfFileRead(int num, void* data);
    int mfFileRead(const char* name, void* data);
    void* mfFileRead2(int num, unsigned int size);
    void* mfFileRead2(const char* name, unsigned int size);
    void* mfFileGetBuf(int num);
    void* mfFileGetBuf(const char* name);
    int mfFileAdd(SDirEntry* de);
    int mfFlush();
};

CResFile::CResFile(const char* name) {
    strcpy(m_Name, name);
    m_File = 0;
    m_Error[0] = 0;
}

CResFile::~CResFile() {
    if (m_File) {
        mfClose();
    }
}

const char* CResFile::mfGetError() {
    if (m_Error[0]) {
        return m_Error;
    }
    return 0;
}

int CResFile::mfOpen(int mode) {
    if (!m_Name[0]) {
        strcpy(m_Error, "CResFile::Open - No Resource name");
        return 0;
    }

    if (mode == 1) {
        m_File = fopen(m_Name, "rb");
        if (!m_File) {
            sprintf(m_Error, "CResFile::Open - Can't open for read resource file <%s>", m_Name);
            return 0;
        }
    } else if (mode == 3) {
        m_File = fopen(m_Name, "r+b");
        if (!m_File) {
            sprintf(m_Error, "CResFile::Open - Can't open for write resource file <%s>", m_Name);
            return 0;
        }
    } else if (mode & 4) {
        m_File = fopen(m_Name, "w+b");
        if (!m_File) {
            sprintf(m_Error, "CResFile::Open - Can't create resource file <%s>", m_Name);
            return 0;
        }
    } else {
        sprintf(m_Error, "CResFile::Open - Error access mode for file <%s>", m_Name);
        return 0;
    }

    m_nTypeAccess = mode;
    SFileResHeader hdr;
    if (mode & 1) {
        if (fread(&hdr, 1, sizeof(hdr), m_File) != sizeof(hdr)) {
            sprintf(m_Error, "CResFile::Open - Error read header in resource file <%s>", m_Name);
            return 0;
        }
        if (hdr.hid != 0x4b435053) {
            sprintf(m_Error, "CResFile::Open - Error header-id in resource file <%s>", m_Name);
            return 0;
        }
        if (hdr.ver != 1) {
            sprintf(m_Error, "CResFile::Open - Error version number in resource file <%s>", m_Name);
            return 0;
        }
        m_Dir.Alloc(hdr.num_files);
        if (m_Dir.m_nCount == 0) {
            sprintf(m_Error, "CResFile::Open - Empty resource file <%s>", m_Name);
            return 0;
        }
        if (!m_Dir.m_pElements) {
            sprintf(m_Error, "CResFile::Open - Can't allocate memory for directory in resource file <%s>", m_Name);
            return 0;
        }
        int num = 0;
        int off = hdr.ofs_first;
        while (off >= 0) {
            SFileDirEntry fde;
            fseek(m_File, off, 0);
            if (fread(&fde, 1, sizeof(fde), m_File) != sizeof(fde)) {
                sprintf(m_Error, "CResFile::Open - Error read directory in resource file <%s>", m_Name);
                return 0;
            }
            strcpy(m_Dir[num].name, fde.name);
            m_Dir[num].size = fde.size;
            m_Dir[num].offset = fde.offset;
            m_Dir[num].curseek = 0;
            m_Dir[num].user = fde.user;
            m_Dir[num].earc = fde.earc;
            m_Dir[num].flags = 0;
            m_Dir[num].data = 0;
            num++;
            off = fde.offnext;
        }
        if (num != m_Dir.m_nCount) {
            sprintf(m_Error, "CResFile::Open - Error number directory files in resource file <%s>", m_Name);
            return 0;
        }
    } else {
        hdr.hid = 0x4b435053;
        hdr.ver = 1;
        hdr.num_files = 0;
        hdr.ofs_first = -1;
        if (fwrite(&hdr, 1, sizeof(hdr), m_File) != sizeof(hdr)) {
            sprintf(m_Error, "CResFile::Open - Error write header in resource file <%s>", m_Name);
            return 0;
        }
    }
    return 1;
}

int CResFile::mfClose() {
    for (int i = 0; i < m_Dir.m_nCount; i++) {
        if (m_Dir[i].data) {
            FreeCompilerMemory(m_Dir[i].data);
        }
    }
    if (m_File) {
        fclose(m_File);
        m_File = 0;
    }
    m_Name[0] = 0;
    return 1;
}

inline int CResFile::mfFileGetNum(const char* name) {
    for (int i = 0; i < m_Dir.m_nCount; i++) {
        if (CompareStringsIgnoreCase(m_Dir[i].name, name) == 0) {
            return i;
        }
    }
    sprintf(m_Error, "CResFile::mfFileGetNum - Can't find file <%s> in resource file <%s>", name, m_Name);
    return -1;
}

int CResFile::mfFileRead(int num) {
    if (num < 0 || num >= m_Dir.m_nCount) {
        sprintf(m_Error, "CResFile::mfFileRead - error file number in resource file <%s>", m_Name);
        return 0;
    }
    if (m_Dir[num].data) {
        return m_Dir[num].size;
    }
    if (m_Dir[num].earc) {
        fseek(m_File, m_Dir[num].offset, 0);
        int size;
        fread(&size, 1, 4, m_File);
        m_Dir[num].data = AllocateCompilerMemory(size);
        if (!m_Dir[num].data) {
            sprintf(m_Error, "CResFile::mfFileRead - Can't allocate %i memory for file <%s> in resource file <%s>",
                    size, m_Dir[num].name, m_Name);
            return 0;
        }
        unsigned char* buf = (unsigned char*)AllocateCompilerMemory(m_Dir[num].size);
        if (!buf) {
            sprintf(m_Error, "CResFile::mfFileRead - Can't allocate %i memory for file <%s> in resource file <%s>",
                    m_Dir[num].size, m_Dir[num].name, m_Name);
            return 0;
        }
        fread(buf, m_Dir[num].size - 4, 1, m_File);
        switch (m_Dir[num].earc) {
        case 2:
            Decrunch(buf, (unsigned char*)m_Dir[num].data, m_Dir[num].size - 4);
            break;
        }
        FreeCompilerMemory(buf);
        return size;
    }
    m_Dir[num].data = AllocateCompilerMemory(m_Dir[num].size);
    if (!m_Dir[num].data) {
        sprintf(m_Error, "CResFile::mfFileRead - Can't allocate %i memory for file <%s> in resource file <%s>",
                m_Dir[num].size, m_Dir[num].name, m_Name);
        return 0;
    }
    fseek(m_File, m_Dir[num].offset, 0);
    if (fread(m_Dir[num].data, 1, m_Dir[num].size, m_File) != m_Dir[num].size) {
        sprintf(m_Error, "CResFile::mfFileRead - Error read file <%s> in resource file <%s>",
                m_Dir[num].name, m_Name);
        return 0;
    }
    return m_Dir[num].size;
}

int CResFile::mfFileRead(const char* name) {
    return mfFileRead(mfFileGetNum(name));
}

int CResFile::mfFileRead(int num, void* data) {
    if (num < 0 || num >= m_Dir.m_nCount) {
        sprintf(m_Error, "CResFile::mfFileRead - error file number in resource file <%s>", m_Name);
        return 0;
    }
    if (!data) {
        sprintf(m_Error, "CResFile::mfFileRead - data is NULL for file <%s> in resource file <%s>",
                m_Dir[num].name, m_Name);
        return 0;
    }
    if (m_Dir[num].earc) {
        fseek(m_File, m_Dir[num].offset, 0);
        int size;
        fread(&size, 1, 4, m_File);
        unsigned char* buf = (unsigned char*)AllocateCompilerMemory(m_Dir[num].size);
        if (!buf) {
            sprintf(m_Error, "CResFile::mfFileRead - Can't allocate %i memory for file <%s> in resource file <%s>",
                    m_Dir[num].size, m_Dir[num].name, m_Name);
            return 0;
        }
        fread(buf, m_Dir[num].size - 4, 1, m_File);
        switch (m_Dir[num].earc) {
        case 2:
            Decrunch(buf, (unsigned char*)data, m_Dir[num].size - 4);
            break;
        }
        FreeCompilerMemory(buf);
        return size;
    }
    fseek(m_File, m_Dir[num].offset, 0);
    if (fread(data, 1, m_Dir[num].size, m_File) != m_Dir[num].size) {
        sprintf(m_Error, "CResFile::mfFileRead - Error read file <%s> in resource file <%s>",
                m_Dir[num].name, m_Name);
        return 0;
    }
    return m_Dir[num].size;
}

int CResFile::mfFileRead(const char* name, void* data) {
    return mfFileRead(mfFileGetNum(name), data);
}

void* CResFile::mfFileRead2(int num, unsigned int size) {
    if (num < 0 || num >= m_Dir.m_nCount) {
        sprintf(m_Error, "CResFile::mfFileRead2 - error file number in resource file <%s>", m_Name);
        return 0;
    }
    void* buf = AllocateCompilerMemory(size);
    if (!buf) {
        sprintf(m_Error, "CResFile::mfFileRead2 - Can't allocate %i memory for file <%s> in resource file <%s>",
                size, m_Dir[num].name, m_Name);
        return 0;
    }
    if (m_Dir[num].data) {
        memcpy(buf, (unsigned char*)m_Dir[num].data + m_Dir[num].curseek, size);
        m_Dir[num].curseek += size;
        return buf;
    }
    fseek(m_File, m_Dir[num].offset + m_Dir[num].curseek, 0);
    if (fread(buf, 1, size, m_File) != size) {
        sprintf(m_Error, "CResFile::mfFileRead2 - Error read file <%s> in resource file <%s>",
                m_Dir[num].name, m_Name);
        return 0;
    }
    m_Dir[num].curseek += size;
    return buf;
}

void* CResFile::mfFileRead2(const char* name, unsigned int size) {
    return mfFileRead2(mfFileGetNum(name), size);
}

inline void* CResFile::mfFileGetBuf(int num) {
    if (num < 0 || num >= m_Dir.m_nCount) {
        sprintf(m_Error, "CResFile::mfFileGetBuf - error file number in resource file <%s>", m_Name);
        return 0;
    }
    return m_Dir[num].data;
}

void* CResFile::mfFileGetBuf(const char* name) {
    return mfFileGetBuf(mfFileGetNum(name));
}

int CResFile::mfFileAdd(SDirEntry* de) {
    if (m_nTypeAccess == 1) {
        sprintf(m_Error, "CResFile::mfFileAdd - Operation 'Add' during RA_READ access mode in resource file <%s>", m_Name);
        return -1;
    }
    if (de->size != 0 && de != 0 && de->name[0] != 0 && de->data != 0) {
        m_Dir.AddElem(*de);
        m_Dir[m_Dir.m_nCount - 1].flags |= 1;
    }
    return m_Dir.m_nCount;
}

int CResFile::mfFlush() {
    int bFound = 0;
    int n = 0;
    if (m_nTypeAccess == 1) {
        sprintf(m_Error, "CResFile::mfFlush - Operation 'Flush' during RA_READ access mode in resource file <%s>", m_Name);
        return -1;
    }

    SFileResHeader hdr;
    SFileDirEntry fde;
    fseek(m_File, 0, 0);
    fread(&hdr, 1, sizeof(hdr), m_File);

    int last_off = -1;
    int off = hdr.ofs_first;
    while (off >= 0) {
        fseek(m_File, off, 0);
        if (fread(&fde, 1, sizeof(fde), m_File) != sizeof(fde)) {
            sprintf(m_Error, "CResFile::mfFlush - Error read directory in resource file <%s>", m_Name);
            return 0;
        }
        last_off = off;
        off = fde.offnext;
        n++;
        bFound = 1;
    }

    if (n != m_Dir.m_nCount) {
        if (n > m_Dir.m_nCount) {
            sprintf(m_Error, "CResFile::mfFlush - Error number directory files in resource file <%s>", m_Name);
            return 0;
        }
        fseek(m_File, 0, 2);
        int cur_off = ftell(m_File);
        if (bFound) {
            fde.offnext = cur_off;
            fseek(m_File, last_off, 0);
            fwrite(&fde, 1, sizeof(fde), m_File);
        } else {
            hdr.ofs_first = cur_off;
        }

        for (int i = 0; i < m_Dir.m_nCount; i++) {
            if (m_Dir[i].flags & 1) {
                m_Dir[i].flags &= ~1;
                strcpy(fde.name, m_Dir[i].name);
                fde.size = m_Dir[i].size;
                fde.offset = cur_off + sizeof(fde);
                fde.user = m_Dir[i].user;
                fde.earc = m_Dir[i].earc;
                fde.offnext = fde.offset + fde.size;
                fde.offprev = last_off;
                last_off = cur_off;
                fseek(m_File, cur_off, 0);
                cur_off = fde.offnext;
                if (fde.earc) {
                    unsigned int* buf = (unsigned int*)AllocateCompilerMemory(fde.size * 2 + 128);
                    if (!buf) {
                        sprintf(m_Error, "CResFile::mfFlush - Can't allocate %i memory for file <%s> in resource file <%s>",
                                fde.size, fde.name, m_Name);
                        return 0;
                    }
                    switch (fde.earc) {
                    case 2:
                        Encrunch((unsigned char*)m_Dir[i].data, (unsigned char*)(buf + 1), fde.size);
                        *buf = fde.size;
                        fde.size = codesize + 4;
                        m_Dir[i].size = fde.size;
                        if (fwrite(&fde, 1, sizeof(fde), m_File) != sizeof(fde)) {
                            sprintf(m_Error, "CResFile::mfFlush - Error write directory in resource file <%s>", m_Name);
                            return 0;
                        }
                        if (fwrite(buf, 1, fde.size, m_File) != fde.size) {
                            sprintf(m_Error, "CResFile::mfFlush - Error write file <%s> in resource file <%s>",
                                    m_Dir[i].name, m_Name);
                            return 0;
                        }
                        break;
                    }
                    FreeCompilerMemory(buf);
                } else {
                    if (fwrite(&fde, 1, sizeof(fde), m_File) != sizeof(fde)) {
                        sprintf(m_Error, "CResFile::mfFlush - Error write directory in resource file <%s>", m_Name);
                        return 0;
                    }
                    if (fwrite(m_Dir[i].data, 1, m_Dir[i].size, m_File) != m_Dir[i].size) {
                        sprintf(m_Error, "CResFile::mfFlush - Error write file <%s> in resource file <%s>",
                                m_Dir[i].name, m_Name);
                        return 0;
                    }
                }
                m_Dir[i].data = 0;
            }
        }
        if (last_off != -1) {
            fseek(m_File, last_off, 0);
            fde.offnext = -1;
            fwrite(&fde, 1, sizeof(fde), m_File);
        }
        hdr.num_files = m_Dir.m_nCount;
        fseek(m_File, 0, 0);
        fwrite(&hdr, 1, sizeof(hdr), m_File);
    }
    return 1;
}
