#include "ogl_types.h"

struct NvLexerBuffer {
    void* file;
    char *data, *position;
    int capacity, count, owned, interactive, line_start, fill, status;
};

struct NvScanner {
    char *text, *last_position;
    int last_state, unknown_0c, unknown_10, count;
    char saved;
    NvLexerBuffer* buffer;
    char* cursor;
    int start;
    void* file;
};
typedef char CheckLexerBuffer[sizeof(NvLexerBuffer) == 40 ? 1 : -1];
typedef char CheckScanner[sizeof(NvScanner) == 44 ? 1 : -1];

extern "C" {
__declspec(dllimport) void* __cdecl malloc(uint);
__declspec(dllimport) void* __cdecl realloc(void*, uint);
__declspec(dllimport) int __cdecl fprintf(void*, const char*, ...);
__declspec(dllimport) __declspec(noreturn) void __cdecl exit(int);
__declspec(dllimport) extern char _iob[];
NvScanner g_combinerScanner, g_textureScanner;
char* DAT_204bdec0;

#include "ogl_nv_tables.inc"

void __cdecl SetTextureShaderLexerInput(char* text) {
    DAT_204bdec0 = text;
}

static inline void LexerFatal(const char* message) {
    fprintf(_iob + 64, "%s\n", message);
    exit(2);
}

static inline void LoadScanner(NvScanner& scanner) {
    scanner.count = scanner.buffer->count;
    scanner.text = scanner.cursor = scanner.buffer->position;
    scanner.file = scanner.buffer->file;
    scanner.saved = *scanner.cursor;
}

static inline void FlushScanner(NvScanner& scanner, NvLexerBuffer* buffer) {
    if (!buffer) return;
    buffer->count = 0;
    buffer->data[0] = 0;
    buffer->data[1] = 0;
    buffer->position = buffer->data;
    buffer->line_start = 1;
    buffer->status = 0;
    if (buffer == scanner.buffer) LoadScanner(scanner);
}

static inline void InitScanner(NvScanner& scanner, NvLexerBuffer* buffer, void* file) {
    FlushScanner(scanner, buffer);
    buffer->file = file;
    buffer->fill = 1;
    buffer->interactive = 1;
}

static inline NvLexerBuffer* CreateBuffer(NvScanner& scanner, void* file, int size) {
    NvLexerBuffer* buffer = (NvLexerBuffer*)malloc(sizeof(NvLexerBuffer));
    if (!buffer) LexerFatal("out of dynamic memory in yy_create_buffer()");
    buffer->capacity = size;
    buffer->data = (char*)malloc(size + 2);
    if (!buffer->data) LexerFatal("out of dynamic memory in yy_create_buffer()");
    buffer->owned = 1;
    InitScanner(scanner, buffer, file);
    return buffer;
}

static __forceinline int RecoverState(NvScanner& scanner, const short* accept, const int* classes,
                                      const int* meta, const short* base, const short* fallback,
                                      const short* next, const short* check, int threshold) {
    int state = scanner.start;
    for (char* p = scanner.text; p < scanner.cursor; ++p) {
        uchar c = *p ? (uchar)classes[(uchar)*p] : 1;
        if (accept[state]) {
            scanner.last_state = state;
            scanner.last_position = p;
        }
        while (check[base[state] + c] != state) {
            state = fallback[state];
            if (state >= threshold) c = (uchar)meta[c];
        }
        state = next[base[state] + c];
    }
    return state;
}

static __forceinline int Refill(NvScanner& scanner) {
    char* dest = scanner.buffer->data;
    char* source = scanner.text;
    if (scanner.cursor > scanner.buffer->data + scanner.count + 1)
        LexerFatal("fatal flex scanner internal error--end of buffer missed");
    if (!scanner.buffer->fill)
        return scanner.cursor - scanner.text == 1 ? 1 : 2;
    int kept = scanner.cursor - scanner.text - 1;
    for (int i = 0; i < kept; ++i) *dest++ = *source++;
    if (scanner.buffer->status == 2) {
        scanner.buffer->count = scanner.count = 0;
    } else {
        while (scanner.buffer->capacity - kept - 1 <= 0) {
            NvLexerBuffer* buffer = scanner.buffer;
            int offset = scanner.cursor - buffer->data;
            if (buffer->owned) {
                int size = buffer->capacity * 2;
                if (size <= 0) buffer->capacity += (uint)buffer->capacity / 8;
                else buffer->capacity = size;
                buffer->data = (char*)realloc(buffer->data, buffer->capacity + 2);
            } else buffer->data = 0;
            if (!buffer->data) LexerFatal("fatal error - scanner input buffer overflow");
            scanner.cursor = buffer->data + offset;
        }
        int c = *DAT_204bdec0++;
        if (c) {
            scanner.buffer->data[kept] = (char)c;
            scanner.count = 1;
        } else scanner.count = 0;
        scanner.buffer->count = scanner.count;
    }
    int result;
    if (!scanner.count) {
        if (!kept) {
            result = 1;
            void* file = scanner.file;
            if (!scanner.buffer) scanner.buffer = CreateBuffer(scanner, file, 16384);
            InitScanner(scanner, scanner.buffer, file);
            LoadScanner(scanner);
        } else {
            result = 2;
            scanner.buffer->status = 2;
        }
    } else result = 0;
    scanner.count += kept;
    scanner.buffer->data[scanner.count] = 0;
    scanner.buffer->data[scanner.count + 1] = 0;
    scanner.text = scanner.buffer->data;
    return result;
}

int __cdecl RefillCombinerLexerBuffer() { return Refill(g_combinerScanner); }
int __cdecl RecomputeCombinerLexerState() {
    return RecoverState(g_combinerScanner, rc_accept, rc_classes, rc_meta, rc_base,
                        rc_fallback, rc_next, rc_check, 302);
}
void __cdecl LoadCurrentCombinerLexerBufferState() { LoadScanner(g_combinerScanner); }
void __cdecl InitializeCombinerLexerBuffer(NvLexerBuffer* buffer, void* file) {
    InitScanner(g_combinerScanner, buffer, file);
}
void __cdecl FlushCombinerLexerBuffer(NvLexerBuffer* buffer) {
    FlushScanner(g_combinerScanner, buffer);
}

int __cdecl TextureShaderLexerRefillBuffer() { return Refill(g_textureScanner); }
int __cdecl TextureShaderLexerRecoverPreviousState() {
    return RecoverState(g_textureScanner, ts_accept, ts_classes, ts_meta, ts_base,
                        ts_fallback, ts_next, ts_check, 397);
}
void __cdecl TextureShaderLexerLoadBufferState() { LoadScanner(g_textureScanner); }
NvLexerBuffer* __cdecl TextureShaderLexerCreateBuffer(void* file, int size) {
    return CreateBuffer(g_textureScanner, file, size);
}
void __cdecl TextureShaderLexerFlushBuffer(NvLexerBuffer* buffer) {
    FlushScanner(g_textureScanner, buffer);
}
}
