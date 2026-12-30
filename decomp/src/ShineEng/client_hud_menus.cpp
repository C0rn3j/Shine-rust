#include "client_snapshot.h"
#include "loading_text.h"
#include "console_draw.h"
#include "console_variables.h"
#include "rules_profile.h" // VC6 orders the scoreboard count loads differently without this header.

// Local view of the HUD, including the input queue used by the menus.
struct ScreenHud {
    int field00, atlas, field08, lastKey, field10, startChat, teamChat;
    int joinRequested, commandMenu, pickup;
    float pickupStart, crosshairScale;
    unsigned char down[256], released[256];
    int events[256], count, active, tauntActive, tauntVisible;

    void EnterInputMode();
    void LeaveInputMode();
    int ConsumeKeyRelease(int key);
    void DrawJoinMenu();
    void DrawCommandMenu();
    void DrawScoreboard();
};

struct MenuLocalizedText {
    int fields00[3];
    const char* text;
};

struct BrowserLocalizer {
    MenuLocalizedText* Lookup(int);
};

extern CConsole g_console;
extern "C" {
extern SnapshotHudDisplay* g_pIRender3D;
extern int g_nScreen_cursor_y, g_nScreen_cursor_x;
extern int g_joinMenuVisible;
extern BrowserLocalizer g_localizer;
char* __cdecl strcpy(char*, const char*);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
}

// The by-value path copies the name and calls the localizer. The reference
// path below checks the override table directly.
static inline const char* MenuLabel(NameHandle name) {
    MenuLocalizedText* entry = g_localizer.Lookup(name.index);
    if (entry)
        return entry->text;
    return name.Text();
}

static inline const char* Label(const NameHandle& name) {
    AppLocalizedText* entry;
    if (name.index < Localization::overrides.count &&
        (entry = ((AppLocalizedText**)Localization::overrides.data)[name.index]) != 0)
        return entry->text;
    return name.Text();
}

void ScreenHud::DrawJoinMenu() {
    if (field10)
        return;
    g_pIRender3D->SetFont(1);
    if (!g_joinMenuVisible) {
        if (joinRequested) {
            g_joinMenuVisible = 1;
            joinRequested = 0;
            EnterInputMode();
        }
        return;
    }

    char line[256];
    if (ConsumeKeyRelease('1')) {
        strcpy(line, "color 1");
        g_console.CConsole::Execute(line);
        g_joinMenuVisible = 0;
        LeaveInputMode();
        return;
    }
    if (ConsumeKeyRelease('2')) {
        strcpy(line, "color 2");
        g_console.CConsole::Execute(line);
        g_joinMenuVisible = 0;
        LeaveInputMode();
    }
    if (ConsumeKeyRelease(10) || ConsumeKeyRelease('3')) {
        g_joinMenuVisible = 0;
        LeaveInputMode();
    }
    g_nScreen_cursor_y = 200;
    strcpy(line, MenuLabel(NameHandle("JM_PleaseSelect", 0)));
    g_pIRender3D->DrawText(line, 9, -1, 1);
    g_nScreen_cursor_y += 16;
    sprintf(line, "%s \\b0/0/255/255|%s", MenuLabel(NameHandle("JM_Join1", 0)),
            Label(NameHandle("JM_Blue", 0)));
    g_pIRender3D->DrawText(line, 9, -1, 1);
    g_nScreen_cursor_y += 16;
    sprintf(line, "%s \\b255/0/0/255|%s", Label(NameHandle("JM_Join2", 0)),
            Label(NameHandle("JM_Red", 0)));
    g_pIRender3D->DrawText(line, 9, -1, 1);
    g_nScreen_cursor_y += 16;
    sprintf(line, "%s", Label(NameHandle("JM_NeverMind", 0)));
    g_pIRender3D->DrawText(line, 9, -1, 1);
}

struct RadioOrder {
    int command;
    char label[64];
};

struct RadioModel {
    int field00;
    char name[1];
};

struct RadioObject {
    unsigned char fields00[0x94], model;
};

extern RadioOrder g_ctfOrders[], g_domOrders[], g_assaultOrders[];
extern int g_commandMenuStage;
void CommandMenuCloseAndReset();

extern "C" {
extern ScreenHud g_screenHud;
extern int g_radioRecipient;
extern char g_radioRecipientName[];
extern int g_nClient_game_type, g_nClient_player_entity_num;
extern int g_nScoreboard_max_clients, g_nScoreboard_max_bots;
extern ClientScoreEntry* g_pScoreboard_entries;
extern RadioObject** g_ppClientMoveObjects;
extern RadioModel*** g_modelTable;
int __cdecl FindPlayerIcon(char*);
unsigned __cdecl strlen(const char*);
}

