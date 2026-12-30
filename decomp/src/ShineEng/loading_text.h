#ifndef SHINE_LOADING_TEXT_H
#define SHINE_LOADING_TEXT_H

#include "static_arrays.h"

struct AppScreen {
    void InitializeScreenCommandsAndVariables();
    void ClientSetAndDrawLoadingText(const char* text, int slot, int draw, int color, int progress);
};
extern AppScreen g_appScreen;
extern int g_loadingProgress;

struct AppLocalizedText {
    int fields00[3];
    const char* text;
};
static inline const char* Localized(NameHandle name) {
    AppLocalizedText* entry;
    if (name.index < Localization::overrides.count &&
        (entry = ((AppLocalizedText**)Localization::overrides.data)[name.index]) != 0)
        return entry->text;
    return name.Text();
}

#endif
