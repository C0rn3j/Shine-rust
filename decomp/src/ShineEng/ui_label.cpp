#include "ui_label.h"
#include "eng_types.h"

// Only the interface slots used by these controls are identified here.
struct UILogoModel {
    char fields[0x104];
    int handle;
};
struct UIDisplay {
    virtual void Slot00();
    virtual void Slot04();
    virtual void Slot08();
    virtual void Slot0c();
    virtual void SelectFont(int font);
    virtual void Slot14();
    virtual void Slot18();
    virtual void Slot1c();
    virtual void Slot20();
    virtual void Slot24();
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
    virtual UILogoModel* LoadModel(const char* name, int flags);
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
    virtual void Slot94();
    virtual void Slot98();
    virtual void Slot9c();
    virtual void SlotA0();
    virtual void SlotA4(int);
    char fields04[0x42fc];
    unsigned flags;
};

extern "C" {
extern UIDisplay* g_pIRender3D;
extern ShineEngineHost* g_pEngineHost;
extern char g_szEmptyString[];
void* __cdecl AllocateAviObject(unsigned);
unsigned __cdecl strlen(const char*);
char* __cdecl strcpy(char*, const char*);
void* __cdecl memset(void*, int, unsigned);
}
#pragma intrinsic(strlen, strcpy, memset)

extern const char* g_scriptWhitespace;
unsigned ResolveImage(UIImageDescriptor* image);
bool PointInRectangle(int x, int y, const UIRect* rect);

static inline void CopyColor(float* dst, const float* src) {
    dst[0] = src[0];
    dst[1] = src[1];
    dst[2] = src[2];
    dst[3] = src[3];
}

// Descriptors copy their source rectangle and name, then resolve a fresh handle.
#define COPY_IMAGE(dst, src)               \
    CopyColor(dst.color, src->color);      \
    strcpy(dst.name, src->name);           \
    dst.height = src->height;              \
    dst.x = src->x;                        \
    dst.y = src->y;                        \
    dst.width = src->width;                \
    ResolveImage(&dst)

struct UIPreviewClient {
    void Preview(UIRect* viewport, int model, int flags, float scale, float* angles);
};
extern UIPreviewClient g_previewClient;
extern float g_uiWidth, g_uiHeight, g_uiSeconds;

void UIDesktopWindow::Update() {
    logo = g_pIRender3D->LoadModel("DeskLogo.smd", 1)->handle;
    if (g_pIRender3D->flags & 0x40) {
        tiled = 0;
        backdrop.SetColor(1);
        strcpy(backdrop.name, "Desktop");
        backdrop.height = 1024;
        backdrop.x = 0;
        backdrop.y = 0;
        backdrop.width = 1024;
    } else {
        tiled = 1;
        // The tiled path writes the tint only for the first image.
        tiles[0].SetColor(1);
        strcpy(tiles[0].name, "DesktopTile1");
        tiles[0].x = 0;
        tiles[0].y = 0;
        tiles[0].width = tiles[0].height = 256;
        strcpy(tiles[1].name, "DesktopTile2");
        tiles[1].x = 0;
        tiles[1].y = 0;
        tiles[1].width = tiles[1].height = 256;
        strcpy(tiles[2].name, "DesktopTile3");
        tiles[2].x = 0;
        tiles[2].y = 0;
        tiles[2].width = tiles[2].height = 256;
        strcpy(tiles[3].name, "DesktopTile4");
        tiles[3].x = 0;
        tiles[3].y = 0;
        tiles[3].width = tiles[3].height = 256;
        strcpy(tiles[4].name, "DesktopTile5");
        tiles[4].x = 0;
        tiles[4].y = 0;
        tiles[4].width = tiles[4].height = 256;
        strcpy(tiles[5].name, "DesktopTile6");
        tiles[5].x = 0;
        tiles[5].y = 0;
        tiles[5].width = tiles[5].height = 256;
    }
    if (!tiled)
        ResolveImage(&backdrop);
    else {
        ResolveImage(&tiles[0]);
        ResolveImage(&tiles[1]);
        ResolveImage(&tiles[2]);
        ResolveImage(&tiles[3]);
        ResolveImage(&tiles[4]);
        ResolveImage(&tiles[5]);
    }
    UIWindow::Update();
}

