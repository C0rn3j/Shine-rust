#define SHINE_UI_NOTHROW_CONTROL_DTOR
#include "ui_lists.h"
#undef SHINE_UI_NOTHROW_CONTROL_DTOR
#include "config.h"

// VC6 x86 cdecl: every variadic argument here occupies whole stack words.
typedef char* va_list;
#define va_start(ap, last) (ap = (char*)&last + sizeof(last))
#define va_arg(ap, type) (*(type*)((ap += sizeof(type)) - sizeof(type)))
#define va_end(ap) (ap = 0)

// ShineEng uses these three slots for font selection, line height and cursor drawing.
struct UIListDisplay {
    virtual void Slot00();
    virtual void Slot04();
    virtual void Slot08();
    virtual void Slot0c();
    virtual void SelectFont(int font);
    virtual void Slot14();
    virtual void Slot18();
    virtual void Slot1c();
    virtual void Slot20();
    virtual int GlyphHeight(int ch);
    virtual void Slot28();
    virtual void Slot2c();
    virtual void Slot30();
    virtual void Slot34();
    virtual void Slot38();
    virtual void Slot3c();
    virtual void Slot40();
    virtual void Slot44();
    virtual void Slot48();
    virtual void Slot4c();
    virtual void Slot50();
    virtual void Slot54();
    virtual void Slot58();
    virtual void Slot5c();
    virtual void Slot60();
    virtual void Slot64();
    virtual void Slot68();
    virtual void Slot6c();
    virtual void Slot70();
    virtual void Slot74();
    virtual void Slot78();
    virtual void Slot7c();
    virtual void Slot80();
    virtual void Slot84();
    virtual void Slot88();
    virtual void Slot8c();
    virtual void Slot90();
    virtual void DrawImage(unsigned handle, UIRect* dest, UIRect* src, float* color);
};

extern "C" {
extern UIListDisplay* g_pIRender3D;
extern char g_szEmptyString[];
void* __cdecl AllocateAviObject(unsigned);
unsigned __cdecl strlen(const char*);
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
void* __cdecl memset(void*, int, unsigned);
__declspec(dllimport) char* __cdecl strncpy(char*, const char*, unsigned);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
}
#pragma intrinsic(strlen, strcpy, strcat, memset)

unsigned ResolveImage(UIImageDescriptor* image);
bool PointInRectangle(int x, int y, const UIRect* rect);

static inline void CopyColor(float* dst, const float* src) {
    dst[0] = src[0];
    dst[1] = src[1];
    dst[2] = src[2];
    dst[3] = src[3];
}

static inline void SetGray(float* dst, float gray) {
    dst[0] = gray;
    dst[1] = gray;
    dst[2] = gray;
    dst[3] = 1;
}

#define SetSource(image, sx, sy, w, h) \
    do { (image).x = (sx); (image).y = (sy); (image).width = (w); (image).height = (h); } while (0)
#define SetRect(rect, dx, dy, w, h) \
    do { (rect).x = (dx); (rect).y = (dy); (rect).width = (w); (rect).height = (h); } while (0)

// UITextEdit stores its current byte length in field524.
void UITextEdit::PointerDown(int, int, int) {
    if (onPress)
        onPress();
}

void UITextEdit::Key(int key, int) {
    if (key == 1002) {
        if (caret > 0) {
            --caret;
            UpdateViewport();
        }
    } else if (key == 1003) {
        if (caret < field524) {
            ++caret;
            UpdateViewport();
        }
    } else if (key == 8) {
        if (caret > 0) {
            for (int i = caret - 1; i < 255; ++i)
                if (i < field524)
                    text[i] = text[i + 1];
                else
                    text[i] = 0;
            --caret;
            --field524;
            UpdateViewport();
        }
    } else if (key == 1009) {
        if (caret < field524) {
            for (int i = caret; i < 255; ++i)
                if (i < field524)
                    text[i] = text[i + 1];
                else
                    text[i] = 0;
            --field524;
            UpdateViewport();
        }
    } else if (key >= 32 && key <= 255 && parent && caret < 254) {
        text[caret] = parent->Translate(key);
        if (caret == field524) {
            ++caret;
            ++field524;
        } else
            ++caret;
        UpdateViewport();
    }
    if (onKey)
        onKey(key);
}

void UITextEdit::SetPosition(int x, int y) { UIControl::SetPosition(x, y); }
void UITextEdit::SetSize(int w, int h) { UIControl::SetSize(w, h); }

int UITextEdit::FindEnd(int first) {
    char glyph[2];
    int width = 0;
    glyph[1] = 0;
    if (!g_pIRender3D)
        return 0;
    g_pIRender3D->SelectFont(2);
    int i;
    for (i = first; i < field524; ++i) {
        if (parent) {
            glyph[0] = text[i];
            width += parent->TextWidth(glyph);
            int available = bounds.width;
            if (width >= available - 2 * textX - parent->TextWidth(glyph))
                break;
        }
    }
    return i;
}

void UITextEdit::UpdateViewport() {
    if (!g_pIRender3D)
        return;
    g_pIRender3D->SelectFont(2);
    textX = 4;
    if (parent) {
        int h = bounds.height;
        textY = (h - parent->GlyphWidth("0")) / 2;
        caretRect.y = textY;
        caretRect.height = parent->GlyphWidth("0") + 1;
    } else
        textY = 0;
    if (caret < start) {
        start -= 4;
        if (start < 0)
            start = 0;
        end = FindEnd(start);
    } else if (caret > end) {
        if (caret <= FindEnd(start))
            end = FindEnd(start);
        else {
            start += 4;
            if (start > field524)
                start = field524 - 2;
            end = FindEnd(start);
        }
    } else
        end = FindEnd(start);
    int x = textX;
    char glyph[2];
    glyph[1] = 0;
    if (parent) {
        int i;
        for (i = start; i <= end; ++i) {
            glyph[0] = text[i];
            int width = parent->TextWidth(glyph);
            if (i == caret)
                break;
            x += width;
        }
        caretRect.x = x;
        caretRect.width = 2;
        // The original loop includes index 255.
        for (i = start; i <= 255; ++i)
            if (i <= end)
                visibleText[i - start] = text[i];
            else
                visibleText[i - start] = 0;
    }
}

void UITextEdit::SetSupplemental(const char* value) {
    memset(supplemental, 0, sizeof(supplemental));
    strcpy(supplemental, value);
}

