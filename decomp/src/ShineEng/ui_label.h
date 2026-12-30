#ifndef SHINE_ENGINE_UI_LABEL_H
#define SHINE_ENGINE_UI_LABEL_H

#include "ui_control.h"
#include "static_arrays.h"

struct UISegment {
    UISegment& operator=(const UISegment&);
    char* text;
    int x, y, width, field10;
    float color[4];
    int font;
};

struct UISegments : ShineArray {
    void Grow();
    UISegment& operator[](int i) { return static_cast<UISegment*>(data)[i]; }
};

struct UILabel : UIChild {
    static void* operator new(unsigned size);
    UILabel(int x, int y, const char* text, const float* color, bool autoSize);
    virtual ~UILabel();
    virtual void Draw();
    virtual void SetSize(int width, int height);
    virtual void Attached();
    void ClearSegments();
    void SetText(const char* value);
    void SetColor(const float* rgba);
    void Rebuild();  // 1003cb60

    UISegments segments;
    char* text;
    int font, lineHeight, alignment;
    bool autoSize;
    float color[4];
};

struct UITextImageControl : UIChild {
    UITextImageControl(int command);
    virtual ~UITextImageControl();
    virtual void Draw();
    virtual void PointerMove(int x, int y);
    virtual void PointerDown(int x, int y, int button);
    virtual void PointerUp(int x, int y, int button);
    virtual void PointerEnter();
    virtual void PointerLeave();
    virtual void Character(unsigned ch);
    virtual void Key(int key, int flags);
    virtual void Attached();
    virtual void Update();
    virtual bool CanFocus();
    void SetText(const char* value);
    void Layout();  // 1003d250
    void SetColors(const float* normal, const float* hover, const float* down);
    void SetImages(const UIImageDescriptor* normal, const UIImageDescriptor* hover,
                   const UIImageDescriptor* down);

    char text[256];
    float hoverColor[4], normalColor[4], downColor[4];
    int textX, textY, imageX, imageY;
    unsigned state, flags;
    UIImageDescriptor hoverImage, normalImage, downImage, image394;
    int command;
    char fields3f0[0x54];
    int font;
    void (*onClick)();
};

struct UIFramePart {
    UIImageDescriptor image;
    float target, initial;
    UIRect rect;
};

struct UIScrollbar : UIChild {
    UIScrollbar(int orientation);
    virtual ~UIScrollbar();
    virtual void Draw();
    virtual void PointerMove(int x, int y);
    virtual void PointerDown(int x, int y, int button);
    virtual void PointerUp(int x, int y, int button);
    virtual void PointerLeave();
    virtual void SetSize(int width, int height);
    virtual void Slot4c();
    virtual void SetValue(int value);
    void SetRange(int low, int high);
    int GetValue();
    void SetProportional(bool enabled);
    void SetPageStep(int step);
    int GetPageStep();
    void UpdateThumb();

    int orientation;
    UIRect thumb;
    int minimum, maximum, value;
    bool proportional;
    int pageStep;
    bool dragging;
    int dragX, dragY;
    bool hovering;
    int trackWidth, trackHeight, trackX, trackY;
    void (*onChange)();
    UIImageDescriptor thumbImage;
    UIFramePart track, leading, trailing;
};

struct UIImageControl : UIChild {
    UIImageControl(int x, int y, const UIImageDescriptor* image);
    virtual ~UIImageControl();
    virtual void Draw();
    virtual void Update();
    void SetImage(const UIImageDescriptor* source);
    UIImageDescriptor image;
};

struct UIToggle : UITextImageControl {
    UIToggle();
    virtual ~UIToggle();
    virtual void PointerUp(int x, int y, int button);
    virtual void Update();
    virtual void Draw();
    void SetImages(const UIImageDescriptor* normal, const UIImageDescriptor* hover,
                   const UIImageDescriptor* down, const UIImageDescriptor* checkedNormal,
                   const UIImageDescriptor* checkedHover, const UIImageDescriptor* checkedDown);
    bool checked;
    UIImageDescriptor selected, selectedHover, selectedDown;
    void (*onChange)();
};

struct UICheckBox : UIToggle {
    static void* operator new(unsigned size);
    UICheckBox(int x, int y, int width, int height, const char* text);
    virtual void Update();
    virtual void Draw();
    virtual void Attached();
};

struct UITextEdit : UIChild {
    UITextEdit();
    virtual ~UITextEdit();
    virtual void Update();
    virtual void Draw();
    virtual void PointerDown(int x, int y, int button);
    virtual void Character(unsigned ch);
    virtual void Key(int key, int flags);
    virtual void SetPosition(int x, int y);
    virtual void SetSize(int width, int height);
    virtual void Attached();
    virtual bool CanFocus();
    void SetBackground(const UIImageDescriptor* source);
    int FindEnd(int first);
    void UpdateViewport();
    void SetSupplemental(const char* value);
    void SetText(const char* value);
    char text[255], visibleText[255], supplemental[255];
    int caret, start, end;
    bool showSupplemental;
    int textX, textY;
    UIImageDescriptor background, cursor;
    int field50c;
    UIRect caretRect;
    int field524;
};

struct UIFrameWindow : UIWindow {
    UIFrameWindow(int x, int y, int width, int height, const char* title, bool closeButton);
    virtual ~UIFrameWindow();
    virtual void Slot4c();
    virtual void Activate();
    virtual void Deactivate();
    virtual void Attached();
    virtual void Update();
    virtual void Draw();
    virtual void SetSize(int width, int height);
    virtual void SetPosition(int x, int y);
    void Interpolate();
    UIFramePart bar, frame, background;
    char fieldsad0[0x258];
    UITextImageControl* closeButton;
    int step;
    bool hasCloseButton, fieldd31;
};

struct UIDesktopWindow : UIWindow {
    UIDesktopWindow();
    virtual ~UIDesktopWindow();
    virtual void Update();
    virtual void Draw();
    virtual void SetSize(int width, int height);
    UIImageDescriptor backdrop, tiles[6];
    UIRect screen, tileRects[6];
    int tiled, logo;
};

typedef char CheckUIChild[sizeof(UIChild) == 0x144 ? 1 : -1];
typedef char CheckUISegment[sizeof(UISegment) == 0x28 ? 1 : -1];
typedef char CheckUILabel[sizeof(UILabel) == 0x174 ? 1 : -1];
typedef char CheckUITextImageControl[sizeof(UITextImageControl) == 0x44c ? 1 : -1];
typedef char CheckUIScrollbar[sizeof(UIScrollbar) == 0x348 ? 1 : -1];
typedef char CheckUIImageControl[sizeof(UIImageControl) == 0x19c ? 1 : -1];
typedef char CheckUIToggle[sizeof(UIToggle) == 0x55c ? 1 : -1];
typedef char CheckUITextEdit[sizeof(UITextEdit) == 0x528 ? 1 : -1];
typedef char CheckUIFrameWindow[sizeof(UIFrameWindow) == 0xd34 ? 1 : -1];
typedef char CheckUIDesktopWindow[sizeof(UIDesktopWindow) == 0xc70 ? 1 : -1];

#endif
