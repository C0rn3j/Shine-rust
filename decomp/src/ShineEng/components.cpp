#include "startup.h"

RenderEffectParams::RenderEffectParams() {
    v04[0] = v04[1] = v04[2] = 0;
    v10[0] = v10[1] = v10[2] = 0;
    v1c[0] = v1c[1] = v1c[2] = 1;
    v28[0] = v28[1] = v28[2] = 0;
    field34 = 0;
    v38[0] = v38[1] = v38[2] = 0.5f;
    v44[0] = v44[1] = v44[2] = 0.2f;
    v50[0] = v50[1] = v50[2] = 0;
    v5c[0] = v5c[1] = v5c[2] = 0.5f;
}

RenderEffectParams::~RenderEffectParams() {}

UiContainer::UiContainer() {
    for (int i = 0; i < 30; ++i)
        ClearSlot(i);
    field214 = 0;
    current = field218 = -1;
}

UiContainer::~UiContainer() {
    for (int i = 0; i < 30; ++i)
        Remove(i);
    operator delete(data);
}

void UiContainer::ClearSlot(int i) {
    slots[i].window = 0;
    slots[i].id = -1;
}