void UITextEdit::SetText(const char* value) {
    memset(text, 0, sizeof(text));
    memset(visibleText, 0, sizeof(visibleText));
    memset(supplemental, 0, sizeof(supplemental));
    int length = strlen(value);
    if (length > 254)
        length = 254;
    strncpy(text, value, length);
    field524 = strlen(text);
    caret = field524;
    start = 0;
    end = FindEnd(start);
    UpdateViewport();
}

void UITextEdit::Attached() {
    if (onAttach)
        onAttach();
    start = 0;
    end = FindEnd(start);
    caretRect.x = 0;
    UpdateViewport();
}

UIActionButton::UIActionButton(int x, int y, int w, int h, const char* text, int id)
    : UIFramedButton(x, y, w, h, text, id, 1) {}

UIFramedButton::UIFramedButton(int x, int y, int w, int h, const char* value, int id, int type)
    : UITextImageControl(0) {
    // The DLL constructs a separate temporary before initializing the frame.
    UITextImageControl((int)id);
    SetGray(tint, 0);
    SetPosition(x, y);
    SetSize(w, h);
    SetText(value);
    flags |= 0x150;
    Layout();
    command = id;
    style = type;
}

void UIFramedButton::SetTint(const float* rgba) {
    CopyColor(tint, rgba);
    Attached();
}

void UIFramedButton::Update() {
    ResolveImage(&underline.image);
    ResolveImage(&left.image);
    ResolveImage(&right.image);
    ResolveImage(&middle.image);
}

void UIFramedButton::Attached() {
    float down[4], hover[4], normal[4];
    down[0] = 0.7f;
    down[1] = 0.7f;
    down[2] = 1;
    down[3] = 1;
    hover[0] = hover[1] = hover[2] = hover[3] = 1;
    normal[0] = normal[1] = normal[2] = normal[3] = 0.8f;
    SetColors(normal, hover, down);
    SetSource(underline.image, 0, 0, 4, 4);
    CopyColor(underline.image.color, tint);
    SetRect(underline.rect, 6, bounds.height - 5, bounds.width - 12, 1);
    strcpy(underline.image.name, "White");
    ResolveImage(&underline.image);
    if (style) {
        SetSource(left.image, 14, 3, 4, 21);
        CopyColor(left.image.color, tint);
        SetRect(left.rect, 0, 0, 4, 21);
        strcpy(left.image.name, "Window");
        SetSource(right.image, 22, 3, 4, 21);
        SetRect(right.rect, bounds.width - 4, 0, 4, 21);
        SetGray(right.image.color, 0);
        strcpy(right.image.name, "Window");
        SetSource(middle.image, 19, 3, 1, 21);
        middle.rect.x = left.rect.x + left.image.width;
        middle.rect.y = left.rect.y;
        middle.rect.width = right.rect.x - middle.rect.x;
        middle.rect.height = 21;
        CopyColor(middle.image.color, tint);
        strcpy(middle.image.name, "Window");
    } else {
        SetSource(left.image, 1, 3, 4, 21);
        CopyColor(left.image.color, tint);
        SetRect(left.rect, 0, 0, 4, 21);
        strcpy(left.image.name, "Window");
        SetSource(right.image, 9, 3, 4, 21);
        right.rect.width = 4;
        right.rect.x = bounds.width - right.rect.width;
        right.rect.y = 0;
        right.rect.height = 21;
        CopyColor(right.image.color, tint);
        strcpy(right.image.name, "Window");
        SetSource(middle.image, 6, 3, 1, 21);
        middle.rect.x = left.rect.x + left.image.width;
        middle.rect.y = left.rect.y;
        middle.rect.width = right.rect.x - middle.rect.x;
        middle.rect.height = 21;
        CopyColor(middle.image.color, tint);
        strcpy(middle.image.name, "Window");
    }
    ResolveImage(&left.image);
    ResolveImage(&right.image);
    ResolveImage(&middle.image);
    UITextImageControl::Attached();
}

void UIFramedButton::Draw() {
    UIColor4 drawColor = tint;
    float* rgba = &drawColor.r;
    if (parent && visible) {
        if (focused && parent->IsActive()) {
            UpdatePulse();
            underline.image.color[3] = pulse;
            parent->DrawChildRect(parentSlot, &underline.rect, &underline.image);
        }
        parent->DrawChildRect(parentSlot, &middle.rect, &middle.image);
        parent->DrawChildRect(parentSlot, &left.rect, &left.image);
        parent->DrawChildRect(parentSlot, &right.rect, &right.image);
        if (flags & 1) {
            if (state & 1) {
                UpdatePulse();
                rgba[3] = pulse;
            }
            if (style)
                parent->DrawChildText(parentSlot, textX, textY, rgba, text, 3, false, 1, 1);
            else
                parent->DrawChildText(parentSlot, textX, textY, rgba, text, 2, true, 1, 1);
        }
    }
}

void UIFramedButton::SetSize(int w, int h) {
    if (w < 51)
        w = 51;
    if (h < 19)
        h = 21;
    UIControl::SetSize(w, h);
}

UIFramedTextEdit::UIFramedTextEdit(int x, int y, int w, int h, const char* value) {
    SetPosition(x, y);
    SetSize(w, h);
    SetText(value);
}

void UIFramedTextEdit::Update() {
    ResolveImage(&outer.image);
    ResolveImage(&inner.image);
    UITextEdit::Update();
}

void UIFramedTextEdit::Draw() {
    if (parent && visible) {
        parent->DrawChildRect(parentSlot, &outer.rect, &outer.image);
        parent->DrawChildRect(parentSlot, &inner.rect, &inner.image);
        if (focused)
            parent->DrawChildRect(parentSlot, &caretRect, &cursor);
        UITextEdit::Draw();
    }
}

void UIFramedTextEdit::Attached() {
    UITextEdit::Attached();
    UIImageDescriptor blank;
    blank.SetColor(0);
    strcpy(blank.name, "White");
    SetBackground(&blank);
    strcpy(outer.image.name, "White");
    strcpy(inner.image.name, "White");
    strcpy(decoration.image.name, "Window");
    SetSource(outer.image, 0, 0, 16, 16);
    SetGray(outer.image.color, 0);
    SetSource(inner.image, 0, 0, 16, 16);
    SetGray(inner.image.color, 1);
    SetRect(outer.rect, 0, 0, bounds.width, bounds.height);
    SetRect(inner.rect, 1, 1, bounds.width - 2, bounds.height - 2);
    ResolveImage(&outer.image);
    ResolveImage(&inner.image);
    ResolveImage(&decoration.image);
}

void UIFramedTextEdit::SetSize(int w, int h) {
    UITextEdit::SetSize(w, h);
    SetRect(outer.rect, 0, 0, w, h);
    SetRect(inner.rect, 1, 1, w - 2, h - 2);
}

