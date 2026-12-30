#include "sound_interfaces.h"
#include "sound_dispatch.h"
#include "console_variables.h"
#include "static_arrays.h"
#include "eng_types.h"

struct CDirectSound3DChannel {
    int active;
    unsigned flags;
    int lastFrame, soundIndex, rate, byteLength, bits;
    CDirectSoundBuffer* buffer;
    CDirectSound3DBuffer* spatial;
    int entity;
    unsigned channelFlags;
    float baseVolume, currentVolume, origin[3], angles[3];
    int field4c;
};

typedef char CheckDirectSound3DChannel[sizeof(CDirectSound3DChannel) == 0x50 ? 1 : -1];

struct IKsPropertySet : IUnknown {
    virtual void __stdcall Get() = 0;
    virtual long __stdcall Set(const SoundGuid&, unsigned, void*, unsigned, void*, unsigned) = 0;
    virtual long __stdcall QuerySupport(const SoundGuid&, unsigned, unsigned*) = 0;
};

struct SoundMoveObject {
    unsigned char state[0x160];
    float origin[3];
    unsigned char field16c[0x24];
    float angles[3];
};

enum {
    USE_3D = 1, USE_VELOCITY = 2, USE_CONE = 4, USE_SLOT = 8, LOOPING = 0x10,
    USE_VOLUME = 0x20, PLAYING = 0x100, POSITIONAL = 0x200, HARDWARE = 0x400,
    POSITION_DIRTY = 0x1000, MUSIC = 0x2000, STOP_RELEASE = 0x4000
};

struct SoundEnvironment {
    int id, eax;
};

extern ShineArray g_soundEntries;
void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);

extern "C" {
extern ShineEngineHost* g_pEngineHost;
extern void* ghWnd;
extern int g_nSound_total_channels, g_nSound_3d_channels;
extern int g_nSound_sfx_bits, g_nSound_sfx_freq;
extern int g_nClient_frame_count, g_nClient_player_entity_num;
extern float g_soundViewOrigin[3];
extern unsigned g_soundViewContents;
extern int g_soundViewEnvironment;
extern SoundMoveObject** g_ppClientMoveObjects;
extern NetworkCvar g_cvar_s_SfxVolume, g_cvar_s_MusVolume;
float g_aDS3D_listener_pos[3];
SoundEnvironment g_aEAX_sound_env_map[] = {
    {0,0}, {1,1}, {2,2}, {3,3}, {4,4}, {5,5}, {6,6}, {7,7}, {8,8}, {9,9},
    {10,11}, {11,12}, {12,13}, {13,14}, {14,15}, {15,16}, {16,17}, {17,18},
    {18,19}, {19,20}, {20,21}, {21,22}, {22,23}, {23,24}, {24,25}
};
NetworkCvar g_cvar_ds3d_DopplerFactor = {"ds3d_DopplerFactor", "1"};
NetworkCvar g_cvar_ds3d_DistanceFactor = {"ds3d_DistanceFactor", "0.5"};
NetworkCvar g_cvar_ds3d_RolloffFactor = {"ds3d_RolloffFactor", "1"};
NetworkCvar g_cvar_ds3d_MinDistance = {"ds3d_MinDistance", "400"};
NetworkCvar g_cvar_ds3d_MaxDistance = {"ds3d_MaxDistance", "1000"};
NetworkCvar g_cvar_ds3d_EAXEnvironment = {"ds3d_EAXEnvironment", "1"};
NetworkCvar g_cvar_ds3d_UseEAX = {"ds3d_UseEAX", "1", 32};
extern const SoundGuid CLSID_DirectSound, IID_IDirectSound;
extern const SoundGuid IID_IDirectSound3DBuffer = {0x279afa86, 0x4981, 0x11ce,
    {0xa5, 0x21, 0, 0x20, 0xaf, 0x0b, 0xe5, 0x60}};
extern const SoundGuid IID_IKsPropertySet = {0x31efac30, 0x515c, 0x11d0,
    {0xa9, 0xaa, 0, 0xaa, 0, 0x61, 0xbe, 0x93}};
extern const SoundGuid CLSID_EAXDirectSound = {0x4ff53b81, 0x1ce0, 0x11d3,
    {0xaa, 0xb8, 0, 0xa0, 0xc9, 0x59, 0x49, 0xd5}};
extern const SoundGuid DSPROPSETID_EAX20_ListenerProperties = {0x0306a6a8, 0xb224, 0x11d2,
    {0x99, 0xe5, 0, 0, 0xe8, 0xd8, 0xc7, 0x22}};
void* __cdecl AllocateAviObject(unsigned);
void __cdecl EngineFreeIfNonNull(void*);
void* __cdecl memset(void*, int, unsigned);
void* __cdecl memcpy(void*, const void*, unsigned);
double __cdecl fabs(double);
#pragma intrinsic(memset, memcpy, fabs)
__declspec(dllimport) long __stdcall CoInitialize(void*);
__declspec(dllimport) void __stdcall CoUninitialize();
__declspec(dllimport) long __stdcall CoCreateInstance(const SoundGuid&, void*, unsigned,
    const SoundGuid&, void**);
}

