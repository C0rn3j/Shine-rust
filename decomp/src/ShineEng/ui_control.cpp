#include "ui_control.h"
#include "config.h"
#include "path_host.h"
#include "cycle_timer.h"

struct _iobuf;
extern "C" {
double __cdecl sin(double);
char* __cdecl strcpy(char*, const char*);
__declspec(dllimport) char* __cdecl strncpy(char*, const char*, unsigned int);
__declspec(dllimport) _iobuf* __cdecl fopen(const char*, const char*);
__declspec(dllimport) unsigned __cdecl fread(void*, unsigned, unsigned, _iobuf*);
}
#pragma intrinsic(strcpy, sin)

unsigned ResolveImage(UIImageDescriptor* image);

void UIChild::UpdatePulse() {
    unsigned lo, hi;
    SHINE_READ_COUNTER(lo, hi)
    float elapsed = SHINE_COUNTER_SECONDS(lo, hi) - pulseStart;
    if (elapsed > 3.14) {
        unsigned startLo, startHi;
        SHINE_READ_COUNTER(startLo, startHi)
        pulseStart = SHINE_COUNTER_SECONDS(startLo, startHi);
        elapsed = 0;
    }
    pulse = (float)sin(elapsed);
}

bool PointInRectangle(int x, int y, const UIRect* rect) {
    if (x >= rect->x && y >= rect->y &&
        x <= rect->x + rect->width && y <= rect->y + rect->height)
        return true;
    return false;
}

void UIChild::Detach() {
    if (parent)
        parent->DetachChild(parentSlot);
}

int UIWindow::FindFreeChild() {
    int i;
    for (i = 0; i < MaxChildren; ++i)
        if (!children[i])
            break;
    // The original rejects the last slot and returns 300 if every slot is used.
    return i == MaxChildren - 1 ? -1 : i;
}

void UIWindow::SetPosition(int x, int y) {
    UIControl::SetPosition(x, y);
    resizeHandle.x = x + bounds.width - 10;
    resizeHandle.y = y + bounds.height - 10;
    resizeHandle.width = 10;
    resizeHandle.height = 10;
}

void UIWindow::SetSize(int width, int height) {
    if (width < minWidth)
        width = minWidth;
    if (height < minHeight)
        height = minHeight;
    clientImage.width = outerImage.width = width;
    clientImage.height = outerImage.height = height;
    resizeHandle.x = bounds.x + width - 10;
    resizeHandle.y = bounds.y + height - 10;
    resizeHandle.width = 10;
    resizeHandle.height = 10;
    UIControl::SetSize(width, height);
    if (onResize)
        onResize();
}

int UIWindow::AddChild(UIChild* child) {
    for (int i = 0; i < MaxChildren; ++i)
        if (children[i] == child)
            return i;
    int slot = FindFreeChild();
    if (slot == -1)
        return -1;
    children[slot] = child;
    ++childCount;
    children[slot]->parentSlot = slot;
    children[slot]->parent = this;
    children[slot]->Attached();
    focus = -1;
    Key(9, 0);
    return slot;
}

bool UIWindow::DetachChild(int i) {
    if (children[i]) {
        children[i]->Detached();
        ClearChild(i);
        --childCount;
    }
    return true;
}

bool UIWindow::DeleteChild(int i) {
    if (children[i]) {
        delete children[i];
        ClearChild(i);
        --childCount;
    }
    return true;
}

UIWindow::UIWindow() {
    active = false;
    style = 7;
    for (int i = 0; i < MaxChildren; ++i)
        ClearChild(i);
    childCount = 0;
    dragging = false;
    outerImage.SetColor(0.5f);
    strcpy(outerImage.name, "Window");
    outerImage.height = 64;
    outerImage.x = 0;
    outerImage.y = 0;
    outerImage.width = 64;
    clientImage.SetColor(1.0f);
    strcpy(clientImage.name, "Window");
    clientImage.height = 64;
    clientImage.x = 0;
    clientImage.y = 0;
    clientImage.width = 64;
    childArea.x = 0;
    childArea.y = 0;
    minWidth = 200;
    minHeight = 100;
    resizing = false;
    closeOnEscape = false;
    focus = -1;
    onClose = 0;
    onResize = 0;
    onDestroy = 0;
}