UIHorizontalBar::UIHorizontalBar(int x, int y, int w, int high) : UIScrollbar(1) {
    SetPosition(x, y);
    SetSize(w, 14);
    SetRange(0, high);
    trackWidth = w - 30;
    trackHeight = 12;
    trackX = 14;
    trackY = 0;
}

void UIHorizontalBar::Attached() {
    float* color = track.image.color;
    color[0] = color[1] = color[2] = color[3] = 1;
    strcpy(track.image.name, "Window");
    SetSource(track.image, 16, 26, 2, 14);
    track.rect.x = 14;
    track.rect.y = 0;
    track.rect.height = 14;
    track.rect.width = bounds.width - 28;
    SetGray(track.image.color, 0);
    ResolveImage(&track.image);
    strcpy(leading.image.name, "Window");
    SetSource(leading.image, 1, 26, 14, 14);
    ResolveImage(&leading.image);
    SetRect(leading.rect, 0, 0, 14, leading.image.height);
    SetGray(leading.image.color, 0);
    strcpy(trailing.image.name, "Window");
    SetSource(trailing.image, 31, 26, 14, 14);
    ResolveImage(&trailing.image);
    SetRect(trailing.rect, bounds.width - trailing.image.width, 0, 14, trailing.image.height);
    SetGray(trailing.image.color, 0);
    SetSource(thumbImage, 18, 28, 10, 10);
    SetGray(thumbImage.color, 0);
    strcpy(thumbImage.name, "Window");
    ResolveImage(&thumbImage);
    thumb.width = 12;
    thumb.height = 12;
}

void UIHorizontalBar::Update() {
    ResolveImage(&track.image);
    ResolveImage(&leading.image);
    ResolveImage(&trailing.image);
    ResolveImage(&thumbImage);
}

void UIHorizontalBar::Draw() {
    if (parent && visible) {
        parent->DrawChildRect(parentSlot, &track.rect, &track.image);
        parent->DrawChildRect(parentSlot, &leading.rect, &leading.image);
        parent->DrawChildRect(parentSlot, &trailing.rect, &trailing.image);
        if (hovering) {
            UpdatePulse();
            thumbImage.color[3] = pulse;
        } else
            thumbImage.color[3] = 1;
        parent->DrawChildImage(parentSlot, thumb.x + 2, thumb.y + 2, &thumbImage);
    }
}

void UICursorManager::Update() {
    for (int i = 0; i < count; ++i) {
        ResolveImage(&images[i]);
        ResolveImage(&shadows[i]);
    }
}

UICursorManager::UICursorManager() {
    UIImageDescriptor image, shadow;
    SetSource(image, 73, 3, 12, 18);
    SetGray(image.color, 1);
    strcpy(image.name, "Cursor");
    ResolveImage(&image);
    SetSource(extra, 229, 24, 12, 18);
    float* color = extra.color;
    color[0] = color[1] = color[2] = color[3] = 1;
    strcpy(extra.name, "White");
    ResolveImage(&extra);
    SetSource(shadow, 0, 0, 1, 1);
    SetGray(shadow.color, 0);
    shadow.color[3] = 0.6f;
    strcpy(shadow.name, "CursorShadow");
    ResolveImage(&shadow);
    trail = false;
    for (int i = 0; i < 5; ++i)
        trailX[i] = trailY[i] = -1;
    current = 0;
    count = 0;
    Add(&image, &shadow);
}

void UICursorManager::Add(const UIImageDescriptor* image, const UIImageDescriptor* shadow) {
    CopyColor(images[count].color, image->color);
    images[count].x = image->x;
    images[count].y = image->y;
    images[count].width = image->width;
    images[count].height = image->height;
    strcpy(images[count].name, image->name);
    ResolveImage(&images[count]);
    CopyColor(shadows[count].color, shadow->color);
    shadows[count].x = shadow->x;
    shadows[count].y = shadow->y;
    shadows[count].width = shadow->width;
    shadows[count].height = shadow->height;
    strcpy(shadows[count].name, shadow->name);
    ResolveImage(&shadows[count]);
    ++count;
}

void UICursorManager::Move(int newX, int newY) {
    if (trail && trailX[0] != x && trailY[0] != y) {
        for (int i = 4; i > 0; --i) {
            trailX[i] = trailX[i - 1];
            trailY[i] = trailY[i - 1];
            trailAlpha[i] = 0.9 - i / 4;
        }
        trailX[0] = x;
        trailY[0] = y;
        trailAlpha[0] = 0.9f;
    }
    x = newX;
    y = newY;
}

void UICursorManager::Draw() {
    UIRect dest, src;
    dest.x = x;
    dest.y = y;
    dest.width = src.width = images[current].width;
    dest.height = src.height = images[current].height;
    src.x = images[current].x;
    src.y = images[current].y;
    g_pIRender3D->DrawImage(images[current].handle, &dest, &src, images[current].color);
}

UITextListBar::UITextListBar(int x, int y, int w, int h, UITextList* list) : UIScrollbar(2) {
    owner = list;
    SetPosition(x, y);
    SetSize(w, h);
    trackWidth = w;
    trackHeight = h - 30;
    trackX = 0;
    trackY = 14;
}

void UITextListBar::SetValue(int next) {
    if (next >= minimum && next <= maximum && next != value) {
        value = next;
        UpdateThumb();
        static_cast<UITextList*>(owner)->SetStart(next);
        if (onChange)
            onChange();
    }
}

void UITextListBar::Update() {
    ResolveImage(&track.image);
    ResolveImage(&leading.image);
    ResolveImage(&trailing.image);
    ResolveImage(&thumbImage);
    ResolveImage(&backing.image);
}

