#include "guard.h"
#include "ui_control.h"

extern "C" {
unsigned __cdecl strlen(const char*);
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
void* __cdecl memset(void*, int, unsigned);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
__declspec(dllimport) char* __cdecl strncpy(char*, const char*, unsigned);
__declspec(dllimport) char* __cdecl strstr(const char*, const char*);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);

// Unreferenced diagnostic beside the material constructor strings in .data.
// The original use and linkage of the path are unknown.
char g_materialSourcePath[] = "F:\\prejects\\shine2\\ShineDll\\Engine\\Client\\Material.cpp";
}

struct CMaterial {
    int index;
    char name[64];
    int type, footSound, rightFootSound, hitSound, explodeSound, ambientSound;
    float friction;
    int field60;

    CMaterial() {
        type = 0;
        strcpy(name, "<Unknown>");
        // The constructor leaves rightFootSound untouched.
        footSound = hitSound = explodeSound = ambientSound = 0;
        field60 = 0;
        friction = 1.0f;
    }
};

typedef char CheckMaterialSize[sizeof(CMaterial) == 100 ? 1 : -1];
extern ShineArray g_materials;

CMaterial* MaterialFindOrCreateByName(const char* name, int fallbackToDefault) {
    SHINE_GUARD("CMaterial::mfForName") {
        if (!name || !*name)
            g_pEngineHost->ErrorFormatted("CMaterial::mfForName: NULL name\n");

        CMaterial* material;
        for (int i = 0; i < g_materials.count; ++i) {
            material = ((CMaterial**)g_materials.data)[i];
            if (!_stricmp(material->name, name))
                return material;
        }
        if (i == g_materials.count) {
            if (fallbackToDefault)
                return ((CMaterial**)g_materials.data)[0];
            material = new CMaterial;
        }
        if (!material)
            return 0;
        if (++g_materials.count > g_materials.capacity) {
            g_materials.capacity = g_materials.count + (g_materials.count >> 2) + 32;
            void* old = g_materials.data;
            g_materials.data = g_pMemoryAllocator->Reallocate(
                old, g_materials.capacity * sizeof(CMaterial*), (unsigned)"TArray");
        }
        strcpy(material->name, name);
        ((CMaterial**)g_materials.data)[i] = material;
        material->index = i;
        return material;
    } SHINE_UNGUARD
}

struct ClientMenuImage {
    int fields00[2];
    unsigned field08;
    int fields0c[4];
    unsigned handle;
};

struct PreviewScene;
struct ClientMenuDisplay {
    virtual void Slot00();
    virtual void DrawText(const char*, int, int, int);
    virtual void Slot08();
    virtual void Slot0c();
    virtual void Slot10();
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
    virtual void DrawScene(PreviewScene*);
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
    virtual void Slot94();
    virtual void Slot98();
    virtual void Slot9c();
    virtual void SlotA0();
    virtual void SlotA4();
    virtual void SlotA8();
    virtual int LoadPortrait(const char*, int);
    virtual void SlotB0();
    virtual void SlotB4();
    virtual void SlotB8();
    virtual void SlotBc();
    virtual void SlotC0();
    virtual void SlotC4();
    virtual void SlotC8();
    virtual void SlotCc();
    virtual void SlotD0();
    virtual void SlotD4();
    virtual void SlotD8();
    virtual void SlotDc();
    virtual void SlotE0();
    virtual void SlotE4();
    virtual void SlotE8();
    virtual void SlotEc();
    virtual void SlotF0();
    virtual ClientMenuImage* LoadImage(const char*, int, int, int);
    virtual void SlotF8();
    virtual void SlotFc();
    virtual void Slot100();
    virtual void Slot104();
    virtual void Slot108();
    virtual void Slot10c();
    virtual void Slot110();
    virtual void Slot114();
    virtual const char* RendererName();
};

extern "C" ClientMenuDisplay* g_pIRender3D;

struct RadioOrder {
    int command;
    char label[64];
};
RadioOrder g_ctfOrders[] = {
    {1, "CTF_COM_DefendFlag"}, {2, "CTF_COM_GetFlag"},
    {3, "CTF_COM_ReturnFlag"}, {5, "CTF_COM_DefendCarrier"}
};
RadioOrder g_domOrders[] = {
    {11, "DOM_COM_DefendPoint"}, {12, "DOM_COM_FreeHunt"},
    {13, "DOM_COM_AttackPoints"}, {14, "DOM_COM_CoverMyButt"}
};
// The three modes reserve four orders each. Assault initializes only three.
RadioOrder g_assaultOrders[4] = {
    {22, "ASS_COM_GuardBase"}, {23, "ASS_COM_GetFlag"}, {24, "ASS_COM_FreeHunt"}
};