void ScreenHud::DrawCommandMenu() {
    if (field10 || joinRequested || startChat || !commandMenu)
        return;
    int type = g_nClient_game_type & 127;
    if (type == 2) {
        commandMenu = 0;
        return;
    }
    if (type == 4) {
        commandMenu = 0;
        return;
    }
    int players = g_nScoreboard_max_clients + g_nScoreboard_max_bots;
    ClientScoreEntry* self = 0;
    for (int i = 0; i < players; ++i) {
        self = &g_pScoreboard_entries[i];
        if (self->entity == g_nClient_player_entity_num)
            break;
    }
    if (!self || i >= players)
        return;
    if (type == 6 && self->team == 1)
        return;

    if (active) {
        char line[256], message[256];
        g_pIRender3D->SetFont(1);
        switch (g_commandMenuStage) {
        case 1: {
            g_nScreen_cursor_y = 100;
            ((ConsoleDisplay*)g_pIRender3D)->DrawText(Label(NameHandle("COM_Select_Bot", 0)), 9, -1, 1);
            g_nScreen_cursor_x = ((ConsoleDisplay*)g_pIRender3D)->width / 2 - 100;
            g_nScreen_cursor_y += 10;
            sprintf(line, "1 : %s", Label(NameHandle("COM_MENU_Everyone", 0)));
            g_pIRender3D->DrawText(line, 1, -1, 1);
            int key = 0;
            for (i = 0; i < players; ++i) {
                ClientScoreEntry* p = &g_pScoreboard_entries[i];
                if (!*p->name || p->entity == g_nClient_player_entity_num || p->team != self->team)
                    continue;
                ++key;
                g_nScreen_cursor_x = ((ConsoleDisplay*)g_pIRender3D)->width / 2 - 100;
                g_nScreen_cursor_y += 12;
                RadioObject* obj = g_ppClientMoveObjects[p->entity];
                if (obj) {
                    RadioModel* model = (*g_modelTable)[obj->model];
                    int icon = FindPlayerIcon(model->name);
                    if (icon != -1)
                        ((ConsoleDisplay*)g_pIRender3D)->DrawLogo(icon, g_nScreen_cursor_x - 36,
                            g_nScreen_cursor_y - 4, 32, 32, 1);
                }
                sprintf(line, "%i : %s", key + 1, p->name);
                g_pIRender3D->DrawText(line, 1, -1, 1);
                if (ConsumeKeyRelease('1' + key)) {
                    g_radioRecipient = i;
                    g_commandMenuStage = 2;
                    strcpy(g_radioRecipientName, p->name);
                    return;
                }
                if (ConsumeKeyRelease('1')) {
                    // The original stores -1 for everyone and still indexes the recipient on send.
                    g_radioRecipient = -1;
                    g_commandMenuStage = 2;
                    strcpy(g_radioRecipientName, Label(NameHandle("COM_Everyone", 0)));
                    return;
                }
                if (key >= 8)
                    break;
            }
            g_nScreen_cursor_x = ((ConsoleDisplay*)g_pIRender3D)->width / 2 - 100;
            g_nScreen_cursor_y += 12;
            sprintf(line, "0 : %s", Label(NameHandle("COM_Cancel", 0)));
            g_pIRender3D->DrawText(line, 1, -1, 1);
            if (ConsumeKeyRelease('0')) {
                g_screenHud.commandMenu = 0;
                g_screenHud.active = 0;
                g_commandMenuStage = 0;
                CommandMenuCloseAndReset();
            }
            break;
        }

        case 2:
            g_nScreen_cursor_x = ((ConsoleDisplay*)g_pIRender3D)->width / 2 - 100;
            g_nScreen_cursor_y = 100;
            ((ConsoleDisplay*)g_pIRender3D)->DrawText(Label(NameHandle("COM_Select_Command", 0)), 9, -1, 1);
            if (type == 3) {
                int key = '1';
                for (i = 0; i < 4; ++i, ++key) {
                    g_nScreen_cursor_x = ((ConsoleDisplay*)g_pIRender3D)->width / 2 - 100;
                    g_nScreen_cursor_y += 10;
                    sprintf(line, "%i : %s", key - '0', g_ctfOrders[i].label);
                    g_pIRender3D->DrawText(line, 1, -1, 1);
                    if (ConsumeKeyRelease(key)) {
                        CommandMenuCloseAndReset();
                        g_screenHud.commandMenu = 0;
                        g_screenHud.active = 0;
                        g_commandMenuStage = 0;
                        sprintf(message, "say_team %s, %s ", g_radioRecipientName, g_ctfOrders[i].label);
                        int length = strlen(message);
                        message[length] = (char)254;
                        message[length + 1] = 0;
                        sprintf(line, "%s %i %i %i %i \n", message, 38, g_ctfOrders[i].command,
                                g_nClient_player_entity_num, g_pScoreboard_entries[g_radioRecipient].entity);
                        g_console.CConsole::Execute(line);
                        return;
                    }
                }
                g_nScreen_cursor_x = ((ConsoleDisplay*)g_pIRender3D)->width / 2 - 100;
                g_nScreen_cursor_y += 12;
                sprintf(line, "0 : %s", Label(NameHandle("COM_Cancel", 0)));
                g_pIRender3D->DrawText(line, 1, -1, 1);
                if (ConsumeKeyRelease('0')) {
                    g_screenHud.commandMenu = 0;
                    g_screenHud.active = 0;
                    g_commandMenuStage = 0;
                    CommandMenuCloseAndReset();
                }
            } else if (type == 5) {
                int key = '1';
                for (i = 0; i < 4; ++i, ++key) {
                    g_nScreen_cursor_x = ((ConsoleDisplay*)g_pIRender3D)->width / 2 - 100;
                    g_nScreen_cursor_y += 10;
                    sprintf(line, "%i : %s", key - '0', g_domOrders[i].label);
                    g_pIRender3D->DrawText(line, 1, -1, 1);
                    if (ConsumeKeyRelease(key)) {
                        CommandMenuCloseAndReset();
                        g_screenHud.commandMenu = 0;
                        g_screenHud.active = 0;
                        g_commandMenuStage = 0;
                        sprintf(message, "say_team %s, %s ", g_radioRecipientName, g_domOrders[i].label);
                        int length = strlen(message);
                        message[length] = (char)254;
                        message[length + 1] = 0;
                        sprintf(line, "%s %i %i %i %i \n", message, 38, g_domOrders[i].command,
                                g_nClient_player_entity_num, g_pScoreboard_entries[g_radioRecipient].entity);
                        g_console.CConsole::Execute(line);
                        return;
                    }
                }
                g_nScreen_cursor_x = ((ConsoleDisplay*)g_pIRender3D)->width / 2 - 100;
                g_nScreen_cursor_y += 12;
                sprintf(line, "0 : %s", Label(NameHandle("COM_Cancel", 0)));
                g_pIRender3D->DrawText(line, 1, -1, 1);
                if (ConsumeKeyRelease('0')) {
                    g_screenHud.commandMenu = 0;
                    g_screenHud.active = 0;
                    g_commandMenuStage = 0;
                    CommandMenuCloseAndReset();
                }
            } else if (type == 6) {
                int key = '1';
                for (i = 0; i < 3; ++i, ++key) {
                    g_nScreen_cursor_x = ((ConsoleDisplay*)g_pIRender3D)->width / 2 - 100;
                    g_nScreen_cursor_y += 10;
                    sprintf(line, "%i : %s", key - '0', g_assaultOrders[i].label);
                    g_pIRender3D->DrawText(line, 1, -1, 1);
                    if (ConsumeKeyRelease(key)) {
                        CommandMenuCloseAndReset();
                        g_screenHud.commandMenu = 0;
                        g_screenHud.active = 0;
                        g_commandMenuStage = 0;
                        sprintf(message, "say_team %s, %s ", g_radioRecipientName, g_assaultOrders[i].label);
                        int length = strlen(message);
                        message[length] = (char)254;
                        message[length + 1] = 0;
                        sprintf(line, "%s %i %i %i %i \n", message, 38, g_assaultOrders[i].command,
                                g_nClient_player_entity_num, g_pScoreboard_entries[g_radioRecipient].entity);
                        g_console.CConsole::Execute(line);
                        return;
                    }
                }
                g_nScreen_cursor_x = ((ConsoleDisplay*)g_pIRender3D)->width / 2 - 100;
                g_nScreen_cursor_y += 12;
                sprintf(line, "0 : %s", Label(NameHandle("COM_Cancel", 0)));
                g_pIRender3D->DrawText(line, 1, -1, 1);
                if (ConsumeKeyRelease('0')) {
                    g_screenHud.commandMenu = 0;
                    g_screenHud.active = 0;
                    g_commandMenuStage = 0;
                    CommandMenuCloseAndReset();
                }
            }
            break;
        }
    } else {
        EnterInputMode();
        active = 1;
        g_commandMenuStage = 1;
    }
}

