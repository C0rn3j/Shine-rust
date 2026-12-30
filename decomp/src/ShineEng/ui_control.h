#ifndef SHINE_ENGINE_UI_CONTROL_H
#define SHINE_ENGINE_UI_CONTROL_H

#include "startup.h"

struct UIWindow;
struct UIComponentContainer;

struct UIRect {
    int x, y, width, height;
    int field10;
};

struct UIImageDescriptor {
    int x, y, width, height;
    char name[52];
    unsigned handle;
    float color[4];
    void SetColor(float value) {
        color[0] = color[1] = color[2] = color[3] = value;
    }
};

// Shared prefix of child controls and windows. Their fields diverge at +130.
struct UIControl {
    static void* operator new(unsigned size);
    UIControl() throw();
#ifdef SHINE_UI_NOTHROW_CONTROL_DTOR
    // The list and binding destructors assume that the base vtable reset
    // cannot throw. VC6 does not infer that across translation units.
    __declspec(nothrow)
#endif
    virtual ~UIControl();
    virtual void Draw();
    virtual void PointerMove(int x, int y);
    virtual void PointerDown(int x, int y, int button);
    virtual void PointerUp(int x, int y, int button);
    virtual void PointerEnter();
    virtual void PointerLeave();
    virtual void Character(unsigned ch);
    virtual void Key(int key, int flags);
    virtual void SetPosition(int x, int y);
    virtual void SetSize(int width, int height);
    virtual void Show();
    virtual void Hide();
    virtual bool HitTest(int x, int y);
    virtual void Attached();
    virtual void Detached();
    virtual void Update();
    virtual bool CanFocus();
    virtual void SetFocus(bool focus);

    UIRect bounds;
    int parentSlot;
    char fields1c[255];
    bool focused, visible, captureKeys;
    void (*onDraw)();
    void (*onPress)();
    void (*onKey)(int);
    void (*onAttach)();
};

struct UIChild : UIControl {
    void Detach();
    void UpdatePulse();
    float pulse, pulseStart;
    UIWindow* parent;
    int fields13c[2];
};

struct UIWindow : UIControl {
    UIWindow();
    virtual ~UIWindow();
    virtual void Draw();
    virtual void PointerMove(int x, int y);
    virtual void PointerDown(int x, int y, int button);
    virtual void PointerUp(int x, int y, int button);
    virtual void PointerEnter();
    virtual void PointerLeave();
    virtual void Character(unsigned ch);
    virtual void Key(int key, int flags);
    virtual void SetPosition(int x, int y);
    virtual void SetSize(int width, int height);
    virtual bool HitTest(int x, int y);
    virtual void Attached();
    virtual void Update();
    virtual void Slot4c();
    virtual void Deactivate();
    virtual void Activate();
    virtual bool IsActive();
    virtual void SetChildArea(const UIRect* rect);
    virtual void HandleCommand(int command);
    virtual void SetStyle(unsigned flags);

    int FindFreeChild();
    int AddChild(UIChild* child);
    bool DetachChild(int i);
    bool DeleteChild(int i);
    void ClearChild(int i);
    void SetImages(const UIImageDescriptor* outer, const UIImageDescriptor* client);
    void DrawChildText(int i, int dx, int dy, float* color, const char* text,
                       int font, bool unclipped, float scaleX, float scaleY);
    int TextWidth(const char* text);
    int GlyphWidth(const char* text);
    void SetString64c(const char* text);
    bool HitDragArea(int x, int y);
    bool HitResizeHandle(int x, int y);
    void DrawChildImage(int i, int dx, int dy, UIImageDescriptor* image);
    void DrawChildRect(int i, const UIRect* rect, UIImageDescriptor* image);
    void SetString854(const char* text);
    void Close();
    unsigned char Translate(int ch);

    enum { MaxChildren = 300 };
    bool active, dragging, resizing;
    unsigned style;
    UIRect dragArea1, dragArea2, childArea, resizeHandle;
    UIChild* children[MaxChildren];
    int childCount, field63c;
    UIComponentContainer* container;
    int hovered, focus;
    char string64c[256];
    UIImageDescriptor clientImage, outerImage, image7fc;
    char string854[256];
    int minWidth, minHeight;
    bool closeOnEscape;
    int fields960[2];
    void (*onClose)();
    void (*onDestroy)();
    void (*onResize)();
};

struct UICursorManager {
    UICursorManager();
    virtual void Move(int x, int y);
    virtual void Update();
    void Add(const UIImageDescriptor* image, const UIImageDescriptor* shadow);
    void Draw();
    UIImageDescriptor images[30], shadows[30], extra;
    int trailX[5], trailY[5];
    float trailAlpha[5];
    int current, count, x, y;
    bool trail;
};

// The startup unit owns the container layout. This view adds no storage:
// field214 selects character translation, field218 is the hovered window,
// and field21c is the modal window. Language text starts at order[30].
struct UIComponentContainer : UiContainer {
    UIWindow* Window(int index) { return static_cast<UIWindow*>(slots[index].window); }
    UICursorManager* Cursor() { return static_cast<UICursorManager*>(data); }
    void ResetCursor();
    unsigned char Translate(int ch);
    const char* Language();
    void ToggleTranslation();
    void LoadLanguage();
    void Character(unsigned ch);
    void Key(int key, int flags);
    int FindFreeWindow();
    bool SetModal(UIWindow* window, bool owned);
    void DeactivateCurrent();
    void ActivateWindow(int index);
    int AddWindow(UIWindow* window, bool owned);
    bool RemoveWindow(int index);
    void Update();
    void DrawWindowsAndCursor();
    void PointerMove(int x, int y);
    void PointerDown(int x, int y, int button);
    void PointerUp(int x, int y, int button);
    void DrawText(int index, int x, int y, float* color, const char* text, UIRect* rect,
                  int font, bool unclipped, float scaleX, float scaleY);
    void DrawImage(int index, int x, int y, UIImageDescriptor* image);
    void DrawRect(int index, UIRect* rect, UIImageDescriptor* image);
    int TextWidth(const char* text);
    int GlyphWidth(const char* text);
};

typedef char CheckUIRect[sizeof(UIRect) == 0x14 ? 1 : -1];
typedef char CheckUIImageDescriptor[sizeof(UIImageDescriptor) == 0x58 ? 1 : -1];
typedef char CheckUIControl[sizeof(UIControl) == 0x130 ? 1 : -1];
typedef char CheckUIWindow[sizeof(UIWindow) == 0x974 ? 1 : -1];
typedef char CheckUICursorManager[sizeof(UICursorManager) == 0x154c ? 1 : -1];
typedef char CheckUIComponentContainer[sizeof(UIComponentContainer) == 0x224 ? 1 : -1];

#endif
