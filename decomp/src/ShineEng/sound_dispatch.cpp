#include "sound_dispatch.h"
#include "guard.h"
#include "config.h"
#include "console_variables.h"
#include "static_arrays.h"
#include "path_host.h"
#include "sound_mixer.h"
#include "sound_direct.h"

// The remaining device implementations share the first eight virtual slots.
#define SOUND_DEVICE_METHODS \
    virtual int InitializeWaveOutMapperAudioDevice(); \
    virtual int SoftwareSoundMixerPlay(int, int, int, unsigned, const float*, float, float, unsigned, int); \
    virtual int ClearSoundChannelsByEntityAndChannel(int, int, int, unsigned); \
    virtual void SoftwareSoundMixerUpdate(); \
    virtual void SoftwareSoundMixerSetListener(const float*, const float*, const float*)
struct CA3DSoundBackend : CSoundBackend {
    CA3DSoundBackend();
    SOUND_DEVICE_METHODS;
    unsigned char state[0x4ef8 - sizeof(CSoundBackend)];
};
struct CDirectSound3DBackend : CSoundBackend {
    CDirectSound3DBackend();
    SOUND_DEVICE_METHODS;
    unsigned char state[0x2c - sizeof(CSoundBackend)];
};
#undef SOUND_DEVICE_METHODS

struct WaveInfo {
    // The parser supplies bits; conversion changes width to bytes.
    int rate, width, channels, loopStart, frames, dataOffset;
};

extern CConfigFile* g_pConfigIni;
extern ShineArray g_soundEntries;
extern "C" {
extern short (__cdecl *g_pfnLittle_short)(short);
extern char g_szSounds_resource_path[64];
int __cdecl FileLoadAllocatedNullTerminated(char*, void**);
char* __cdecl strcpy(char*, const char*);
void* __cdecl memcpy(void*, const void*, unsigned);
void* __cdecl memset(void*, int, unsigned);
__declspec(dllimport) char* __cdecl _strlwr(char*);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl _strnicmp(const char*, const char*, unsigned);
__declspec(dllimport) int __cdecl strncmp(const char*, const char*, unsigned);

NetworkCvar g_cvar_s_NoSound = {"s_NoSound", "0"};
NetworkCvar g_cvar_s_NoMusic = {"s_NoMusic", "0"};
NetworkCvar g_cvar_s_Frequency = {"s_Frequency", "22050"};
NetworkCvar g_cvar_s_MusFrequency = {"s_MusFrequency", "22050"};
NetworkCvar g_cvar_s_Bits = {"s_Bits", "16"};
NetworkCvar g_cvar_s_MusBits = {"s_MusBits", "16"};
NetworkCvar g_cvar_s_SfxVolume = {"s_SfxVolume", "0.8"};
NetworkCvar g_cvar_s_MusVolume = {"s_MusVolume", "0.8"};
NetworkCvar g_cvar_s_CDVolume = {"s_CDVolume", "1"};
// Present in .data but skipped by the registration sequence below.
NetworkCvar g_cvar_s_LoadAs8bit = {"s_Loadas8bit", "0"};
NetworkCvar g_cvar_s_Channels = {"s_Channels", "32"};
NetworkCvar g_cvar_s_StereoMusic = {"s_StereoMusic", "1"};

int g_nSound_sfx_bits, g_nSound_mus_bits, g_nSound_sfx_freq, g_nSound_mus_freq;
int g_nSound_total_channels, g_nSound_3d_channels;
int g_nSound_stereo_music_channels, g_nSound_last_channel_index;
int g_nWave_chunk_length;
unsigned char *g_pWave_chunk_search_start, *g_pWave_next_chunk;
unsigned char *g_pWave_data_end, *g_pWave_chunk_cursor;
}

