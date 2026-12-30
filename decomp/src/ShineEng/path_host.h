#ifndef SHINE_ENGINE_PATH_HOST_H
#define SHINE_ENGINE_PATH_HOST_H

// The app interface at 10460ae0 supplies the resource path builder at +18.
struct UIPathHost {
    virtual void Slot00();
    virtual void Slot04();
    virtual void Slot08();
    virtual void Slot0c();
    virtual void Slot10();
    virtual void Slot14();
    virtual void BuildPath(const char* name, const char* directory, char* dest);
};

extern UIPathHost* g_pRealShineApp;

#endif