void UIControl::Show() {
    visible = true;
}

void UIControl::Hide() {
    visible = false;
}

bool UIControl::CanFocus() {
    return false;
}

void UIControl::SetFocus(bool value) {
    focused = value;
}

bool UIWindow::IsActive() {
    return active;
}

void UIWindow::ClearChild(int i) {
    children[i] = 0;
}

void UIWindow::Activate() {
    active = true;
    hovered = -1;
}

void UIWindow::Deactivate() {
    active = false;
    if (hovered != -1)
        children[hovered]->PointerLeave();
}

void UIWindow::PointerLeave() {
    if (hovered != -1)
        children[hovered]->PointerLeave();
    dragging = false;
}

void UIWindow::PointerEnter() {
    dragging = false;
}

void UIWindow::SetStyle(unsigned flags) {
    style = flags;
}

void UIWindow::PointerMove(int x, int y) {
    if (!active)
        return;
    int previous = hovered;
    if (previous != -1) {
        if (children[previous]->HitTest(x - childArea.x, y - childArea.y) && children[previous]->visible) {
            children[hovered]->PointerMove(x - children[previous]->bounds.x - childArea.x,
                                           y - children[previous]->bounds.y - childArea.y);
        } else if (children[previous]->visible) {
            children[hovered]->PointerLeave();
        }
    }
    for (int i = 0; i < childCount; ++i) {
        if (children[i]->HitTest(x - childArea.x, y - childArea.y) && children[i]->visible) {
            children[i]->PointerEnter();
            hovered = i;
        }
    }
}

void UIWindow::PointerDown(int x, int y, int button) {
    // Press visits every visible hit; release stops at the first one.
    for (int i = 0; i < childCount; ++i) {
        if (children[i]->HitTest(x - childArea.x, y - childArea.y) && children[i]->visible) {
            children[i]->PointerDown(x - children[i]->bounds.x - childArea.x,
                                     y - children[i]->bounds.y - childArea.y, button);
            if (children[i]->CanFocus() && i != focus) {
                if (focus != -1)
                    children[focus]->SetFocus(false);
                focus = i;
                children[i]->SetFocus(true);
            }
        }
    }
}

void UIWindow::Update() {
    for (int i = 0; i < childCount; ++i)
        children[i]->Update();
}

void UIWindow::PointerUp(int x, int y, int button) {
    for (int i = 0; i < childCount; ++i) {
        if (children[i]->HitTest(x - childArea.x, y - childArea.y) && children[i]->visible) {
            children[i]->PointerUp(x - children[i]->bounds.x - childArea.x,
                                   y - children[i]->bounds.y - childArea.y, button);
            return;
        }
    }
}

UIWindow::~UIWindow() {
    for (int i = 0; i < MaxChildren; ++i)
        DeleteChild(i);
    if (onDestroy)
        onDestroy();
}

void UIWindow::SetImages(const UIImageDescriptor* outer, const UIImageDescriptor* client) {
    outerImage.color[0] = outer->color[0];
    outerImage.color[1] = outer->color[1];
    outerImage.color[2] = outer->color[2];
    outerImage.color[3] = outer->color[3];
    strcpy(outerImage.name, outer->name);
    outerImage.height = outer->height;
    outerImage.x = outer->x;
    outerImage.y = outer->y;
    outerImage.width = outer->width;
    ResolveImage(&outerImage);
    clientImage.color[0] = client->color[0];
    clientImage.color[1] = client->color[1];
    clientImage.color[2] = client->color[2];
    clientImage.color[3] = client->color[3];
    strcpy(clientImage.name, client->name);
    clientImage.height = client->height;
    clientImage.x = client->x;
    clientImage.y = client->y;
    clientImage.width = client->width;
    ResolveImage(&clientImage);
}