void CSound::SoundRegisterConsoleVariablesOnce() {
    if (!cvarsRegistered) {
        g_cvar_s_NoSound.ConsoleVariableRegister();
        g_cvar_s_NoMusic.ConsoleVariableRegister();
        g_cvar_s_Frequency.ConsoleVariableRegister();
        g_cvar_s_MusFrequency.ConsoleVariableRegister();
        g_cvar_s_Bits.ConsoleVariableRegister();
        g_cvar_s_MusBits.ConsoleVariableRegister();
        g_cvar_s_SfxVolume.ConsoleVariableRegister();
        g_cvar_s_MusVolume.ConsoleVariableRegister();
        g_cvar_s_CDVolume.ConsoleVariableRegister();
        g_cvar_s_Channels.ConsoleVariableRegister();
        g_cvar_s_StereoMusic.ConsoleVariableRegister();
        cvarsRegistered = 1;
        SoundApplyConfiguredFormatSettings();
    }
}

void CSound::SoundApplyConfiguredFormatSettings() {
    g_nSound_sfx_bits = g_cvar_s_Bits.GetInteger();
    g_nSound_mus_bits = g_cvar_s_MusBits.GetInteger();
    g_nSound_sfx_freq = g_cvar_s_Frequency.GetInteger();
    g_nSound_mus_freq = g_cvar_s_MusFrequency.GetInteger();
    if (g_cvar_s_Channels.GetInteger() < 8)
        g_cvar_s_Channels.ConsoleVariableSetFloatValue(8);
    else if (g_cvar_s_Channels.GetInteger() > 100)
        g_cvar_s_Channels.ConsoleVariableSetFloatValue(100);
    g_nSound_total_channels = g_cvar_s_Channels.GetInteger();
    g_nSound_stereo_music_channels = g_cvar_s_StereoMusic.GetInteger() ? 2 : 1;
    g_nSound_3d_channels = (int)(g_nSound_total_channels * 0.75f);
    g_nSound_last_channel_index = g_nSound_total_channels - 1;
}

void CSound::SoundInitializeConfiguredBackend() {
    SHINE_GUARD("CSound::mfInit") {
        if (initialized)
            return;
        SoundRegisterConsoleVariablesOnce();
        if (g_cvar_s_NoSound.GetInteger()) {
            g_pEngineHost->AppendConsoleEdit("  Audio output is disable.\n");
            if (backend) {
                delete backend;
                backend = 0;
            }
            return;
        }
        g_pEngineHost->PrintFormatted(4, "  Sound settings: %d Bits, %d Freq, %d 2D-Chans, %d 3D-Chans\n",
            g_nSound_sfx_bits, g_nSound_sfx_freq, g_nSound_total_channels - g_nSound_3d_channels,
            g_nSound_3d_channels);
        char* driver = (char*)g_pConfigIni->GetString("Engine", "AudioDevice", "auto");
        // Retain the original case for display; lowercase the returned string in place.
        strcpy(device, driver);
        _strlwr(driver);
        initialized = 1;
        if (!_strnicmp(driver, "auto", 4)) {
            backend = new CA3DSoundBackend;
            if (!backend->InitializeWaveOutMapperAudioDevice()) {
                delete backend;
                backend = new CDirectSound3DBackend;
                if (!backend->InitializeWaveOutMapperAudioDevice()) {
                    delete backend;
                    backend = new CDirectSoundBackend;
                    if (!backend->InitializeWaveOutMapperAudioDevice()) {
                        delete backend;
                        backend = new CWaveOutSoundBackend;
                        if (!backend->InitializeWaveOutMapperAudioDevice()) {
                            delete backend;
                            initialized = 0;
                        }
                    }
                }
            }
        } else {
            if (!_strnicmp(driver, "a3d", 3)) {
                backend = new CA3DSoundBackend;
                if (backend->InitializeWaveOutMapperAudioDevice()) {
                    initialized = 1;
                } else {
                    delete backend;
                    initialized = 0;
                }
            } else if (!_strnicmp(driver, "directsound3d", 13)) {
                backend = new CDirectSound3DBackend;
                if (backend->InitializeWaveOutMapperAudioDevice()) {
                    initialized = 1;
                } else {
                    delete backend;
                    initialized = 0;
                }
            } else if (!_strnicmp(driver, "directsound", 11)) {
                backend = new CDirectSoundBackend;
                if (backend->InitializeWaveOutMapperAudioDevice()) {
                    initialized = 1;
                } else {
                    delete backend;
                    initialized = 0;
                }
            } else if (!_strnicmp(driver, "wavemap", 7)) {
                backend = new CWaveOutSoundBackend;
                if (backend->InitializeWaveOutMapperAudioDevice()) {
                    initialized = 1;
                } else {
                    delete backend;
                    initialized = 0;
                }
            } else {
                // The unsupported-driver path leaves initialized set.
                g_pEngineHost->PrintFormatted(4, "  Audio driver '%s' not supported\n", device);
                g_pEngineHost->PrintFormatted(4, "  Only 'Auto', 'DirectSound', 'DirectSound3D' or 'A3D' supported\n");
            }
        }
        if (!initialized) {
            g_pEngineHost->PrintFormatted(4, "  Can't initialize Audio subsystem\n");
            backend = 0;
            SoundSetBackendSuppressed(1);
        } else {
            SoundSetBackendSuppressed(0);
        }
    } SHINE_UNGUARD
}

