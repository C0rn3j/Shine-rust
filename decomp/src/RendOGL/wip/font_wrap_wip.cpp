#include "ogl_renderer.h"

extern "C" {
extern int* g_pScreen_cursor_x;
extern char* DAT_204b7de4[40];
extern char DAT_204b6de4[4096];
extern char* DAT_204b6d44[40];
extern char DAT_204b6944[1024];

__declspec(dllimport) char* __cdecl strncpy(char* dst, const char* src, uint count);
__declspec(dllimport) long __cdecl strtol(const char* str, char** endptr, int base);
extern void* __cdecl memset(void* dst, int val, uint count);
#pragma intrinsic(memset)
}

int OGLRendererBase::WrapFontTextFromCurrentCursor(char* text, int font_idx, int* out_width) {
    int max_width = video_width;
    int x = *g_pScreen_cursor_x;
    memset(DAT_204b7de4, 0, sizeof(DAT_204b7de4));

    char** line_ptr;
    int line = 0;
    int start = 0;
    int out_pos = 0;
    int space_x = -1;
    int space_pos = 0;
    int max_x = 0;
    int i = 0;
    char c = text[i];
    if (!c) goto finish;
    line_ptr = DAT_204b7de4;
    do {
        if (c == '\n') {
            line++;
            *line_ptr++ = &DAT_204b6de4[out_pos];
            strncpy(&DAT_204b6de4[out_pos], &text[start], i - start);
            out_pos += i - start;
            DAT_204b6de4[out_pos++] = '\0';
            space_x = -1;
            start = i + 1;
            i = start;
            x = *g_pScreen_cursor_x;
        } else {
            if (c != '\r') {
                if (c == '\\') {
                    char next = text[i + 1];
                    if (next == 't') {
                        char* end_ptr;
                        int tab = strtol(&text[i + 2], &end_ptr, 10);
                        if (tab > 0) x = tab;
                        i = (int)(end_ptr - text);
                        if (x >= max_x) max_x = x;
                        goto skip_inc;
                    }
                    if (next == 'b' || next == 'c') {
                        i += 2;
                        while (text[i] != '|' && text[i] > '\n') i++;
                        // Leave a line break or terminator for the next iteration.
                        if (text[i] <= '\n') i--;
                    } else {
                        goto normal_char;
                    }
                } else if (c == ' ') {
                    space_x = x;
                    space_pos = i;
                    x += fonts[font_idx].space_advance;
                } else {
                normal_char:
                    uchar glyph = (uchar)(text[i] - 0x21);
                    if ((int)glyph >= fonts[font_idx].metric_count) glyph = 0;
                    int end_x = x + (fonts[font_idx].metrics[glyph].width + fonts[font_idx].glyph_spacing);
                    x = end_x;
                    if (x >= max_x) max_x = x;
                    if (end_x > max_width) {
                        if (space_x >= 0) {
                            line++;
                            *line_ptr++ = &DAT_204b6de4[out_pos];
                            int len = space_pos - start;
                            strncpy(&DAT_204b6de4[out_pos], &text[start], len);
                            DAT_204b6de4[out_pos + len] = '\0';
                            out_pos += len + 1;
                            i = space_pos;
                        } else {
                            line++;
                            *line_ptr++ = &DAT_204b6de4[out_pos];
                            strncpy(&DAT_204b6de4[out_pos], &text[start], i - start);
                            out_pos += i - start;
                            DAT_204b6de4[out_pos++] = '\0';
                        }
                        start = i + 1;
                        space_x = -1;
                        x = *g_pScreen_cursor_x;
                    }
                }
            }
            i++;
        skip_inc:;
        }
    } while ((c = text[i]) != 0);

finish:
    if (i - start != 0) {
        DAT_204b7de4[line] = &DAT_204b6de4[out_pos];
        line++;
        strncpy(&DAT_204b6de4[out_pos], &text[start], i - start);
        DAT_204b6de4[out_pos + (i - start)] = '\0';
    }
    DAT_204b7de4[line] = 0;
    if (out_width) *out_width = max_x;
    return (int)DAT_204b7de4;
}

int* OGLRendererBase::MeasureAndWrapFontText(int* text_ptr, int font_idx, int* out_width, int* out_height) {
    const char* text = (const char*)text_ptr;
    int max_width = video_width;
    int x = 0;
    memset(DAT_204b6d44, 0, sizeof(DAT_204b6d44));

    int line = 0;
    int start = 0;
    int out_pos = 0;
    int space_x = -1;
    int space_pos = 0;
    int max_x = 0;
    char** line_ptr = DAT_204b6d44;
    for (int i = 0; text[i]; ) {
        char c = text[i];
        if (c == '\n') {
            line++;
            *line_ptr++ = &DAT_204b6944[out_pos];
            space_x = -1;
            strncpy(&DAT_204b6944[out_pos], &text[start], i - start);
            out_pos += i - start;
            DAT_204b6944[out_pos++] = '\0';
            start = i + 1;
            i = start;
            x = 0;
        } else {
            if (c != '\r') {
                if (c == '\\') {
                    char next = text[i + 1];
                    if (next == 't') {
                        char* end_ptr;
                        int tab = strtol(&text[i + 2], &end_ptr, 10);
                        if (tab > 0) x = tab;
                        i = (int)(end_ptr - text);
                        if (x >= max_x) max_x = x;
                        goto skip_inc;
                    }
                    if (next == 'b' || next == 'c') {
                        i += 2;
                        c = text[i];
                        while (c != '|') {
                            if (c <= '\n') { i--; break; }
                            i++;
                            c = text[i];
                        }
                    } else {
                        goto normal_char;
                    }
                } else if (c == ' ') {
                    space_x = x;
                    space_pos = i;
                    x += fonts[font_idx].space_advance;
                } else {
                normal_char:
                    uchar glyph = (uchar)(c - 0x21);
                    if ((int)glyph >= fonts[font_idx].metric_count) glyph = 0;
                    int end_x = x + (fonts[font_idx].metrics[glyph].width + fonts[font_idx].glyph_spacing);
                    x = end_x;
                    if (x >= max_x) max_x = x;
                    if (end_x > max_width) {
                        line++;
                        *line_ptr++ = &DAT_204b6944[out_pos];
                        if (space_x >= 0) {
                            int len = space_pos - start;
                            strncpy(&DAT_204b6944[out_pos], &text[start], len);
                            DAT_204b6944[out_pos + len] = '\0';
                            out_pos += len + 1;
                            i = space_pos;
                        } else {
                            strncpy(&DAT_204b6944[out_pos], &text[start], i - start);
                            out_pos += i - start;
                            DAT_204b6944[out_pos++] = '\0';
                        }
                        start = i + 1;
                        space_x = -1;
                        x = 0;
                    }
                }
            }
            i++;
        skip_inc:;
        }
    }

    if (i - start != 0) {
        DAT_204b6d44[line] = &DAT_204b6944[out_pos];
        line++;
        strncpy(&DAT_204b6944[out_pos], &text[start], i - start);
        DAT_204b6944[out_pos + (i - start)] = '\0';
    }
    DAT_204b6d44[line] = 0;
    if (out_width) *out_width = max_x;
    if (out_height) {
        int n = 0;
        if (DAT_204b6d44[0]) {
            char** p = DAT_204b6d44;
            do { p++; n++; } while (*p);
            *out_height = n ? n * fonts[font_idx].line_height : 0;
        } else {
            *out_height = 0;
        }
    }
    return (int*)DAT_204b6d44;
}