static inline void CopyVector(const float* from, float* to) {
    to[0] = from[0];
    to[1] = from[1];
    to[2] = from[2];
}

// 0x10135010
CDirectSound3DBackend::CDirectSound3DBackend() {
    backendType = 2;
    g_cvar_ds3d_DopplerFactor.ConsoleVariableRegister();
    g_cvar_ds3d_DistanceFactor.ConsoleVariableRegister();
    g_cvar_ds3d_RolloffFactor.ConsoleVariableRegister();
    g_cvar_ds3d_MinDistance.ConsoleVariableRegister();
    g_cvar_ds3d_MaxDistance.ConsoleVariableRegister();
    g_cvar_ds3d_EAXEnvironment.ConsoleVariableRegister();
    g_cvar_ds3d_UseEAX.ConsoleVariableRegister();
    device = 0;
    listener = 0;
    primaryBuffer = 0;
    channels = 0;
    eaxSupported = 0;
    eaxPropertySet = 0;
    lastEaxEnvironment = -1;
}

// 0x10135100
int CDirectSound3DBackend::InitializeWaveOutMapperAudioDevice() {
    g_pEngineHost->PrintFormatted(4, "...Using DirectSound3D driver...\n");
    if (CoInitialize(0) < 0) {
        g_pEngineHost->PrintFormatted(4, "...Failed to initialize COM library\n");
        return 0;
    }
    unsigned support;
    IDirectSound* sound;
    if (!g_cvar_ds3d_UseEAX.integerValue ||
        CoCreateInstance(CLSID_EAXDirectSound, 0, 1, IID_IDirectSound, (void**)&sound) < 0) {
        if (CoCreateInstance(CLSID_DirectSound, 0, 1, IID_IDirectSound, (void**)&sound) < 0 || !sound) {
            g_pEngineHost->PrintFormatted(4, "...Failed to create DirectSound object\n");
            return 0;
        }
    }
    ResetDirectSoundInterface(sound);
    long hr = InitializeDirectSoundInterface(0);
    if (hr < 0) {
        SetDirectXErrorCodeAndDescription(hr);
        ShutdownDirectSoundMixer();
        g_pEngineHost->PrintFormatted(4, "...Failed to Initialize DirectSound (%s)\n", g_pszDirectXError);
        return 0;
    }
    hr = SetDirectSoundCooperativeLevel(ghWnd, 3);
    if (hr < 0) {
        SetDirectXErrorCodeAndDescription(hr);
        ShutdownDirectSoundMixer();
        g_pEngineHost->PrintFormatted(4, "...Failed to SetCooperativeLevel in DirectSound (%s)\n", g_pszDirectXError);
        return 0;
    }
    g_pEngineHost->PrintFormatted(4, "...Try to use DirectSound3D interface...\n");
    SoundBufferDesc desc;
    memset(&desc, 0, sizeof(desc));
    desc.size = sizeof(desc);
    desc.flags = 0x11;
    primaryBuffer = new CDirectSoundBuffer;
    hr = CreateDirectSoundBuffer(&desc, primaryBuffer);
    if (hr < 0) {
        SetDirectXErrorCodeAndDescription(hr);
        ShutdownDirectSoundMixer();
        g_pEngineHost->PrintFormatted(4, "...Failed to Create Primary buffer (%s)\n", g_pszDirectXError);
        return 0;
    }
    WaveFormat format;
    format.extraSize = sizeof(format);
    format.bits = g_nSound_sfx_bits;
    format.channels = 2;
    format.sampleRate = g_nSound_sfx_freq;
    format.blockAlign = (g_nSound_sfx_bits / 8) * 2;
    format.bytesPerSecond = format.sampleRate * format.blockAlign;
    format.tag = 1;
    g_pEngineHost->PrintFormatted(4, "...Creating Primary DS buffer (%d bits, %d chans, %d Hz)\n",
        g_nSound_sfx_bits, 2, g_nSound_sfx_freq);
    hr = primaryBuffer->SetFormat(&format);
    if (hr < 0) {
        SetDirectXErrorCodeAndDescription(hr);
        ShutdownDirectSoundMixer();
        g_pEngineHost->PrintFormatted(4, "...Failed to SetFormat for Primary DS buffer (%s)\n", g_pszDirectXError);
        return 0;
    }
    listener = new CDirectSound3DListener;
    if (!listener->Acquire(primaryBuffer)) {
        ShutdownDirectSoundMixer();
        return 0;
    }
    float doppler = g_cvar_ds3d_DopplerFactor.numericValue;
    hr = listener->SetDopplerFactor(doppler, 1);
    if (hr < 0) {
        SetDirectXErrorCodeAndDescription(hr);
        g_pEngineHost->PrintFormatted(4, "...Failed to SetDopplerFactor (%s)\n", g_pszDirectXError);
    }
    float distance = g_cvar_ds3d_DistanceFactor.numericValue;
    hr = listener->SetDistanceFactor(distance, 1);
    if (hr < 0) {
        SetDirectXErrorCodeAndDescription(hr);
        g_pEngineHost->PrintFormatted(4, "...Failed to SetDistanceFactor for DS3DListener (%s)\n", g_pszDirectXError);
    }
    float rolloff = g_cvar_ds3d_RolloffFactor.numericValue;
    hr = listener->SetRolloffFactor(rolloff, 1);
    if (hr < 0) {
        SetDirectXErrorCodeAndDescription(hr);
        g_pEngineHost->PrintFormatted(4, "...Failed to SetRolloffFactor for DS3DListener (%s)\n", g_pszDirectXError);
    }
    if (g_cvar_ds3d_UseEAX.integerValue) {
        WaveFormat mono;
        memset(&mono, 0, sizeof(mono));
        mono.tag = 1;
        mono.channels = 1;
        mono.sampleRate = g_nSound_sfx_freq;
        mono.bits = g_nSound_sfx_bits;
        mono.blockAlign = mono.bits >> 3;
        mono.bytesPerSecond = mono.sampleRate * mono.blockAlign;
        SoundBufferDesc probe;
        memset(&probe, 0, sizeof(probe));
        probe.size = sizeof(probe);
        probe.flags = 0x12;
        probe.bytes = 64;
        probe.format = &mono;
        eaxBuffer = new CDirectSoundBuffer;
        hr = CreateDirectSoundBuffer(&probe, eaxBuffer);
        if (hr < 0) {
            SetDirectXErrorCodeAndDescription(hr);
            ShutdownDirectSoundMixer();
            g_pEngineHost->PrintFormatted(4, "...Failed to Create EAX buffer (%s)\n", g_pszDirectXError);
            return 0;
        }
        hr = eaxBuffer->object->QueryInterface(IID_IKsPropertySet, (IUnknown**)&eaxPropertySet);
        support = 0;
        if (hr >= 0 && eaxPropertySet) {
            hr = eaxPropertySet->QuerySupport(DSPROPSETID_EAX20_ListenerProperties, 1, &support);
            if (hr >= 0 && (support & 3) == 3)
                eaxSupported = 1;
        } else {
            g_pEngineHost->PrintFormatted(4, "...Cannot get properties, this device may not support EAX\n");
        }
        if (!eaxSupported) {
            g_pEngineHost->PrintFormatted(4, "...This device does not support EAX 2.0\n");
            g_cvar_ds3d_UseEAX.ConsoleVariableSetFloatValue(0);
            delete eaxBuffer;
            eaxBuffer = 0;
            eaxPropertySet = 0;
        } else {
            g_pEngineHost->PrintFormatted(4, "...Using EAX 2.0 Environment sound\n");
        }
    } else {
        g_pEngineHost->PrintFormatted(4, "...EAX Environment sound is disabled\n");
    }
    channels = (CDirectSound3DChannel*)AllocateAviObject(g_nSound_total_channels * sizeof(*channels));
    memset(channels, 0, g_nSound_total_channels * sizeof(*channels));
    for (int i = 0; i < g_nSound_total_channels; ++i) {
        (channels + i)->active = 0;
        (channels + i)->buffer = new CDirectSoundBuffer;
        (channels + i)->spatial = new CDirectSound3DBuffer;
    }
    return 1;
}

