#include "ui_credits.h"

extern "C" __declspec(dllimport) char* __cdecl strncpy(char*, const char*, unsigned);
char* NextTextToken(char** cursor);

static inline void AppendSegment(UISegments& segments, UISegment value) {
    int i = segments.count++;
    if (segments.count > segments.capacity) {
        segments.capacity = segments.count + (segments.count >> 2) + 32;
        segments.Grow();
    }
    segments[i] = value;
}

void UILabel::Rebuild() {
    if (!g_pIRender3D)
        return;
    if (autoSize) {
        if (parent) {
            g_pIRender3D->SelectFont(font);
            bounds.width = parent->TextWidth(text);
            bounds.height = parent->GlyphWidth(text);
        }
        return;
    }
    // NextTextToken splits a writable copy and advances the cursor in place.
    char* cursor = (char*)AllocateAviObject(strlen(text) + 1);
    ClearSegments();
    strcpy(cursor, text);
    char* word = NextTextToken(&cursor);
    while (*word) {
        UISegment segment;
        segment.text = (char*)AllocateAviObject(strlen(word) + 1);
        strcpy(segment.text, word);
        segment.font = 2;
        *(UIColor4*)segment.color = *(const UIColor4*)color;
        AppendSegment(segments, segment);
        word = NextTextToken(&cursor);
    }
    if (!parent || !bounds.width || !parent->TextWidth("Test"))
        return;
    int i;
    for (i = 0; i < segments.count; ++i) {
        g_pIRender3D->SelectFont(segments[i].font);
        segments[i].width = parent->TextWidth(segments[i].text);
    }
    int space = parent->TextWidth(" ");
    int height = parent->GlyphWidth("A");
    height += height / 2;
    int first = 0, y = 0, width = 0;
    for (i = 0; i < segments.count; ++i) {
        width += segments[i].width + space;
        if (width - space > bounds.width) {
            int x = 0, gap;
            switch (alignment) {
            case 1:
                // Justify the completed line; i is the first word of the next one.
                gap = (bounds.width - width + segments[i].width + space) / (i - first - 1) + space;
                break;
            default:
                gap = space;
            }
            for (int k = first; k < i; ++k) {
                segments[k].x = x;
                segments[k].y = y;
                x += segments[k].width + gap;
            }
            if (alignment == 1)
                segments[i - 1].x = bounds.width - segments[i - 1].width;
            y += height;
            first = i;
            width = segments[i].width + space;
        }
    }
    int x = 0;
    for (int k = first; k < i; ++k) {
        segments[k].x = x;
        segments[k].y = y;
        x += segments[k].width + space;
    }
}

void UITextImageControl::Layout() {
    int tw = 0, th = 0, iw = 0, ih = 0;
    if (!parent)
        return;
    if (normalImage.x != -1 && (flags & 2)) {
        iw = normalImage.width;
        ih = normalImage.height;
    }
    if (text && (flags & 1)) {
        g_pIRender3D->SelectFont(font);
        tw = parent->TextWidth(text);
        th = parent->GlyphWidth(text);
    }
    int w, h, tx, ty, ix, iy;
    if (flags & 0x100) {
        // Overlay: align text and image independently in the same bounds.
        w = iw > tw ? iw : tw;
        if (bounds.width > w)
            w = bounds.width;
        h = ih > th ? ih : th;
        if (bounds.height > h)
            h = bounds.height;
        if (flags & 4)
            tx = ix = 0;
        else if (flags & 0x10) {
            tx = (w - tw) / 2;
            ix = (w - iw) / 2;
        } else {
            tx = w - tw;
            ix = w - iw;
        }
        if (flags & 0x20)
            ty = iy = 0;
        else if (flags & 0x40) {
            ty = (h - th) / 2;
            iy = (h - ih) / 2;
        } else {
            ty = h - th;
            iy = h - ih;
        }
        textX = tx;
        textY = ty;
        imageX = ix;
        imageY = iy;
        SetSize(w, h);
        return;
    }

    // Side by side or stacked, with a five-pixel gap.
    if ((flags & 8) || (flags & 4)) {
        w = iw + tw + 5;
        h = ih > th ? ih : th;
        if (bounds.height > h)
            h = bounds.height;
        if (bounds.width > w)
            w = bounds.width;
        if (flags & 8) {
            tx = w - iw - tw - 5;
            ty = (h - th) / 2;
            ix = w - iw;
            iy = (h - ih) / 2;
        } else {
            tx = iw + 5;
            ty = (h - th) / 2;
            ix = 0;
            iy = (h - ih) / 2;
        }
    } else {
        h = ih + th + 5;
        w = iw > tw ? iw : tw;
        if (bounds.height > h)
            h = bounds.height;
        if (bounds.width > w)
            w = bounds.width;
        if (flags & 0x80) {
            tx = (w - tw) / 2;
            ty = h - ih - th - 5;
            ix = (w - iw) / 2;
            iy = h - ih;
        } else {
            tx = (w - tw) / 2;
            ty = (h - ih - th) / 2 + ih + 5;
            ix = (w - iw) / 2;
            iy = (h - ih - th) / 2;
        }
    }
    textX = tx;
    textY = ty;
    imageX = ix;
    imageY = iy;
    SetSize(w, h);
}