void UITextListBar::Attached() {
    track.image.SetColor(1);
    strcpy(track.image.name, "Window");
    SetSource(track.image, 46, 41, 14, 2);
    track.rect.x = 0;
    track.rect.height = bounds.height - 28;
    track.rect.y = 14;
    track.rect.width = track.image.width;
    SetGray(track.image.color, 0);
    backing.image.SetColor(1);
    strcpy(backing.image.name, "White");
    SetSource(backing.image, 0, 0, 16, 16);
    backing.rect.x = 0;
    backing.rect.y = 0;
    backing.rect.height = bounds.height;
    backing.rect.width = track.image.width;
    SetGray(backing.image.color, 1);
    strcpy(leading.image.name, "Window");
    SetSource(leading.image, 46, 26, 14, 14);
    leading.rect.x = 0;
    leading.rect.y = 0;
    leading.rect.height = 14;
    leading.rect.width = 14;
    SetGray(leading.image.color, 0);
    strcpy(trailing.image.name, "Window");
    SetSource(trailing.image, 46, 56, 14, 14);
    trailing.rect.x = 0;
    trailing.rect.y = bounds.height - 14;
    trailing.rect.height = 14;
    trailing.rect.width = 14;
    SetGray(trailing.image.color, 0);
    SetSource(thumbImage, 18, 28, 10, 10);
    SetGray(thumbImage.color, 0);
    strcpy(thumbImage.name, "Window");
    ResolveImage(&track.image);
    ResolveImage(&leading.image);
    ResolveImage(&trailing.image);
    ResolveImage(&thumbImage);
    thumb.width = 12;
    thumb.height = 12;
}

void UITextListBar::Draw() {
    if (parent && visible) {
        parent->DrawChildRect(parentSlot, &backing.rect, &backing.image);
        parent->DrawChildRect(parentSlot, &track.rect, &track.image);
        parent->DrawChildRect(parentSlot, &leading.rect, &leading.image);
        parent->DrawChildRect(parentSlot, &trailing.rect, &trailing.image);
        if (hovering) {
            UpdatePulse();
            thumbImage.color[3] = pulse;
        } else
            thumbImage.color[3] = 1;
        parent->DrawChildImage(parentSlot, thumb.x + 2, thumb.y + 2, &thumbImage);
    }
}

UIColumnBar::UIColumnBar(int x, int y, int w, int h, UIMultiColumnList* list) : UIScrollbar(2) {
    owner = list;
    SetPosition(x, y);
    SetSize(w, h);
    trackWidth = w;
    trackHeight = h - 30;
    trackX = 0;
    trackY = 14;
}

void UIColumnBar::SetValue(int next) {
    if (next >= minimum && next <= maximum && next != value) {
        value = next;
        UpdateThumb();
        static_cast<UIMultiColumnList*>(owner)->SetStart(next);
        if (onChange)
            onChange();
    }
}

void UIColumnBar::SetSize(int, int h) {
    UIScrollbar::SetSize(14, h);
    trackWidth = 14;
    trackHeight = h - 30;
    trackX = 0;
    trackY = 14;
    Attached();
}

// The binding methods operate on the engine's object table at 1033dd28.
struct UIInputManager {
    void RemoveKey(int key);
    void BindKey(int key, int flags, char* name, float argument, char* alternate);
};
extern UIInputManager g_uiInput;
extern ShineArray g_inputKeyBindings;
extern CConfigFile* g_pConfigIni;

struct UIInputBinding {
    int key, fields04[3];
    const char* alternate;
    int action;
};

// Local view of the interned name used by the profile and UI units.
struct UINameHandle {
    int index;
    UINameHandle(const char*, int);
    ~UINameHandle() {}
    const char* Text() const {
        return ((char**)NameTable::entries.data)[index] + 12;
    }
};

struct UILocalizedText {
    int fields00[3];
    const char* text;
};

static inline const char* Localized(UINameHandle name) {
    UILocalizedText* entry;
    if (name.index < Localization::overrides.count &&
        (entry = ((UILocalizedText**)Localization::overrides.data)[name.index]) != 0)
        return entry->text;
    return name.Text();
}

UIKeyBindingControl::UIKeyBindingControl(int x, int y, int h, const UIBinding* binding,
                                         const char* caption, const char* ending, const char* alt) {
    primary = secondary = special = 0;
    hovering = false;
    strcpy(display, g_szEmptyString);
    SetPosition(x, y);
    SetSize(0, h);
    captureKeys = true;
    action = binding->action;
    if (binding->name) {
        name = (char*)AllocateAviObject(strlen(binding->name) + 1);
        strcpy(name, binding->name);
    } else {
        name = (char*)AllocateAviObject(strlen(alt) + 1);
        strcpy(name, alt);
    }
    strcpy(label, caption);
    strcpy(suffix, ending);
    memset(alternate, 0, sizeof(alternate));
    if (alt)
        strcpy(alternate, alt);
}

bool UIKeyBindingControl::CanFocus() { return true; }

UIKeyBindingControl::~UIKeyBindingControl() {
    if (name)
        delete name;
}

void UIKeyBindingControl::Draw() {
    if (parent && visible) {
        float color[4];
        SetGray(color, 0);
        if (hovering) {
            UpdatePulse();
            color[3] = pulse;
        }
        int h = bounds.height;
        parent->DrawChildText(parentSlot, 4, (h - parent->GlyphWidth("0")) / 2,
                              color, label, 2, true, 1, 1);
        parent->DrawChildImage(parentSlot, 140, 0, &border);
        parent->DrawChildImage(parentSlot, 141, 1, &background);
        h = bounds.height;
        parent->DrawChildText(parentSlot, 145, (h - parent->GlyphWidth("0")) / 2,
                              color, display, 2, true, 1, 1);
        parent->DrawChildImage(parentSlot, 151 + border.width, 1, &clearButton);
    }
    UIControl::Draw();
}

void UIKeyBindingControl::PointerDown(int x, int, int button) {
    int left = border.width + 151;
    if (x >= left && x <= left + clearButton.width) {
        if (primary) {
            g_uiInput.RemoveKey(primary);
            primary = 0;
            if (onChange)
                onChange(0);
        }
        if (secondary) {
            g_uiInput.RemoveKey(secondary);
            secondary = 0;
            if (onChange)
                onChange(0);
        }
        if (special) {
            g_uiInput.RemoveKey(special);
            special = 0;
            if (onChange)
                onChange(0);
        }
    } else if (idle) {
        strcpy(display, Localized(UINameHandle("PrBut", 0)));
        idle = false;
    } else {
        switch (button) {
        case 0: AddKey(1027, true); break;
        case 1: AddKey(1028, true); break;
        case 2: AddKey(1029, true); break;
        case 1031: AddKey(1031, true); break;
        case 1032: AddKey(1032, true); break;
        }
        idle = true;
    }
}

void UIKeyBindingControl::Key(int key, int) {
    if (!idle && key != '[' && key != ']') {
        AddKey(key, true);
        idle = true;
    }
}

void UIKeyBindingControl::PointerEnter() { hovering = true; }
void UIKeyBindingControl::PointerLeave() { hovering = false; }

void UIKeyBindingControl::Update() {
    ResolveImage(&border);
    ResolveImage(&background);
    ResolveImage(&clearButton);
}

