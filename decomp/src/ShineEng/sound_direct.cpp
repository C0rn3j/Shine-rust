#include "sound_direct.h"
#include "console_variables.h"
#include "eng_types.h"

struct StereoSample {
    int left, right;
};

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

// The COM interfaces use stdcall, including the implicit object argument.
// Only methods called by this backend have their full prototypes here.
struct IDirectSound {
    virtual void __stdcall QueryInterface();
    virtual unsigned __stdcall AddRef();
    virtual unsigned __stdcall Release();
    virtual long __stdcall CreateSoundBuffer(SoundBufferDesc*, IDirectSoundBuffer**, void*);
    virtual long __stdcall GetCaps(SoundDeviceCaps*);
    virtual void __stdcall DuplicateSoundBuffer();
    virtual long __stdcall SetCooperativeLevel(void*, unsigned);
    virtual void __stdcall Compact();
    virtual void __stdcall GetSpeakerConfig();
    virtual void __stdcall SetSpeakerConfig();
    virtual long __stdcall Initialize(const SoundGuid*);
};

struct IDirectSoundBuffer {
    virtual void __stdcall QueryInterface();
    virtual unsigned __stdcall AddRef();
    virtual unsigned __stdcall Release();
    virtual long __stdcall GetCaps(SoundBufferCaps*);
    virtual long __stdcall GetCurrentPosition(unsigned*, unsigned*);
    virtual void __stdcall GetFormat();
    virtual void __stdcall GetVolume();
    virtual void __stdcall GetPan();
    virtual void __stdcall GetFrequency();
    virtual long __stdcall GetStatus(unsigned*);
    virtual void __stdcall Initialize();
    virtual long __stdcall Lock(unsigned, unsigned, void**, unsigned*, void**, unsigned*, unsigned);
    virtual long __stdcall Play(unsigned, unsigned, unsigned);
    virtual void __stdcall SetCurrentPosition();
    virtual long __stdcall SetFormat(const WaveFormat*);
    virtual void __stdcall SetVolume();
    virtual void __stdcall SetPan();
    virtual void __stdcall SetFrequency();
    virtual long __stdcall Stop();
    virtual long __stdcall Unlock(void*, unsigned, void*, unsigned);
    virtual long __stdcall Restore();
};

enum {
    DSSCL_NORMAL = 1, DSSCL_EXCLUSIVE = 3, DSSCL_WRITEPRIMARY = 4,
    DSCAPS_EMULDRIVER = 0x20, DSBCAPS_PRIMARYBUFFER = 1,
    DSBCAPS_LOCSOFTWARE = 8, DSBCAPS_CTRLFREQUENCY = 0x20,
    DSBPLAY_LOOPING = 1, DSBSTATUS_PLAYING = 1, DSBSTATUS_BUFFERLOST = 2
};
static const long DSERR_BUFFERLOST = (long)0x88780096;

extern "C" {
extern ShineEngineHost* g_pEngineHost;
extern void* ghWnd;
extern int g_nSound_sfx_bits, g_nSound_sfx_freq;
extern NetworkCvar g_cvar_s_SfxVolume;
extern StereoSample g_anSound_paint_buffer[512];
extern int* g_pSound_paint_cursor;
extern short* g_pSound_mix_out_ptr;
extern int g_nSound_mix_scale, g_nSound_mix_count;
extern const char* g_pszDirectXError;
NetworkCvar g_cvar_ds_MixAhead = {"ds_MixAhead", "0.1"};
NetworkCvar g_cvar_ds_PrimaryBuffer = {"ds_PrimaryBuffer", "1"};
NetworkCvar g_cvar_ds_OnlyHW = {"ds_OnlyHW", "1"};
int g_nDirectSound_first_init = 1;
extern const SoundGuid CLSID_DirectSound = {0x47d4d946, 0x62e8, 0x11cf,
    {0x93, 0xbc, 0x44, 0x45, 0x53, 0x54, 0, 0}};
extern const SoundGuid IID_IDirectSound = {0x279afa83, 0x4981, 0x11ce,
    {0xa5, 0x21, 0, 0x20, 0xaf, 0x0b, 0xe5, 0x60}};
int __cdecl CommandLineFindArgument(char*);
void __cdecl ClipAndPackStereoSoundSamples16();
void* __cdecl memset(void*, int, unsigned);
#pragma intrinsic(memset)
__declspec(dllimport) long __stdcall CoInitialize(void*);
__declspec(dllimport) void __stdcall CoUninitialize();
__declspec(dllimport) long __stdcall CoCreateInstance(const SoundGuid&, void*, unsigned,
    const SoundGuid&, void**);
}