void UIDesktopWindow::SetSize(int width, int height) {
    if (!tiled) {
        screen.x = 0;
        screen.y = 0;
        screen.width = (int)g_uiWidth;
        screen.height = (int)g_uiHeight;
    } else {
        float w = g_uiWidth, h = g_uiHeight;
        w /= 3.0;
        tileRects[1].width = tileRects[2].width = tileRects[3].width =
            tileRects[4].width = tileRects[0].width = tileRects[5].width = (int)w;
        tileRects[0].height = tileRects[1].height = tileRects[2].height =
            tileRects[3].height = tileRects[4].height = tileRects[5].height = (int)(h / 2.0);
        tileRects[0].x = 0;
        tileRects[3].x = 0;
        tileRects[4].x = tileRects[1].x = tileRects[0].width;
        tileRects[2].x = tileRects[5].x = tileRects[1].x + tileRects[1].width;
        tileRects[0].y = tileRects[1].y = tileRects[2].y = 0;
        tileRects[3].y = tileRects[4].y = tileRects[5].y = tileRects[5].height;
    }
    UIWindow::SetSize(width, height);
}

void UIDesktopWindow::Draw() {
    g_pIRender3D->SlotA4(0);
    g_pIRender3D->SlotA0();
    if (!tiled) {
        if (container && visible)
            container->DrawRect(parentSlot, &screen, &backdrop);
    } else if (container && visible) {
        container->DrawRect(parentSlot, &tileRects[0], &tiles[0]);
        container->DrawRect(parentSlot, &tileRects[1], &tiles[1]);
        container->DrawRect(parentSlot, &tileRects[2], &tiles[2]);
        container->DrawRect(parentSlot, &tileRects[3], &tiles[3]);
        container->DrawRect(parentSlot, &tileRects[4], &tiles[4]);
        container->DrawRect(parentSlot, &tileRects[5], &tiles[5]);
    }
    UIRect viewport;
    viewport.x = 0;
    viewport.y = 0;
    viewport.width = bounds.width;
    viewport.height = bounds.height;
    g_pIRender3D->SlotA4(0);
    float angles[3];
    angles[0] = 0;
    angles[1] = (float)((int)(g_uiSeconds * 20.0f) % 360);
    angles[2] = 0;
    g_previewClient.Preview(&viewport, logo, 0, 0.7f, angles);
    UIWindow::Draw();
}

// The base destructor is a vtable reset only. VC6 needs its body here to
// infer that destroying a child cannot throw during label/scrollbar cleanup.
UIControl::~UIControl() {}

UILabel::~UILabel() {
    // Only ClearSegments deletes individual words. The array destructor
    // releases the backing storage.
    if (text)
        delete text;
}

void UILabel::Draw() {
    if (text && parent && visible) {
        if (autoSize)
            parent->DrawChildText(parentSlot, 0, 0, color, text, font, true, 1, 1);
        else
            for (int i = 0; i < segments.count; ++i) {
                UISegment& s = segments[i];
                parent->DrawChildText(parentSlot, s.x, s.y, s.color, s.text, s.font, true, 1, 1);
            }
    }
    UIControl::Draw();
}

void UILabel::ClearSegments() {
    for (int i = 0; i < segments.count; ++i)
        delete segments[i].text;
    if (segments.data) {
        g_pMemoryAllocator->Free(segments.data);
        segments.data = 0;
    }
    segments.count = segments.capacity = 0;
}

void UILabel::SetText(const char* value) {
    if (text) {
        delete text;
        text = 0;
    }
    text = (char*)AllocateAviObject(strlen(value) + 1);
    if (text) {
        strcpy(text, value);
        Rebuild();
    } else
        g_pEngineHost->PrintFormatted(4, "  Error '%s' in label\n", value);
}

void UILabel::SetColor(const float* rgba) {
    CopyColor(color, rgba);
}