struct PlayerPortrait {
    char filename[64], model[64];
};
// The sixth entry really does use the same search key as the first.
PlayerPortrait g_playerPortraits[] = {
    {"baster_hi.tga", "baster"}, {"cat_hi.tga", "cat"},
    {"fatman_hi.tga", "fatman"}, {"KC_301F_hi.tga", "kc_301f"},
    {"lr300_hi.tga", "lr300"}, {"mario_hi.tga", "baster"},
    {"paul_hi.tga", "paul"}, {"RD_600M_hi.tga", "rd_600m"},
    {"Rock_Ray_hi.tga", "rock_ray"}, {"ron_hi.tga", "ron"}
};
extern int g_portraitHandles[10], g_radioLabelsInitialized;

void StringUppercaseAsciiInPlace(char* text) {
    int length = strlen(text);
    for (int i = 0; i < length; ++i)
        if (text[i] >= 'a' && text[i] <= 'z')
            text[i] -= 'a' - 'A';
}

int CommandMenuFindPlayerIconByModelName(const char* model) {
    char upper[256];
    strncpy(upper, model, 255);
    upper[255] = 0;
    StringUppercaseAsciiInPlace(upper);
    for (int i = 0; i < 10; ++i)
        if (strstr(upper, g_playerPortraits[i].model))
            return g_portraitHandles[i];
    return -1;
}

struct MenuLocalizedText {
    int fields00[3];
    const char* text;
};

MenuLocalizedText* __stdcall NameTableGetEntryIfInRange(int index) {
    if (index >= Localization::overrides.count)
        return 0;
    return ((MenuLocalizedText**)Localization::overrides.data)[index];
}

static inline const char* LocalizedLabel(NameHandle name) {
    MenuLocalizedText* entry;
    if (name.index < Localization::overrides.count &&
        (entry = ((MenuLocalizedText**)Localization::overrides.data)[name.index]) != 0)
        return entry->text;
    return name.Text();
}

void CommandMenuInitializeLabelsAndIcons() {
    if (!g_radioLabelsInitialized) {
        g_radioLabelsInitialized = 1;
        for (int i = 0; i < 4; ++i)
            strcpy(g_ctfOrders[i].label, LocalizedLabel(NameHandle(g_ctfOrders[i].label, 0)));
        for (i = 0; i < 4; ++i)
            strcpy(g_domOrders[i].label, LocalizedLabel(NameHandle(g_domOrders[i].label, 0)));
        for (i = 0; i < 3; ++i)
            strcpy(g_assaultOrders[i].label, LocalizedLabel(NameHandle(g_assaultOrders[i].label, 0)));
    }
    for (int j = 0; j < 10; ++j) {
        char path[256];
        strcpy(path, "interface/");
        strcat(path, g_playerPortraits[j].filename);
        g_portraitHandles[j] = g_pIRender3D->LoadPortrait(path, 0);
        StringUppercaseAsciiInPlace(g_playerPortraits[j].model);
    }
}

// With no renderer the original leaves EAX unspecified.
#pragma warning(push)
#pragma warning(disable: 4715)
unsigned ResolveUIServerMapPreviewResource(UIImageDescriptor* image) {
    if (g_pIRender3D) {
        ClientMenuImage* resource = g_pIRender3D->LoadImage(image->name, -1, 6, 0);
        image->handle = resource->handle;
        return resource->field08;
    }
}
#pragma warning(pop)

struct RendererSelection {
    int type;
    char name[32], suffix[32];
};
extern RendererSelection g_currentRenderer, g_savedRenderer;

void ParseRendererSelection(const char* text, RendererSelection* selection) {
    for (int i = 0; text[i] != '.' && text[i]; ++i)
        selection->name[i] = text[i];
    selection->name[i] = 0;
    if (text[i])
        strcpy(selection->suffix, text + i + 1);
    else
        strcpy(selection->suffix, "Auto");
    if (!_stricmp(selection->name, "RendOGL"))
        selection->type = 0;
    else if (!_stricmp(selection->name, "RendD3D8"))
        selection->type = 1;
    else {
        strcpy(selection->name, "RendOGL");
        selection->type = 0;
    }
}

void UIReadAndSnapshotRendererSelection() {
    char text[256];
    strcpy(text, g_pIRender3D->RendererName());
    ParseRendererSelection(text, &g_currentRenderer);
    g_savedRenderer = g_currentRenderer;
}

