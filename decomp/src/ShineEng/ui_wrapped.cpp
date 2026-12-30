#define SHINE_UI_NOTHROW_CONTROL_DTOR
#include "ui_lists.h"
#undef SHINE_UI_NOTHROW_CONTROL_DTOR

struct UIWrapDisplay {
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
};

extern "C" {
extern UIWrapDisplay* g_pIRender3D;
void* __cdecl AllocateAviObject(unsigned);
unsigned __cdecl strlen(const char*);
char* __cdecl strcpy(char*, const char*);
void* __cdecl memset(void*, int, unsigned);
__declspec(dllimport) void* __cdecl memmove(void*, const void*, unsigned);
}
#pragma intrinsic(strlen, strcpy, memset)

unsigned ResolveImage(UIImageDescriptor* image);

struct List {
    struct Node {
        virtual ~Node();
        Node *next, *prev;
    };
    Node *root, *current;
    int count;

    void Remove() {
        if (current != root) {
            current = current->prev;
            Node* item = current->next;
            item->prev->next = item->next;
            item->next->prev = item->prev;
            item->next = item->prev = item;
            delete item;
            --count;
        }
    }

    ~List() {
        while (count > 0) {
            current = root->next;
            Remove();
        }
        delete root;
    }
};

UiOwnedList::~UiOwnedList() {
    if (list) {
        list->current = list->root->next;
        // The original continues when the count is zero or negative.
        while (list->current != list->root->prev || list->count <= 0)
            list->Remove();
        delete list;
    }
}

struct UIWrappedTextList;

struct UIWrappedBar : UIScrollbar {
    static void* operator new(unsigned size) {
        void* memory = g_pMemoryAllocator->Allocate(size, (unsigned)"new CMessageReceiver");
        memset(memory, 0, size);
        return memory;
    }
    UIWrappedBar(int x, int y, int width, int height, UIWrappedTextList* list);
    virtual void Draw();
    virtual void PointerDown(int x, int y, int button);
    virtual void PointerUp(int x, int y, int button);
    virtual void SetSize(int width, int height);
    virtual void Attached();
    virtual void Update();
    virtual void SetValue(int value);
    void SetDimmed(bool enabled);
    UIWrappedTextList* owner;
    bool dimmed;
};

struct UIWrappedTextList : UIChild {
    UIWrappedTextList(int x, int y, int width, int height);
    virtual ~UIWrappedTextList();
    virtual void Draw();
    virtual void SetSize(int width, int height);
    virtual void Attached();
    virtual void Detached();
    virtual void Update();
    virtual void Append(const char* text);
    void SetStart(int index);
    void AppendLines(int index);
    void Rebuild();
    void UpdateRange();
    void Clear();
    UIStrings lines, sources;
    int first, end, visibleRows, lineHeight;
    UIWrappedBar* bar;
    UIImageDescriptor border, background;
};

typedef char CheckUIWrappedBar[sizeof(UIWrappedBar) == 0x350 ? 1 : -1];
typedef char CheckUIWrappedTextList[sizeof(UIWrappedTextList) == 0x220 ? 1 : -1];

UIWrappedBar::UIWrappedBar(int x, int y, int w, int h, UIWrappedTextList* list) : UIScrollbar(2) {
    owner = list;
    SetPosition(x, y);
    SetSize(w, h);
    trackWidth = w;
    trackHeight = h - 30;
    trackX = 0;
    trackY = 14;
    SetProportional(false);
}

void UIWrappedBar::SetValue(int next) {
    if (next >= minimum && next <= maximum && next != value) {
        value = next;
        UpdateThumb();
        owner->SetStart(next);
        if (onChange)
            onChange();
    }
}

static inline void SetBlack(float* color) {
    color[0] = 0;
    color[1] = 0;
    color[2] = 0;
    color[3] = 1;
}

#define SetSource(image, sx, sy, w, h) \
    do { (image).x = (sx); (image).y = (sy); (image).width = (w); (image).height = (h); } while (0)