void UIKeyBindingControl::Attached() {
    if (onAttach)
        onAttach();
    if (g_pIRender3D) {
        g_pIRender3D->SelectFont(2);
        int height = bounds.height;
        SetSize(parent->TextWidth("Mouse middle or Mouse middle") + 190, height);
        idle = true;
        SetGray(border.color, 0);
        SetSource(border, 0, 0, bounds.width - 170, bounds.height);
        strcpy(border.name, "White");
        ResolveImage(&border);
        SetGray(background.color, 1);
        SetSource(background, 1, 1, bounds.width - 172, bounds.height - 2);
        strcpy(background.name, "White");
        ResolveImage(&background);
        strcpy(clearButton.name, "Window");
        SetSource(clearButton, 46, 56, 14, 14);
        SetGray(clearButton.color, 0);
        ResolveImage(&clearButton);
        LoadBindings();
    }
}

void UIKeyBindingControl::LoadBindings() {
    primary = 0;
    secondary = 0;
    special = 0;
    for (int i = 0; i < g_inputKeyBindings.count; ++i) {
        UIInputBinding* binding = ((UIInputBinding**)g_inputKeyBindings.data)[i];
        if (binding && binding->action == action &&
            (!*alternate || !_stricmp(alternate, binding->alternate)))
            AddKey(((UIInputBinding**)g_inputKeyBindings.data)[i]->key, false);
    }
    RefreshText();
}

void UIKeyBindingControl::SetFocus(bool active) {
    focused = active;
    if (!active) {
        RefreshText();
        idle = true;
    }
}

void UIKeyBindingControl::AddKey(int key, bool bind) {
    if (key == 1031 || key == 1032) {
        special = key;
        RefreshText();
        if (bind)
            RegisterKey(key);
    } else {
        if (primary) {
            if (secondary) {
                g_uiInput.RemoveKey(secondary);
                primary = key;
                secondary = 0;
            } else
                secondary = key;
        } else
            primary = key;
        if (primary == secondary)
            secondary = 0;
        RefreshText();
        if (bind)
            RegisterKey(key);
    }
}

// Both name lookups reuse the same single-character fallback.
extern char g_keyCharacter[2];

const char* KeyConfigName(int key) {
    switch (key) {
    case 27: return "Esc";
    case 10: return "Enter";
    case 9: return "Tab";
    case 8: return "BACKSPACE";
    case 32: return "Space";
    case 1000: return "UpArrow";
    case 1001: return "DownArrow";
    case 1002: return "LeftArrow";
    case 1003: return "RightArrow";
    case 1004: return "PgUp";
    case 1005: return "PgDn";
    case 1006: return "Home";
    case 1007: return "END";
    case 1008: return "Ins";
    case 1009: return "Delete";
    case 1010: return "Ctrl";
    case 1011: return "Alt";
    case 1012: return "Shift";
    case 1013: return "F1";
    case 1014: return "F2";
    case 1030: return "Pause";
    case 1031: return "PistolFire";
    case 1032: return "PistolSelect";
    case 1027: return "MouseButL";
    case 1029: return "MouseButR";
    case 1028: return "MouseButM";
    case 1033: return "mousewheelup";
    case 1034: return "mousewheeldown";
    case 1015: return "F3";
    case 1016: return "F4";
    case 1017: return "F5";
    case 1018: return "F6";
    case 1019: return "F7";
    case 1020: return "F8";
    case 1021: return "F9";
    case 1022: return "F10";
    case 1023: return "F11";
    case 1024: return "F12";
    }
    g_keyCharacter[0] = (char)key;
    g_keyCharacter[1] = 0;
    return g_keyCharacter;
}

const char* KeyDisplayName(int key) {
    switch (key) {
    case 27: return "Escape";
    case 10: return "Enter";
    case 9: return "Tab";
    case 8: return "Backspace";
    case 32: return "Space";
    case 1000: return "Up Arrow";
    case 1001: return "Down Arrow";
    case 1002: return "Left Arrow";
    case 1003: return "Right Arrow";
    case 1004: return "Page Up";
    case 1005: return "Page Down";
    case 1006: return "Home";
    case 1007: return "End";
    case 1008: return "Ins";
    case 1009: return "Delete";
    case 1010: return "CTRL";
    case 1011: return "ALT";
    case 1012: return "SHIFT";
    case 1013: return "F1";
    case 1014: return "F2";
    case 1030: return "Pause";
    case 1031: return "GS Fire";
    case 1032: return "GS Select";
    case 1027: return "Mouse left";
    case 1025:
    case 1026: return g_szEmptyString;
    case 1029: return "Mouse right";
    case 1028: return "Mouse middle";
    case 1033: return "Wheel up";
    case 1034: return "Wheel down";
    case 1015: return "F3";
    case 1016: return "F4";
    case 1017: return "F5";
    case 1018: return "F6";
    case 1019: return "F7";
    case 1020: return "F8";
    case 1021: return "F9";
    case 1022: return "F10";
    case 1023: return "F11";
    case 1024: return "F12";
    }
    g_keyCharacter[0] = (char)key;
    g_keyCharacter[1] = 0;
    return g_keyCharacter;
}

void UIKeyBindingControl::RefreshText() {
    if (secondary && secondary != 1025 && secondary != 1026) {
        char a[20], b[20];
        strcpy(a, KeyDisplayName(primary));
        strcpy(b, KeyDisplayName(secondary));
        sprintf(display, "%s %s %s", a, Localized(UINameHandle("or", 0)), b);
    } else
        sprintf(display, "%s", KeyDisplayName(primary));
    if (special) {
        strcat(display, " ");
        strcat(display, Localized(UINameHandle("or", 0)));
        strcat(display, " ");
        strcat(display, KeyDisplayName(special));
    }
}

void UIKeyBindingControl::WriteConfig() {
    char value[256];
    if (primary && primary != 1025 && primary != 1026) {
        if (!*alternate)
            sprintf(value, "%s%s", name, suffix);
        else
            sprintf(value, "%s%s", alternate, suffix);
        g_pConfigIni->SetString("Input", KeyConfigName(primary), value);
    }
    if (secondary && secondary != 1025 && secondary != 1026) {
        if (!*alternate)
            sprintf(value, "%s%s", name, suffix);
        else
            sprintf(value, "%s%s", alternate, suffix);
        g_pConfigIni->SetString("Input", KeyConfigName(secondary), value);
    }
    if (special) {
        if (!*alternate)
            sprintf(value, "%s%s", name, suffix);
        else
            sprintf(value, "%s%s", alternate, suffix);
        g_pConfigIni->SetString("Input", KeyConfigName(special), value);
    }
}