// 0x101342a0
CDirectSoundBackend::CDirectSoundBackend() {
    g_cvar_ds_MixAhead.ConsoleVariableRegister();
    g_cvar_ds_PrimaryBuffer.ConsoleVariableRegister();
    g_cvar_ds_OnlyHW.ConsoleVariableRegister();
    device = 0;
    primary = 0;
    playing = 0;
    buffer = 0;
    blockCount = 0;
    field2084 = 0;
    activeChannels = 0;
    paintedTime = 0;
    backendType = 3;
    memset(channels, 0, sizeof(channels));
}

// 0x10134380
CDirectSoundBackend::~CDirectSoundBackend() {
    ReleaseDirectSoundAndComObjects();
}

// 0x101343f0
void CDirectSoundBackend::ReleaseDirectSoundAndComObjects() {
    if (playing) {
        playing->Stop();
        playing->Release();
    }
    if (primary && playing != primary)
        primary->Release();
    if (device) {
        device->SetCooperativeLevel(ghWnd, DSSCL_NORMAL);
        device->Release();
    }
    device = 0;
    playing = 0;
    primary = 0;
    buffer = 0;
    CoUninitialize();
}

// 0x10134470
void CDirectSoundBackend::UnlockAndResetWaveOutDevice(int blocked) {
    if (!blocked) {
        ReleaseDirectSoundAndComObjects();
        InitializeDirectSoundDevice();
    }
}