// 0x10135760
void CDirectSound3DBackend::ClearDirectSound3DChannelSlots() {
    if (channels) {
        for (int i = 0; i < g_nSound_total_channels; ++i) {
            channels[i].active = 0;
            if (channels[i].buffer) {
                delete channels[i].buffer;
                channels[i].buffer = 0;
            }
            if (channels[i].spatial) {
                delete channels[i].spatial;
                channels[i].spatial = 0;
            }
        }
    }
}

// 0x101357d0
int CDirectSound3DBackend::SyncSoundChannelWithEntity(CDirectSound3DChannel* ch) {
    if (ch->entity > 0) {
        SoundMoveObject* object = g_ppClientMoveObjects[ch->entity];
        if (object) {
            if (fabs(object->origin[0] - ch->origin[0]) > 0.031 ||
                fabs(object->origin[1] - ch->origin[1]) > 0.031 ||
                fabs(object->origin[2] - ch->origin[2]) > 0.031) {
                CopyVector(object->origin, ch->origin);
                ch->flags |= POSITION_DIRTY;
            }
            unsigned flags = ch->flags;
            if ((flags & USE_CONE) &&
                (fabs(ch->angles[0] - object->angles[0]) > 0.031 ||
                 fabs(ch->angles[1] - object->angles[1]) > 0.031 ||
                 fabs(ch->angles[2] - object->angles[2]) > 0.031)) {
                CopyVector(object->angles, ch->angles);
                ch->flags = flags | POSITION_DIRTY;
            }
        }
    }
    return 1;
}