void UIWrappedBar::Attached() {
    float* color = track.image.color;
    color[0] = color[1] = color[2] = color[3] = 1;
    strcpy(track.image.name, "Window");
    SetSource(track.image, 46, 41, 14, 2);
    track.rect.x = 0;
    track.rect.height = bounds.height - 28;
    track.rect.y = 14;
    track.rect.width = track.image.width;
    SetBlack(track.image.color);
    strcpy(leading.image.name, "Window");
    SetSource(leading.image, 46, 26, 14, 14);
    leading.rect.x = 0;
    leading.rect.height = 14;
    leading.rect.y = 0;
    leading.rect.width = 14;
    SetBlack(leading.image.color);
    strcpy(trailing.image.name, "Window");
    SetSource(trailing.image, 46, 56, 14, 14);
    trailing.rect.x = 0;
    trailing.rect.height = 14;
    trailing.rect.y = bounds.height - 14;
    trailing.rect.width = 14;
    SetBlack(trailing.image.color);
    SetSource(thumbImage, 18, 28, 10, 10);
    SetBlack(thumbImage.color);
    strcpy(thumbImage.name, "Window");
    ResolveImage(&track.image);
    ResolveImage(&leading.image);
    ResolveImage(&trailing.image);
    ResolveImage(&thumbImage);
    thumb.width = 12;
    thumb.height = 12;
}

void UIWrappedBar::SetDimmed(bool enabled) { dimmed = enabled; }

void UIWrappedBar::Draw() {
    if (parent && visible) {
        if (dimmed) {
            track.image.color[3] = 0.4f;
            leading.image.color[3] = 0.4f;
            trailing.image.color[3] = 0.4f;
        } else {
            track.image.color[3] = 1;
            leading.image.color[3] = 1;
            trailing.image.color[3] = 1;
        }
        parent->DrawChildRect(parentSlot, &track.rect, &track.image);
        parent->DrawChildRect(parentSlot, &leading.rect, &leading.image);
        parent->DrawChildRect(parentSlot, &trailing.rect, &trailing.image);
        if (!dimmed) {
            if (hovering) {
                UpdatePulse();
                thumbImage.color[3] = pulse;
            } else
                thumbImage.color[3] = 1;
            parent->DrawChildImage(parentSlot, thumb.x + 2, thumb.y + 2, &thumbImage);
        }
    }
}

void UIWrappedBar::PointerDown(int x, int y, int button) {
    UIScrollbar::PointerDown(x, y, button);
}

void UIWrappedBar::PointerUp(int x, int y, int button) {
    UIScrollbar::PointerUp(x, y, button);
}

void UIWrappedTextList::SetSize(int w, int h) {
    UIControl::SetSize(w, h);
    border.width = w;
    border.height = h;
    background.width = w - 2;
    background.height = h - 2;
    if (bar) {
        bar->SetPosition(bounds.x + w - 1, 0);
        bar->SetSize(20, h);
    }
    Rebuild();
    UpdateRange();
}

void UIWrappedTextList::Attached() {
    Show();
    g_pIRender3D->SelectFont(2);
    lineHeight = g_pIRender3D->GlyphHeight('0');
    strcpy(border.name, "White");
    SetSource(border, 0, 0, 16, 16);
    SetBlack(border.color);
    strcpy(background.name, "ConsoleBackground");
    SetSource(background, 0, 0, 64, 64);
    SetBlack(background.color);
    if (onAttach)
        onAttach();
    parent->AddChild(bar);
    visibleRows = bounds.height / lineHeight;
    if (visibleRows < lines.Count()) {
        end = visibleRows;
        first = 0;
        bar->SetRange(0, lines.Count() - visibleRows);
        bar->SetPageStep(end);
        bar->SetDimmed(false);
    } else {
        end = lines.Count();
        first = 0;
        bar->SetDimmed(true);
    }
    ResolveImage(&border);
    ResolveImage(&background);
    Rebuild();
    UpdateRange();
}

void UIWrappedTextList::SetStart(int index) {
    first = index;
    end = first + visibleRows;
}

void UIWrappedTextList::Detached() {
    bar->Detach();
    Hide();
}

UIWrappedTextList::UIWrappedTextList(int x, int y, int w, int h) {
    bar = 0;
    SetSize(w, h);
    SetPosition(x, y);
    bar = new UIWrappedBar(x + w - 1, y, 20, h, this);
    bar->Show();
}

static inline void ReleaseArray(ShineArray& array) {
    if (array.data) {
        g_pMemoryAllocator->Free(array.data);
        array.data = 0;
    }
    array.count = array.capacity = 0;
}

UIWrappedTextList::~UIWrappedTextList() {
    Clear();
    ReleaseArray(lines);
}

void UIWrappedTextList::Draw() {
    if (parent && visible) {
        UIControl::Draw();
        border.width = bounds.width;
        border.height = bounds.height;
        background.width = bounds.width - 2;
        background.height = bounds.height - 2;
        parent->DrawChildImage(parentSlot, 0, 0, &border);
        parent->DrawChildImage(parentSlot, 1, 1, &background);
        for (int i = first; i < end; ++i)
            parent->DrawChildText(parentSlot, 4, (i - first) * lineHeight + 1,
                                  UIColor4(1, 1, 1, 1), lines[i], 2, false, 1, 1);
    }
}