void CSound::SoundShutdownBackend() {
    SHINE_GUARD("CSound::mfClose") {
        if (initialized) {
            if (backend) {
                delete backend;
                backend = 0;
            }
            initialized = 0;
        }
    } SHINE_UNGUARD
}

int CSound::SoundGetBackendTypeIfEnabled() {
    return backend && !g_cvar_s_NoSound.integerValue ? backend->backendType : 0;
}

void CSound::InvokeClientSubObjectSlot10IfActive() {
    SHINE_GUARD("CSound::mfUpdate") {
        if (backend && !suppressed && !g_cvar_s_NoSound.integerValue)
            backend->SoftwareSoundMixerUpdate();
    } SHINE_UNGUARD
}

void CSound::DispatchClientSubObjectAction14(float* position, float* velocity, float* angles) {
    SHINE_GUARD("CSound::mfSetListener") {
        if (backend)
            backend->SoftwareSoundMixerSetListener(position, velocity, angles);
    } SHINE_UNGUARD
}

static inline void* ResizeSoundArray(void* data, unsigned size) {
    return g_pMemoryAllocator->Reallocate(data, size, (unsigned)"TArray");
}

static inline int SoundCount() {
    // Reading through the array pointer preserves VC6's count reloads during growth.
    const ShineArray* array = &g_soundEntries;
    return array->count;
}

static inline void AddSoundSlot() {
    if (++g_soundEntries.count > g_soundEntries.capacity) {
        g_soundEntries.capacity = g_soundEntries.count + (g_soundEntries.count >> 2) + 32;
        g_soundEntries.data = ResizeSoundArray(g_soundEntries.data,
            g_soundEntries.capacity * sizeof(SoundEntry*));
    }
}

SoundEntry* SoundFindOrCreateNamedEntry(const char* name) {
    SHINE_GUARD("CSound::mfFindName") {
        if (!name || !*name)
            g_pEngineHost->ErrorFormatted("CSound::mfFindName: NULL name\n");
        SoundEntry* entry;
        int i;
        for (i = 0; i < SoundCount(); ++i) {
            entry = ((SoundEntry**)g_soundEntries.data)[i];
            if (!_stricmp(entry->name, name))
                break;
        }
        if (!SoundCount()) {
            AddSoundSlot();
            entry = new SoundEntry;
            strcpy(entry->name, "NULL sound");
            entry->needsLoad = 0;
            entry->loopStart = -1;
            ((SoundEntry**)g_soundEntries.data)[i] = entry;
            entry->index = i++;
        }
        if (i == SoundCount()) {
            entry = new SoundEntry;
            if (!entry)
                return 0;
            AddSoundSlot();
            strcpy(entry->name, name);
            entry->needsLoad = 1;
            entry->loopStart = -1;
            ((SoundEntry**)g_soundEntries.data)[i] = entry;
            entry->index = i;
        }
        return entry;
    } SHINE_UNGUARD
}

