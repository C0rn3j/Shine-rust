#include "ogl_flare.h"
#include "ogl_smd.h"

OGLClientEffect::~OGLClientEffect() {}
OGLLightFlareElement::~OGLLightFlareElement() {}
void OGLClientEffect::Slot04() {}
int OGLClientEffect::Slot08(uint, uint) { return 0; }
int OGLClientEffect::Slot0c(uint) { return 0; }
void OGLClientEffect::Slot10(uint) {}
void OGLClientEffect::Slot14(uint) {}
void OGLClientEffect::Slot18(uint, uint) {}
void* OGLClientEffect::EmitInstance(int, int, int) { return 0; }

OGLClientEffect* OGLClientEffect::CloneRenderElementBase() {
    OGLClientEffect* copy = new OGLClientEffect;
    *copy = *this;
    return copy;
}

void OGLClientEffect::WriteDefaultFiveWords(uint* words) {
    words[0] = words[1] = 0;
    words[2] = 0x3f800000;
    words[3] = 0;
    words[4] = 0;
}

void OGLClientEffect::ZeroThreeWords(uint* words) {
    words[0] = words[1] = words[2] = 0;
}

int OGLClientEffect::Slot2c(uint, uint, uint, uint, uint) { return 0; }
int OGLClientEffect::UpdateStages(OGLEffector*, OGLSceneRenderEntry*, float) { return 1; }
void OGLClientEffect::Slot34(uint, uint) {}
void OGLClientEffect::Slot38() {}
int OGLClientEffect::ParseParameters(OGLEffector*, char*) { return 1; }

// SMD's copy of the reset thunk only writes the shared vtable pointer.
extern "C" void* g_sOGLModelBaseVtable;
void __fastcall ResetSmdRenderElementBaseVtable(OGLRenderElementBase* self) {
    *(void***)self = &g_sOGLModelBaseVtable;
}