// 0x101358e0
int CDirectSound3DBackend::UpdateDirectSound3DListener(const float* pos, const float* vel,
        const float* angles) {
    int valid;
    if (listener && fabs(pos[0]) < 100000.0) {
        valid = 1;
        float forward[3], right[3], up[3];
        AnglesToForwardRightUpVectors(angles, forward, right, up);
        long hr = listener->SetPosition(pos[0], pos[2], pos[1], 1);
        if (hr < 0) {
            SetDirectXErrorCodeAndDescription(hr);
            g_pEngineHost->PrintFormatted(3, "...Failed to SetPosition for DS3DListener (%s)\n", g_pszDirectXError);
        }
        hr = listener->SetVelocity(vel[0], vel[2], vel[1], 1);
        if (hr < 0) {
            SetDirectXErrorCodeAndDescription(hr);
            g_pEngineHost->PrintFormatted(3, "...Failed to SetVelocity for DS3DListener (%s)\n", g_pszDirectXError);
        }
        hr = listener->SetOrientation(forward[0], forward[2], forward[1],
            up[0], up[2], up[1], 1);
        if (hr < 0) {
            SetDirectXErrorCodeAndDescription(hr);
            g_pEngineHost->PrintFormatted(3, "...Failed to SetOrientation for DS3DListener (%s)\n", g_pszDirectXError);
        }
    } else {
        valid = 0;
    }
    return valid;
}

static inline float ClampVolume(float v) {
    if (v < 0)
        return 0;
    if (v >= 1)
        return 1;
    return v;
}

