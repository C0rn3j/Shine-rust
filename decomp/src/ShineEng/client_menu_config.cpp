#include "client_console_ui.h"

void ConfigWriteConsoleVariableString(const char* section, const char* variable, const char* key) {
    g_pConfigIni->ClearEntry(section, key);
    g_pConfigIni->SetString(section, key, ConsoleVariableGetStringByName((char*)variable));
}

void OverwriteConfigSectionString(const char* section, const char* key, const char* value) {
    g_pConfigIni->ClearEntry(section, key);
    g_pConfigIni->SetString(section, key, value);
}

void ConfigWriteFormattedInteger(const char* section, const char* key, int value) {
    char text[12];
    sprintf(text, "%i", value);
    g_pConfigIni->ClearEntry(section, key);
    g_pConfigIni->SetString(section, key, text);
}

void ConfigWriteFormattedFloat(const char* section, const char* key, float value) {
    char text[12];
    sprintf(text, "%f", value);
    g_pConfigIni->ClearEntry(section, key);
    g_pConfigIni->SetString(section, key, text);
}

void UIChoiceSetFromInvertedConsoleVariable(UIChoiceControl* control, const char* variable) {
    if (!(int)ConsoleVariableGetNumericValueByName((char*)variable))
        SelectChoice(control, 1);
    else
        SelectChoice(control, 0);
}

void UIChoiceSetFromConsoleVariable(UIChoiceControl* control, const char* variable) {
    if ((int)ConsoleVariableGetNumericValueByName((char*)variable))
        SelectChoice(control, 1);
    else
        SelectChoice(control, 0);
}

void UIChoiceWriteConsoleVariable(UIChoiceControl* control, const char* variable) {
    ConsoleVariableSetFloatByName((char*)variable, (float)Selection(control));
}

void UIChoiceWriteInvertedConsoleVariable(UIChoiceControl* control, const char* variable) {
    ConsoleVariableSetFloatByName((char*)variable, (float)!Selection(control));
}