// 0x10134490
int CDirectSoundBackend::InitializeDirectSoundDevice() {
    memset(&dma, 0, sizeof(dma));
    dma.channels = 2;
    dma.sampleBits = g_nSound_sfx_bits;
    dma.speed = g_nSound_sfx_freq;
    WaveFormat format;
    memset(&format, 0, sizeof(format));
    format.tag = 1;
    format.channels = dma.channels;
    format.bits = dma.sampleBits;
    format.sampleRate = dma.speed;
    format.blockAlign = format.bits * format.channels / 8;
    format.bytesPerSecond = format.sampleRate * format.blockAlign;
    format.extraSize = 0;

    if (CoInitialize(0) < 0) {
        g_pEngineHost->PrintFormatted(4, "...Failed to initialize COM library\n");
        return 0;
    }
    if (CoCreateInstance(CLSID_DirectSound, 0, 1, IID_IDirectSound, (void**)&device) < 0 || !device) {
        g_pEngineHost->PrintFormatted(4, "...Failed to create DirectSound object\n");
        return 0;
    }
    long result = device->Initialize(0);
    if (result < 0) {
        SetDirectXErrorCodeAndDescription(result);
        ReleaseDirectSoundAndComObjects();
        g_pEngineHost->PrintFormatted(4, "...Failed to Initialize DirectSound (%s)\n", g_pszDirectXError);
        return 0;
    }
    SoundDeviceCaps caps;
    caps.size = sizeof(caps);
    if (device->GetCaps(&caps))
        g_pEngineHost->PrintFormatted(4, "Couldn't get DS caps\n");
    if (g_cvar_ds_OnlyHW.integerValue && (caps.flags & DSCAPS_EMULDRIVER)) {
        g_pEngineHost->PrintFormatted(4, "No DirectSound driver installed\n");
        ReleaseDirectSoundAndComObjects();
        return 0;
    }
    if (device->SetCooperativeLevel(ghWnd, DSSCL_EXCLUSIVE)) {
        g_pEngineHost->PrintFormatted(4, "Set coop level failed\n");
        ReleaseDirectSoundAndComObjects();
        return 0;
    }

    SoundBufferCaps bufferCaps;
    SoundBufferDesc desc;
    memset(&desc, 0, sizeof(desc));
    desc.size = sizeof(desc);
    desc.flags = DSBCAPS_PRIMARYBUFFER;
    desc.bytes = 0;
    desc.format = 0;
    memset(&bufferCaps, 0, sizeof(bufferCaps));
    bufferCaps.size = sizeof(bufferCaps);
    primaryFormatSet = 0;
    if (!CommandLineFindArgument("-snoforceformat")) {
        if (!device->CreateSoundBuffer(&desc, &primary, 0)) {
            WaveFormat primaryFormat = format;
            if (!primary->SetFormat(&primaryFormat))
                primaryFormatSet = 1;
        }
    }
    int usePrimary = CommandLineFindArgument("-primarysound") || g_cvar_ds_PrimaryBuffer.integerValue;
    if (primaryFormatSet && usePrimary) {
        if (device->SetCooperativeLevel(ghWnd, DSSCL_WRITEPRIMARY)) {
            g_pEngineHost->PrintFormatted(4, "Set coop level failed\n");
            ReleaseDirectSoundAndComObjects();
            return 0;
        }
        if (primary->GetCaps(&bufferCaps)) {
            g_pEngineHost->PrintFormatted(4, "DS:GetCaps failed\n");
            return 0;
        }
        playing = primary;
        if (g_nDirectSound_first_init)
            g_pEngineHost->PrintFormatted(4, "Using primary sound buffer\n");
    } else {
        memset(&desc, 0, sizeof(desc));
        desc.size = sizeof(desc);
        desc.flags = DSBCAPS_LOCSOFTWARE | DSBCAPS_CTRLFREQUENCY;
        desc.bytes = 0x10000;
        desc.format = &format;
        memset(&bufferCaps, 0, sizeof(bufferCaps));
        bufferCaps.size = sizeof(bufferCaps);
        if (device->CreateSoundBuffer(&desc, &playing, 0)) {
            g_pEngineHost->PrintFormatted(4, "DS:CreateSoundBuffer Failed");
            ReleaseDirectSoundAndComObjects();
            return 0;
        }
        dma.channels = format.channels;
        dma.sampleBits = format.bits;
        dma.speed = format.sampleRate;
        if (playing->GetCaps(&bufferCaps)) {
            g_pEngineHost->PrintFormatted(4, "DS:GetCaps failed\n");
            ReleaseDirectSoundAndComObjects();
            return 0;
        }
        g_pEngineHost->PrintFormatted(4, "Using secondary sound buffer\n");
    }
    playing->Play(0, 0, DSBPLAY_LOOPING);
    bufferBytes = bufferCaps.bytes;
    unsigned bytes;
    int retries = 0;
    // Both startup errors in the non-3D driver use the DirectSound3D prefix.
    while ((result = playing->Lock(0, bufferBytes, (void**)&buffer, &bytes, 0, 0, 0)) != 0) {
        if (result != DSERR_BUFFERLOST) {
            g_pEngineHost->PrintFormatted(4, "CDirectSound3D::mfStartup: DS::Lock Sound Buffer Failed\n");
            ReleaseDirectSoundAndComObjects();
            return 0;
        }
        if (++retries > 10000) {
            g_pEngineHost->PrintFormatted(4, "CDirectSound3D::mfStartup: DS: couldn't restore buffer\n");
            ReleaseDirectSoundAndComObjects();
            return 0;
        }
    }
    memset(buffer, 0, bytes);
    playing->Unlock(buffer, bytes, 0, 0);
    buffer = 0;
    playing->Stop();
    unsigned writeCursor;
    playing->GetCurrentPosition(&initialPlayCursor, &writeCursor);
    playing->Play(0, 0, DSBPLAY_LOOPING);
    dma.soundAlive = 1;
    dma.splitBuffer = 0;
    dma.samples = bufferBytes / (dma.sampleBits / 8);
    dma.samplePosition = 0;
    dma.submissionChunk = 1;
    dma.buffer = buffer;
    sampleShift = dma.sampleBits / 8 - 1;
    g_nDirectSound_first_init = 0;
    return 1;
}

