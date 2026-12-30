#ifndef SHINE_CLIENT_EVENT_PLAYBACK_H
#define SHINE_CLIENT_EVENT_PLAYBACK_H

#include "client_models.h"

struct PlaybackLight {
    float origin[3], color[3], radius;
    int fields1c[6], flags;
};
struct PlaybackLights {
    unsigned char fields00[0x11a4];
    PlaybackLight* lights;
    int count, maximum;
};
struct PlaybackEffector {
    virtual int Update(CCObject*, float) = 0;
    int field04, flags, fields0c[4], index, field20;
    char name[1];
};
struct ThunderSettings {
    float fields00[21], minDelay, maxDelay, minVolume, maxVolume, field64, distance;
};
struct PlaybackDisplay : EffectDisplay {
    virtual PlaybackEffector* Instantiate(PlaybackEffector*) = 0;
    virtual void Release(PlaybackEffector*) = 0;
#define PLAYBACK_SLOT(n) virtual void Slot##n() = 0
    PLAYBACK_SLOT(100); PLAYBACK_SLOT(104); PLAYBACK_SLOT(108); PLAYBACK_SLOT(10c);
    PLAYBACK_SLOT(110); PLAYBACK_SLOT(114); PLAYBACK_SLOT(118); PLAYBACK_SLOT(11c);
    PLAYBACK_SLOT(120); PLAYBACK_SLOT(124); PLAYBACK_SLOT(128); PLAYBACK_SLOT(12c);
    PLAYBACK_SLOT(130); PLAYBACK_SLOT(134); PLAYBACK_SLOT(138); PLAYBACK_SLOT(13c);
    PLAYBACK_SLOT(140); PLAYBACK_SLOT(144);
#undef PLAYBACK_SLOT
    virtual ThunderSettings* GetSkyParameterPtr(int) = 0;
};

struct PlaybackGame : ClientEffects {
    EffectSprite* ClientCreateTimedMediaEffect(float*, float*, float, float*, float, float, unsigned, int);
    void ClientPlayEntitySoundByIndex(int, int, int, int);
    void ClientPlayGlobalSoundByMediaId(int, int, int);
    void ClientPlayGlobalSoundByIndex(int, int, int);
    void ClientUpdateScheduledThunderSounds();
    void UpdateThunder();
};
struct PickupGame : ClientModels {
    unsigned char fields429e4[0x42a70 - 0x429e4];
    int selectedWeapon;
    float selectedAt, notifyAt;
    void ClientSelectWeaponAndNotify(int);
};
typedef char CheckPickupGame[sizeof(PickupGame) == 0x42a7c ? 1 : -1];
typedef char CheckPlaybackLight[sizeof(PlaybackLight) == 0x38 ? 1 : -1];
typedef char CheckPlaybackLights[sizeof(PlaybackLights) == 0x11b0 ? 1 : -1];

#endif