void UIWindow::Draw() {
    if (visible)
        for (int i = 0; i < childCount; ++i)
            children[i]->Draw();
}

void UIWindow::DrawChildText(int i, int dx, int dy, float* color, const char* text,
                             int font, bool unclipped, float scaleX, float scaleY) {
    UIRect rect;
    dx += children[i]->bounds.x + childArea.x;
    rect.x = dx;
    dy += children[i]->bounds.y + childArea.y;
    // Both 1003a529 and 1003a538 store the same adjusted X in the clip rectangle.
    rect.x = dx;
    rect.y = dy;
    rect.width = children[i]->bounds.width;
    rect.height = children[i]->bounds.height;
    if (container)
        container->DrawText(parentSlot, dx, dy, color, text, &rect, font, unclipped, scaleX, scaleY);
}

int UIWindow::TextWidth(const char* text) {
    return container ? container->TextWidth(text) : 0;
}

int UIWindow::GlyphWidth(const char* text) {
    return container ? container->GlyphWidth(text) : 0;
}

void UIWindow::SetString64c(const char* text) {
    strcpy(string64c, text);
}

bool UIWindow::HitDragArea(int x, int y) {
    if (style & 1)
        return PointInRectangle(x, y, &dragArea1) || PointInRectangle(x, y, &dragArea2);
    return false;
}

bool UIWindow::HitResizeHandle(int x, int y) {
    if (style & 16)
        return PointInRectangle(x, y, &resizeHandle);
    return false;
}

bool UIControl::HitTest(int x, int y) {
    return PointInRectangle(x, y, &bounds);
}

bool UIWindow::HitTest(int x, int y) {
    return UIControl::HitTest(x, y) || HitDragArea(x, y);
}

void UIWindow::DrawChildImage(int i, int dx, int dy, UIImageDescriptor* image) {
    if (container)
        container->DrawImage(parentSlot, children[i]->bounds.x + childArea.x + dx,
                             children[i]->bounds.y + childArea.y + dy, image);
}

void UIWindow::DrawChildRect(int i, const UIRect* rect, UIImageDescriptor* image) {
    UIRect dest;
    dest.x = children[i]->bounds.x + childArea.x + rect->x;
    dest.y = children[i]->bounds.y + childArea.y + rect->y;
    dest.width = rect->width;
    dest.height = rect->height;
    if (container)
        container->DrawRect(parentSlot, &dest, image);
}

void UIWindow::SetString854(const char* text) {
    strcpy(string854, text);
}

void UIWindow::Attached() {
    dragging = resizing = false;
    for (int i = 0; i < childCount; ++i)
        children[i]->Attached();
    if (onAttach)
        onAttach();
}

void UIWindow::HandleCommand(int command) {
    if (command == 3) {
        if (onClose)
            onClose();
        if (container)
            container->RemoveWindow(parentSlot);
    }
}

void UIWindow::Close() {
    if (container)
        container->RemoveWindow(parentSlot);
    if (onClose)
        onClose();
}

void UIWindow::SetChildArea(const UIRect* rect) {
    childArea.x = rect->x;
    childArea.y = rect->y;
    childArea.width = rect->width;
    childArea.height = rect->height;
}

void UIWindow::Character(unsigned ch) {
    if (focus != -1)
        children[focus]->Character(ch);
}

void UIWindow::Key(int key, int flags) {
    if (key == 9 && (focus == -1 || !children[focus]->captureKeys)) {
        // Even with no prior focus, Tab tries only childCount - 1 entries.
        int next = focus != -1 ? focus : -1;
        ++next;
        for (int i = 1; i < childCount; ++i, ++next) {
            if (next >= childCount)
                next = 0;
            if (children[next]->CanFocus()) {
                if (focus != -1)
                    children[focus]->SetFocus(false);
                focus = next;
                children[next]->SetFocus(true);
                return;
            }
        }
        return;
    }
    if (key == 27 && (focus == -1 || !children[focus]->captureKeys) && closeOnEscape)
        Close();
    if (focus != -1)
        children[focus]->Key(key, 0);
}