struct ScoreObject {
    char fields00[0x94];
    unsigned char model;
    char fields95[0xac - 0x95];
    int flags;
};

struct ScoreSortKey {
    int player;
    float score;
};

extern "C" {
extern int g_viewActive, g_predictedMoveType, g_hudMatchFlags, g_nDemo_playing;
extern unsigned char g_abScoreboard_received_flags[];
extern ShineSizeBuffer g_sClientMsgBuffer;
extern float g_flClient_game_time;
extern short g_hudStats[];
extern ScoreObject** g_hudObjects;
extern int g_scorePulseRising;
extern NetworkCvar g_cvar_sv_ScoreRed, g_cvar_sv_ScoreBlue;
char* __cdecl FormatSharedBuffer(char*, ...);
void* __cdecl memset(void*, int, unsigned);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) void __cdecl qsort(void*, unsigned, unsigned, int (__cdecl*)(const void*, const void*));
}
extern float g_uiWidth;
extern CNet g_networkMessages;
int __cdecl CompareScoreboardEntries(const void*, const void*);
void ClientDrawScoreboardColumnBars(int, int, int, int, int, int, int, ScoreColumnColor);

static float scoreAlpha = 1.0f;

#define HEADING(key) MenuLabel(NameHandle(key, 0))
#define TITLE(key) Label(NameHandle(key, 0))