int SoundRegisterAndLoadByName(const char* name, int music) {
    SHINE_GUARD("CSound::mfSoundIndex") {
        if (music && g_cvar_s_NoMusic.integerValue)
            return 0;
        SoundEntry* entry = SoundFindOrCreateNamedEntry(name);
        if (!entry)
            return 0;
        if (!g_sound.cvarsRegistered)
            g_sound.SoundRegisterConsoleVariablesOnce();
        entry->SoundEntryLoadAndConvertWave(music);
        return entry->index;
    } SHINE_UNGUARD
}

static inline void* AllocateWave(int size) {
    if (!size)
        return 0;
    return g_pMemoryAllocator->Allocate(size, (unsigned)"malloc");
}

unsigned char* SoundEntry::SoundConvertPcmToConfiguredFormat(WaveInfo* info,
        unsigned char* file, int music) {
    if (!music) {
        if (info->width == g_nSound_sfx_bits && info->rate == g_nSound_sfx_freq &&
                info->channels == 1) {
            info->width /= 8;
            return file;
        }
    } else if (info->width == g_nSound_mus_bits && info->rate == g_nSound_mus_freq &&
               info->channels == g_nSound_stereo_music_channels) {
        info->width /= 8;
        return file;
    }

    unsigned char* input = file + info->dataOffset;
    int inputWidth = info->width / 8;
    int outputWidth;
    float step;
    if (!music) {
        outputWidth = g_nSound_sfx_bits / 8;
        step = (float)info->rate / g_nSound_sfx_freq;
    } else {
        outputWidth = g_nSound_mus_bits / 8;
        step = (float)info->rate / g_nSound_mus_freq;
    }
    int count = info->frames = (int)(info->frames / step);
    if (info->loopStart != -1)
        info->loopStart = (int)(info->loopStart / step);

    if (!music) {
        info->rate = g_nSound_sfx_freq;
        if (g_cvar_s_LoadAs8bit.GetInteger())
            info->width = 1;
        else
            info->width = outputWidth;
    } else {
        info->width = outputWidth;
        info->rate = g_nSound_mus_freq;
    }
    int stereoOut = music && g_nSound_stereo_music_channels == 2;
    int stereoIn = info->channels == 2;
    // The original keeps info->channels unchanged even when converting stereo.
    int size = count * outputWidth;
    if (stereoOut)
        size *= 2;
    unsigned char* buffer = (unsigned char*)AllocateWave(size + info->dataOffset);
    memcpy(buffer, file, info->dataOffset);
    unsigned char* out = buffer + info->dataOffset;
    int sample;
    if (step == 1 && inputWidth == 1 && outputWidth == 1) {
        int src = 0;
        int dst = 0;
        for (int i = 0; i < count; ++i) {
            sample = input[src++] - 128;
            out[dst++] = sample;
            if (stereoIn)
                sample = input[src++] - 128;
            if (stereoOut)
                out[dst++] = sample;
        }
    } else {
        int fraction = 0;
        int increment = (int)(step * 256);
        int dst = 0;
        for (int i = 0; i < count; ++i) {
            int src = fraction >> 8;
            if (stereoIn)
                src *= 2;
            fraction += increment;
            if (inputWidth == 2)
                sample = g_pfnLittle_short(((short*)input)[src]);
            else
                sample = (input[src] - 128) << 8;
            if (outputWidth == 2)
                ((short*)out)[dst++] = sample;
            else
                out[dst++] = (sample >> 8) + 128;
            if (stereoIn) {
                if (inputWidth == 2)
                    sample = g_pfnLittle_short(((short*)input)[src + 1]);
                else
                    sample = (input[src + 1] - 128) << 8;
            }
            if (stereoOut) {
                if (outputWidth == 2)
                    ((short*)out)[dst++] = sample;
                else
                    out[dst++] = (sample >> 8) + 128;
            }
        }
    }
    if (file)
        g_pMemoryAllocator->Free(file);
    return buffer;
}

