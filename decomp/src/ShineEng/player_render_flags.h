#ifndef SHINE_ENGINE_PLAYER_RENDER_FLAGS_H
#define SHINE_ENGINE_PLAYER_RENDER_FLAGS_H

// CPlayerState::renderFlags, before conversion to the client entity state.
namespace PlayerRender {
    const unsigned Console = 1;
    const unsigned Menu = 2;
    const unsigned Talking = 4;
    const unsigned Firing = 0x8000;
    const unsigned Walking = 0x10000000;
}

#endif
