#ifndef SHINE_ENGINE_SOUND_DIRECT_H
#define SHINE_ENGINE_SOUND_DIRECT_H

#include "sound_mixer.h"

struct IDirectSound;
struct IDirectSoundBuffer;

struct DirectXError {
    virtual ~DirectXError() {}
    void SetDirectXErrorCodeAndDescription(long);
};

// The secondary vtable at 0x1015bfd0 adjusts this by -0x2064.
struct CDirectSoundBackend : CSoftwareSoundMixer, DirectXError {
    int field2068;
    unsigned initialPlayCursor;
    int field2070;
    IDirectSound* device;
    IDirectSoundBuffer *playing, *primary;
    int blockCount, field2084, field2088, primaryFormatSet;

    CDirectSoundBackend();
    virtual ~CDirectSoundBackend();
    void ReleaseDirectSoundAndComObjects();
    int InitializeDirectSoundDevice();
    void TransferDirectSoundStereo16Buffer(int end);

    // The inherited slot names describe the WaveOut implementation.
    virtual int InitializeWaveOutMapperAudioDevice();
    virtual void UnlockAndResetWaveOutDevice(int);
    virtual int GetWaveOutMaskedSampleOffset();
    virtual void ResetWaveOutSamplePosition();
    virtual void UpdateAndMixSoftwareSoundBuffers();
    virtual void AdvanceWaveOutPlaybackAndMix(int end);
};

typedef char CheckDirectSoundBackend[sizeof(CDirectSoundBackend) == 0x2090 ? 1 : -1];

#endif
