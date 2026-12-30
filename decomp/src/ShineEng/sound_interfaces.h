#ifndef SHINE_ENGINE_SOUND_INTERFACES_H
#define SHINE_ENGINE_SOUND_INTERFACES_H

#include "sound_mixer.h"

struct CDirectSound3DChannel;
struct SoundEntry;
struct IKsPropertySet;
struct IDirectSoundBuffer;

#pragma pack(push, 1)
struct WaveFormat {
    unsigned short tag, channels;
    unsigned sampleRate, bytesPerSecond;
    unsigned short blockAlign, bits, extraSize;
};
#pragma pack(pop)

struct SoundGuid {
    unsigned data1;
    unsigned short data2, data3;
    unsigned char data4[8];
};

struct SoundDeviceCaps {
    unsigned size, flags, rest[22];
};

struct SoundBufferCaps {
    unsigned size, flags, bytes, unlockRate, cpuOverhead;
};

struct SoundBufferDesc {
    unsigned size, flags, bytes, reserved;
    WaveFormat* format;
    SoundGuid algorithm;
};

extern "C" const char* g_pszDirectXError;

struct IUnknown {
    virtual long __stdcall QueryInterface(const SoundGuid&, IUnknown**) = 0;
    virtual unsigned __stdcall AddRef() = 0;
    virtual unsigned __stdcall Release() = 0;
};

// The COM interfaces pass this on the stack. Unused methods only mark slots.
struct IDirectSound : IUnknown {
    virtual long __stdcall CreateSoundBuffer(SoundBufferDesc*, IDirectSoundBuffer**, void*) = 0;
    virtual long __stdcall GetCaps(SoundDeviceCaps*) = 0;
    virtual void __stdcall DuplicateSoundBuffer() = 0;
    virtual long __stdcall SetCooperativeLevel(void*, unsigned) = 0;
    virtual void __stdcall Compact() = 0;
    virtual void __stdcall GetSpeakerConfig() = 0;
    virtual void __stdcall SetSpeakerConfig() = 0;
    virtual long __stdcall Initialize(const SoundGuid*) = 0;
};

struct IDirectSoundBuffer : IUnknown {
    virtual long __stdcall GetCaps(SoundBufferCaps*) = 0;
    virtual long __stdcall GetCurrentPosition(unsigned*, unsigned*) = 0;
    virtual void __stdcall GetFormat() = 0;
    virtual void __stdcall GetVolume() = 0;
    virtual void __stdcall GetPan() = 0;
    virtual void __stdcall GetFrequency() = 0;
    virtual long __stdcall GetStatus(unsigned*) = 0;
    virtual void __stdcall Initialize() = 0;
    virtual long __stdcall Lock(unsigned, unsigned, void**, unsigned*, void**, unsigned*, unsigned) = 0;
    virtual long __stdcall Play(unsigned, unsigned, unsigned) = 0;
    virtual void __stdcall SetCurrentPosition() = 0;
    virtual long __stdcall SetFormat(const WaveFormat*) = 0;
    virtual long __stdcall SetVolume(int) = 0;
    virtual void __stdcall SetPan() = 0;
    virtual void __stdcall SetFrequency() = 0;
    virtual long __stdcall Stop() = 0;
    virtual long __stdcall Unlock(void*, unsigned, void*, unsigned) = 0;
    virtual long __stdcall Restore() = 0;
};

struct DirectXError {
    virtual ~DirectXError() {}
    long SetDirectXErrorCodeAndDescription(long result);
};

struct DirectSoundInterface : DirectXError {
    IUnknown* object;
    void Release();
    int Replace(IUnknown*);
};

struct CDirectSoundBuffer : DirectSoundInterface {
    CDirectSoundBuffer();
    virtual ~CDirectSoundBuffer();
    int GetCaps(SoundBufferCaps*);
    int GetStatus(unsigned*);
    int SetFormat(const WaveFormat*);
    int Lock(unsigned, unsigned, void**, unsigned*, void**, unsigned*, unsigned);
    int Play(unsigned);
    int Stop();
    int Unlock(void*, unsigned, void*, unsigned);
    int SetVolume(int);
};

