typedef char* va_list;
#define _INTSIZEOF(n) ((sizeof(n) + sizeof(int) - 1) & ~(sizeof(int) - 1))
#define va_start(ap,v) (ap = (va_list)&v + _INTSIZEOF(v))
#define va_end(ap) (ap = (va_list)0)

struct _iobuf {
    char* _ptr;
    int _cnt;
    char* _base;
    int _flag;
    int _file;
    int _charbuf;
    int _bufsiz;
    char* _tmpfname;
};
typedef struct _iobuf FILE;
typedef void (__cdecl *SignalHandler)(int);

extern "C" {
extern char* strcpy(char*, const char*);
extern char* strcat(char*, const char*);
extern unsigned strlen(const char*);
#pragma intrinsic(strcpy, strcat, strlen)

extern int vsprintf(char*, const char*, va_list);
extern int printf(const char*, ...);
extern int fputs(const char*, FILE*);
extern int fflush(FILE*);
extern int fclose(FILE*);
extern int _cputs(const char*);
extern __declspec(noreturn) void exit(int);
extern SignalHandler signal(int, SignalHandler);

extern FILE _iob[];
#define stdout (&_iob[1])

extern void RestoreConsoleState();
extern void SetConsoleCursorPos(int, int);
extern void SetConsoleForegroundColor(int);
extern void SetConsoleBackgroundColor(int);
extern void WriteColoredConsoleText(const char*, ...);
extern void FillConsoleCharacter(short, short, int, int, char);
extern void DrawConsoleBox(short, short, int, int);
extern void DrawConsoleHorizontalLine(short, short, int);
extern void DrawConsoleVerticalLine(short, short, int);
extern void ScrollConsoleRegion(int, int, int, int, int, int);

extern double GetTimerSeconds();
extern void UpdateConsoleBspStats();
void WriteFormattedLogLine(FILE*, const char*, ...);

extern int g_nConsoleWidth;
extern int g_nConsoleHeight;
extern int g_nConsoleLogRow;
extern int g_nProgressBarValue;
extern int g_nStartTimerSecond;
extern int g_nLastTimerSecond;
extern int g_nConsoleStatInit;
extern int g_nAllocatedMemoryBytes;
extern int g_bVerbose;
extern FILE* g_pLogFile;

static inline void UpdateConsoleTimer() {
    int now = (int)GetTimerSeconds();
    if (now != g_nLastTimerSecond) {
        int elapsed = now - g_nStartTimerSecond;
        if (elapsed > 0) {
            SetConsoleCursorPos(16, 3);
#ifdef SHINEMAP_V51
            WriteColoredConsoleText("$f2%02ld:%02ld:%02ld $f3%7ld$f7 Kbytes",
                (elapsed / 3600) % 24,
                (elapsed / 60) % 60,
                elapsed % 60,
                g_nAllocatedMemoryBytes / 1024);
#else
            WriteColoredConsoleText("$f2%02ld:%02ld:%02ld $f3%7ld$f7 Kbytes",
                elapsed / 360,
                (elapsed / 60) % 59,
                elapsed % 59,
                g_nAllocatedMemoryBytes / 1024);
#endif
        }
        g_nLastTimerSecond = now;
    }
}

void HandleCtrlCSignal(int sig) {
    int now = (int)GetTimerSeconds();
    int elapsed = now - g_nStartTimerSecond;
    fflush(stdout);
    RestoreConsoleState();
    if (g_pLogFile) {
        fflush(g_pLogFile);
        fclose(g_pLogFile);
    }
    printf("Ctrl+C hit.  Aborting compile after %02ld:%02ld:%02ld.\n",
        elapsed / 360,
        (elapsed / 60) % 59,
        elapsed % 59,
        g_nAllocatedMemoryBytes);
    fflush(stdout);
    exit(-1);
}

void UpdateConsoleProgressBar(int value) {
    if (value > 256) value = 256;
    if (value != g_nProgressBarValue) {
        int filled = (value * 37) / 256;
        SetConsoleBackgroundColor(4);
        SetConsoleForegroundColor(2);
        FillConsoleCharacter(41, 2, filled, 1, '#');
        SetConsoleForegroundColor(4);
        FillConsoleCharacter((short)(filled + 41), 2, 37 - filled, 1, '-');
        g_nProgressBarValue = value;
    }
    UpdateConsoleTimer();
}

void InitializeConsoleUi() {
    RestoreConsoleState();
    signal(2, HandleCtrlCSignal);
    signal(22, HandleCtrlCSignal);
    g_nLastTimerSecond = (int)GetTimerSeconds();
    g_nStartTimerSecond = g_nLastTimerSecond;
    SetConsoleForegroundColor(7);
    SetConsoleBackgroundColor(4);
    DrawConsoleBox(0, 0, g_nConsoleWidth, g_nConsoleHeight);
    g_nConsoleStatInit = -1;
    g_nProgressBarValue = -1;
    g_nConsoleLogRow = 6;
    SetConsoleCursorPos(2, 1);
    SetConsoleForegroundColor(7);
    SetConsoleBackgroundColor(4);
    DrawConsoleVerticalLine(50, 5, g_nConsoleHeight - 6);
    DrawConsoleHorizontalLine(1, 4, g_nConsoleWidth - 2);
    SetConsoleCursorPos(2, 3);
    WriteColoredConsoleText("$f3Elapsed time: $f200:00:00       $f30 $f7Kbytes $f4----------");
    UpdateConsoleProgressBar(0);
    SetConsoleForegroundColor(7);
    DrawConsoleBox(40, 1, 39, 3);
}

void PrintConsoleStatusMessage(const char* fmt, ...) {
    char buf[1024];
    va_list args;
    va_start(args, fmt);
    vsprintf(buf, fmt, args);
    va_end(args);

    SetConsoleBackgroundColor(4);
    SetConsoleForegroundColor(7);
    if (g_nConsoleLogRow > g_nConsoleHeight - 2) {
        ScrollConsoleRegion(2, 6, 49, g_nConsoleHeight - 7, 2, 5);
        FillConsoleCharacter(1, (short)(g_nConsoleHeight - 2), 49, 1, ' ');
        g_nConsoleLogRow--;
    }
    SetConsoleCursorPos(2, g_nConsoleLogRow);
    WriteColoredConsoleText("%s", buf);
    if (g_pLogFile) {
        WriteFormattedLogLine(g_pLogFile, "%s", buf);
    }
    g_nConsoleLogRow++;
    UpdateConsoleBspStats();
    UpdateConsoleTimer();
}

void PrintCompilerMessage(const char* fmt, ...) {
    char buf[1024];
    char displayBuf[1024];
    va_list args;
    va_start(args, fmt);
    vsprintf(buf, fmt, args);
    va_end(args);

    SetConsoleBackgroundColor(4);
    if (g_nConsoleLogRow > g_nConsoleHeight - 2) {
        SetConsoleForegroundColor(7);
        ScrollConsoleRegion(2, 6, 49, g_nConsoleHeight - 7, 2, 5);
        FillConsoleCharacter(1, (short)(g_nConsoleHeight - 2), 50, 1, ' ');
        g_nConsoleLogRow--;
    }
    SetConsoleForegroundColor(7);
    SetConsoleCursorPos(3, g_nConsoleLogRow);
    strcpy(displayBuf, buf);
    if ((int)strlen(buf) > 49) {
        displayBuf[45] = 0;
        strcat(displayBuf, "...");
    }
    WriteColoredConsoleText("%s", displayBuf);
    if (g_pLogFile) {
        WriteFormattedLogLine(g_pLogFile, "$t%s", buf);
    }
    g_nConsoleLogRow++;
    UpdateConsoleBspStats();
    UpdateConsoleTimer();
}

void PrintVerboseMessage(const char* fmt, ...) {
    char buf[1024];
    if (g_bVerbose) {
        va_list args;
        va_start(args, fmt);
        vsprintf(buf, fmt, args);
        va_end(args);
        PrintCompilerMessage(buf);
    }
}

void PrintCompilerWarning(const char* fmt, ...) {
    char buf[1024];
    char displayBuf[1024];
    va_list args;
    va_start(args, fmt);
    vsprintf(buf, fmt, args);
    va_end(args);

    SetConsoleBackgroundColor(4);
    if (g_nConsoleLogRow > g_nConsoleHeight - 2) {
        SetConsoleForegroundColor(7);
        ScrollConsoleRegion(2, 6, 49, g_nConsoleHeight - 7, 2, 5);
        FillConsoleCharacter(1, (short)(g_nConsoleHeight - 2), 50, 1, ' ');
        g_nConsoleLogRow--;
    }
    SetConsoleForegroundColor(1);
    strcpy(displayBuf, buf);
    if ((int)strlen(buf) > 45) {
        displayBuf[41] = 0;
        strcat(displayBuf, "...");
    }
    SetConsoleCursorPos(3, g_nConsoleLogRow);
    WriteColoredConsoleText("$f1*** %s", displayBuf);
    if (g_pLogFile) {
        WriteFormattedLogLine(g_pLogFile, "*** %s", buf);
    }
    g_nConsoleLogRow++;
    UpdateConsoleBspStats();
    UpdateConsoleTimer();
}

void WriteFormattedLogLine(FILE* handle, const char* fmt, ...) {
#ifdef SHINEMAP_V51
    if (!handle) return;
#endif
    char buf[1024];
    char out[1024];
    va_list args;
    va_start(args, fmt);
    vsprintf(buf, fmt, args);
    va_end(args);

    char* dst = out;
    for (char* src = buf; *src; src++) {
        char c = *src;
        if (c == '$') {
            src++;
            switch (*src) {
            case '$':
                *dst++ = '$';
                break;
            case 'a':
                *dst = 0;
                dst = out;
                fputs(out, handle);
                break;
            case 't':
                *dst = 0;
                dst = out;
                _cputs(out);
                fputs("\t", handle);
                break;
            case 'n':
                *dst = 0;
                dst = out;
                _cputs(out);
                fputs("\n", handle);
                break;
            case 'f':
                *dst = 0;
                dst = out;
                fputs(out, handle);
                src++;
                break;
            case 'c':
                *dst = 0;
                dst = out;
                fputs(out, handle);
                src++;
                break;
            case 'b':
                *dst = 0;
                dst = out;
                fputs(out, handle);
                src++;
                break;
            }
        } else if (c >= ' ' && c <= '~') {
            *dst++ = c;
        }
    }
    *dst = 0;
    fputs(out, handle);
    fputs("\n", handle);
    fflush(handle);
}
}