struct CommandMenuInput {
    int fields00[4], menu10, menu14, field18, menu1c, commandMenu, fields24[3];
    unsigned char down[256], released[256];
    int events[256], count, active, tauntActive, tauntVisible;

    void CommandMenuClearKeyState();
    void CommandMenuQueueKeyDown(int key);
    void CommandMenuQueueKeyUp(int key);
    void CommandMenuProcessKeyQueue();
    void CommandMenuHandleKeyDown(int key, int flags);
    void CommandMenuHandleKeyUp(int key, int flags);
    int CommandMenuConsumeKeyRelease(int key);
    void CommandMenuEnterInputMode();
    void CommandMenuLeaveInputMode();
    void ClientDrawAndHandleTauntMenu();
};

struct MenuInputDevice {
    virtual void Slot00();
    virtual void Slot04();
    virtual void Slot08();
    virtual void ClearKeys();
};

struct MenuHost : ShineEngineHost {
    MenuInputDevice* input;
};

extern CommandMenuInput g_commandMenu;
extern int g_eKey_dest, g_commandKeyFlags, g_commandMenuStage, g_menuCursorY;
extern CConsole g_console;

void CommandMenuInput::CommandMenuClearKeyState() {
    memset(down, 0, sizeof(down));
    memset(released, 0, sizeof(released));
    count = 0;
}

void CommandMenuInput::CommandMenuQueueKeyDown(int key) {
    if (count < 256) {
        events[count] = key;
        ++count;
    }
}

void CommandMenuInput::CommandMenuQueueKeyUp(int key) {
    if (count < 256) {
        events[count] = key + 0x4000;
        ++count;
    }
}

void CommandMenuInput::CommandMenuProcessKeyQueue() {
    if (g_eKey_dest == 5) {
        memset(released, 0, sizeof(released));
        for (int i = 0; i < count; ++i) {
            int key = events[i];
            if (key & 0x4000) {
                released[key - 0x4000] = 1;
                down[key - 0x4000] = 0;
            } else {
                down[key] = 1;
            }
        }
        count = 0;
    }
}

void CommandMenuInput::CommandMenuHandleKeyDown(int key, int flags) {
    g_commandKeyFlags = flags;
    if (key >= 0 && key <= 255)
        down[key] = 1;
    CommandMenuQueueKeyDown(key);
}

void CommandMenuInput::CommandMenuHandleKeyUp(int key, int) {
    if (key >= 0 && key <= 255)
        down[key] = 0;
    CommandMenuQueueKeyUp(key);
}

int CommandMenuInput::CommandMenuConsumeKeyRelease(int key) {
    // VC6 reloads the argument for the uninitialized result on invalid keys.
    int result;
    if (key >= 0 && key <= 255)
        result = released[key];
    // The original clears the byte even when the bounds check failed.
    released[key] = 0;
    return result;
}

void CommandMenuInput::CommandMenuEnterInputMode() {
    CommandMenuClearKeyState();
    g_eKey_dest = 5;
}

void CommandMenuInput::CommandMenuLeaveInputMode() {
    g_eKey_dest = 0;
    static_cast<MenuHost*>(g_pEngineHost)->input->ClearKeys();
}

void CommandMenuCloseAndReset() {
    g_commandMenu.CommandMenuLeaveInputMode();
    g_commandMenu.commandMenu = 0;
    g_commandMenu.active = 0;
    g_commandMenuStage = 0;
}

char g_tauntLabels[5][16] = {"TAU_STR1", "TAU_STR2", "TAU_STR3", "TAU_STR4", "TAU_STR5"};

void CommandMenuInput::ClientDrawAndHandleTauntMenu() {
    if (menu10 || menu1c || menu14 || commandMenu || !tauntActive)
        return;
    if (tauntVisible) {
        g_menuCursorY = 100;
        for (int i = 0; i < 5; ++i) {
            char line[256];
            g_menuCursorY += 10;
            sprintf(line, "%i : %s", i + 1, LocalizedLabel(NameHandle(g_tauntLabels[i], 0)));
            g_pIRender3D->DrawText(line, 9, -1, 1);
            if (CommandMenuConsumeKeyRelease('1' + i)) {
                CommandMenuCloseAndReset();
                tauntVisible = 0;
                tauntActive = 0;
                sprintf(line, "say %s\n", LocalizedLabel(NameHandle(g_tauntLabels[i], 0)));
                g_console.Execute(line);
                return;
            }
        }
    } else {
        CommandMenuEnterInputMode();
        tauntVisible = 1;
    }
}