WaveInfo WaveParsePcmMetadata(const char* name, unsigned char* data, int length);

void SoundEntry::SoundEntryLoadAndConvertWave(int music) {
    void* file = 0;
    SHINE_GUARD("CSoundItem::mfLoad") {
        if (!needsLoad)
            return;
        needsLoad = 0;
        loaded = 0;
        samples = 0;
        allocation = 0;
        char path[1024];
        g_pRealShineApp->BuildPath(name, g_szSounds_resource_path, path);
        int length = FileLoadAllocatedNullTerminated(path, &file);
        if (length < 0 || !file)
            return;
        WaveInfo info;
        info = WaveParsePcmMetadata(path, (unsigned char*)file, length);
        flags = 0;
        if (info.width == 16)
            flags = 2;
        unsigned char* buffer = SoundConvertPcmToConfiguredFormat(&info, (unsigned char*)file, music);
        bits = info.width * 8;
        channels = info.channels;
        rate = info.rate;
        byteLength = info.frames * info.channels * info.width;
        frameCount = info.frames;
        allocation = buffer;
        samples = buffer + info.dataOffset;
        loaded = 1;
    } SHINE_UNGUARD
}

short WaveCursorReadLittleEndian16();
int WaveCursorRead32();
void WaveFindFirstChunk(const char*);
void WaveFindNextChunk(const char*);

WaveInfo WaveParsePcmMetadata(const char* name, unsigned char* data, int length) {
    WaveInfo info;
    memset(&info, 0, sizeof(info));
    if (!data)
        return info;
    g_pWave_chunk_search_start = data;
    g_pWave_data_end = data + length;
    WaveFindFirstChunk("RIFF");
    if (!g_pWave_chunk_cursor || strncmp((char*)g_pWave_chunk_cursor + 8, "WAVE", 4)) {
        g_pEngineHost->PrintFormatted(3, "Missing RIFF/WAVE chunks\n");
        return info;
    }
    g_pWave_chunk_search_start = g_pWave_chunk_cursor + 12;
    WaveFindFirstChunk("fmt ");
    if (!g_pWave_chunk_cursor) {
        g_pEngineHost->PrintFormatted(3, "Missing fmt chunk\n");
        return info;
    }
    g_pWave_chunk_cursor += 8;
    if (WaveCursorReadLittleEndian16() != 1) {
        g_pEngineHost->PrintFormatted(3, "Microsoft PCM format only\n");
        return info;
    }
    info.channels = WaveCursorReadLittleEndian16();
    info.rate = WaveCursorRead32();
    g_pWave_chunk_cursor += 6;
    info.width = WaveCursorReadLittleEndian16();
    WaveFindFirstChunk("cue ");
    if (g_pWave_chunk_cursor) {
        g_pWave_chunk_cursor += 32;
        info.loopStart = WaveCursorRead32();
        WaveFindNextChunk("LIST");
        if (g_pWave_chunk_cursor && !strncmp((char*)g_pWave_chunk_cursor + 28, "mark", 4)) {
            g_pWave_chunk_cursor += 24;
            info.frames = info.loopStart + WaveCursorRead32();
        }
    } else {
        info.loopStart = -1;
    }
    WaveFindFirstChunk("data");
    if (!g_pWave_chunk_cursor) {
        g_pEngineHost->PrintFormatted(3, "Missing data chunk\n");
        return info;
    }
    g_pWave_chunk_cursor += 4;
    int count = WaveCursorRead32() / (info.width / 8);
    if (info.frames) {
        if (count < info.frames)
            g_pEngineHost->ErrorFormatted("Sound %s has a bad loop length", name);
    } else {
        info.frames = count;
    }
    info.frames /= info.channels;
    info.dataOffset = g_pWave_chunk_cursor - data;
    return info;
}