void UIKeyBindingControl::RegisterKey(int key) {
    g_uiInput.RemoveKey(key);
    g_uiInput.BindKey(key, 0, name, 0, alternate);
    if (onChange)
        onChange(key);
}

UIChoiceControl::UIChoiceControl(int x, int y, int w, int mode) {
    SetPosition(x, y);
    SetSize(w, 0);
    if (mode == 1) {
        Append(Localized(UINameHandle("Yes", 0)));
        Append(Localized(UINameHandle("No", 0)));
    }
}

UIChoiceControl::~UIChoiceControl() {
    for (int i = 0; i < count; ++i) {
        if (items[i]) {
            if (items[i]->text)
                delete items[i]->text;
            delete items[i];
        }
    }
}

void UIChoiceControl::Draw() {
    if (parent && visible) {
        for (int i = 0; i < count; ++i) {
            if (i == selected) {
                checked.color[3] = 1;
                parent->DrawChildImage(parentSlot, items[i]->imageX, items[i]->imageY, &checked);
                float color[4] = {0, 0, 0, 1};
                parent->DrawChildText(parentSlot, items[i]->textX, items[i]->textY,
                                      color, items[i]->text, 2, true, 1, 1);
            } else if (i == hovered) {
                UpdatePulse();
                parent->DrawChildImage(parentSlot, items[i]->imageX, items[i]->imageY, &hover);
                UIColor4 color(0, 0, 0, pulse);
                parent->DrawChildText(parentSlot, items[i]->textX, items[i]->textY,
                                      color, items[i]->text, 2, true, 1, 1);
            } else {
                parent->DrawChildImage(parentSlot, items[i]->imageX, items[i]->imageY, &normal);
                float color[4] = {0, 0, 0, 1};
                parent->DrawChildText(parentSlot, items[i]->textX, items[i]->textY,
                                      color, items[i]->text, 2, true, 1, 1);
            }
        }
    }
}

void UIChoiceControl::PointerDown(int x, int y, int) {
    for (int i = 0; i < count; ++i)
        if (PointInRectangle(x, y, &items[i]->rect)) {
            selected = i;
            if (onChange)
                onChange();
        }
}

void UIChoiceControl::PointerMove(int x, int y) {
    for (int i = 0; i < count; ++i)
        if (PointInRectangle(x, y, &items[i]->rect))
            hovered = i;
}

// The linker folded this empty callback with other two-argument methods.
void UIControl::PointerMove(int, int) {}

void UIChoiceControl::PointerLeave() {
    hovering = false;
    hovered = -1;
}

void UIChoiceControl::Update() {
    ResolveImage(&hover);
    ResolveImage(&normal);
    ResolveImage(&checked);
}

void UIChoiceControl::Attached() {
    normal.x = hover.x = 27;
    normal.y = hover.y = 3;
    normal.width = hover.width = 10;
    normal.height = hover.height = 13;
    strcpy(normal.name, "Window");
    strcpy(hover.name, "Window");
    ResolveImage(&hover);
    ResolveImage(&normal);
    SetSource(checked, 38, 3, 10, 13);
    strcpy(checked.name, "Window");
    SetGray(normal.color, 0);
    UIColor4 color = *reinterpret_cast<UIColor4*>(normal.color);
    CopyColor(hover.color, color);
    UIColor4 active = *reinterpret_cast<UIColor4*>(hover.color);
    CopyColor(checked.color, active);
    ResolveImage(&checked);
    if (onAttach)
        onAttach();
    Layout();
    hovered = -1;
}

void UIChoiceControl::Layout() {
    int x = 0, y = 0, imageY = 0, textY = 0, height;
    if (parent) {
        g_pIRender3D->SelectFont(2);
        if (normal.height > parent->GlyphWidth("0")) {
            height = normal.height;
            textY = (normal.height - parent->GlyphWidth("0")) / 2 + 3;
        } else {
            height = parent->GlyphWidth("0");
            imageY = (parent->GlyphWidth("0") - normal.height) / 2;
        }
        if (height > bounds.height)
            SetSize(bounds.width, height);
        for (int i = 0; i < count; ++i) {
            int width = bounds.width;
            if (parent->TextWidth(items[i]->text) + normal.width + 5 + x > width) {
                y += height + 2;
                if (y > bounds.height)
                    SetSize(bounds.width, y + height);
                x = 0;
            }
            items[i]->imageX = x;
            items[i]->imageY = y + imageY;
            items[i]->rect.x = x;
            items[i]->rect.y = y;
            x += normal.width + 5;
            items[i]->textX = x;
            x += parent->TextWidth(items[i]->text);
            items[i]->textY = y + textY;
            items[i]->rect.width = x - items[i]->rect.x;
            items[i]->rect.height = height;
            x += 10;
        }
    }
}

void UIChoiceControl::Append(const char* text) {
    items[count] = new UIChoiceItem;
    items[count]->text = (char*)AllocateAviObject(strlen(text) + 1);
    strcpy(items[count]->text, text);
    ++count;
    Layout();
}

inline void* UITextListBar::operator new(unsigned size) {
    void* memory = g_pMemoryAllocator->Allocate(size, (unsigned)"new CMessageReceiver");
    memset(memory, 0, size);
    return memory;
}

inline void* UIColumnBar::operator new(unsigned size) {
    void* memory = g_pMemoryAllocator->Allocate(size, (unsigned)"new CMessageReceiver");
    memset(memory, 0, size);
    return memory;
}

UITextList::UITextList(int x, int y, int w, int h) {
    bar = new UITextListBar(x + w - 1, y, 20, h, this);
    selected = 0;
    hovered = 0;
    field16c = false;
    SetGray(pressedColor, 0);
    SetGray(normalColor, 0);
    SetGray(hoverColor, 0);
    SetSize(w, h);
    SetPosition(x, y);
}

void UITextList::Show() { visible = true; }

void UITextList::Hide() {
    visible = false;
    bar->Hide();
}

void UITextList::SetStart(int index) {
    first = index;
    end = first + visibleRows;
}

void UITextList::Detached() { bar->Detach(); }

// The original releases the two backing stores before member destruction.
static inline void ReleaseArray(ShineArray& array) {
    if (array.data) {
        g_pMemoryAllocator->Free(array.data);
        array.data = 0;
    }
    array.count = array.capacity = 0;
}

UITextList::~UITextList() {
    ReleaseArray(lines);
    ReleaseArray(colors);
}

void UITextList::Clear() {
    selected = 0;
    end = 0;
    for (int i = 0; i < lines.Count(); ++i)
        delete lines[i];
    ReleaseArray(lines);
    bar->Hide();
}