// 0x10135a20
void CDirectSound3DBackend::SetDirectSoundChannelVolume(CDirectSound3DChannel* ch, float scale) {
    scale *= ch->baseVolume;
    float volume = scale;
    if (ch->flags & MUSIC)
        volume = ClampVolume(volume * g_cvar_s_MusVolume.numericValue);
    else
        volume = ClampVolume(volume * g_cvar_s_SfxVolume.numericValue);
    if (volume != ch->currentVolume) {
        ch->currentVolume = volume;
        long hr = ch->buffer->SetVolume((int)(-5000.0f - volume * -5000.0f));
        if (hr < 0) {
            SetDirectXErrorCodeAndDescription(hr);
            g_pEngineHost->PrintFormatted(3, "...Failed to SetVolume for DS source\n");
        }
    }
}

static inline void StopChannel(CDirectSound3DChannel* ch) {
    ch->active = 0;
    if (ch->buffer) {
        ch->buffer->Stop();
        ch->buffer->Release();
        ch->spatial->Release();
    }
}

// 0x10135af0
void CDirectSound3DBackend::UpdateDirectSoundBufferPlayState(CDirectSound3DChannel* ch) {
    if (!ch)
        return;
    if (!(ch->flags & PLAYING)) {
        if (ch->lastFrame != g_nClient_frame_count) {
            StopChannel(ch);
        } else {
            long hr = ch->buffer->Play(1);
            ch->flags |= PLAYING;
            if (hr < 0)
                g_pEngineHost->PrintFormatted(3, "...Failed to Playing DS source\n");
        }
    } else if (ch->lastFrame != g_nClient_frame_count) {
        StopChannel(ch);
        ch->flags &= ~PLAYING;
    }
}

// 0x10135bb0
void CDirectSound3DBackend::SoftwareSoundMixerSetListener(const float* pos, const float* vel,
        const float* angles) {
    UpdateDirectSound3DListener(pos, vel, angles);
    CopyVector(pos, g_aDS3D_listener_pos);
}

// 0x10135bf0
void CDirectSound3DBackend::SoftwareSoundMixerUpdate() {
    int valid = 0;
    if (listener && fabs(g_aDS3D_listener_pos[0]) < 100000.0)
        valid = 1;
    float scale = 1;
    if (valid) {
        if (g_soundViewContents & 0x38)
            scale = 0.5f;
        else if (g_soundViewContents & 0x80)
            scale = 0.8f;
    }
    long hr;
    for (int i = 0; i < g_nSound_total_channels; ++i) {
        CDirectSound3DChannel* ch = &channels[i];
        if (!ch->active)
            continue;
        if (ch->flags & STOP_RELEASE) {
            StopChannel(ch);
            continue;
        }
        if (ch->flags & LOOPING) {
            UpdateDirectSoundBufferPlayState(ch);
            if (!ch->active)
                continue;
        } else if (!(ch->flags & PLAYING)) {
            hr = ch->buffer->Play(0);
            if (hr < 0) {
                SetDirectXErrorCodeAndDescription(hr);
                g_pEngineHost->PrintFormatted(3, "...Failed to Playing DS source\n");
                continue;
            }
            ch->flags |= PLAYING;
        } else {
            unsigned status;
            hr = ch->buffer->GetStatus(&status);
            if (hr < 0) {
                SetDirectXErrorCodeAndDescription(hr);
                g_pEngineHost->PrintFormatted(3, "...Failed to GetStatus for Secondary Buffer (%s)\n", g_pszDirectXError);
                continue;
            }
            if ((status & 1) != 1) {
                ch->active = 0;
                ch->buffer->Release();
                ch->spatial->Release();
                continue;
            }
        }
        if (ch->flags & POSITIONAL) {
            SetDirectSoundChannelVolume(ch, scale);
            SyncSoundChannelWithEntity(ch);
            if (ch->flags & POSITION_DIRTY) {
                hr = ch->spatial->SetPosition(ch->origin[0], ch->origin[2], ch->origin[1], 1);
                if (hr < 0) {
                    SetDirectXErrorCodeAndDescription(hr);
                    g_pEngineHost->PrintFormatted(3, "...Failed to SetPosition in DirectSound3DBuffer (%s)\n", g_pszDirectXError);
                }
                if (ch->flags & USE_CONE) {
                    float forward[3];
                    AnglesToForwardRightUpVectors(ch->angles, forward, 0, 0);
                    hr = ch->spatial->SetConeOrientation(forward[0], forward[2], forward[1], 1);
                    if (hr < 0) {
                        SetDirectXErrorCodeAndDescription(hr);
                        g_pEngineHost->PrintFormatted(3, "...Failed to SetConeOrientation in DirectSound3DBuffer (%s)\n", g_pszDirectXError);
                    }
                }
            }
        } else {
            SetDirectSoundChannelVolume(ch, 1);
        }
    }
    if (g_cvar_ds3d_EAXEnvironment.integerValue && eaxSupported && eaxPropertySet) {
        int environment = 0;
        lastEaxEnvironment = g_soundViewEnvironment;
        for (int j = 0; j < 25; ++j) {
            if (g_aEAX_sound_env_map[j].id == lastEaxEnvironment) {
                environment = g_aEAX_sound_env_map[j].eax;
                break;
            }
        }
        eaxPropertySet->Set(DSPROPSETID_EAX20_ListenerProperties, 11, 0, 0, &environment, 4);
    }
    hr = listener->CommitDeferredSettings();
    if (hr < 0) {
        SetDirectXErrorCodeAndDescription(hr);
        g_pEngineHost->PrintFormatted(3, "...Failed to CommitDeferredSettings in DS3DListener (%s)\n", g_pszDirectXError);
    }
}

