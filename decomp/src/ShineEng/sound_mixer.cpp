#include "sound_mixer.h"
#include "sound_dispatch.h"
#include "console_variables.h"
#include "static_arrays.h"
#include "eng_types.h"

struct MixerClientObject {
    unsigned char state[0x160];
    float origin[3];
};

struct StereoSample {
    int left, right;
};

struct WaveHeader {
    unsigned char* data;
    unsigned length, recorded, user, flags, loops;
    WaveHeader* next;
    unsigned reserved;
};

#pragma pack(push, 1)
struct WaveFormat {
    unsigned short tag, channels;
    unsigned sampleRate, bytesPerSecond;
    unsigned short blockAlign, bits, extraSize;
};
#pragma pack(pop)

typedef char CheckWaveHeader[sizeof(WaveHeader) == 32 ? 1 : -1];
typedef char CheckWaveFormat[sizeof(WaveFormat) == 18 ? 1 : -1];

extern ShineArray g_soundEntries;
void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);

extern "C" {
extern ShineEngineHost* g_pEngineHost;
extern int g_nClient_player_entity_num, g_nEngine_frame_counter;
extern int g_nSound_sfx_bits, g_nSound_sfx_freq;
extern float g_soundViewOrigin[3];
extern MixerClientObject** g_ppClientMoveObjects;
extern NetworkCvar g_cvar_s_SfxVolume;
NetworkCvar g_cvar_swave_MixAhead = {"swave_MixAhead", "0.1"};
float g_flSound_nominal_clip_dist = 1000.0f;
int g_nSound_dma_wraps, g_nSound_prev_dma_sample;
int g_anSound_8bit_volume_table[32][256];
StereoSample g_anSound_paint_buffer[512];
int* g_pSound_paint_cursor;
short* g_pSound_mix_out_ptr;
int g_nSound_mix_scale, g_nSound_mix_count;
void __cdecl MixAndClampSoftwareSoundChannel(CSoftwareSoundChannel*, SoundEntry*, int);
void __cdecl MixSoundChannelSamples16Bit(CSoftwareSoundChannel*, SoundEntry*, int);
void __cdecl ClipAndPackStereoSoundSamples16();
void* __cdecl memset(void*, int, unsigned);
double __cdecl sqrt(double);
#pragma intrinsic(memset, sqrt)
__declspec(dllimport) int __cdecl rand();
__declspec(dllimport) unsigned __stdcall waveOutOpen(void**, unsigned, const WaveFormat*, unsigned, unsigned, unsigned);
__declspec(dllimport) unsigned __stdcall waveOutClose(void*);
__declspec(dllimport) unsigned __stdcall waveOutReset(void*);
__declspec(dllimport) unsigned __stdcall waveOutPrepareHeader(void*, WaveHeader*, unsigned);
__declspec(dllimport) unsigned __stdcall waveOutUnprepareHeader(void*, WaveHeader*, unsigned);
__declspec(dllimport) unsigned __stdcall waveOutWrite(void*, WaveHeader*, unsigned);
__declspec(dllimport) void* __stdcall GlobalAlloc(unsigned, unsigned);
__declspec(dllimport) void* __stdcall GlobalLock(void*);
__declspec(dllimport) int __stdcall GlobalUnlock(void*);
__declspec(dllimport) void* __stdcall GlobalFree(void*);
__declspec(dllimport) int __stdcall MessageBoxA(void*, const char*, const char*, unsigned);
}

static inline void CopyOrigin(const float* src, float* dst) {
    dst[0] = src[0];
    dst[1] = src[1];
    dst[2] = src[2];
}