struct CDirectSound3DBuffer : DirectSoundInterface {
    CDirectSound3DBuffer();
    virtual ~CDirectSound3DBuffer();
    int SetMaxDistance(float, unsigned);
    int SetMinDistance(float, unsigned);
    int SetMode(unsigned, unsigned);
    int SetPosition(float, float, float, unsigned);
    int SetConeAngles(unsigned, unsigned, unsigned);
    int SetConeOrientation(float, float, float, unsigned);
    int SetVelocity(float, float, float, unsigned);
};

struct CDirectSound3DListener : DirectSoundInterface {
    CDirectSound3DListener();
    virtual ~CDirectSound3DListener();
    int Acquire(CDirectSoundBuffer*);
    int CommitDeferredSettings();
    int SetDistanceFactor(float, unsigned);
    int SetDopplerFactor(float, unsigned);
    int SetOrientation(float, float, float, float, float, float, unsigned);
    int SetPosition(float, float, float, unsigned);
    int SetVelocity(float, float, float, unsigned);
    int SetRolloffFactor(float, unsigned);
};

// 0x10135010 installs the secondary vtable at +8. The device methods
// at 0x10136970 receive the complete object and use the pointer at +0x10.
struct CDirectSound3DBackend : CSoundBackend, DirectXError {
    CDirectSound3DChannel* channels;
    IDirectSound* device;
    CDirectSound3DListener* listener;
    CDirectSoundBuffer *primaryBuffer, *eaxBuffer;
    int eaxSupported;
    IKsPropertySet* eaxPropertySet;
    int lastEaxEnvironment;

    CDirectSound3DBackend();
    virtual ~CDirectSound3DBackend();
    virtual int InitializeWaveOutMapperAudioDevice();
    virtual int SoftwareSoundMixerPlay(int, int, int, unsigned, const float*, float, float, unsigned, int);
    virtual int ClearSoundChannelsByEntityAndChannel(int, int, int, unsigned);
    virtual void SoftwareSoundMixerUpdate();
    virtual void SoftwareSoundMixerSetListener(const float*, const float*, const float*);
    void ClearDirectSound3DChannelSlots();
    int SyncSoundChannelWithEntity(CDirectSound3DChannel*);
    int UpdateDirectSound3DListener(const float*, const float*, const float*);
    void SetDirectSoundChannelVolume(CDirectSound3DChannel*, float);
    void UpdateDirectSoundBufferPlayState(CDirectSound3DChannel*);
    void ShutdownDirectSoundMixer();
    void CreateDirectSoundSecondaryBuffer(int, CDirectSound3DChannel*, SoundEntry*);
    int AllocateDirectSoundChannelSlot(int, SoundEntry*, int);
    int ResetDirectSoundInterface(IDirectSound*);
    int InitializeDirectSoundInterface(const SoundGuid*);
    int CreateDirectSoundBuffer(SoundBufferDesc*, CDirectSoundBuffer*);
    int SetDirectSoundCooperativeLevel(void*, unsigned);
};

typedef char CheckSoundGuid[sizeof(SoundGuid) == 16 ? 1 : -1];
typedef char CheckWaveFormat[sizeof(WaveFormat) == 18 ? 1 : -1];
typedef char CheckBufferDesc[sizeof(SoundBufferDesc) == 36 ? 1 : -1];
typedef char CheckSoundBuffer[sizeof(CDirectSoundBuffer) == 8 ? 1 : -1];
typedef char CheckSound3DBuffer[sizeof(CDirectSound3DBuffer) == 8 ? 1 : -1];
typedef char CheckSoundListener[sizeof(CDirectSound3DListener) == 8 ? 1 : -1];
typedef char CheckSound3DBackend[sizeof(CDirectSound3DBackend) == 44 ? 1 : -1];

#endif
