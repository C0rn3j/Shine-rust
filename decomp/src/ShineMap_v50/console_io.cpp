typedef char* va_list;
#define _INTSIZEOF(n) ((sizeof(n) + sizeof(int) - 1) & ~(sizeof(int) - 1))
#define va_start(ap,v) (ap = (va_list)&v + _INTSIZEOF(v))
#define va_end(ap) (ap = (va_list)0)

struct COORD {
    short X;
    short Y;
};

struct SMALL_RECT {
    short Left;
    short Top;
    short Right;
    short Bottom;
};

struct CONSOLE_SCREEN_BUFFER_INFO {
    COORD dwSize;
    COORD dwCursorPosition;
    unsigned short wAttributes;
    SMALL_RECT srWindow;
    COORD dwMaximumWindowSize;
};

struct CONSOLE_CURSOR_INFO {
    unsigned long dwSize;
    int bVisible;
};

struct CHAR_INFO {
    union {
        unsigned short UnicodeChar;
        char AsciiChar;
    } Char;
    unsigned short Attributes;
};

extern "C" {
__declspec(dllimport) void* __stdcall GetStdHandle(unsigned long);
__declspec(dllimport) int __stdcall SetConsoleCursorPosition(void*, COORD);
__declspec(dllimport) int __stdcall SetConsoleTextAttribute(void*, unsigned short);
__declspec(dllimport) int __stdcall GetConsoleScreenBufferInfo(void*, CONSOLE_SCREEN_BUFFER_INFO*);
__declspec(dllimport) int __stdcall ReadConsoleOutputA(void*, CHAR_INFO*, COORD, COORD, SMALL_RECT*);
__declspec(dllimport) int __stdcall WriteConsoleOutputA(void*, const CHAR_INFO*, COORD, COORD, SMALL_RECT*);
__declspec(dllimport) int __stdcall SetConsoleCursorInfo(void*, const CONSOLE_CURSOR_INFO*);

extern void* memset(void*, int, unsigned);
#pragma intrinsic(memset)
extern int vsprintf(char*, const char*, va_list);
extern int _cputs(const char*);
extern int _putch(int);
extern int toupper(int);
extern void* malloc(unsigned);
extern void free(void*);

extern int g_anBgColorTable[8];
extern int g_anFgColorTable[8];
extern int g_nCurrentFgAttr;
extern int g_nCurrentBgAttr;
extern int g_nConsoleWidth;
extern int g_nConsoleHeight;
extern int g_bConsoleCursorVisible;

void RestoreConsoleState() {
    COORD pos;
    pos.X = 0;
    pos.Y = 0;
    SetConsoleCursorPosition(GetStdHandle((unsigned long)-11), pos);
    g_nConsoleWidth = 80;
    g_nConsoleHeight = 24;
}

void SetConsoleCursorPos(short x, short y) {
    COORD pos;
    pos.X = (short)(x - 1);
    pos.Y = (short)(y - 1);
    SetConsoleCursorPosition(GetStdHandle((unsigned long)-11), pos);
}

void SetConsoleForegroundColor(int color) {
    if (color > 7 || color < 0) color = 7;
    int bits = g_anFgColorTable[color];
    unsigned short attr = 0;
    if (bits & 1) attr = 1;
    if (bits & 2) attr |= 2;
    if (bits & 4) attr |= 4;
    *(unsigned short*)&g_nCurrentFgAttr = attr;
    attr |= g_nCurrentBgAttr;
    SetConsoleTextAttribute(GetStdHandle((unsigned long)-11), attr);
}

void SetConsoleBackgroundColor(int color) {
    if (color > 7 || color < 0) color = 7;
    int bits = g_anBgColorTable[color];
    unsigned short attr = 0;
    if (bits & 1) attr = 0x10;
    if (bits & 2) attr |= 0x20;
    if (bits & 4) attr |= 0x40;
    *(unsigned short*)&g_nCurrentBgAttr = attr;
    attr |= g_nCurrentFgAttr;
    SetConsoleTextAttribute(GetStdHandle((unsigned long)-11), attr);
}

void WriteColoredConsoleText(const char* fmt, ...) {
    char buf[1024];
    char out[1024];
    va_list args;
    va_start(args, fmt);
    vsprintf(buf, fmt, args);
    va_end(args);

    CONSOLE_SCREEN_BUFFER_INFO info;
    GetConsoleScreenBufferInfo(GetStdHandle((unsigned long)-11), &info);
    int startX = info.dwCursorPosition.X + 1;
    int nextY = info.dwCursorPosition.Y + 1;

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
                _cputs(out);
                _putch(7);
                break;
            case 'n':
                *dst = 0;
                dst = out;
                _cputs(out);
                nextY++;
                SetConsoleCursorPos((short)startX, (short)nextY);
                break;
            case 'f':
                *dst = 0;
                dst = out;
                _cputs(out);
                src++;
                SetConsoleForegroundColor(toupper(*src) - '0');
                break;
            case 'b':
                *dst = 0;
                dst = out;
                _cputs(out);
                src++;
                SetConsoleBackgroundColor(toupper(*src) - '0');
                break;
            case 'c':
                *dst = 0;
                dst = out;
                _cputs(out);
                src++;
                SetConsoleForegroundColor(toupper(*src) - '0');
                src++;
                SetConsoleBackgroundColor(toupper(*src) - '0');
                break;
            }
        } else if (c >= ' ' && c <= '~') {
            *dst++ = c;
        }
    }
    *dst = 0;
    _cputs(out);
}