// 0x1012e6b0
CSoftwareSoundChannel* CSoftwareSoundMixer::SelectBestSoundChannelSlot(int entity, int) {
    int best = -1;
    int life = 0x7fffffff;
    for (int i = 0; i < 32; ++i) {
        if (channels[i].entity == g_nClient_player_entity_num && entity != g_nClient_player_entity_num &&
            channels[i].soundIndex)
            continue;
        if (channels[i].endTime - paintedTime < life) {
            life = channels[i].endTime - paintedTime;
            best = i;
        }
    }
    if (best == -1)
        return 0;
    if (channels[best].soundIndex)
        channels[best].soundIndex = 0;
    return &channels[best];
}

static inline float NormalizeDirection(float* dir) {
    float length = sqrt(dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]);
    if (!length)
        return 0;
    float scale = 1.0f / length;
    dir[0] *= scale;
    dir[1] *= scale;
    dir[2] *= scale;
    return length;
}

// 0x1012e720
void CSoftwareSoundMixer::UpdateSoundChannelVolume(CSoftwareSoundChannel* ch) {
    if ((ch->flags & 0x10) && g_nEngine_frame_counter != ch->lastFrame) {
        ch->soundIndex = 0;
        ch->left = 0;
        ch->right = 0;
        return;
    }
    if (ch->entity == g_nClient_player_entity_num || (ch->entity <= 0 && !(ch->flags & 1))) {
        ch->left = ch->volume;
        ch->right = ch->volume;
        return;
    }
    float dir[3];
    dir[0] = ch->origin[0] - listenerOrigin[0];
    dir[1] = ch->origin[1] - listenerOrigin[1];
    dir[2] = ch->origin[2] - listenerOrigin[2];
    float dist = NormalizeDirection(dir) * ch->distanceScale;
    float dot = dir[0] * listenerRight[0] + dir[1] * listenerRight[1] + dir[2] * listenerRight[2];
    float right, left;
    if (dma.channels == 1) {
        right = left = 1;
    } else {
        right = 1.0 + dot;
        left = 1.0 - dot;
    }
    float scale = (1.0 - dist) * right;
    ch->right = ch->volume * scale;
    if (ch->right < 0)
        ch->right = 0;
    scale = (1.0 - dist) * left;
    ch->left = ch->volume * scale;
    if (ch->left < 0)
        ch->left = 0;
}

// 0x1012e870
int CSoftwareSoundMixer::SoftwareSoundMixerPlay(int sound, int slot, int entity, unsigned flags,
        const float* origin, float, float, unsigned channelFlags, int volume) {
    if (!(flags & 8))
        slot = -1;
    SoundEntry* sample = ((SoundEntry**)g_soundEntries.data)[sound];
    if (!sample->loaded)
        return 0;
    if (!(flags & 0x20))
        volume = 255;
    CSoftwareSoundChannel* ch;
    // Slots 32..127 keep looping sounds alive across frame updates.
    if ((flags & 0x10) && !(flags & 0x2000)) {
        ch = 0;
        CSoftwareSoundChannel* freeChannel = 0;
        for (int i = 32; i < 128; ++i) {
            CSoftwareSoundChannel* cur = &channels[i];
            if (!cur->soundIndex) {
                if (!freeChannel)
                    freeChannel = cur;
            } else if ((cur->flags & 0x10) && cur->entity == entity) {
                if (cur->soundIndex == sound) {
                    cur->lastFrame = g_nEngine_frame_counter;
                    return 0;
                }
                cur->soundIndex = 0;
                ch = cur;
            }
        }
        if (!ch) {
            if (!freeChannel)
                goto unavailable;
            ch = freeChannel;
        }
        int index = ch - channels;
        ch->lastFrame = g_nEngine_frame_counter;
        ch->soundIndex = sound;
        ch->flags = flags;
        ch->channelFlags = channelFlags;
        if (entity == g_nClient_player_entity_num)
            CopyOrigin(g_soundViewOrigin, ch->origin);
        else
            CopyOrigin(origin, ch->origin);
        ch->volume = volume;
        ch->distanceScale = 1.0f / g_flSound_nominal_clip_dist;
        ch->position = 0;
        ch->endTime = paintedTime + sample->frameCount;
        ch->entity = entity;
        ch->slot = index;
        UpdateSoundChannelVolume(ch);
        activeChannels = activeChannels >= index + 1 ? activeChannels : index + 1;
        return 1;
    }
    ch = SelectBestSoundChannelSlot(entity, slot);
    if (!ch) {
unavailable:
        return 0;
    }
    memset(ch, 0, sizeof(*ch));
    if (entity == g_nClient_player_entity_num)
        CopyOrigin(g_soundViewOrigin, ch->origin);
    else
        CopyOrigin(origin, ch->origin);
    ch->distanceScale = 1.0f / g_flSound_nominal_clip_dist;
    ch->volume = volume;
    ch->entity = entity;
    ch->slot = slot;
    ch->flags = flags;
    ch->channelFlags = channelFlags;
    UpdateSoundChannelVolume(ch);
    ch->soundIndex = sound;
    ch->position = 0;
    ch->endTime = paintedTime + sample->frameCount;
    // Stagger identical sounds that would start on the same sample.
    for (int i = 0; i < 32; ++i) {
        CSoftwareSoundChannel* other = &channels[i];
        if (other != ch && other->soundIndex == sound && !other->position) {
            int skip = rand() % (int)(0.1 * dma.speed);
            if (skip >= ch->endTime)
                skip = ch->endTime - 1;
            ch->position += skip;
            ch->endTime -= skip;
            break;
        }
    }
    int newCount = ch - channels + 1;
    activeChannels = activeChannels >= newCount ? activeChannels : newCount;
    return 1;
}

