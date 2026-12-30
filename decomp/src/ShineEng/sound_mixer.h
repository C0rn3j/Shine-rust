#ifndef SHINE_ENGINE_SOUND_MIXER_H
#define SHINE_ENGINE_SOUND_MIXER_H

struct CSoftwareSoundChannel {
    int soundIndex, left, right;
    unsigned channelFlags;
    int position;
    unsigned flags;
    int lastFrame, endTime, field20, entity, slot;
    float origin[3], distanceScale;
    int volume;
};

struct SoundDma {
    int gameAlive, soundAlive, splitBuffer, channels, samples;
    int submissionChunk, samplePosition, sampleBits, speed;
    unsigned char* buffer;
};

// Eight slots at 0x1015bd4c; the base deleting destructor is 0x1012f770.
struct CSoundBackend {
    int backendType;
    CSoundBackend() : backendType(0) {}
    virtual ~CSoundBackend() {}
    virtual int InitializeWaveOutMapperAudioDevice() = 0;
    virtual int SoftwareSoundMixerPlay(int sound, int slot, int entity, unsigned flags,
        const float* origin, float, float, unsigned channelFlags, int volume) = 0;
    virtual int ClearSoundChannelsByEntityAndChannel(int, int, int, unsigned) = 0;
    virtual void SoftwareSoundMixerUpdate() = 0;
    virtual void SoftwareSoundMixerSetListener(const float*, const float*, const float*) = 0;
    virtual void UnlockAndResetWaveOutDevice(int) {}
    virtual void Slot1c(int) {}
};

struct CSoftwareSoundMixer : CSoundBackend {
    int paintedTime, sampleShift, soundTime;
    unsigned bufferBytes;
    unsigned char* buffer;
    int field1c;
    SoundDma dma;
    float listenerOrigin[3], listenerRight[3];
    CSoftwareSoundChannel channels[128];
    int activeChannels;  // Upper bound on slots to scan, including any holes.

    virtual int SoftwareSoundMixerPlay(int, int, int, unsigned, const float*, float, float, unsigned, int);
    virtual int ClearSoundChannelsByEntityAndChannel(int, int, int, unsigned);
    virtual void SoftwareSoundMixerUpdate();
    virtual void SoftwareSoundMixerSetListener(const float*, const float*, const float*);
    virtual int GetWaveOutMaskedSampleOffset() = 0;
    virtual void ResetWaveOutSamplePosition() = 0;
    virtual void UpdateAndMixSoftwareSoundBuffers() = 0;
    virtual void AdvanceWaveOutPlaybackAndMix(int) = 0;
    CSoftwareSoundChannel* SelectBestSoundChannelSlot(int, int);
    void UpdateSoundChannelVolume(CSoftwareSoundChannel*);
    void UpdateSoftwareSoundDmaSamplePosition();
    void MixSoftwareSoundSamplesToBuffer(int);
    void BuildSoundVolumeLookupTable();
};

struct WaveHeader;
// Twelve slots at 0x1015bd1c, including the four DMA operations at +0x20.
struct CWaveOutSoundBackend : CSoftwareSoundMixer {
    void* headerMemory;
    WaveHeader* headers;
    void *bufferMemory, *device;
    int reserved[13];
    int sent, completed, blockCount;

    CWaveOutSoundBackend();
    virtual ~CWaveOutSoundBackend();
    virtual int InitializeWaveOutMapperAudioDevice();
    virtual void UnlockAndResetWaveOutDevice(int);
    virtual int GetWaveOutMaskedSampleOffset();
    virtual void ResetWaveOutSamplePosition();
    virtual void UpdateAndMixSoftwareSoundBuffers();
    virtual void AdvanceWaveOutPlaybackAndMix(int);
    void ShutdownWaveOutDevice();
    int InitializeWaveOutAudioDevice();
    void SubmitWaveOutAudioBuffers();
    void MixAndSubmitWaveOutSamples(int);
};

typedef char CheckSoftwareChannel[sizeof(CSoftwareSoundChannel) == 64 ? 1 : -1];
typedef char CheckSoftwareMixer[sizeof(CSoftwareSoundMixer) == 0x2064 ? 1 : -1];
typedef char CheckWaveBackend[sizeof(CWaveOutSoundBackend) == 0x20b4 ? 1 : -1];

#endif