// 0x10134a00
int CDirectSoundBackend::InitializeWaveOutMapperAudioDevice() {
    g_pEngineHost->PrintFormatted(4, "...Using DirectSound driver...\n");
    if (!InitializeDirectSoundDevice())
        return 0;
    BuildSoundVolumeLookupTable();
    return 1;
}

// 0x10134a40
void CDirectSoundBackend::ResetWaveOutSamplePosition() {
    int silence = dma.sampleBits == 8 ? 0x80 : 0;
    if (playing) {
        void* data;
        unsigned bytes;
        int retries = 0;
        long result;
        while ((result = playing->Lock(0, bufferBytes, &data, &bytes, 0, 0, 0)) != 0) {
            if (result != DSERR_BUFFERLOST) {
                g_pEngineHost->PrintFormatted(3, "CDirectSound::mfClearBuffer: DS::Lock Sound Buffer Failed\n");
                ReleaseDirectSoundAndComObjects();
                InitializeDirectSoundDevice();
                return;
            }
            if (++retries > 10000) {
                g_pEngineHost->PrintFormatted(3, "CDirectSound::mfClearBuffer: DS: couldn't restore buffer\n");
                ReleaseDirectSoundAndComObjects();
                InitializeDirectSoundDevice();
                return;
            }
        }
        memset(data, silence, dma.samples * dma.sampleBits / 8);
        playing->Unlock(data, bytes, 0, 0);
    }
}

// 0x10134b60
int CDirectSoundBackend::GetWaveOutMaskedSampleOffset() {
    int pos = 0;
    if (playing) {
        // MMTIME layout: TIME_SAMPLES followed by the eight-byte union.
        struct { unsigned type, sample, high; } time;
        unsigned write;
        time.type = 2;
        playing->GetCurrentPosition(&time.sample, &write);
        pos = time.sample - initialPlayCursor;
    }
    return (pos >> sampleShift) & (dma.samples - 1);
}

// 0x10134bb0
void CDirectSoundBackend::UpdateAndMixSoftwareSoundBuffers() {
    if (!playing)
        InitializeDirectSoundDevice();
    UpdateSoftwareSoundDmaSamplePosition();
    if (paintedTime < soundTime)
        paintedTime = soundTime;
    unsigned end = soundTime + g_cvar_ds_MixAhead.numericValue * dma.speed;
    int samples = dma.samples >> (dma.channels - 1);
    if (end - soundTime > samples)
        end = soundTime + samples;
    if (playing) {
        unsigned status;
        if (playing->GetStatus(&status))
            g_pEngineHost->PrintFormatted(3, "Couldn't get sound buffer status\n");
        if (status & DSBSTATUS_BUFFERLOST)
            playing->Restore();
        if (!(status & DSBSTATUS_PLAYING))
            playing->Play(0, 0, DSBPLAY_LOOPING);
    }
    MixSoftwareSoundSamplesToBuffer(end);
}