unsigned char UIWindow::Translate(int ch) {
    if (container)
        return container->Translate(ch);
    return 0;
}

extern unsigned char g_characterMap[96];
extern int g_pointerOffsetX, g_pointerOffsetY;

void UIComponentContainer::ResetCursor() {
    if (data)
        delete Cursor();
    data = new UICursorManager;
}

unsigned char UIComponentContainer::Translate(int ch) {
    if (field214 && ch > 32)
        return g_characterMap[ch - 32];
    return ch;
}

const char* UIComponentContainer::Language() {
    return field214 ? (char*)&order[30] : "EN";
}

void UIComponentContainer::ToggleTranslation() {
    field214 = !field214;
}

void UIComponentContainer::Character(unsigned ch) {
    if (current != -1)
        Window(current)->Character(ch);
}

void UIComponentContainer::Key(int key, int flags) {
    if (key == 0x3f4 && flags == 2) {
        ToggleTranslation();
        return;
    }
    if (key == 0x3f2 && flags == 1) {
        ToggleTranslation();
        return;
    }
    if (current != -1)
        Window(current)->Key(key, 0);
}

extern CConfigFile* g_pConfigIni;
extern char g_szSystem_resource_path[64];
extern "C" void __cdecl PathAppendDefaultExtensionUnbounded(char* name, const char* extension);

void UIComponentContainer::LoadLanguage() {
    field218 = -1;
    field21c = -1;
    current = -1;
    char name[128], path[128];
    strcpy(name, "lang");
    PathAppendDefaultExtensionUnbounded(name, ".dat");
    g_pRealShineApp->BuildPath(name, g_szSystem_resource_path, path);
    _iobuf* file = fopen(path, "rb");
    if (file) {
        for (int i = 0; i < 96; ++i)
            fread(&g_characterMap[i], 1, 1, file);
        // The original leaves the file open.
    }
    strncpy((char*)&order[30], g_pConfigIni->GetString("Engine", "Language", "RUS"), 3);
}

int UIComponentContainer::FindFreeWindow() {
    int i;
    for (i = 0; i < 30; ++i)
        if (!slots[i].window)
            break;
    // Same last-slot check as UIWindow::FindFreeChild.
    return i == 29 ? -1 : i;
}

bool UIComponentContainer::SetModal(UIWindow* window, bool owned) {
    if (window && field21c == -1) {
        field21c = AddWindow(window, owned);
        return true;
    }
    field21c = -1;
    return false;
}

void UIComponentContainer::DeactivateCurrent() {
    if (current != -1)
        Window(current)->Deactivate();
}

void UIComponentContainer::ActivateWindow(int index) {
    if (field21c != -1 || !slots[index].window || index == current)
        return;
    DeactivateCurrent();
    current = index;
    if (!(Window(index)->style & 8)) {
        int i;
        for (i = 0; i < count; ++i)
            if (order[i] == index)
                break;
        if (i != count - 1) {
            for (int j = i + 1; j < count; ++j)
                order[j - 1] = order[j];
            order[count - 1] = index;
        }
    }
    Window(current)->Activate();
}

int UIComponentContainer::AddWindow(UIWindow* window, bool owned) {
    if (field21c != -1)
        return -1;
    if (window->container) {
        window->container->RemoveWindow(window->parentSlot);
        if (!window)
            return -1;
    }
    int slot = FindFreeWindow();
    if (slot == -1)
        return -1;
    for (int i = 0; i < 30; ++i) {
        if (slots[i].window == window) {
            ActivateWindow(i);
            return i;
        }
    }
    slots[slot].window = window;
    slots[slot].id = count;
    // Only the low byte of the startup layout's field08 marks ownership.
    *(unsigned char*)&slots[slot].field08 = owned;
    ++count;
    Window(slot)->parentSlot = slot;
    Window(slot)->Update();
    DeactivateCurrent();
    current = slot;
    order[count - 1] = slot;
    Window(current)->Activate();
    Window(current)->container = this;
    Window(current)->Attached();
    return slot;
}