// 0x1012eb20
int CSoftwareSoundMixer::ClearSoundChannelsByEntityAndChannel(int index, int entity, int, unsigned mask) {
    if (index >= 0 && index < 128) {
        CSoftwareSoundChannel* ch = &channels[index];
        if (entity < 0 || (ch->entity == entity && (mask & ch->channelFlags))) {
            ch->endTime = 0;
            ch->soundIndex = 0;
        }
    } else {
        for (int i = 0; i < 128; ++i) {
            CSoftwareSoundChannel* ch = &channels[i];
            if (entity < 0 || (ch->entity == entity && (mask & ch->channelFlags))) {
                ch->endTime = 0;
                ch->soundIndex = 0;
            }
        }
    }
    if (index < 0 && entity < 0) {
        activeChannels = 0;
        ResetWaveOutSamplePosition();
    }
    return 1;
}

// 0x1012ebb0
void CSoftwareSoundMixer::SoftwareSoundMixerSetListener(const float* origin, const float*, const float* angles) {
    CopyOrigin(origin, listenerOrigin);
    AnglesToForwardRightUpVectors(angles, 0, listenerRight, 0);
}

// 0x1012ebe0
void CSoftwareSoundMixer::SoftwareSoundMixerUpdate() {
    CSoftwareSoundChannel* combine = 0;
    CSoftwareSoundChannel* ch = channels;
    for (int i = 0; i < activeChannels; ++i, ++ch) {
        if (!ch->soundIndex)
            continue;
        if (ch->entity > 0) {
            ch->origin[0] = g_ppClientMoveObjects[ch->entity]->origin[0];
            ch->origin[1] = g_ppClientMoveObjects[ch->entity]->origin[1];
            ch->origin[2] = g_ppClientMoveObjects[ch->entity]->origin[2];
        }
        UpdateSoundChannelVolume(ch);
        if (!ch->left && !ch->right)
            continue;
        if (i < 32)
            continue;
        if (combine && combine->soundIndex == ch->soundIndex) {
            combine->left += ch->left;
            combine->right += ch->right;
            ch->left = ch->right = 0;
            continue;
        }
        combine = channels + 32;
        int j;
        for (j = 32; j < i; ++j, ++combine)
            if (combine->soundIndex == ch->soundIndex)
                break;
        if (j == activeChannels)
            combine = 0;
        else if (combine != ch) {
            combine->left += ch->left;
            combine->right += ch->right;
            ch->left = ch->right = 0;
        }
    }
    UpdateAndMixSoftwareSoundBuffers();
}