void UITextList::Draw() {
    if (parent && visible) {
        UIControl::Draw();
        border.width = bounds.width;
        border.height = bounds.height;
        background.width = bounds.width - 2;
        background.height = bounds.height - 2;
        parent->DrawChildImage(parentSlot, 0, 0, &border);
        parent->DrawChildImage(parentSlot, 1, 1, &background);
        for (int i = first; i < end; ++i) {
            if (i == selected) {
                parent->DrawChildImage(parentSlot, 2, (i - first) * lineHeight + 1, &highlight);
                if (pressed)
                    parent->DrawChildText(parentSlot, 2, (i - first) * lineHeight + 1,
                                          colors[i].pressed, lines[i], 2, false, 1, 1);
            }
            if (i == hovered) {
                UpdatePulse();
                colors[i].hover[3] = pulse;
                parent->DrawChildText(parentSlot, 2, (i - first) * lineHeight + 1,
                                      colors[i].hover, lines[i], 2, false, 1, 1);
            } else
                parent->DrawChildText(parentSlot, 2, (i - first) * lineHeight + 1,
                                      colors[i].normal, lines[i], 2, false, 1, 1);
        }
    }
}

void UITextList::SetColors(const float* normal, const float* hover, const float* down) {
    CopyColor(normalColor, normal);
    CopyColor(hoverColor, hover);
    CopyColor(pressedColor, down);
}

void UITextList::PointerDown(int, int y, int) {
    int row = y / lineHeight;
    if (row < lines.count)
        selected = row + first;
    pressed = true;
    if (onPress)
        onPress();
}

void UITextList::PointerUp(int, int, int) { pressed = false; }
void UITextList::PointerLeave() { pressed = false; }
void UITextList::PointerMove(int, int y) { hovered = y / lineHeight + first; }

void UITextList::SetSize(int w, int h) {
    UIControl::SetSize(w, h);
    border.width = w;
    border.height = h;
    background.width = w - 2;
    background.height = h - 2;
    if (bar) {
        // The second coordinate is the control height in both list classes.
        bar->SetPosition(bounds.x + w - 1, bounds.height);
        bar->SetSize(20, h);
    }
}

void UITextList::SetPosition(int x, int y) {
    UIControl::SetPosition(x, y);
    bar->SetPosition(x + bounds.width - 1, y);
}

void UITextList::Update() {
    ResolveImage(&border);
    ResolveImage(&background);
    ResolveImage(&highlight);
}

void UITextList::Attached() {
    g_pIRender3D->SelectFont(2);
    lineHeight = g_pIRender3D->GlyphHeight('0');
    strcpy(border.name, "White");
    SetSource(border, 0, 0, 16, 16);
    SetGray(border.color, 0);
    ResolveImage(&border);
    strcpy(background.name, "White");
    SetSource(background, 0, 0, 16, 16);
    SetGray(background.color, 1);
    ResolveImage(&background);
    strcpy(highlight.name, "White");
    highlight.x = 0;
    highlight.y = 0;
    SetGray(highlight.color, 0.5f);
    ResolveImage(&highlight);
    highlight.width = bounds.width - 4;
    highlight.height = lineHeight;
    if (onAttach)
        onAttach();
    parent->AddChild(bar);
    visibleRows = bounds.height / lineHeight;
    if (visibleRows < lines.Count()) {
        end = visibleRows;
        first = 0;
        bar->SetRange(0, lines.Count() - visibleRows);
        bar->SetPageStep(1);
        bar->Show();
    } else {
        end = lines.Count();
        first = 0;
    }
}

void UITextList::Append(const char* text) {
    lines.Append(AllocateAviObject(strlen(text) + 1));
    colors.Append(UIRowColors());
    strcpy(lines[lines.count - 1], text);
    CopyColor(colors[lines.count - 1].pressed, pressedColor);
    CopyColor(colors[lines.count - 1].hover, hoverColor);
    CopyColor(colors[lines.count - 1].normal, normalColor);
    if (parent) {
        visibleRows = bounds.height / lineHeight;
        if (visibleRows < lines.Count()) {
            end = visibleRows;
            first = 0;
            bar->SetRange(0, lines.Count() - visibleRows);
            bar->Show();
            bar->SetPageStep(1);
        } else {
            end = lines.Count();
            first = 0;
        }
    }
}

void UITextList::AppendColored(const char* text, const float* down, const float* hover,
                               const float* normal) {
    lines.Append(AllocateAviObject(strlen(text) + 1));
    colors.Append(UIRowColors());
    strcpy(lines[lines.count - 1], text);
    CopyColor(colors[lines.count - 1].pressed, down);
    CopyColor(colors[lines.count - 1].hover, hover);
    CopyColor(colors[lines.count - 1].normal, normal);
    if (parent) {
        visibleRows = bounds.height / lineHeight;
        if (visibleRows < lines.Count()) {
            end = visibleRows;
            first = 0;
            bar->SetRange(0, lines.Count() - visibleRows);
            bar->Show();
            bar->SetPageStep(1);
        } else {
            end = lines.Count();
            first = 0;
        }
    }
}

void UITextList::Select(int index) {
    if (index >= lines.count || index < 0)
        return;
    selected = index;
    if (index < first)
        bar->SetValue(index);
    if (index >= end) {
        if (index + visibleRows >= end)
            bar->SetValue(index - visibleRows + 1);
        else
            bar->SetValue(index);
    }
}

void UIMultiColumnList::SetStart(int index) {
    first = index;
    end = first + visibleRows;
}

void UIMultiColumnList::Detached() { bar->Detach(); }
UIMultiColumnList::~UIMultiColumnList() { Clear(); }

void UIMultiColumnList::SetColors(const float* normal, const float* hover, const float* down) {
    CopyColor(normalColor, normal);
    CopyColor(hoverColor, hover);
    CopyColor(pressedColor, down);
}

void UIMultiColumnList::PointerDown(int, int y, int) {
    int row = y / lineHeight;
    if (row < rows.count)
        selected = row + first;
    pressed = true;
    if (onPress)
        onPress();
}

void UIMultiColumnList::PointerUp(int, int, int) { pressed = false; }
void UIMultiColumnList::PointerLeave() { pressed = false; }
void UIMultiColumnList::PointerMove(int, int y) { hovered = y / lineHeight + first; }

void UIMultiColumnList::SetSize(int w, int h) {
    UIControl::SetSize(w, h);
    border.width = w;
    border.height = h;
    background.width = w - 2;
    background.height = h - 2;
    if (bar) {
        bar->SetPosition(bounds.x + w, bounds.height);
        bar->SetSize(20, h);
    }
}