bool UIComponentContainer::RemoveWindow(int index) {
    if (slots[index].window) {
        int i;
        for (i = 0; i < count; ++i)
            if (order[i] == index)
                break;
        if (i != count - 1) {
            for (int j = i + 1; j < count; ++j)
                order[j - 1] = order[j];
            field218 = -1;
        } else if (count > 1) {
            current = order[count - 2];
            field218 = -1;
            Window(current)->Activate();
        } else {
            current = -1;
            field218 = -1;
        }
        --count;
        Window(index)->container = 0;
        if (*(unsigned char*)&slots[index].field08)
            delete Window(index);
        ClearSlot(index);
        if (index == field21c)
            field21c = -1;
    }
    return true;
}

bool UiContainer::Remove(int index) {
    // The shutdown path deletes every window, regardless of its ownership byte.
    if (slots[index].window) {
        int i;
        for (i = 0; i < count; ++i)
            if (order[i] == index)
                break;
        if (i != count - 1) {
            for (int j = i + 1; j < count; ++j)
                order[j - 1] = order[j];
        } else if (count > 1) {
            current = order[count - 2];
            field218 = -1;
            static_cast<UIWindow*>(slots[current].window)->Activate();
        } else {
            current = -1;
            field218 = -1;
        }
        --count;
        delete static_cast<UIWindow*>(slots[index].window);
        ClearSlot(index);
    }
    return true;
}

void UIComponentContainer::Update() {
    for (int i = 0; i < 30; ++i)
        if (slots[i].window)
            Window(i)->Update();
    Cursor()->Update();
}

void UIComponentContainer::PointerMove(int x, int y) {
    Cursor()->Move(x, y);
    if (current != -1 && Window(current)->dragging) {
        Window(current)->SetPosition(x + g_pointerOffsetX, y + g_pointerOffsetY);
        return;
    }
    if (current != -1 && Window(current)->resizing)
        Window(current)->SetSize(x + g_pointerOffsetX, y + g_pointerOffsetY);
    if (field218 != -1 && !Window(field218)->HitTest(x, y))
        Window(field218)->PointerLeave();
    for (int i = count - 1; i >= 0; --i) {
        int slot = order[i];
        if (Window(slot)->HitTest(x, y)) {
            if (slot != field218) {
                Window(slot)->PointerEnter();
                field218 = slot;
            }
            Window(slot)->PointerMove(x - Window(slot)->bounds.x, y - Window(slot)->bounds.y);
            return;
        }
    }
}

void UIComponentContainer::PointerDown(int x, int y, int button) {
    Cursor()->Move(x, y);
    for (int i = count - 1; i >= 0; --i) {
        int slot = order[i];
        if (!Window(slot)->HitTest(x, y) || (field21c != -1 && slot != field21c))
            continue;
        if (slot != current)
            ActivateWindow(slot);
        if (Window(slot)->HitDragArea(x, y) && (Window(current)->style & 4)) {
            Window(current)->dragging = true;
            g_pointerOffsetX = Window(current)->bounds.x - x;
            g_pointerOffsetY = Window(current)->bounds.y - y;
            return;
        }
        if (Window(slot)->HitResizeHandle(x, y) && (Window(current)->style & 16)) {
            Window(current)->resizing = true;
            g_pointerOffsetX = Window(current)->bounds.width - x;
            g_pointerOffsetY = Window(current)->bounds.height - y;
            return;
        }
        Window(current)->PointerDown(x - Window(current)->bounds.x, y - Window(current)->bounds.y, button);
        return;
    }
}

void UIComponentContainer::PointerUp(int x, int y, int button) {
    Cursor()->Move(x, y);
    if (current != -1) {
        if (Window(current)->dragging)
            Window(current)->dragging = false;
        if (Window(current)->resizing)
            Window(current)->resizing = false;
        if (Window(current)->HitTest(x, y))
            Window(current)->PointerUp(x - Window(current)->bounds.x, y - Window(current)->bounds.y, button);
    }
}