// 0x1012ed00
void CSoftwareSoundMixer::UpdateSoftwareSoundDmaSamplePosition() {
    int fullSamples = dma.samples / dma.channels;
    int pos = GetWaveOutMaskedSampleOffset();
    if (pos < g_nSound_prev_dma_sample) {
        ++g_nSound_dma_wraps;
        if (paintedTime > 0x40000000) {
            g_nSound_dma_wraps = 0;
            paintedTime = fullSamples;
            ClearSoundChannelsByEntityAndChannel(-1, -1, 0, -1);
        }
    }
    g_nSound_prev_dma_sample = pos;
    soundTime = g_nSound_dma_wraps * fullSamples + pos / dma.channels;
}

// 0x1012ed70; VC6 emits the scalar deleting destructor at 0x1012ede0.
CWaveOutSoundBackend::CWaveOutSoundBackend() {
    g_cvar_swave_MixAhead.ConsoleVariableRegister();
    backendType = 4;
    activeChannels = 0;
    paintedTime = 0;
    memset(channels, 0, sizeof(channels));
    blockCount = 0;
}

// 0x1012ee00
CWaveOutSoundBackend::~CWaveOutSoundBackend() {
    ShutdownWaveOutDevice();
}

// 0x1012ee50
void CWaveOutSoundBackend::ResetWaveOutSamplePosition() {
    sent = 0;
    completed = 0;
}

// 0x1012ee60
void CWaveOutSoundBackend::ShutdownWaveOutDevice() {
    if (device) {
        waveOutReset(device);
        if (headers) {
            for (int i = 0; i < 64; ++i)
                waveOutUnprepareHeader(device, &headers[i], sizeof(WaveHeader));
        }
        waveOutClose(device);
        if (headerMemory) {
            GlobalUnlock(headerMemory);
            GlobalFree(headerMemory);
        }
        if (bufferMemory) {
            GlobalUnlock(bufferMemory);
            GlobalFree(bufferMemory);
        }
    }
    device = 0;
    bufferMemory = 0;
    headerMemory = 0;
    buffer = 0;
    headers = 0;
}

