#ifndef SHINE_ENGINE_ENEMY_AMMO_H
#define SHINE_ENGINE_ENEMY_AMMO_H

#include "ideal_object.h"

// C_EnemyState packs two ammo counts per storage slot. The pickup handler
// defines this layout; some fire events read a different weapon's count.
namespace EnemyAmmo {
    enum Word {
        Shells = 2 * 2, Bullets = 2 * 2 + 1,
        Cells = 3 * 2,
        Grenades = 4 * 2, Slugs = 4 * 2 + 1,
        Elektra = 5 * 2, Rockets = 5 * 2 + 1
    };

    static inline int Slot(Word word) { return word / 2; }
    static inline bool IsLow(Word word) { return (word & 1) == 0; }

    static inline int Read(CIdealObject* state, Word word) {
        if (IsLow(word)) return (short)state->GetStorageWord0(Slot(word));
        return (short)state->GetStorageWord1(Slot(word));
    }

    static inline void Write(CIdealObject* state, Word word, int value) {
        if (IsLow(word)) state->SetStorageWord0(Slot(word), value);
        else state->SetStorageWord1(Slot(word), value);
    }
}

#endif
