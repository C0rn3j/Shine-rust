#ifndef SHINE_ENGINE_UI_LISTS_H
#define SHINE_ENGINE_UI_LISTS_H

#include "ui_label.h"

struct UIColor4 {
    float r, g, b, a;
    UIColor4() {}
    UIColor4(float red, float green, float blue, float alpha)
        : r(red), g(green), b(blue), a(alpha) {}
    operator float*() { return &r; }
    UIColor4& operator=(const UIColor4& other) {
        r = other.r;
        g = other.g;
        b = other.b;
        a = other.a;
        return *this;
    }
};

struct UIFramedButton : UITextImageControl {
    UIFramedButton(int x, int y, int width, int height, const char* text, int command, int style);
    virtual void SetSize(int width, int height);
    virtual void Update();
    virtual void Draw();
    virtual void Attached();
    void SetTint(const float* rgba);
    UIImageDescriptor image44c;
    UIFramePart left, right, middle, underline;
    int style;
    UIColor4 tint;
};

struct UIActionButton : UIFramedButton {
    UIActionButton(int x, int y, int width, int height, const char* text, int command);
};

struct UIFramedTextEdit : UITextEdit {
    UIFramedTextEdit(int x, int y, int width, int height, const char* text);
    virtual void SetSize(int width, int height);
    virtual void Update();
    virtual void Draw();
    virtual void Attached();
    UIFramePart outer, inner;
    UIImageDescriptor decoration;
};

struct UITextList;
struct UIMultiColumnList;

struct UIHorizontalBar : UIScrollbar {
    UIHorizontalBar(int x, int y, int width, int maximum);
    virtual void Attached();
    virtual void Update();
    virtual void Draw();
};

struct UIColumnBar : UIScrollbar {
    UIFramePart backing;
    UIChild* owner;
    static void* operator new(unsigned size);
    UIColumnBar(int x, int y, int width, int height, UIMultiColumnList* list);
    virtual void PointerDown(int x, int y, int button);
    virtual void PointerUp(int x, int y, int button);
    virtual void SetSize(int width, int height);
    virtual void SetValue(int value);
    virtual void Attached();
    virtual void Update();
    virtual void Draw();
};

struct UITextListBar : UIScrollbar {
    UIFramePart backing;
    UIChild* owner;
    static void* operator new(unsigned size);
    UITextListBar(int x, int y, int width, int height, UITextList* list);
    virtual void PointerDown(int x, int y, int button);
    virtual void PointerUp(int x, int y, int button);
    virtual void SetSize(int width, int height);
    virtual void SetValue(int value);
    virtual void Attached();
    virtual void Update();
    virtual void Draw();
};

struct UIBinding {
    const char* name;
    int action;
};

struct UIKeyBindingControl : UIChild {
    UIKeyBindingControl(int x, int y, int height, const UIBinding* binding,
                        const char* label, const char* suffix, const char* alternate);
    virtual ~UIKeyBindingControl();
    virtual bool CanFocus();
    virtual void SetFocus(bool active);
    virtual void SetSize(int width, int height);
    virtual void PointerEnter();
    virtual void PointerLeave();
    virtual void PointerDown(int x, int y, int button);
    virtual void Key(int key, int flags);
    virtual void Draw();
    virtual void Update();
    virtual void Attached();
    void LoadBindings();
    void AddKey(int key, bool bind);
    void RefreshText();
    void WriteConfig();
    void RegisterKey(int key);
    UIImageDescriptor border, background, clearButton;
    char display[255], label[255], suffix[255], alternate[255];
    int primary, secondary, special;
    bool hovering, idle;
    char* name;
    int action;
    void (*onChange)(int);
};

struct UIChoiceItem {
    UIRect rect;
    char* text;
    int imageX, imageY, textX, textY;
};

struct UIChoiceControl : UIChild {
    UIChoiceControl(int x, int y, int width, int mode);
    virtual ~UIChoiceControl();
    virtual bool CanFocus();
    virtual void SetSize(int width, int height);
    virtual void PointerDown(int x, int y, int button);
    virtual void PointerMove(int x, int y);
    virtual void PointerEnter();
    virtual void PointerLeave();
    virtual void Key(int key, int flags);
    virtual void Draw();
    virtual void Update();
    virtual void Attached();
    void Layout();
    void Append(const char* text);
    int count;
    UIChoiceItem* items[255];
    int selected;
    UIImageDescriptor normal, hover, checked;
    int hovered;
    bool hovering;
    void (*onChange)();
};

struct UIRowColors {
    float hover[4], normal[4], pressed[4];
    UIRowColors() {}
    UIRowColors& operator=(const UIRowColors&);
};

struct UIPointers : ShineArray {
    int Count() const { return count; }
    void Extend(int n);
    void Append(void* value) {
        int i = count;
        Extend(1);
        static_cast<void**>(data)[i] = value;
    }
};

struct UIStrings : UIPointers {
    char*& operator[](int i) { return static_cast<char**>(data)[i]; }
    void Grow();
    void Add(char* value) {
        int i = count++;
        if (count > capacity) {
            capacity = count + (count >> 2) + 32;
            Grow();
        }
        (*this)[i] = value;
    }
};