// 0x10135ee0
void CDirectSound3DBackend::ShutdownDirectSoundMixer() {
    ClearDirectSound3DChannelSlots();
    if (listener) {
        delete listener;
        listener = 0;
    }
    if (primaryBuffer) {
        primaryBuffer->Stop();
        delete primaryBuffer;
        primaryBuffer = 0;
    }
    if (device) {
        device->Release();
        device = 0;
    }
    CoUninitialize();
}

// 0x10135f40
CDirectSound3DBackend::~CDirectSound3DBackend() {
    ShutdownDirectSoundMixer();
    CDirectSound3DChannel* old = channels;
    if (old) {
        EngineFreeIfNonNull(old);
        channels = 0;
    }
}

// 0x10135fc0
void CDirectSound3DBackend::CreateDirectSoundSecondaryBuffer(int index,
        CDirectSound3DChannel* ch, SoundEntry* entry) {
    SoundBufferDesc desc;
    memset(&desc, 0, sizeof(desc));
    desc.size = sizeof(desc);
    if (index < g_nSound_3d_channels)
        desc.flags |= 0x24010;
    desc.flags |= 0x100c2;
    desc.bytes = entry->byteLength;
    WaveFormat format;
    format.extraSize = sizeof(format);
    format.bits = entry->bits;
    format.channels = entry->channels;
    format.sampleRate = entry->rate;
    format.blockAlign = (entry->bits / 8) * entry->channels;
    format.bytesPerSecond = format.sampleRate * format.blockAlign;
    format.tag = 1;
    desc.format = &format;
    long hr = CreateDirectSoundBuffer(&desc, ch->buffer);
    if (hr < 0) {
        SetDirectXErrorCodeAndDescription(hr);
        g_pEngineHost->PrintFormatted(3, "...Failed to create DirectSound buffer (%s)\n", g_pszDirectXError);
        return;
    }
    ch->byteLength = entry->byteLength;
    ch->rate = entry->rate;
    ch->bits = entry->bits;
}

// 0x101360c0
int CDirectSound3DBackend::AllocateDirectSoundChannelSlot(int spatial, SoundEntry* entry, int slot) {
    if (!channels)
        return -1;
    if (slot >= 0) {
        CDirectSound3DChannel* ch = &channels[slot];
        if (!ch->buffer->object) {
            CreateDirectSoundSecondaryBuffer(slot, ch, entry);
            return slot;
        }
        if (ch->active) {
            ch->buffer->Stop();
            ch->active = 0;
        }
        ch->buffer->Release();
        ch->spatial->Release();
        CreateDirectSoundSecondaryBuffer(slot, ch, entry);
        return slot;
    }
    int first, end;
    if (spatial) {
        first = 0;
        end = g_nSound_3d_channels;
    } else {
        first = g_nSound_3d_channels;
        end = g_nSound_total_channels;
    }
    for (; first < end; ++first) {
        CDirectSound3DChannel* ch = &channels[first];
        if (!ch->active) {
            if (ch->buffer)
                ch->buffer->Release();
            CreateDirectSoundSecondaryBuffer(first, ch, entry);
            return first;
        }
    }
    return -1;
}

