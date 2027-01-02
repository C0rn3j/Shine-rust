#ifndef SHINE_ENGINE_ITEM_KINDS_H
#define SHINE_ENGINE_ITEM_KINDS_H

// CItemDef::type selects how to interpret ammoType and maxQuantity.
enum ItemKind {
    ITEM_WEAPON = 1, ITEM_AMMO = 2, ITEM_POWERUP = 3,
    ITEM_HEALTH = 4, ITEM_FLAG = 5, ITEM_ARMOR = 6
};

// The pickup event parameter is an index into g_items.
enum { ITEM_PICKUP = 59 };

#endif