void FillConsoleCharacter(int x, int y, int width, int height, char ch) {
    char buf[256];
    int i;
    for (i = 0; i < width; i++) buf[i] = ch;
    buf[i] = 0;
    for (int row = 0; row < height; row++) {
        COORD pos;
        pos.X = (short)x;
        pos.Y = (short)(row + y);
        SetConsoleCursorPosition(GetStdHandle((unsigned long)-11), pos);
        _cputs(buf);
    }
}

void DrawConsoleBox(short x, short y, int width, int height) {
    char buf[256];
    int i;
    for (i = 0; i < width; i++) buf[i] = ' ';
    buf[0] = (char)0xb3;
    buf[i - 1] = (char)0xb3;
    buf[i] = 0;

    COORD pos;
    pos.X = x;
    pos.Y = y;
    SetConsoleCursorPosition(GetStdHandle((unsigned long)-11), pos);
    _cputs("\xda");
    int inner = width - 2;
    for (i = 0; i < inner; i++) _cputs("\xc4");
    _cputs("\xbf");

    for (int row = 1; row < height - 1; row++) {
        pos.X = x;
        pos.Y = (short)(row + y);
        SetConsoleCursorPosition(GetStdHandle((unsigned long)-11), pos);
        _cputs(buf);
    }

    pos.X = x;
    pos.Y = (short)(y + height - 1);
    SetConsoleCursorPosition(GetStdHandle((unsigned long)-11), pos);
    _cputs("\xc0");
    for (i = 0; i < inner; i++) _cputs("\xc4");
    _cputs("\xd9");
}

void DrawConsoleHorizontalLine(short x, short y, int length) {
    COORD pos;
    pos.X = x;
    pos.Y = y;
    SetConsoleCursorPosition(GetStdHandle((unsigned long)-11), pos);
    for (int i = 0; i < length; i++) _cputs("\xc4");
}

void DrawConsoleVerticalLine(int x, int y, int length) {
    int i;
    for (i = 0; i < length; i++) {
        COORD pos;
        pos.X = (short)x;
        pos.Y = (short)(i + y);
        SetConsoleCursorPosition(GetStdHandle((unsigned long)-11), pos);
        _cputs("\xb3");
    }
}

void ScrollConsoleRegion(int x, int y, int width, int height, int dstX, int dstY) {
    CHAR_INFO* buf = (CHAR_INFO*)malloc(width * height * 4);
    COORD size, zero;
    SMALL_RECT rect;
    zero.X = 0;
    zero.Y = 0;
    int left = x - 1;
    rect.Left = (short)left;
    rect.Top = (short)y;
    rect.Right = (short)(left + width);
    rect.Bottom = (short)(y + height);
    size.X = (short)width;
    size.Y = (short)height;
    ReadConsoleOutputA(GetStdHandle((unsigned long)-11), buf, size, zero, &rect);
    int dstLeft = dstX - 1;
    rect.Left = (short)dstLeft;
    rect.Top = (short)dstY;
    rect.Right = (short)(dstLeft + width);
    rect.Bottom = (short)(dstY + height);
    WriteConsoleOutputA(GetStdHandle((unsigned long)-11), buf, size, zero, &rect);
    free(buf);
}

void ConsoleStatsNoOp() {
    CONSOLE_CURSOR_INFO info;
    if (!g_bConsoleCursorVisible) {
        info.dwSize = 8;
        info.bVisible = 0;
        SetConsoleCursorInfo(GetStdHandle((unsigned long)-11), &info);
    }
}
}