// 0x10134c70
void CDirectSoundBackend::TransferDirectSoundStereo16Buffer(int end) {
    float volume = g_cvar_s_SfxVolume.numericValue;
    g_nSound_mix_scale = volume * 256;
    g_pSound_paint_cursor = (int*)g_anSound_paint_buffer;
    int time = paintedTime;
    // As in the original, both transfer paths request two regions but
    // write and unlock only the first one. They assume an active device.
    void *data, *second;
    unsigned bytes, secondBytes;
    if (playing) {
        int retries = 0;
        long result;
        while ((result = playing->Lock(0, bufferBytes, &data, &bytes, &second, &secondBytes, 0)) != 0) {
            if (result != DSERR_BUFFERLOST) {
                g_pEngineHost->PrintFormatted(3, "CDirectSound::mfTransferStereo16: DS::Lock Sound Buffer Failed\n");
                ReleaseDirectSoundAndComObjects();
                InitializeDirectSoundDevice();
                return;
            }
            if (++retries > 10000) {
                g_pEngineHost->PrintFormatted(3, "CDirectSound::mfTransferStereo16: DS: couldn't restore buffer\n");
                ReleaseDirectSoundAndComObjects();
                InitializeDirectSoundDevice();
                return;
            }
        }
    }
    if (!dma.samples)
        return;
    while (time < end) {
        int pos = time & ((dma.samples >> 1) - 1);
        g_pSound_mix_out_ptr = (short*)data + pos * 2;
        g_nSound_mix_count = (dma.samples >> 1) - pos;
        if (time + g_nSound_mix_count > end)
            g_nSound_mix_count = end - time;
        g_nSound_mix_count <<= 1;
        ClipAndPackStereoSoundSamples16();
        g_pSound_paint_cursor += g_nSound_mix_count;
        time += g_nSound_mix_count >> 1;
    }
    if (playing)
        playing->Unlock(data, bytes, 0, 0);
}

// 0x10134de0
void CDirectSoundBackend::AdvanceWaveOutPlaybackAndMix(int end) {
    if (dma.sampleBits == 16 && dma.channels == 2) {
        TransferDirectSoundStereo16Buffer(end);
        return;
    }
    float volume = g_cvar_s_SfxVolume.numericValue;
    int* in = (int*)g_anSound_paint_buffer;
    int count = (end - paintedTime) * dma.channels;
    int mask = dma.samples - 1;
    int pos = (paintedTime * dma.channels) & mask;
    int step = 3 - dma.channels;
    int scale = volume * 256;
    void *data, *second;
    unsigned bytes, secondBytes;
    if (playing) {
        int retries = 0;
        long result;
        while ((result = playing->Lock(0, bufferBytes, &data, &bytes, &second, &secondBytes, 0)) != 0) {
            if (result != DSERR_BUFFERLOST) {
                g_pEngineHost->PrintFormatted(3, "CDirectSound::mfTransferPaintBuffer: DS::Lock Sound Buffer Failed\n");
                ReleaseDirectSoundAndComObjects();
                InitializeDirectSoundDevice();
                return;
            }
            if (++retries > 10000) {
                g_pEngineHost->PrintFormatted(3, "CDirectSound::mfTransferPaintBuffer: DS: couldn't restore buffer\n");
                ReleaseDirectSoundAndComObjects();
                InitializeDirectSoundDevice();
                return;
            }
        }
    }
    if (dma.sampleBits == 16) {
        short* out = (short*)data;
        while (count--) {
            int value = (*in * scale) >> 8;
            in += step;
            if (value > 32767)
                value = 32767;
            else if (value < -32768)
                value = -32768;
            out[pos] = value;
            pos = (pos + 1) & mask;
        }
    } else if (dma.sampleBits == 8) {
        unsigned char* out = (unsigned char*)data;
        while (count--) {
            int value = (*in * scale) >> 8;
            in += step;
            if (value > 32767)
                value = 32767;
            else if (value < -32768)
                value = -32768;
            out[pos] = (value >> 8) + 128;
            pos = (pos + 1) & mask;
        }
    }
    if (playing) {
        playing->Unlock(data, bytes, 0, 0);
        unsigned play, write;
        playing->GetCurrentPosition(&play, &write);
    }
}