// 10045250: shared line storage is overwritten by the next call.
char** WrapText(const char* text, int font, int* measured, int limit);

static inline void GrowArray(ShineArray& array, unsigned stride) {
    void* old = array.data;
    unsigned size = array.capacity * stride;
    array.data = g_pMemoryAllocator->Reallocate(old, size, (unsigned)"TArray");
}

void UIWrappedTextList::AppendLines(int index) {
    if (g_pIRender3D) {
        int width;
        int limit = bounds.width - 14;
        char** next = WrapText(sources[index], 2, &width, limit - 4);
        for (int i = 0; next[i]; ) {
            char* text = next[i++];
            char* copy = (char*)AllocateAviObject(strlen(text) + 1);
            int j = lines.count++;
            if (lines.count > lines.capacity) {
                lines.capacity = lines.count + (lines.count >> 2) + 32;
                void* old = lines.data;
                lines.data = g_pMemoryAllocator->Reallocate(old, lines.capacity * sizeof(char*),
                                                           (unsigned)"TArray");
            }
            lines[j] = copy;
            strcpy(lines[lines.Count() - 1], text);
        }
    }
}

void UIWrappedTextList::Rebuild() {
    end = 0;
    for (int i = 0; i < lines.Count(); ++i)
        delete lines[i];
    ReleaseArray(lines);
    for (int j = 0; j < sources.Count(); ++j)
        AppendLines(j);
}

static inline void RemoveOldest(UIStrings& array, int n) {
    memmove(array.data, &array[n], (array.count - n) * sizeof(char*));
    array.count -= n;
}

void UIWrappedTextList::Append(const char* text) {
    sources.Add((char*)AllocateAviObject(strlen(text) + 1));
    strcpy(sources[sources.count - 1], text);
    if (sources.Count() > 2000) {
        for (int i = 0; i < 1000; ++i)
            delete sources[i];
        RemoveOldest(sources, 1000);
        if (parent->container)
            Rebuild();
    } else if (parent->container) {
        AppendLines(sources.Count() - 1);
        UpdateRange();
    }
}

void UIWrappedTextList::UpdateRange() {
    if (parent) {
        visibleRows = bounds.height / lineHeight;
        if (visibleRows < lines.Count()) {
            end = visibleRows;
            first = 0;
            bar->SetRange(0, lines.Count() - visibleRows);
            bar->SetDimmed(false);
            bar->SetPageStep(end);
            bar->SetValue(bar->maximum);
        } else {
            end = lines.Count();
            bar->SetDimmed(true);
            first = 0;
        }
    }
}

void UIWrappedTextList::Clear() {
    end = 0;
    for (int i = 0; i < lines.Count(); ++i)
        delete lines[i];
    ReleaseArray(lines);
    for (int j = 0; j < sources.Count(); ++j)
        delete sources[j];
    ReleaseArray(sources);
}

void UIWrappedTextList::Update() {
    ResolveImage(&border);
    ResolveImage(&background);
}

static inline void CopyColor(float* dst, const float* src) {
    dst[0] = src[0];
    dst[1] = src[1];
    dst[2] = src[2];
    dst[3] = src[3];
}

UISegment& UISegment::operator=(const UISegment& other) {
    text = other.text;
    x = other.x;
    y = other.y;
    width = other.width;
    field10 = other.field10;
    CopyColor(color, other.color);
    font = other.font;
    return *this;
}

UIRowColors& UIRowColors::operator=(const UIRowColors& other) {
    CopyColor(hover, other.hover);
    CopyColor(normal, other.normal);
    CopyColor(pressed, other.pressed);
    return *this;
}

static inline void ExtendArray(ShineArray& array, int n, unsigned stride) {
    array.count += n;
    if (array.count > array.capacity) {
        array.capacity = array.count + (array.count >> 2) + 32;
        GrowArray(array, stride);
    }
}

void UIColors::Extend(int n) { ExtendArray(*this, n, sizeof(UIRowColors)); }
void UIPointers::Extend(int n) { ExtendArray(*this, n, sizeof(void*)); }
void UISegments::Grow() { GrowArray(*this, sizeof(UISegment)); }
void UIStrings::Grow() { GrowArray(*this, sizeof(char*)); }
void UIColors::Grow() { GrowArray(*this, sizeof(UIRowColors)); }