short WaveCursorReadLittleEndian16() {
    short value = g_pWave_chunk_cursor[0] + (g_pWave_chunk_cursor[1] << 8);
    g_pWave_chunk_cursor += 2;
    return value;
}

int WaveCursorRead32() {
    int value = g_pWave_chunk_cursor[0] + (g_pWave_chunk_cursor[1] << 8) +
        (g_pWave_chunk_cursor[2] << 16) + (g_pWave_chunk_cursor[3] << 24);
    g_pWave_chunk_cursor += 4;
    return value;
}

void WaveFindNextChunk(const char* id) {
    // Only the chunk start is checked against the end of the file.
    while (1) {
        if (g_pWave_next_chunk >= g_pWave_data_end)
            break;
        g_pWave_chunk_cursor = g_pWave_next_chunk + 4;
        g_nWave_chunk_length = WaveCursorRead32();
        if (g_nWave_chunk_length < 0)
            break;
        g_pWave_chunk_cursor -= 8;
        g_pWave_next_chunk = g_pWave_chunk_cursor + 8 + ((g_nWave_chunk_length + 1) & ~1);
        if (!strncmp((char*)g_pWave_chunk_cursor, id, 4))
            return;
    }
    g_pWave_chunk_cursor = 0;
}

void WaveFindFirstChunk(const char* id) {
    g_pWave_next_chunk = g_pWave_chunk_search_start;
    WaveFindNextChunk(id);
}

void CSound::SoundAdjust8BitSampleBiasForBackend(SoundEntry* entry) {
    if (!backend || entry->bits != 8 || !(entry->flags & 2))
        return;
    if (SoundGetBackendTypeIfEnabled() == 3 && !(entry->flags & 1)) {
        entry->flags |= 1;
        unsigned char* data = entry->samples;
        for (int i = 0; i < entry->frameCount; ++i)
            data[i] -= 128;
    } else if (SoundGetBackendTypeIfEnabled() != 3 && (entry->flags & 1)) {
        entry->flags &= ~1;
        unsigned char* data = entry->samples;
        for (int i = 0; i < entry->frameCount; ++i)
            data[i] += 128;
    }
}

int CSound::SoundDispatchLoadedEntryToBackend(int index, int channel, int entity, int flags,
        float* origin, float arg6, float arg7, int arg8, int volume) {
    SHINE_GUARD("CSound::mfPlay") {
        if (!initialized || !backend || g_cvar_s_NoSound.integerValue)
            return 0;
        SoundEntry* entry = ((SoundEntry**)g_soundEntries.data)[index];
        if (!entry->loaded)
            return 0;
        SoundAdjust8BitSampleBiasForBackend(entry);
        return backend->SoftwareSoundMixerPlay(index, channel, entity, flags, origin, arg6, arg7, arg8, volume);
    } SHINE_UNGUARD
}

int CSound::SoundDispatchControlEvent(int channel, int entity, int arg, int mask) {
    SHINE_GUARD("CSound::mfStop") {
        if (initialized && backend)
            return backend->ClearSoundChannelsByEntityAndChannel(channel, entity, arg, mask);
        return 0;
    } SHINE_UNGUARD
}

void CSound::SoundSetBackendSuppressed(int block) {
    SHINE_GUARD("CSound::mfBlock") {
        suppressed = block;
        if (initialized && backend)
            backend->UnlockAndResetWaveOutDevice(block);
    } SHINE_UNGUARD
}