struct UIColors : ShineArray {
    UIRowColors& operator[](int i) { return static_cast<UIRowColors*>(data)[i]; }
    void Extend(int n);
    void Grow();
    void Append(UIRowColors value) {
        int i = count;
        Extend(1);
        (*this)[i] = value;
    }
    void Add(UIRowColors value) {
        int i = count++;
        if (count > capacity) {
            capacity = count + (count >> 2) + 32;
            Grow();
        }
        (*this)[i] = value;
    }
};

struct UIColumns : ShineArray {
    int& operator[](int i) { return static_cast<int*>(data)[i]; }
    void Grow() {
        void* old = data;
        unsigned size = capacity * sizeof(int);
        data = g_pMemoryAllocator->Reallocate(old, size, (unsigned)"TArray");
    }
    void Add(int x) {
        int i = count++;
        if (count > capacity) {
            capacity = count + (count >> 2) + 32;
            Grow();
        }
        static_cast<int*>(data)[i] = x;
    }
};

template<class T> struct UIRows : UIPointers {
    T*& operator[](int i) { return static_cast<T**>(data)[i]; }
};

struct UITextList : UIChild {
    UITextList(int x, int y, int width, int height);
    virtual ~UITextList();
    virtual void Draw();
    virtual void Update();
    virtual void Attached();
    virtual void Detached();
    virtual void Show();
    virtual void Hide();
    virtual void SetSize(int width, int height);
    virtual void SetPosition(int x, int y);
    virtual void PointerDown(int x, int y, int button);
    virtual void PointerUp(int x, int y, int button);
    virtual void PointerLeave();
    virtual void PointerMove(int x, int y);
    virtual void Key(int key, int flags);
    virtual void Character(unsigned ch);
    virtual bool CanFocus();
    virtual void AppendColored(const char* text, const float* pressed, const float* hover,
                               const float* normal);
    virtual void Append(const char* text);
    void SetColors(const float* normal, const float* hover, const float* pressed);
    void SetStart(int index);
    void Select(int index);
    void Clear();
    UIStrings lines;
    UIColors colors;
    int selected, hovered, first, end;
    bool field16c, pressed;
    UIImageDescriptor border, highlight, background;
    UIRect rect;
    int lineHeight, visibleRows;
    float pressedColor[4], hoverColor[4], normalColor[4];
    UITextListBar* bar;
};

struct UIMultiColumnList : UIChild {
    UIMultiColumnList(int x, int y, int width, int height);
    virtual ~UIMultiColumnList();
    virtual void Draw();
    virtual void Update();
    virtual void Attached();
    virtual void Detached();
    virtual void SetSize(int width, int height);
    virtual void PointerDown(int x, int y, int button);
    virtual void PointerUp(int x, int y, int button);
    virtual void PointerLeave();
    virtual void PointerMove(int x, int y);
    virtual void Key(int key, int flags);
    virtual void Character(unsigned ch);
    virtual bool CanFocus();
    virtual void __cdecl Append(const char* text, ...);
    virtual void __cdecl SetLastRowColors(UIColor4 normal, UIColor4 hover, UIColor4 pressed, ...);
    void __cdecl AddColumns(int x, ...);
    void SetColors(const float* normal, const float* hover, const float* pressed);
    void SetStart(int index);
    void SetCell(int row, int column, const char* value);
    void Clear();
    UIColumns columns;
    UIRows<UIColors> colors;
    UIRows<UIStrings> rows;
    int selected, hovered, first, end;
    bool field178, pressed;
    UIImageDescriptor border, highlight, background;
    UIRect rect;
    int lineHeight, visibleRows;
    float pressedColor[4], hoverColor[4], normalColor[4];
    UIColumnBar* bar;
};

typedef char CheckUIFramedButton[sizeof(UIFramedButton) == 0x688 ? 1 : -1];
typedef char CheckUIFramedTextEdit[sizeof(UIFramedTextEdit) == 0x668 ? 1 : -1];
typedef char CheckUIChoiceItem[sizeof(UIChoiceItem) == 0x28 ? 1 : -1];
typedef char CheckUIChoiceControl[sizeof(UIChoiceControl) == 0x65c ? 1 : -1];
typedef char CheckUIKeyBindingControl[sizeof(UIKeyBindingControl) == 0x664 ? 1 : -1];
typedef char CheckUIRowColors[sizeof(UIRowColors) == 0x30 ? 1 : -1];
typedef char CheckUIHorizontalBar[sizeof(UIHorizontalBar) == 0x348 ? 1 : -1];
typedef char CheckUIColumnBar[sizeof(UIColumnBar) == 0x3c0 ? 1 : -1];
typedef char CheckUITextListBar[sizeof(UITextListBar) == 0x3c0 ? 1 : -1];
typedef char CheckUITextList[sizeof(UITextList) == 0x2c8 ? 1 : -1];
typedef char CheckUIMultiColumnList[sizeof(UIMultiColumnList) == 0x2d4 ? 1 : -1];

#endif