void SkipTextSeparators(char** cursor, const char* chars) {
    unsigned char ch;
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

char* NextTextToken(char** cursor) {
    SkipTextSeparators(cursor, g_scriptWhitespace);
    char* word = *cursor;
    unsigned char ch;
    while ((ch = **cursor) != 0 && ch > ' ')
        ++*cursor;
    **cursor = 0;
    if (ch)
        ++*cursor;
    return word;
}

void UILabel::SetSize(int width, int height) {
    UIControl::SetSize(width, height);
    Rebuild();
}

void UILabel::Attached() {
    if (onAttach)
        onAttach();
    Rebuild();
}

UILabel::UILabel(int x, int y, const char* value, const float* rgba, bool resize) {
    text = 0;
    autoSize = resize;
    lineHeight = 20;
    font = 2;
    SetPosition(x, y);
    SetText(value);
    SetColor(rgba);
}

static inline void SetGray(float* color, float gray) {
    color[0] = color[1] = color[2] = color[3] = gray;
}

UITextImageControl::UITextImageControl(int id) {
    SetGray(hoverColor, 0.8f);
    SetGray(normalColor, 0.6f);
    SetGray(downColor, 1.0f);
    normalImage.x = -1;
    onClick = 0;
    flags = 0;
    state = 0;
    command = id;
    font = 2;
}

void UITextImageControl::Attached() {
    state = 0;
    Layout();
}

UITextImageControl::~UITextImageControl() {}

void UITextImageControl::PointerMove(int x, int y) {
    UIControl::PointerMove(x, y);
}

void UITextImageControl::PointerDown(int, int, int) {
    state |= 2;
    if (onPress)
        onPress();
}

void UITextImageControl::PointerUp(int x, int y, int button) {
    state &= ~2;
    UIControl::PointerUp(x, y, button);
    if (state & 1) {
        if (onClick)
            onClick();
        if (command && parent)
            parent->HandleCommand(command);
    }
}

void UITextImageControl::Key(int key, int) {
    if (key == 10)
        state |= 2;
}

void UITextImageControl::Character(unsigned ch) {
    if (ch == 10) {
        state &= ~2;
        if (onClick)
            onClick();
        if (command && parent)
            parent->HandleCommand(command);
    }
}

void UITextImageControl::SetText(const char* value) {
    if (value)
        strcpy(text, value);
    flags |= 1;
    Layout();
}

void UITextImageControl::PointerEnter() { state |= 1; }
void UITextImageControl::PointerLeave() { state &= ~3; }

void UITextImageControl::SetColors(const float* normal, const float* hover, const float* down) {
    CopyColor(normalColor, normal);
    CopyColor(hoverColor, hover);
    CopyColor(downColor, down);
}

void UITextImageControl::Update() {
    ResolveImage(&normalImage);
    ResolveImage(&hoverImage);
    ResolveImage(&downImage);
}

void UITextImageControl::SetImages(const UIImageDescriptor* normal, const UIImageDescriptor* hover,
                                   const UIImageDescriptor* down) {
    COPY_IMAGE(normalImage, normal);
    COPY_IMAGE(hoverImage, hover);
    COPY_IMAGE(downImage, down);
    flags |= 2;
    Layout();
}

UIScrollbar::UIScrollbar(int direction) {
    orientation = direction;
    visible = false;
    proportional = false;
    dragging = false;
    hovering = false;
    onChange = 0;
    minimum = 0;
    maximum = 1;
    // The original constructs and destroys a separate child on the stack.
    UIChild();
}

UIScrollbar::~UIScrollbar() {
    // Both the explicit and implicit calls reach 1003c120.
    UIChild::~UIChild();
}

void UIScrollbar::SetProportional(bool enabled) {
    proportional = enabled;
    UpdateThumb();
}

void UIScrollbar::SetSize(int width, int height) {
    UIControl::SetSize(width, height);
    trackWidth = width;
    trackHeight = height;
    trackX = 0;
    trackY = 0;
    if (orientation == 1)
        thumb.width = thumb.height = height;
    else
        thumb.height = thumb.width = width;
}

void UIScrollbar::SetRange(int low, int high) {
    if (low > high) {
        int swap = low;
        low = high;
        high = swap;
    }
    minimum = low;
    maximum = high;
    UpdateThumb();
    SetValue(minimum);
    visible = true;
}

void UIScrollbar::SetValue(int next) {
    if (next >= minimum && next <= maximum && next != value) {
        value = next;
        UpdateThumb();
        if (onChange)
            onChange();
    }
}

int UIScrollbar::GetValue() { return value; }

void UIScrollbar::UpdateThumb() {
    // The original scales the absolute value and assumes a nonzero range.
    if (orientation == 1) {
        if (proportional) {
            thumb.width = pageStep * (maximum - minimum) / bounds.width;
            thumb.x = trackX + (trackWidth - thumb.width) * value / (maximum - minimum);
            thumb.y = 0;
        } else {
            thumb.x = trackX + (trackWidth - thumb.width) * value / (maximum - minimum);
            thumb.y = 0;
        }
    } else {
        if (proportional) {
            thumb.height = pageStep * (maximum - minimum) / bounds.height;
            thumb.y = trackY + (trackHeight - thumb.height) * value / (maximum - minimum);
        } else
            thumb.y = trackY + (trackHeight - thumb.height) * value / (maximum - minimum);
        thumb.x = 0;
    }
}

void UIScrollbar::SetPageStep(int step) {
    pageStep = step;
    UpdateThumb();
}

int UIScrollbar::GetPageStep() { return pageStep; }

void UIScrollbar::PointerMove(int x, int y) {
    if (PointInRectangle(x, y, &thumb))
        hovering = true;
    else
        hovering = false;
    if (dragging) {
        hovering = true;
        if (orientation == 1)
            SetValue((maximum - minimum) * (dragX + x) / (trackX + trackWidth - thumb.width));
        else
            SetValue((maximum - minimum) * (dragY + y) / (trackY + trackHeight - thumb.height));
    }
}

void UIScrollbar::PointerDown(int x, int y, int button) {
    if (PointInRectangle(x, y, &thumb)) {
        dragX = thumb.x - x;
        dragY = thumb.y - y;
        dragging = true;
        return;
    }
    int step = 1;
    if (button != 1)
        step = GetPageStep();
    if (orientation == 1) {
        int next = GetValue();
        if (x < thumb.x) {
            next -= step;
            if (next < minimum)
                next = minimum;
        } else {
            next += step;
            if (next > maximum)
                next = maximum;
        }
        SetValue(next);
    } else {
        int next = GetValue();
        if (y < thumb.y) {
            next -= step;
            if (next < minimum)
                next = minimum;
        } else {
            next += step;
            if (next > maximum)
                next = maximum;
        }
        SetValue(next);
    }
}

void UIScrollbar::PointerUp(int, int, int) { dragging = false; }

void UIScrollbar::PointerLeave() {
    dragging = false;
    hovering = false;
}

UIImageControl::UIImageControl(int x, int y, const UIImageDescriptor* source) {
    SetPosition(x, y);
    SetImage(source);
}

UIImageControl::~UIImageControl() {}

void UIImageControl::Draw() {
    if (image.x != -1 && parent && visible) {
        UIControl::Draw();
        parent->DrawChildImage(parentSlot, 0, 0, &image);
    }
}

void UIImageControl::Update() { ResolveImage(&image); }

void UIImageControl::SetImage(const UIImageDescriptor* source) {
    COPY_IMAGE(image, source);
}

UIToggle::UIToggle() : UITextImageControl(0) {
    flags = 0x84;
}

UIToggle::~UIToggle() {}

void UIToggle::Update() {
    ResolveImage(&selected);
    ResolveImage(&selectedHover);
    ResolveImage(&selectedDown);
}

void UIToggle::SetImages(const UIImageDescriptor* normal, const UIImageDescriptor* hover,
                         const UIImageDescriptor* down, const UIImageDescriptor* checkedNormal,
                         const UIImageDescriptor* checkedHover, const UIImageDescriptor* checkedDown) {
    UITextImageControl::SetImages(normal, hover, down);
    COPY_IMAGE(selected, checkedNormal);
    COPY_IMAGE(selectedHover, checkedHover);
    COPY_IMAGE(selectedDown, checkedDown);
    Layout();
}

void UIToggle::PointerUp(int x, int y, int button) {
    UITextImageControl::PointerUp(x, y, button);
    if (state & 1) {
        bool next = !checked;
        if (checked != next) {
            checked = next;
            if (onChange)
                onChange();
        }
    }
}

void UIToggle::Draw() {
    if (!parent || !visible)
        return;
    if (flags & 2) {
        UIImageDescriptor* image;
        if (state & 1) {
            if (checked)
                image = &selectedHover;
            else {
                UpdatePulse();
                image = &hoverImage;
                image->color[3] = pulse;
            }
        } else
            image = checked ? &selected : &normalImage;
        if (state & 2)
            image = checked ? &selectedDown : &downImage;
        parent->DrawChildImage(parentSlot, imageX, imageY, image);
    }
    float color[4];
    color[0] = 0;
    color[1] = 0;
    color[2] = 0;
    color[3] = 1;
    if (flags & 1) {
        if ((state & 1) && !checked)
            color[3] = pulse;
        parent->DrawChildText(parentSlot, textX, textY + 2, color, text, 2, true, 1, 1);
    }
}

inline void* operator new(unsigned, void* memory) { return memory; }
inline void operator delete(void*, void*) {}

UIFrameWindow::UIFrameWindow(int x, int y, int width, int height, const char* title, bool button) {
    if (button) {
        void* memory = g_pMemoryAllocator->Allocate(sizeof(UITextImageControl), (unsigned)"new CMessageReceiver");
        memset(memory, 0, sizeof(UITextImageControl));
        closeButton = ::new (memory) UITextImageControl(3);
        AddChild(closeButton);
    }
    hasCloseButton = button;
    SetPosition(x, y);
    SetSize(width, height);
    SetString854(title);
    minWidth = width;
    minHeight = height;
    UIRect area;
    area.x = 5;
    area.y = 25;
    area.width = 0;
    area.height = 0;
    SetChildArea(&area);
    fieldd31 = false;
}

void UIFrameWindow::Slot4c() {
    UIRect rect = bounds;
    if (container) {
        if (active) {
            float color[4];
            SetGray(color, 1);
            container->DrawText(parentSlot, 5, 5, color, string854, &rect, 3, true, 1, 1);
        } else {
            float color[4];
            SetGray(color, 0.6f);
            container->DrawText(parentSlot, 5, 5, color, string854, &rect, 3, true, 1, 1);
        }
    }
}

UIFrameWindow::~UIFrameWindow() {
    // The shipped destructor calls the window destructor twice.
    UIWindow::~UIWindow();
}

void UIFrameWindow::Deactivate() {
    UIWindow::Deactivate();
    if (!(style & 8)) {
        step = 0;
        frame.target = bar.target = background.target = 0.5f;
        frame.initial = bar.initial = background.initial = 1;
    }
}

void UIFrameWindow::Activate() {
    UIWindow::Activate();
    if (!(style & 8)) {
        step = 0;
        frame.target = bar.target = background.target = 1;
        frame.initial = bar.initial = background.initial = 0.5f;
    }
}

void UIFrameWindow::Update() {
    ResolveImage(&frame.image);
    ResolveImage(&bar.image);
    ResolveImage(&background.image);
    UIWindow::Update();
}

static inline void SetRGBA(float* color, float r, float g, float b, float a) {
    color[0] = r;
    color[1] = g;
    color[2] = b;
    color[3] = a;
}

void UIFrameWindow::Attached() {
    frame.rect.x = 0;
    frame.rect.y = 0;
    frame.image.width = 64;
    frame.image.height = 64;
    frame.image.x = 0;
    frame.image.y = 0;
    strcpy(frame.image.name, "White");
    SetRGBA(frame.image.color, 0, 0, 0, 1);
    ResolveImage(&frame.image);
    bar.rect.x = 1;
    bar.rect.y = 1;
    bar.rect.height = 20;
    bar.image.x = 40;
    bar.image.y = 126;
    bar.image.width = 88;
    bar.image.height = 2;
    strcpy(bar.image.name, "Window");
    ResolveImage(&bar.image);
    SetRGBA(bar.image.color, 74 / 255.0f, 159 / 255.0f, 197 / 255.0f, 1);
    background.image.width = 64;
    background.image.height = 64;
    background.rect.x = 2;
    background.rect.y = 21;
    background.image.x = 0;
    background.image.y = 0;
    strcpy(background.image.name, "WindowBackground");
    SetRGBA(background.image.color, 231 / 255.0f, 231 / 255.0f, 231 / 255.0f, 1);
    ResolveImage(&background.image);
    SetSize(bounds.width, bounds.height);
    step = 0;
    UIWindow::Attached();
}

void UIFrameWindow::Interpolate() {
    if (!(style & 8) && step < 10) {
        ++step;
        frame.image.color[3] = (frame.target - frame.initial) * step * 0.1f + frame.initial;
        background.image.color[3] = (background.target - background.initial) * step * 0.1f + background.initial;
        bar.image.color[3] = (bar.target - bar.initial) * step * 0.1f + bar.initial;
    }
}

void UIFrameWindow::Draw() {
    if (container) {
        Interpolate();
        container->DrawImage(parentSlot, frame.rect.x, frame.rect.y, &frame.image);
        container->DrawImage(parentSlot, background.rect.x, background.rect.y, &background.image);
        container->DrawRect(parentSlot, &bar.rect, &bar.image);
    }
    Slot4c();
    UIWindow::Draw();
}

void UIFrameWindow::SetSize(int width, int height) {
    UIWindow::SetSize(width, height);
    width = bounds.width;
    height = bounds.height;
    bar.rect.width = width - 2;
    background.image.width = width - 4;
    background.image.height = height - 23;
    frame.image.width = width;
    frame.image.height = height;
    dragArea1.width = dragArea2.width = width;
    dragArea1.height = dragArea2.height = 20;
    if (hasCloseButton)
        closeButton->SetPosition(width - closeButton->bounds.width - childArea.x - 1, -childArea.y);
}

void UIFrameWindow::SetPosition(int x, int y) {
    UIWindow::SetPosition(x, y);
    dragArea1.y = dragArea2.y = y;
    dragArea1.x = dragArea2.x = x;
}

UICheckBox::UICheckBox(int x, int y, int width, int height, const char* value) {
    // A second toggle is constructed on the stack and immediately destroyed.
    UIToggle();
    SetPosition(x, y);
    SetSize(width, height);
    SetText(value);
}

void UICheckBox::Update() { UITextImageControl::Update(); }

void UICheckBox::Attached() {
    UIImageDescriptor normal, hover, down, checkedNormal, checkedHover, checkedDown;
    normal.x = hover.x = down.x = 27;
    normal.y = hover.y = down.y = 3;
    down.width = hover.width = normal.width = 10;
    down.height = hover.height = normal.height = 13;
    strcpy(normal.name, "Window");
    strcpy(hover.name, "Window");
    strcpy(down.name, "Window");
    checkedNormal.x = checkedHover.x = checkedDown.x = 38;
    checkedNormal.y = checkedHover.y = checkedDown.y = 3;
    checkedNormal.width = checkedHover.width = checkedDown.width = 10;
    checkedNormal.height = checkedHover.height = checkedDown.height = 13;
    strcpy(checkedNormal.name, "Window");
    strcpy(checkedHover.name, "Window");
    strcpy(checkedDown.name, "Window");
    SetRGBA(checkedNormal.color, 0, 0, 0, 1);
    SetRGBA(normal.color, 0, 0, 0, 1);
    SetRGBA(checkedHover.color, 0, 0, 0, 1);
    SetRGBA(hover.color, 0, 0, 0, 1);
    SetRGBA(checkedDown.color, 0, 0, 0, 1);
    SetRGBA(down.color, 0, 0, 0, 1);
    SetImages(&normal, &hover, &down, &checkedNormal, &checkedHover, &checkedDown);
    UITextImageControl::Attached();
}

void UICheckBox::Draw() { UIToggle::Draw(); }

UITextEdit::UITextEdit() {
    strcpy(text, g_szEmptyString);
    caret = 0;
    SetGray(background.color, 0.5f);
    strcpy(background.name, "White");
    background.x = 0;
    background.y = 0;
    ResolveImage(&background);
    SetGray(cursor.color, 0);
    field50c = 0;
    strcpy(cursor.name, "White");
    cursor.x = 0;
    cursor.y = 0;
    cursor.width = 32;
    cursor.height = 32;
    ResolveImage(&cursor);
    field524 = 0;
    start = 0;
    showSupplemental = false;
    end = 0;
}

void UITextEdit::Update() {
    ResolveImage(&background);
    ResolveImage(&cursor);
}

UITextEdit::~UITextEdit() {}

void UITextEdit::SetBackground(const UIImageDescriptor* source) {
    CopyColor(background.color, source->color);
    strcpy(background.name, source->name);
    background.height = source->height;
    background.width = source->width;
    background.x = source->x;
    background.y = source->y;
    ResolveImage(&background);
}

void UITextEdit::Draw() {
    if (!parent || !visible)
        return;
    UpdatePulse();
    SetRGBA(cursor.color, 0, 0, 0, 1);
    g_pIRender3D->SelectFont(2);
    float color[4];
    SetRGBA(color, 0, 0, 0, 1);
    parent->DrawChildText(parentSlot, textX, textY, color, visibleText, 2, true, 1, 1);
    if (showSupplemental) {
        SetRGBA(color, 0, 0, 1, 1);
        parent->DrawChildText(parentSlot, textX + parent->TextWidth(visibleText), textY,
                              color, supplemental, 2, true, 1, 1);
    }
    if (focused)
        parent->DrawChildRect(parentSlot, &caretRect, &cursor);
}