struct PreviewObject {
    unsigned char state[0x94];
    unsigned char model;
    unsigned char fields95[0x160 - 0x95];
    float origin[3], axis[3][3], angles[3];
    unsigned char animation[0x350 - 0x19c];
    int flags;
    void* effector;
    void* lightFlare;
    unsigned char fields35c[0x400 - 0x35c];
    PreviewObject() {
        memset(origin, 0, sizeof(origin) + sizeof(axis));
        flags = 0;
        effector = lightFlare = 0;
    }
};

struct PreviewScene {
    UIRect viewport;
    float fovX, fovY;
    int fields1c[6];
    float axis[3][3];
    int fields58[9], flags, fields80[3], count;
    PreviewObject** objects;
    int fields94[11];
};

struct PreviewModel {
    unsigned char fields00[0x118];
    float mins[3], maxs[3];
};

typedef char CheckPreviewObjectSize[sizeof(PreviewObject) == 0x400 ? 1 : -1];
typedef char CheckPreviewSceneSize[sizeof(PreviewScene) == 0xc0 ? 1 : -1];

struct UIPreviewClient {
    void Preview(UIRect* viewport, int model, int flags, float scale, float* angles);
};

struct PreviewGame {
    void ResetClientFrameStateAndNotifyRenderer();
};

extern "C" {
extern PreviewModel*** g_modelTable;
double __cdecl atan2(double, double);
double __cdecl tan(double);
}
extern PreviewGame g_previewGame;
extern PreviewObject** g_queuedObjects;
extern int g_queuedObjectCount;
extern float g_vectorOrigin[3], g_uiWidth;
void __fastcall ClientQueueObjectUpTo1024(PreviewObject*);
void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);

void UIPreviewClient::Preview(UIRect* viewport, int index, int, float scale, float* angles) {
    PreviewObject object;
    PreviewScene scene;
    PreviewModel* model = (*g_modelTable)[index];
    if (model && g_queuedObjects) {
        float mins[3], maxs[3], position[3], right[3];
        mins[0] = model->mins[0];
        mins[1] = model->mins[1];
        mins[2] = model->mins[2];
        maxs[0] = model->maxs[0];
        maxs[1] = model->maxs[1];
        maxs[2] = model->maxs[2];

        // The preview fits the model using its scaled vertical extent.
        scale = 1.0f / scale;
        mins[0] *= scale;
        mins[1] *= scale;
        mins[2] *= scale;
        maxs[0] *= scale;
        maxs[1] *= scale;
        maxs[2] *= scale;

        memset(&scene, 0, sizeof(scene));
        scene.viewport = *viewport;
        scene.flags = 2;
        scene.axis[0][0] = 1;
        scene.axis[0][1] = 0;
        scene.axis[0][2] = 0;
        scene.axis[1][0] = 0;
        scene.axis[1][1] = 1;
        scene.axis[1][2] = 0;
        scene.axis[2][0] = 0;
        scene.axis[2][1] = 0;
        scene.axis[2][2] = 1;

        const double pi = 3.141592653589793;
        scene.fovX = (float)(int)(viewport->width / g_uiWidth * 90.0f);
        float distance = viewport->width / tan(scene.fovX / 360.0f * pi);
        scene.fovY = (float)(atan2(viewport->height, distance) * (360.0 / pi));
        position[0] = (float)((maxs[2] - mins[2]) * 0.7 /
                              tan(((float)(scene.fovX * (float)pi) / 180.0f) / 2.0));
        position[1] = (maxs[1] + mins[1]) * 0.5;
        position[2] = (float)((maxs[2] + mins[2]) * -0.5);

        // The view borrows the queued object until DrawScene returns.
        memset(&object, 0, sizeof(object));
        g_previewGame.ResetClientFrameStateAndNotifyRenderer();
        ClientQueueObjectUpTo1024(&object);
        object.origin[0] = position[0];
        object.origin[1] = position[1];
        object.origin[2] = position[2];
        AnglesToForwardRightUpVectors(angles, object.axis[0], right, object.axis[2]);
        object.axis[1][0] = g_vectorOrigin[0] - right[0];
        object.axis[1][1] = g_vectorOrigin[1] - right[1];
        object.axis[1][2] = g_vectorOrigin[2] - right[2];
        object.angles[0] = angles[0];
        object.angles[1] = angles[1];
        object.angles[2] = angles[2];
        object.model = (unsigned char)index;
        scene.count = g_queuedObjectCount;
        scene.objects = g_queuedObjects;
        g_pIRender3D->DrawScene(&scene);
    }
}