// The font metrics prefix is followed by eight-byte glyph records.
struct WrapGlyph {
    short x, y, width, height;
};

// Each call replaces both the text and the line pointers.
extern char g_wrapBuffer[];
extern char* g_wrapLines[40];

char** WrapText(const char* text, int font, int* measured, int limit) {
    int lines = 0, i = 0, first = 0, used = 0;
    int breakWidth = -1, lastSpace = 0, width = 0, maximum = 0;
    memset(g_wrapLines, 0, sizeof(g_wrapLines));
    g_pIRender3D->SelectFont(font);
    UIFontMetrics* metrics = g_pIRender3D->Font();
    unsigned char ch;
    while ((ch = text[i]) != 0) {
        if (ch == '\n') {
            g_wrapLines[lines++] = g_wrapBuffer + used;
            breakWidth = -1;
            strncpy(g_wrapBuffer + used, text + first, i - first);
            g_wrapBuffer[used + i - first] = 0;
            used += i - first + 1;
            first = i + 1;
            ++i;
            width = 0;
            continue;
        }
        if (ch == '\r') {
            ++i;
            continue;
        }
        if (ch == '\\') {
            if (text[i + 1] == 't') {
                char* end;
                int tab = strtol(text + i + 2, &end, 10);
                if (tab > 0)
                    width = tab;
                i = end - text;
                maximum = width >= maximum ? width : maximum;
                continue;
            }
            if (text[i + 1] == 'b' || text[i + 1] == 'c') {
                i += 2;
                while (text[i] != '|') {
                    if (text[i] <= '\n') {
                        --i;
                        break;
                    }
                    ++i;
                }
                ++i;
                continue;
            }
        } else if (ch == ' ') {
            breakWidth = width;
            lastSpace = i;
            width += metrics->spaceWidth;
            ++i;
            continue;
        }
        ch -= 33;
        if (ch <= 32 || ch >= metrics->field58)
            ch = 0;
        width += ((WrapGlyph*)(metrics + 1))[ch].width + metrics->spacing;
        maximum = width >= maximum ? width : maximum;
        if (width > limit) {
            if (breakWidth >= 0) {
                g_wrapLines[lines++] = g_wrapBuffer + used;
                strncpy(g_wrapBuffer + used, text + first, lastSpace - first);
                g_wrapBuffer[used + lastSpace - first] = 0;
                used += lastSpace - first + 1;
                i = lastSpace;
            } else {
                g_wrapLines[lines++] = g_wrapBuffer + used;
                strncpy(g_wrapBuffer + used, text + first, i - first);
                g_wrapBuffer[used + i - first] = 0;
                used += i - first + 1;
            }
            first = i + 1;
            width = 0;
            breakWidth = -1;
        }
        ++i;
    }
    if (i - first) {
        g_wrapLines[lines++] = g_wrapBuffer + used;
        strncpy(g_wrapBuffer + used, text + first, i - first);
        g_wrapBuffer[used + i - first] = 0;
    }
    g_wrapLines[lines] = 0;
    if (measured)
        *measured = maximum;
    return g_wrapLines;
}
