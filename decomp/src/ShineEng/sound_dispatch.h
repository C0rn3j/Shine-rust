#ifndef SHINE_ENGINE_SOUND_DISPATCH_H
#define SHINE_ENGINE_SOUND_DISPATCH_H

struct CSoundBackend;
struct WaveInfo;

struct SoundEntry {
    char name[64];
    int index, needsLoad, loopStart, byteLength, frameCount;
    unsigned char *samples, *allocation;
    int bits, rate, channels, loaded;
    unsigned flags;

    void SoundEntryLoadAndConvertWave(int music);
    unsigned char* SoundConvertPcmToConfiguredFormat(WaveInfo*, unsigned char*, int music);
};

struct CSound {
    CSoundBackend* backend;
    int cvarsRegistered;
    char device[64];
    int suppressed, initialized;

    CSound() {
        backend = 0;
        cvarsRegistered = initialized = 0;
    }

    void SoundRegisterConsoleVariablesOnce();
    void SoundApplyConfiguredFormatSettings();
    void SoundInitializeConfiguredBackend();
    void SoundShutdownBackend();
    int SoundGetBackendTypeIfEnabled();
    void InvokeClientSubObjectSlot10IfActive();
    void DispatchClientSubObjectAction14(float* position, float* velocity, float* angles);
    void SoundAdjust8BitSampleBiasForBackend(SoundEntry*);
    int SoundDispatchLoadedEntryToBackend(int index, int channel, int entity, int flags,
        float* origin, float arg6, float arg7, int arg8, int volume);
    int SoundDispatchControlEvent(int channel, int entity, int arg, int mask);
    void SoundSetBackendSuppressed(int block);
};

typedef char CheckSound[sizeof(CSound) == 80 ? 1 : -1];
typedef char CheckSoundEntry[sizeof(SoundEntry) == 112 ? 1 : -1];
extern CSound g_sound;
int SoundRegisterAndLoadByName(const char* name, int music);

#endif