// 0x101361a0
int CDirectSound3DBackend::ClearSoundChannelsByEntityAndChannel(int slot, int entity, int, unsigned mask) {
    if (channels) {
        if (slot >= 0 && slot < g_nSound_total_channels) {
            CDirectSound3DChannel* ch = &channels[slot];
            if (ch && (entity < 0 || (ch->entity == entity && (mask & ch->channelFlags))))
                ch->flags |= STOP_RELEASE;
        } else {
            for (int i = 0; i < g_nSound_total_channels; ++i) {
                CDirectSound3DChannel* ch = &channels[i];
                if (ch && (entity < 0 || (ch->entity == entity && (mask & ch->channelFlags))))
                    ch->flags |= STOP_RELEASE;
            }
        }
        for (int j = 0; j < g_nSound_total_channels; ++j) {
            CDirectSound3DChannel* ch = &channels[j];
            if (ch && ch->active && (ch->flags & STOP_RELEASE))
                StopChannel(ch);
        }
    }
    if (listener) {
        long hr = listener->CommitDeferredSettings();
        if (hr < 0) {
            SetDirectXErrorCodeAndDescription(hr);
            g_pEngineHost->PrintFormatted(3, "...Failed to CommitDeferredSettings in DS3DListener (%s)\n", g_pszDirectXError);
        }
    }
    return 1;
}

// 0x101362d0. The assertions retain the original path and source lines.
#define DS3D_ASSERT(test, text, line) \
    if (!(test)) g_pEngineHost->ErrorFormatted("Assert: Shine fatal error <%s>. Module: <%s>. Line: %d", \
        text, "F:\\prejects\\shine2\\ShineDll\\system\\win32\\directx\\DirectSound3D.cpp", line)
#define DS3D_CHECK(message) \
    if (hr < 0) { \
        SetDirectXErrorCodeAndDescription(hr); \
        g_pEngineHost->PrintFormatted(3, message, g_pszDirectXError); \
        return -1; \
    }

