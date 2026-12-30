#include "ui_lists.h"
#include "config.h"

extern "C" {
char* __cdecl strcpy(char*, const char*);
void* __cdecl memset(void*, int, unsigned);
}

inline void* UIControl::operator new(unsigned size) {
    void* memory = g_pMemoryAllocator->Allocate(size, (unsigned)"new CMessageReceiver");
    memset(memory, 0, size);
    return memory;
}

extern CConfigFile* g_uiLayout;
extern UIImageControl* g_layoutImage;

UIImageControl* BuildUIImageControlFromConfig(const char* section) {
    UIImageDescriptor image;
    strcpy(image.name, g_uiLayout->GetString(section, "Effector", "White"));
    image.x = g_uiLayout->GetInteger(section, "EX", 0);
    image.y = g_uiLayout->GetInteger(section, "EY", 0);
    image.height = g_uiLayout->GetInteger(section, "EH", 64);
    image.width = g_uiLayout->GetInteger(section, "EW", 64);
    image.color[3] = image.color[2] = image.color[1] = image.color[0] =
        (float)g_uiLayout->GetInteger(section, "EC", 1);
    g_layoutImage = new UIImageControl(
        g_uiLayout->GetInteger(section, "X", 0), g_uiLayout->GetInteger(section, "Y", 0), &image);
    return g_layoutImage;
}

extern UIFramedTextEdit* g_layoutEdit;
UIFramedTextEdit* UIBuildFramedTextEditFromConfig(const char* section) {
    g_layoutEdit = new UIFramedTextEdit(
        g_uiLayout->GetInteger(section, "X", 0), g_uiLayout->GetInteger(section, "Y", 0),
        g_uiLayout->GetInteger(section, "W", 0), g_uiLayout->GetInteger(section, "H", 0),
        g_uiLayout->GetString(section, "Text", "None"));
    return g_layoutEdit;
}

// View of the input-name table at 101767f8. The original uses the Action
// setting directly as an index, including its out-of-range default of 100.
extern UIBinding g_layoutBindings[];
extern UIKeyBindingControl* g_layoutBinding;
UIKeyBindingControl* UIBuildKeyBindingControlFromConfig(const char* section) {
    g_layoutBinding = new UIKeyBindingControl(
        g_uiLayout->GetInteger(section, "X", 0), g_uiLayout->GetInteger(section, "Y", 0),
        g_uiLayout->GetInteger(section, "H", 0),
        &g_layoutBindings[g_uiLayout->GetInteger(section, "Action", 100)],
        g_uiLayout->GetString(section, "Name", "None"),
        g_uiLayout->GetString(section, "Text", "None"), 0);
    return g_layoutBinding;
}

extern UIMultiColumnList* g_layoutColumns;
UIMultiColumnList* UIBuildMultiColumnListFromConfig(const char* section) {
    g_layoutColumns = new UIMultiColumnList(
        g_uiLayout->GetInteger(section, "X", 0), g_uiLayout->GetInteger(section, "Y", 0),
        g_uiLayout->GetInteger(section, "W", 0), g_uiLayout->GetInteger(section, "H", 0));
    return g_layoutColumns;
}

extern UITextList* g_layoutList;
UITextList* UIBuildTextListFromConfig(const char* section) {
    g_layoutList = new UITextList(
        g_uiLayout->GetInteger(section, "X", 0), g_uiLayout->GetInteger(section, "Y", 0),
        g_uiLayout->GetInteger(section, "W", 0), g_uiLayout->GetInteger(section, "H", 0));
    return g_layoutList;
}

extern UIFrameWindow* g_layoutWindow;
UIFrameWindow* UIBuildWindowFromConfig(const char* section) {
    g_layoutWindow = new UIFrameWindow(
        g_uiLayout->GetInteger(section, "X", 60), g_uiLayout->GetInteger(section, "Y", 30),
        g_uiLayout->GetInteger(section, "W", 100), g_uiLayout->GetInteger(section, "H", 100),
        g_uiLayout->GetString(section, "Text", "None"),
        g_uiLayout->GetInteger(section, "CLOSED", 0) != 0);
    bool autoClose = g_uiLayout->GetInteger(section, "AutoClosed", 0) != 0;
    g_layoutWindow->closeOnEscape = autoClose;
    return g_layoutWindow;
}

extern UIChoiceControl* g_layoutChoice;
UIChoiceControl* UIBuildChoiceControlFromConfig(const char* section) {
    g_layoutChoice = new UIChoiceControl(
        g_uiLayout->GetInteger(section, "X", 0), g_uiLayout->GetInteger(section, "Y", 0),
        g_uiLayout->GetInteger(section, "W", 100), g_uiLayout->GetInteger(section, "Type", 0));
    return g_layoutChoice;
}

extern UIHorizontalBar* g_layoutBar;
UIHorizontalBar* UIBuildWrappedTextScrollbarFromConfig(const char* section) {
    g_layoutBar = new UIHorizontalBar(
        g_uiLayout->GetInteger(section, "X", 0), g_uiLayout->GetInteger(section, "Y", 0),
        g_uiLayout->GetInteger(section, "W", 0), g_uiLayout->GetInteger(section, "Range", 10));
    return g_layoutBar;
}

extern UIFramedButton* g_layoutButton;
UIFramedButton* BuildUIMessageReceiverFromConfig(const char* section) {
    g_layoutButton = new UIFramedButton(
        g_uiLayout->GetInteger(section, "X", 0), g_uiLayout->GetInteger(section, "Y", 0),
        g_uiLayout->GetInteger(section, "W", 0), g_uiLayout->GetInteger(section, "H", 0),
        g_uiLayout->GetString(section, "Text", "None"), g_uiLayout->GetInteger(section, "MR", 0), 0);
    return g_layoutButton;
}

UIFramedButton* BuildUIMessageReceiverControlType1(const char* section) {
    g_layoutButton = new UIActionButton(
        g_uiLayout->GetInteger(section, "X", 0), g_uiLayout->GetInteger(section, "Y", 0),
        g_uiLayout->GetInteger(section, "W", 0), g_uiLayout->GetInteger(section, "H", 0),
        g_uiLayout->GetString(section, "Text", "None"), g_uiLayout->GetInteger(section, "MR", 0));
    return g_layoutButton;
}