// 0x1012ef10
int CWaveOutSoundBackend::InitializeWaveOutAudioDevice() {
    WaveFormat format;
    sent = 0;
    completed = 0;
    blockCount = 0;
    memset(&dma, 0, sizeof(dma));
    dma.channels = 2;
    dma.sampleBits = g_nSound_sfx_bits;
    dma.speed = g_nSound_sfx_freq;
    memset(&format, 0, sizeof(format));
    format.channels = dma.channels;
    format.bits = dma.sampleBits;
    format.sampleRate = dma.speed;
    format.blockAlign = (format.bits * format.channels) / 8;
    format.tag = 1;
    format.extraSize = 0;
    format.bytesPerSecond = format.blockAlign * format.sampleRate;
    unsigned result;
    while ((result = waveOutOpen(&device, -1, &format, 0, 0, 0)) != 0) {
        if (result != 4) {
            g_pEngineHost->PrintFormatted(3, "waveOutOpen failed\n");
            return 0;
        }
        if (MessageBoxA(0, "The sound hardware is in use by another app.\n\n"
                           "Select Retry to try to start sound again or Cancel to run HT with no sound.",
                        "Sound not available", 0x10035) != 4) {
            g_pEngineHost->PrintFormatted(3, "waveOutOpen failure (hardware already in use)\n");
            return 0;
        }
    }
    bufferBytes = 65536;
    bufferMemory = GlobalAlloc(0x2002, bufferBytes);
    if (!bufferMemory) {
        g_pEngineHost->PrintFormatted(3, "Sound: Out of memory.\n");
        ShutdownWaveOutDevice();
        return 0;
    }
    buffer = (unsigned char*)GlobalLock(bufferMemory);
    if (!buffer) {
        g_pEngineHost->PrintFormatted(3, "Sound: Failed to lock.\n");
        ShutdownWaveOutDevice();
        return 0;
    }
    memset(buffer, 0, bufferBytes);
    headerMemory = GlobalAlloc(0x2002, 64 * sizeof(WaveHeader));
    if (!headerMemory) {
        g_pEngineHost->PrintFormatted(3, "Sound: Failed to Alloc header.\n");
        ShutdownWaveOutDevice();
        return 0;
    }
    headers = (WaveHeader*)GlobalLock(headerMemory);
    if (!headers) {
        g_pEngineHost->PrintFormatted(3, "Sound: Failed to lock header.\n");
        ShutdownWaveOutDevice();
        return 0;
    }
    memset(headers, 0, 64 * sizeof(WaveHeader));
    for (int i = 0; i < 64; ++i) {
        headers[i].length = 1024;
        headers[i].data = buffer + i * 1024;
        if (waveOutPrepareHeader(device, &headers[i], sizeof(WaveHeader))) {
            g_pEngineHost->PrintFormatted(3, "Sound: failed to prepare wave headers\n");
            ShutdownWaveOutDevice();
            return 0;
        }
    }
    dma.soundAlive = 1;
    dma.submissionChunk = 1;
    dma.splitBuffer = 0;
    dma.samples = bufferBytes / (dma.sampleBits / 8);
    dma.samplePosition = 0;
    sampleShift = dma.sampleBits / 8 - 1;
    dma.buffer = buffer;
    return 1;
}

// 0x1012f1f0
int CWaveOutSoundBackend::InitializeWaveOutMapperAudioDevice() {
    g_pEngineHost->PrintFormatted(4, "...Using waveMapper driver...\n");
    if (!InitializeWaveOutAudioDevice())
        return 0;
    BuildSoundVolumeLookupTable();
    return 1;
}

// 0x1012f230
int CWaveOutSoundBackend::GetWaveOutMaskedSampleOffset() {
    return ((sent * 1024) >> sampleShift) & (dma.samples - 1);
}

// 0x1012f250
void CWaveOutSoundBackend::UpdateAndMixSoftwareSoundBuffers() {
    UpdateSoftwareSoundDmaSamplePosition();
    if (paintedTime < soundTime)
        paintedTime = soundTime;
    unsigned end = soundTime + g_cvar_swave_MixAhead.numericValue * dma.speed;
    int samples = dma.samples >> (dma.channels - 1);
    if (end - soundTime > samples)
        end = soundTime + samples;
    MixSoftwareSoundSamplesToBuffer(end);
    SubmitWaveOutAudioBuffers();
}

// 0x1012f2b0
void CWaveOutSoundBackend::SubmitWaveOutAudioBuffers() {
    // Retire completed blocks before refilling the 64-header ring.
    while (true) {
        if (completed == sent)
            break;
        if (!(headers[completed & 63].flags & 1))
            break;
        ++completed;
    }
    while (((sent - completed) >> sampleShift) < 4) {
        WaveHeader* header = &headers[sent & 63];
        ++sent;
        if (waveOutWrite(device, header, sizeof(WaveHeader))) {
            g_pEngineHost->PrintFormatted(3, "Failed to write block to device\n");
            ShutdownWaveOutDevice();
            return;
        }
    }
}

// 0x1012f370
void CWaveOutSoundBackend::UnlockAndResetWaveOutDevice(int lock) {
    if (lock) {
        if (++blockCount == 1)
            waveOutReset(device);
    } else if (--blockCount < 0) {
        blockCount = 0;
    }
}