int CDirectSound3DBackend::SoftwareSoundMixerPlay(int sound, int slot, int entity,
        unsigned flags, const float* origin, float velocityArg, float anglesArg, unsigned channelFlags, int volume) {
    SoundBufferCaps caps;
    memset(&caps, 0, sizeof(caps));
    caps.size = sizeof(caps);
    void *pbWrite1 = 0, *pbWrite2 = 0;
    unsigned cbLen1, cbLen2;
    SoundEntry* it = ((SoundEntry**)g_soundEntries.data)[sound];
    if (!it->loaded)
        return 0;
    int spatial = (flags & USE_3D) == USE_3D;
    float position[3];
    if (entity == g_nClient_player_entity_num)
        CopyVector(g_soundViewOrigin, position);
    else
        CopyVector(origin, position);

    int index;
    if ((flags & LOOPING) && !(flags & MUSIC) && channels) {
        for (index = 0; index < g_nSound_3d_channels; ++index) {
            CDirectSound3DChannel* old = &channels[index];
            if (old && old->active && !(old->flags & STOP_RELEASE) &&
                (old->flags & LOOPING) && old->entity == entity) {
                if (old->soundIndex == sound) {
                    old->lastFrame = g_nClient_frame_count;
                    return 0;
                }
                ClearSoundChannelsByEntityAndChannel(old - channels, entity, 0, -1);
            }
        }
    }
    if (!(flags & USE_SLOT)) {
        index = AllocateDirectSoundChannelSlot(spatial, it, -1);
    } else {
        int requestedSlot = slot;
        if (!spatial && requestedSlot < g_nSound_3d_channels)
            requestedSlot += g_nSound_3d_channels;
        if (requestedSlot < 0 || requestedSlot >= g_nSound_total_channels)
            return -1;
        index = AllocateDirectSoundChannelSlot(spatial, it, requestedSlot);
    }
    if (index < 0)
        return -1;
    CDirectSound3DChannel* ch = &channels[index];
    CDirectSoundBuffer* buffer = ch->buffer;
    if (!buffer->object) {
        g_pEngineHost->PrintFormatted(3, "Using sound channel without sount Ptr (%s)\n", it->name);
        return -1;
    }
    ch->entity = entity;
    ch->flags = flags;
    ch->channelFlags = channelFlags;
    ch->soundIndex = sound;
    ch->lastFrame = g_nClient_frame_count;
    // The sixth and seventh mixer slots contain vector addresses for DS3D.
    const float* velocity = *(const float**)&velocityArg;
    const float* angles = *(const float**)&anglesArg;
    if (spatial) {
        ch->flags |= POSITIONAL;
        CopyVector(position, ch->origin);
        if (angles)
            CopyVector(angles, ch->angles);
        else
            ch->angles[0] = ch->angles[1] = ch->angles[2] = 0;
    }
    int hr = buffer->Lock(0, it->byteLength, &pbWrite1, &cbLen1, &pbWrite2, &cbLen2, 0);
    DS3D_CHECK("...Failed to Lock DirectSound buffer (%s)\n")
    DS3D_ASSERT(pbWrite1 != 0, "pbWrite1 != NULL", 919);
    DS3D_ASSERT(cbLen1 == it->byteLength, "cbLen1 == it->mSize", 920);
    memcpy(pbWrite1, it->samples, it->byteLength);
    DS3D_ASSERT(0 == cbLen2, "0 == cbLen2", 924);
    DS3D_ASSERT(0 == pbWrite2, "NULL == pbWrite2", 925);
    hr = ch->buffer->Unlock(pbWrite1, it->byteLength, pbWrite2, 0);
    DS3D_CHECK("...Failed to UnLock DirectSound buffer (%s)\n")
    hr = ch->buffer->GetCaps(&caps);
    DS3D_CHECK("...Failed to GetCaps in DirectSound (%s)\n")
    if (caps.flags & 4)
        ch->flags |= HARDWARE;
    else
        ch->flags &= ~HARDWARE;
    if (spatial) {
        hr = ch->buffer->object->QueryInterface(IID_IDirectSound3DBuffer, &ch->spatial->object);
        DS3D_CHECK("...Failed to get IDirectSound3DBuffer interface (%s)\n")
        hr = ch->spatial->SetPosition(position[0], position[2], position[1], 1);
        DS3D_CHECK("...Failed to SetPosition in DirectSound3DBuffer (%s)\n")
        if (flags & USE_VELOCITY)
            hr = ch->spatial->SetVelocity(velocity[0], velocity[2], velocity[1], 1);
        else
            hr = ch->spatial->SetVelocity(0, 0, 0, 1);
        DS3D_CHECK("...Failed to SetVelocity in DirectSound3DBuffer (%s)\n")
        if (flags & USE_CONE) {
            float forward[3];
            AnglesToForwardRightUpVectors(angles, forward, 0, 0);
            hr = ch->spatial->SetConeOrientation(forward[0], forward[2], forward[1], 1);
        }
        DS3D_CHECK("...Failed to SetConeOrientation in DirectSound3DBuffer (%s)\n")
        hr = ch->spatial->SetConeAngles(0, 0, 1);
        DS3D_CHECK("...Failed to SetConeAngles in DirectSound3DBuffer (%s)\n")
        float minDistance = g_cvar_ds3d_MinDistance.numericValue;
        hr = ch->spatial->SetMinDistance(minDistance, 1);
        DS3D_CHECK("...Failed to SetMinDistance in DirectSound3DBuffer (%s)\n")
        float maxDistance = g_cvar_ds3d_MaxDistance.numericValue;
        hr = ch->spatial->SetMaxDistance(maxDistance, 1);
        DS3D_CHECK("...Failed to SetMaxDistance in DirectSound3DBuffer (%s)\n")
        hr = ch->spatial->SetMode(0, 1);
        DS3D_CHECK("...Failed to SetMode in DirectSound3DBuffer (%s)\n")
    }
    ch->baseVolume = flags & USE_VOLUME ? volume * (1.0f / 255.0f) : 1.0f;
    ch->currentVolume = -1;
    ch->active = 1;
    return index;
}

#undef DS3D_CHECK
#undef DS3D_ASSERT