void UIMultiColumnList::Update() {
    ResolveImage(&border);
    ResolveImage(&background);
    ResolveImage(&highlight);
}

void UIMultiColumnList::Attached() {
    g_pIRender3D->SelectFont(2);
    lineHeight = g_pIRender3D->GlyphHeight('0');
    strcpy(border.name, "White");
    SetSource(border, 0, 0, 16, 16);
    SetGray(border.color, 0);
    strcpy(background.name, "White");
    SetSource(background, 0, 0, 16, 16);
    SetGray(background.color, 1);
    strcpy(highlight.name, "White");
    highlight.x = 0;
    highlight.y = 0;
    SetGray(highlight.color, 0.5f);
    highlight.width = bounds.width - 4;
    highlight.height = lineHeight;
    if (onAttach)
        onAttach();
    parent->AddChild(bar);
    visibleRows = bounds.height / lineHeight;
    if (visibleRows < rows.Count()) {
        end = visibleRows;
        first = 0;
        bar->SetRange(0, rows.Count() - visibleRows);
        bar->SetPageStep(1);
        bar->Show();
    } else {
        end = rows.Count();
        first = 0;
    }
    ResolveImage(&border);
    ResolveImage(&background);
    ResolveImage(&highlight);
}

UIMultiColumnList::UIMultiColumnList(int x, int y, int w, int h) {
    bar = 0;
    selected = 0;
    hovered = 0;
    field178 = false;
    SetGray(pressedColor, 0);
    SetGray(normalColor, 0);
    SetGray(hoverColor, 0);
    SetSize(w, h);
    SetPosition(x, y);
    bar = new UIColumnBar(x + w, y, 20, h, this);
}

void UIMultiColumnList::Draw() {
    if (parent && visible) {
        UIControl::Draw();
        border.width = bounds.width;
        border.height = bounds.height;
        background.width = bounds.width - 2;
        background.height = bounds.height - 2;
        parent->DrawChildImage(parentSlot, 0, 0, &border);
        parent->DrawChildImage(parentSlot, 1, 1, &background);
        for (int i = first; i < end; ++i) {
            if (i == selected) {
                parent->DrawChildImage(parentSlot, 2, (i - first) * lineHeight + 1, &highlight);
                if (pressed)
                    for (int j = 0; j < rows[i]->count; ++j)
                        parent->DrawChildText(parentSlot, 2 + columns[j], (i - first) * lineHeight + 1,
                                              (*colors[i])[j].pressed, (*rows[i])[j], 2, false, 1, 1);
            }
            if (i == hovered) {
                UpdatePulse();
                for (int j = 0; j < rows[i]->count; ++j) {
                    (*colors[i])[j].hover[3] = pulse;
                    parent->DrawChildText(parentSlot, 2 + columns[j], (i - first) * lineHeight + 1,
                                          (*colors[i])[j].hover, (*rows[i])[j], 2, false, 1, 1);
                }
            } else {
                for (int j = 0; j < rows[i]->count; ++j)
                    parent->DrawChildText(parentSlot, 2 + columns[j], (i - first) * lineHeight + 1,
                                          (*colors[i])[j].normal, (*rows[i])[j], 2, false, 1, 1);
            }
        }
    }
}

void __cdecl UIMultiColumnList::AddColumns(int x, ...) {
    // Column positions are terminated by -1, cell strings by a null pointer.
    va_list args;
    va_start(args, x);
    int column = x;
    while (column != -1) {
        columns.Add(column);
        column = va_arg(args, int);
    }
    va_end(args);
}

// The typed row arrays add accessors only. Their sole resource belongs to
// ShineArray; the original inlines its destructor before freeing each row.
static inline void DeleteArray(ShineArray* array) {
    if (array) {
        array->~ShineArray();
        ::operator delete(array);
    }
}

void UIMultiColumnList::Clear() {
    for (int i = 0; i < rows.count; ++i) {
        for (int j = 0; j < rows[i]->count; ++j)
            delete (*rows[i])[j];
        ReleaseArray(*rows[i]);
        ReleaseArray(*colors[i]);
        DeleteArray(rows[i]);
        DeleteArray(colors[i]);
    }
    ReleaseArray(rows);
    ReleaseArray(colors);
    first = 0;
    end = 0;
}

void UIMultiColumnList::SetCell(int row, int column, const char* value) {
    if (row < rows.count && column < rows[row]->count && value && *value) {
        if ((*rows[row])[column])
            delete (*rows[row])[column];
        char* copy = (char*)AllocateAviObject(strlen(value) + 1);
        (*rows[row])[column] = copy;
        strcpy((*rows[row])[column], value);
    }
}

void __cdecl UIMultiColumnList::Append(const char* text, ...) {
    UIColors* palette = new UIColors;
    UIStrings* cells = new UIStrings;
    va_list args;
    va_start(args, text);
    const char* cell = text;
    while (cell) {
        char* copy = (char*)AllocateAviObject(strlen(cell) + 1);
        strcpy(copy, cell);
        cells->Add(copy);
        cell = va_arg(args, const char*);
        UIRowColors row;
        CopyColor(row.pressed, pressedColor);
        CopyColor(row.hover, hoverColor);
        CopyColor(row.normal, normalColor);
        palette->Add(row);
    }
    va_end(args);
    rows.Append(cells);
    colors.Append(palette);
    if (parent) {
        visibleRows = bounds.height / lineHeight;
        if (visibleRows < rows.Count()) {
            end = visibleRows;
            first = 0;
            bar->SetRange(0, rows.Count() - visibleRows);
            bar->Show();
            bar->SetPageStep(1);
        } else {
            end = rows.Count();
            first = 0;
        }
    }
}

void __cdecl UIMultiColumnList::SetLastRowColors(UIColor4 normal, UIColor4 hover, UIColor4 down, ...) {
    // Each column consumes a complete triplet, including the sentinel triplet.
    va_list args;
    va_start(args, down);
    for (int i = 0; normal.a != -1; ++i) {
        if (rows.count) {
            CopyColor((*colors[rows.count - 1])[i].normal, &normal.r);
            CopyColor((*colors[rows.count - 1])[i].hover, &hover.r);
            CopyColor((*colors[rows.count - 1])[i].pressed, &down.r);
        }
        normal = va_arg(args, UIColor4);
        hover = va_arg(args, UIColor4);
        down = va_arg(args, UIColor4);
    }
    va_end(args);
}