// 0x1012f3c0
void CWaveOutSoundBackend::MixAndSubmitWaveOutSamples(int end) {
    g_nSound_mix_scale = g_cvar_s_SfxVolume.numericValue * 256;
    g_pSound_paint_cursor = (int*)g_anSound_paint_buffer;
    int time = paintedTime;
    short* out = (short*)dma.buffer;
    while (time < end) {
        int pos = time & ((dma.samples >> 1) - 1);
        g_pSound_mix_out_ptr = out + pos * 2;
        g_nSound_mix_count = (dma.samples >> 1) - pos;
        if (time + g_nSound_mix_count > end)
            g_nSound_mix_count = end - time;
        g_nSound_mix_count <<= 1;
        ClipAndPackStereoSoundSamples16();
        g_pSound_paint_cursor += g_nSound_mix_count;
        time += g_nSound_mix_count >> 1;
    }
}

// 0x1012f450
void CWaveOutSoundBackend::AdvanceWaveOutPlaybackAndMix(int end) {
    int bits = dma.sampleBits;
    if (bits == 16 && dma.channels == 2) {
        MixAndSubmitWaveOutSamples(end);
        return;
    }
    float volume = g_cvar_s_SfxVolume.numericValue;
    int* in = (int*)g_anSound_paint_buffer;
    int count = (end - paintedTime) * dma.channels;
    int mask = dma.samples - 1;
    int pos = (paintedTime * dma.channels) & mask;
    int step = 3 - dma.channels;
    int scale = volume * 256;
    unsigned char* output = dma.buffer;
    if (bits == 16) {
        short* out = (short*)output;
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
    } else if (bits == 8) {
        unsigned char* out = output;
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
}

// 0x1012f580
void CSoftwareSoundMixer::MixSoftwareSoundSamplesToBuffer(int endTime) {
    while (paintedTime < endTime) {
        int end = endTime;
        if (endTime - paintedTime > 512)
            end = paintedTime + 512;
        memset(g_anSound_paint_buffer, 0, (end - paintedTime) * sizeof(StereoSample));
        CSoftwareSoundChannel* ch = channels;
        for (int i = 0; i < activeChannels; ++i, ++ch) {
            if (!ch->soundIndex || (!ch->left && !ch->right))
                continue;
            SoundEntry* sample = ((SoundEntry**)g_soundEntries.data)[ch->soundIndex];
            int time = paintedTime;
            while (time < end) {
                int count = (ch->endTime < end ? ch->endTime : end) - time;
                if (count > 0) {
                    if (sample->bits == 8)
                        MixAndClampSoftwareSoundChannel(ch, sample, count);
                    else
                        MixSoundChannelSamples16Bit(ch, sample, count);
                    time += count;
                }
                if (time >= ch->endTime) {
                    if (ch->flags & 0x10) {
                        ch->position = 0;
                        ch->endTime = time + sample->frameCount;
                    } else {
                        ch->soundIndex = 0;
                        break;
                    }
                }
            }
        }
        AdvanceWaveOutPlaybackAndMix(end);
        paintedTime = end;
    }
}

// 0x1012f6d0
extern "C" void __cdecl MixSoundChannelSamples16Bit(CSoftwareSoundChannel* ch, SoundEntry* sample, int count) {
    short* input = (short*)sample->samples + ch->position;
    int left = ch->left;
    int right = ch->right;
    for (int i = 0; i < count; ++i) {
        int value = input[i];
        g_anSound_paint_buffer[i].left += (value * left) >> 8;
        g_anSound_paint_buffer[i].right += (value * right) >> 8;
    }
    ch->position += count;
}

// 0x1012f740
void CSoftwareSoundMixer::BuildSoundVolumeLookupTable() {
    for (int i = 0; i < 32; ++i)
        for (int j = 0; j < 256; ++j)
            g_anSound_8bit_volume_table[i][j] = (signed char)j * i * 8;
}