static inline void SetColor(ScoreColumnColor& c, float r, float g, float b, float a) {
    c.r = r;
    c.g = g;
    c.b = b;
    c.a = a;
}

static inline int PlayerCount() {
    return g_nScoreboard_max_clients + g_nScoreboard_max_bots;
}

void ScreenHud::DrawScoreboard() {
    if (!g_viewActive)
        return;
    if ((g_predictedMoveType != 5 || !(g_hudMatchFlags & 1)) && !field08 && g_hudStats[0] > 0) {
        memset(g_abScoreboard_received_flags, 0, PlayerCount());
        return;
    }
    if (!g_abScoreboard_received_flags[0]) {
        scoreAlpha = 1.0f;
        g_scorePulseRising = 0;
    }
    if (!g_scorePulseRising) {
        scoreAlpha -= 0.005;
        if (scoreAlpha <= 0.2)
            g_scorePulseRising = 1;
    } else {
        scoreAlpha += 0.005;
        if (scoreAlpha >= 1.0)
            g_scorePulseRising = 0;
    }

    int alpha = (int)(scoreAlpha * 255.0f);
    float width = g_uiWidth;
    int x1 = (int)(width * 0.10f);
    int x2 = (int)(width * 0.27f);
    int x3 = (int)(width * 0.40f);
    int x4 = (int)(width * 0.55f);
    int x5 = (int)(width * 0.70f);
    char line[256];
    g_nScreen_cursor_y = 40;
    g_nScreen_cursor_x = 10;
    g_pIRender3D->SetFont(1);
    if (g_predictedMoveType != 5) {
        sprintf(line, "\\b%i/%i/%i/%i|\\t%i%s\\t%i%s\\t%i%s\\t%i%s\\t%i%s", 255, 255, 0, alpha,
            x1, HEADING("SB_Score"), x2, HEADING("SB_Ping"), x3, HEADING("SB_Time"), x4, HEADING("SB_Name"), x5, HEADING("SB_AI"));
        g_pIRender3D->DrawText(line, 0, -1, 1);
    } else {
        sprintf(line, "\\b%i/%i/%i/%i|\\t%i%s\\t%i%s\\t%i%s\\t%i%s\\t%i%s", 255, 255, 0, alpha,
            x1, HEADING("SB_Score"), x2, HEADING("SB_Ping"), x3, HEADING("SB_Time"), x4, HEADING("SB_Name"), x5, HEADING("SB_Status"));
        g_pIRender3D->DrawText(line, 0, -1, 1);
    }

    g_nScreen_cursor_y = 48;
    int y = 80;
    g_pIRender3D->SetFont(1);
    g_pIRender3D->LoadTexture("T00/white", 101);

    ScoreSortKey order[128];
    int count = 0;
    for (int i = 0; i < g_nScoreboard_max_clients + g_nScoreboard_max_bots; ++i) {
        ClientScoreEntry* entry = &g_pScoreboard_entries[i];
        if (!entry->name[0])
            continue;
        if (entry->lastRequest > g_flClient_game_time)
            entry->lastRequest = g_flClient_game_time;
        if (!g_nDemo_playing) {
            if (!g_abScoreboard_received_flags[i] && g_flClient_game_time - entry->lastRequest > 0.4) {
                entry->lastRequest = g_flClient_game_time;
                g_networkMessages.NetworkMessageWriteByte(&g_sClientMsgBuffer, 5);
                g_networkMessages.NetworkMessageWriteString(&g_sClientMsgBuffer, FormatSharedBuffer("getscore %i\n", i));
                continue;
            }
            if (g_flClient_game_time - entry->lastRequest > 1.0f) {
                entry->lastRequest = g_flClient_game_time;
                g_networkMessages.NetworkMessageWriteByte(&g_sClientMsgBuffer, 5);
                g_networkMessages.NetworkMessageWriteString(&g_sClientMsgBuffer, FormatSharedBuffer("getscore %i\n", i));
            }
        }
        order[count].player = i;
        order[count].score = (float)entry->score;
        ++count;
    }

    qsort(order, count, sizeof(ScoreSortKey), CompareScoreboardEntries);
    int type = g_nClient_game_type & 127;
    if (g_predictedMoveType == 5) {
        if (g_hudMatchFlags & 64) {
            g_nScreen_cursor_y = 1;
            g_nScreen_cursor_x = 0;
            sprintf(line, "\\b255/0/0/255| %s", TITLE("TimeLimitHit"));
            g_pIRender3D->DrawText(line, 9, -1, 1);
        }
        if (g_hudMatchFlags & 128) {
            g_nScreen_cursor_y = 1;
            g_nScreen_cursor_x = 0;
            sprintf(line, "\\b255/0/0/255| %s", TITLE("FragLimitHit"));
            g_pIRender3D->DrawText(line, 9, -1, 1);
        }
        line[0] = 0;
        if (!count)
            return;
        // Both individual modes share the winner block in the original branch order.
        if (type == 1)
            goto singleWinner;
        if (type == 2) {
singleWinner:
            g_nScreen_cursor_y = 20;
            g_nScreen_cursor_x = 0;
            sprintf(line, "'%s' %s \\b0/255/255/255|%d!", g_pScoreboard_entries[order[0].player].name,
                TITLE("HeWins"), g_pScoreboard_entries[order[0].player].score);
        } else if (type >= 3) {
            g_nScreen_cursor_y = 22;
            g_nScreen_cursor_x = 0;
            const int& blue = g_cvar_sv_ScoreBlue.integerValue;
            const int& red = g_cvar_sv_ScoreRed.integerValue;
            if (blue > red)
                sprintf(line, "%s \\b0/255/255/255|%d!", TITLE("BlueTeamWins"), g_cvar_sv_ScoreBlue.GetInteger());
            else if (blue < red)
                sprintf(line, "%s \\b0/255/255/255|%d!", TITLE("RedTeamWins"), g_cvar_sv_ScoreRed.GetInteger());
        }
        if (*line)
            g_pIRender3D->DrawText(line, 9, -1, 1);
    } else if (type >= 3) {
        g_nScreen_cursor_y = 1;
        g_nScreen_cursor_x = 0;
        line[0] = 0;
        if (g_cvar_sv_ScoreBlue.GetInteger() > g_cvar_sv_ScoreRed.GetInteger())
            sprintf(line, "\\b0/0/255/255| %s \\b255/255/0/0| %s \\b0/0/255/255|%d \\b255/255/255/255|: \\b255/0/0/255|%d",
                TITLE("SB_Blue"), TITLE("SB_Lead"), g_cvar_sv_ScoreBlue.GetInteger(), g_cvar_sv_ScoreRed.GetInteger());
        else if (g_cvar_sv_ScoreBlue.GetInteger() < g_cvar_sv_ScoreRed.GetInteger())
            sprintf(line, "\\b255/0/0/255| %s \\b255/255| %s \\b0/0/255/255|%d \\b255/255/255/255|: \\b255/0/0/255|%d",
                TITLE("SB_Red"), TITLE("SB_Lead"), g_cvar_sv_ScoreBlue.GetInteger(), g_cvar_sv_ScoreRed.GetInteger());
        else
            sprintf(line, " %s \\b0/0/255/255|%d \\b255/255/255/255|: \\b255/0/0/255|%d", TITLE("SB_Deuce"), g_cvar_sv_ScoreBlue.GetInteger(), g_cvar_sv_ScoreRed.GetInteger());
        if (*line)
            g_pIRender3D->DrawText(line, 9, -1, 1);
    }

    for (i = 0; i < count; ++i) {
        for (int j = 0; j < g_nScoreboard_max_clients + g_nScoreboard_max_bots; ++j)
            if (j == order[i].player)
                break;
        ClientScoreEntry* p = &g_pScoreboard_entries[j];
        if (*p->name && _stricmp(p->name, "unconnected")) {
            float elapsed = g_flClient_game_time - p->joined;
            int minutes = (int)(elapsed * (1.0f / 60.0f));
            int seconds = (int)(elapsed - minutes * 60);
            int tens = seconds / 10;
            int ones = seconds - tens * 10;
            ScoreColumnColor color;
            if (type >= 3) {
                if (p->team == 1) {
                    SetColor(color, 0, 0, 1, 0.25f);
                } else {
                    SetColor(color, 1, 0, 0, 0.25f);
                }
                if (p->entity == g_nClient_player_entity_num)
                    color.a = 0.5f;
                ClientDrawScoreboardColumnBars(x1, x2, x3, x4, x5, y, (int)width, color);
            } else if (p->entity == g_nClient_player_entity_num) {
                SetColor(color, 0.66f, 0.66f, 0.66f, 0.66f);
                ClientDrawScoreboardColumnBars(x1, x2, x3, x4, x5, y, (int)width, color);
            } else {
                SetColor(color, 0.3f, 0.3f, 0.3f, 0.3f);
                ClientDrawScoreboardColumnBars(x1, x2, x3, x4, x5, y, (int)width, color);
            }

            g_nScreen_cursor_y = y;
            ScoreObject* obj = g_hudObjects[p->entity];
            if (obj) {
                ScoreColumnRect dest, src;
                if (obj->flags & 8) {
                    dest.x = x1 - 32; dest.y = y;
                    dest.width = 29; dest.height = 28;
                    src.x = 7; src.y = 94;
                    src.width = 29; src.height = 28;
                    color.r = 1; color.g = 0; color.b = 0; color.a = 1;
                    g_pIRender3D->DrawRect(atlas, &dest, &src, &color, 34);
                }
                if (obj->flags & 4) {
                    dest.x = x1 - 32; dest.y = y;
                    dest.width = 29; dest.height = 28;
                    src.x = 7; src.y = 94;
                    src.width = 29; src.height = 28;
                    color.r = 0; color.g = 0; color.b = 1; color.a = 1;
                    g_pIRender3D->DrawRect(atlas, &dest, &src, &color, 34);
                }
            }

            char name[1024];
            strcpy(name, p->name);
            if (g_predictedMoveType != 5)
                sprintf(line, "\\t%i %i\\t%i %i\\t%i %3i:%i%i\\t%i%s", x1, p->score, x2, p->ping, x3, minutes, tens, ones, x5,
                    p->entity <= g_nScoreboard_max_clients ? TITLE("IAmHuman") : TITLE("IAmBot"));
            else if (g_hudMatchFlags & 256)
                sprintf(line, "\\t%i %i\\t%i %i\\t%i %3i:%i%i\\t%i%s", x1, p->score, x2, p->ping, x3, minutes, tens, ones, x5, TITLE("ServLoad"));
            else if (p->entity <= g_nScoreboard_max_clients) {
                int ready = g_hudStats[9] & (1 << j);
                sprintf(line, "\\t%i %i\\t%i %i\\t%i %3i:%i%i\\t%i%s", x1, p->score, x2, p->ping, x3, minutes, tens, ones, x5,
                    ready ? TITLE("Ready") : TITLE("NotReady"));
            } else
                sprintf(line, "\\c%i/%i/%i/%i|\\t%i %i\\t%i %i\\t%i %3i:%i%i\\t%i%s", 7, 7, 7, 7,
                    x1, p->score, x2, p->ping, x3, minutes, tens, ones, x5, TITLE("IAmBot"));
            g_nScreen_cursor_y = y;
            g_pIRender3D->DrawText(line, 1, -1, 1);
            sprintf(line, "\\t%i%s", x4, name);
            g_nScreen_cursor_y = y;
            g_pIRender3D->DrawText(line, 1, x5 - 8, 1);
            y += 40;
        }
    }
}

#undef HEADING
#undef TITLE
