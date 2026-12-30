#ifndef SHINE_ENGINE_ITEM_DEFS_H
#define SHINE_ENGINE_ITEM_DEFS_H

struct CEntity;
struct CSBaseItemObject;
struct CItemDef {
    char* className;
    int (__cdecl* pickup)(CSBaseItemObject*, CEntity*);
    void (__cdecl* use)(CEntity*, CItemDef*);
    void (__cdecl* drop)(CEntity*, CItemDef*);
    void (__cdecl* weaponThink)(CEntity*);
    char *pickupSound, *worldModel, *thirdPersonHands;
    unsigned renderEffects;
    char *firstPersonModel, *icon, *displayName, *ammoName;
    int type, quantity, ammoType, maxQuantity, pickupAmount, weaponFlag;
    int worldModelIndex, viewModelIndex, handsIndex, soundIndex, iconHandle, serverViewModelIndex;
};
extern "C" CItemDef g_items[];
typedef char CheckItemDefSize[sizeof(CItemDef) == 100 ? 1 : -1];

#endif
