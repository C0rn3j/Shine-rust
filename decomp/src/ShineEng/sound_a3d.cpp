#include "sound_a3d.h"
#include "sound_dispatch.h"
#include "console_variables.h"
#include "static_arrays.h"
#include "eng_types.h"

struct A3DCaps {
    unsigned size, flags, rest[7];
};

// Offsets in the COM vtables are in bytes. Reserve uncalled slots.
#define A3D_SLOT(off) virtual void __stdcall Slot##off() = 0
#define A3D_METHOD virtual long __stdcall
struct IA3dMaterial : IUnknown {
    A3D_SLOT(0c); A3D_SLOT(10); A3D_SLOT(14); A3D_SLOT(18); A3D_SLOT(1c);
    A3D_SLOT(20); A3D_SLOT(24); A3D_SLOT(28); A3D_SLOT(2c);
    A3D_METHOD SetReflectance(float, float) = 0;
    A3D_SLOT(34);
    A3D_METHOD SetTransmittance(float, float) = 0;
};

struct IA3dListener : IUnknown {
    A3D_METHOD SetPosition(float, float, float) = 0;
    A3D_SLOT(10); A3D_SLOT(14); A3D_SLOT(18); A3D_SLOT(1c); A3D_SLOT(20);
    A3D_SLOT(24); A3D_SLOT(28); A3D_SLOT(2c); A3D_SLOT(30);
    A3D_METHOD SetOrientation(const float*) = 0;
    A3D_SLOT(38);
    A3D_METHOD SetVelocity(float, float, float) = 0;
};

struct IA3dSource : IUnknown {
    A3D_SLOT(0c); A3D_SLOT(10);
    A3D_METHOD AllocateWaveData(int) = 0;
    A3D_SLOT(18);
    A3D_METHOD SetWaveFormat(const WaveFormat*) = 0;
    A3D_SLOT(20); A3D_SLOT(24); A3D_SLOT(28);
    A3D_METHOD Lock(int, int, void**, int*, void**, int*, unsigned) = 0;
    A3D_METHOD Unlock(void*, int, void*, int) = 0;
    A3D_METHOD Play(unsigned) = 0;
    A3D_METHOD Stop() = 0;
    A3D_SLOT(3c); A3D_SLOT(40); A3D_SLOT(44); A3D_SLOT(48); A3D_SLOT(4c);
    A3D_METHOD SetPosition(float, float, float) = 0;
    A3D_SLOT(54); A3D_SLOT(58); A3D_SLOT(5c); A3D_SLOT(60);
    A3D_SLOT(64); A3D_SLOT(68); A3D_SLOT(6c); A3D_SLOT(70); A3D_SLOT(74);
    A3D_METHOD SetOrientation(const float*) = 0;
    A3D_SLOT(7c);
    A3D_METHOD SetVelocity(float, float, float) = 0;
    A3D_SLOT(84); A3D_SLOT(88); A3D_SLOT(8c);
    A3D_METHOD SetCone(float, float, float) = 0;
    A3D_SLOT(94);
    A3D_METHOD SetMinMaxDistance(float, float, int) = 0;
    A3D_SLOT(9c);
    A3D_METHOD SetGain(float) = 0;
    A3D_SLOT(a4); A3D_SLOT(a8); A3D_SLOT(ac);
    A3D_METHOD SetDopplerScale(float) = 0;
    A3D_SLOT(b4); A3D_SLOT(b8); A3D_SLOT(bc);
    A3D_METHOD SetEq(float) = 0;
    A3D_SLOT(c4); A3D_SLOT(c8); A3D_SLOT(cc);
    A3D_METHOD SetRenderMode(int) = 0;
    A3D_SLOT(d4); A3D_SLOT(d8); A3D_SLOT(dc);
    A3D_METHOD GetStatus(unsigned*) = 0;
};
#undef A3D_SLOT
#undef A3D_METHOD

struct CA3DSoundChannel {
    int active;
    unsigned flags;
    int soundIndex, lastFrame, size, rate, bits;
    IA3dSource* source;
    int entity;
    unsigned channelFlags;
    float origin[3], angles[3], field40, baseVolume, currentVolume, lastStopTime;
};

typedef char CheckA3DCaps[sizeof(A3DCaps) == 36 ? 1 : -1];
typedef char CheckA3DChannel[sizeof(CA3DSoundChannel) == 80 ? 1 : -1];

struct A3DClientObject {
    char state[0x160];
    float origin[3];
    char state16c[0x24];
    float angles[3];
};

extern ShineArray g_soundEntries;
extern float g_uiSeconds;
void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);

extern "C" {
extern ShineEngineHost* g_pEngineHost;
extern void* ghWnd;
extern A3DClientObject** g_ppClientMoveObjects;
extern int g_nClient_frame_count, g_nEngine_frame_counter;
extern int g_nSound_total_channels, g_nSound_3d_channels, g_nSound_last_channel_index;
extern int g_nSound_stereo_music_channels;
extern int g_nSound_sfx_bits, g_nSound_mus_bits, g_nSound_sfx_freq, g_nSound_mus_freq;
extern NetworkCvar g_cvar_s_SfxVolume, g_cvar_s_MusVolume;
extern int g_a3dViewContents, g_a3dViewFlags, g_a3dViewFrame, g_bspVisibilityStamp;
float g_a3dListenerOrigin[3];
void* __cdecl AllocateAviObject(unsigned);
void __cdecl EngineFreeIfNonNull(void*);
void* __cdecl memset(void*, int, unsigned);
void* __cdecl memcpy(void*, const void*, unsigned);
double __cdecl fabs(double);
#pragma intrinsic(memset, memcpy, fabs)
__declspec(dllimport) long __stdcall CoInitialize(void*);
__declspec(dllimport) long __stdcall CoCreateInstance(const SoundGuid&, void*, unsigned, const SoundGuid&, void**);
__declspec(dllimport) void __stdcall CoUninitialize();

extern const SoundGuid CLSID_A3d = {0xd8f1eee0, 0xf634, 0x11cf, {0x87,0,0,0xa0,0x24,0x5d,0x91,0x8b}};
extern const SoundGuid CLSID_A3dApi = {0x92fa2c24, 0x253c, 0x11d2, {0x90,0xfb,0,0x60,8,0xa1,0xf4,0x41}};
extern const SoundGuid IID_IA3d = {0xd8f1eee1, 0xf634, 0x11cf, {0x87,0,0,0xa0,0x24,0x5d,0x91,0x8b}};
extern const SoundGuid IID_IA3d2 = {0xfb80d1e0, 0x98d3, 0x11d1, {0x90,0xfb,0,0x60,8,0xa1,0xf4,0x41}};
extern const SoundGuid IID_IA3d3 = {0xc398e560, 0xd90b, 0x11d1, {0x90,0xfb,0,0x60,8,0xa1,0xf4,0x41}};
extern const SoundGuid IID_IA3d4 = {0xe4c40280, 0xccba, 0x11d2, {0x9d,0xcf,0,0x50,4,0x11,0x58,0x2f}};
extern const SoundGuid IID_IA3dGeom = {0xc398e561, 0xd90b, 0x11d1, {0x90,0xfb,0,0x60,8,0xa1,0xf4,0x41}};
extern const SoundGuid IID_IA3dSource = {0xc398e562, 0xd90b, 0x11d1, {0x90,0xfb,0,0x60,8,0xa1,0xf4,0x41}};
extern const SoundGuid IID_IA3dListener = {0xc398e563, 0xd90b, 0x11d1, {0x90,0xfb,0,0x60,8,0xa1,0xf4,0x41}};
extern const SoundGuid IID_IA3dList = {0xc398e564, 0xd90b, 0x11d1, {0x90,0xfb,0,0x60,8,0xa1,0xf4,0x41}};
extern const SoundGuid IID_IA3dMaterial = {0xc398e565, 0xd90b, 0x11d1, {0x90,0xfb,0,0x60,8,0xa1,0xf4,0x41}};

NetworkCvar g_cvar_a3d_DopplerFactor = {"a3d_DopplerFactor", "1"};
NetworkCvar g_cvar_a3d_RollOffFactor = {"a3d_RollOffFactor", "1"};
NetworkCvar g_cvar_a3d_UseReflections = {"a3d_UseReflections", "1"};
NetworkCvar g_cvar_a3d_UseOcclusions = {"a3d_UseOcclusions", "1"};
NetworkCvar g_cvar_a3d_RefDelay = {"a3d_RefDelay", "2"};
NetworkCvar g_cvar_a3d_RefGain = {"a3d_RefGain", "0.4"};
NetworkCvar g_cvar_a3d_Bloat = {"a3d_Bloat", "2"};
NetworkCvar g_cvar_a3d_Distance = {"a3d_Distance", "100"};
NetworkCvar g_cvar_a3d_Geometry = {"a3d_Geometry", "1"};
NetworkCvar g_cvar_a3d_NumPolys = {"a3d_NumPolys", "400"};
NetworkCvar g_cvar_a3d_PolySize = {"a3d_PolySize", "1000"};
NetworkCvar g_cvar_a3d_PolyKeep = {"a3d_PolyKeep", "100000"};
NetworkCvar g_cvar_a3d_PolyReflectSize = {"a3d_PolyReflectSize", "1000"};
NetworkCvar g_cvar_a3d_OccFactor = {"a3d_OccFactor", "0.25"};
NetworkCvar g_cvar_a3d_Occ_Eq = {"a3d_Occ_Eq", "1"};
NetworkCvar g_cvar_a3d_MinDistance = {"a3d_MinDistance", "3"};
NetworkCvar g_cvar_a3d_MaxDistance = {"a3d_MaxDistance", "1000"};
NetworkCvar g_cvar_a3d_FogEq = {"a3d_FogEq", "0.8"};
NetworkCvar g_cvar_a3d_WaterEq = {"a3d_WaterEq", "0.2"};
NetworkCvar g_cvar_a3d_HardwareOnly = {"a3d_HardwareOnly", "1"};
}

CA3DSoundBackend::CA3DSoundBackend() {
    backendType = 1;
    a3d = 0;
    listener = 0;
    geometry = 0;
    channels = 0;
    g_cvar_a3d_DopplerFactor.ConsoleVariableRegister();
    g_cvar_a3d_RollOffFactor.ConsoleVariableRegister();
    g_cvar_a3d_UseOcclusions.ConsoleVariableRegister();
    g_cvar_a3d_UseReflections.ConsoleVariableRegister();
    g_cvar_a3d_RefDelay.ConsoleVariableRegister();
    g_cvar_a3d_RefGain.ConsoleVariableRegister();
    g_cvar_a3d_Bloat.ConsoleVariableRegister();
    g_cvar_a3d_Distance.ConsoleVariableRegister();
    g_cvar_a3d_Geometry.ConsoleVariableRegister();
    g_cvar_a3d_PolySize.ConsoleVariableRegister();
    g_cvar_a3d_NumPolys.ConsoleVariableRegister();
    g_cvar_a3d_PolyKeep.ConsoleVariableRegister();
    g_cvar_a3d_PolyReflectSize.ConsoleVariableRegister();
    g_cvar_a3d_OccFactor.ConsoleVariableRegister();
    g_cvar_a3d_Occ_Eq.ConsoleVariableRegister();
    g_cvar_a3d_FogEq.ConsoleVariableRegister();
    g_cvar_a3d_WaterEq.ConsoleVariableRegister();
    g_cvar_a3d_MinDistance.ConsoleVariableRegister();
    g_cvar_a3d_MaxDistance.ConsoleVariableRegister();
    g_cvar_a3d_HardwareOnly.ConsoleVariableRegister();
}

CA3DSoundBackend::~CA3DSoundBackend() {
    ShutdownDirectSoundComObjects();
    if (channels) {
        EngineFreeIfNonNull(channels);
        channels = 0;
    }
}

static inline float CvarFloat(const NetworkCvar& value) {
    return value.numericValue;
}

// The null path returns zero in EAX. The other path forwards the cache reset's
// cleared generation; the caller ignores the result.
unsigned CA3DSoundBackend::InitializeA3DGeometryAndChannels() {
    if (a3d->QueryInterface(IID_IA3dGeom, (IUnknown**)&geometry) < 0) {
        g_pEngineHost->PrintFormatted(4, "...Failed to get IA3dGeom interface\n");
        geometry = 0;
    }
    if (!geometry)
        return 0;
    if (g_cvar_a3d_UseOcclusions.GetInteger())
        geometry->Enable(0x40);
    if (g_cvar_a3d_UseReflections.GetInteger())
        geometry->Enable(2);
    geometry->SetReflectionDelay(CvarFloat(g_cvar_a3d_RefDelay));
    geometry->SetReflectionGain(CvarFloat(g_cvar_a3d_RefGain));
    geometry->NewMaterial(&material);
    material->SetTransmittance(0.25f, 0.75f);
    material->SetReflectance(1, 1);
    occlusionFactor = 0.25f;
    occlusionEq = 0.75f;
    movementThreshold = 40000;
    geometry->LoadIdentity();
    geometry->Rotate3f(90, 1, 0, 0);
    geometry->PushMatrix();
    a3d->SetOption(1001, 1);
    geometry->SetBloat(CvarFloat(g_cvar_a3d_Bloat));
    geometry->SetReflectionLimit(4);
    geometry->SetReflectionMode(2);
    return ClearSoundSystemChannelArray();
}

int CA3DSoundBackend::InitializeWaveOutMapperAudioDevice() {
    g_pEngineHost->PrintFormatted(4, "...Try to using Aureal A3D driver...\n");
    if (InitializeComAndRegisterA3D() < 0) {
        g_pEngineHost->PrintFormatted(4, "...Failed to Register the COM objects for A3D\n");
        return 0;
    }
    if (CoInitialize(0) < 0) {
        g_pEngineHost->PrintFormatted(4, "...Failed to get A3D interface\n");
        return 0;
    }
    IA3d4* root = 0;
    if (CoCreateInstance(CLSID_A3dApi, 0, 1, IID_IA3d4, (void**)&root) < 0 || !root) {
        g_pEngineHost->PrintFormatted(4, "...Failed to get A3D interface\n");
        return 0;
    }
    SetA3DInterfacePointer(root);
    InitializeA3DGeometryAndChannels();
    if (a3d->Initialize(0, 0xc2, 0) < 0) {
        g_pEngineHost->PrintFormatted(4, "...Failed to Initialize A3droot\n");
        ShutdownDirectSoundComObjects();
        return 0;
    }
    if (a3d->SetCooperativeLevel(ghWnd, 1) < 0) {
        g_pEngineHost->PrintFormatted(4, "...Failed to set A3D_CL_NORMAL Cooperative Level\n");
        ShutdownDirectSoundComObjects();
        return 0;
    }
    A3DCaps caps;
    memset(&caps, 0, sizeof(caps));
    caps.size = sizeof(caps);
    a3d->GetCaps(&caps);
    if (!(caps.flags & 0x28)) {
        g_pEngineHost->PrintFormatted(4, "...No hardware acceleration in A3D\n");
        if (g_cvar_a3d_HardwareOnly.integerValue) {
            ShutdownDirectSoundComObjects();
            return 0;
        }
    }
    a3d->SetOption(1011, 1);
    if (!a3d->IsFeatureAvailable(2))
        g_pEngineHost->PrintFormatted(4, "...No hardware supported for reflections in A3D\n");
    if (a3d->QueryInterface(IID_IA3dListener, (IUnknown**)&listener) < 0 || !listener) {
        g_pEngineHost->PrintFormatted(4, "...Failed to get A3dListener interface\n");
        ShutdownDirectSoundComObjects();
        return 0;
    }
    WaveFormat format;
    format.extraSize = sizeof(format);
    format.channels = 1;
    format.sampleRate = g_nSound_sfx_freq;
    format.bits = g_nSound_sfx_bits;
    format.blockAlign = g_nSound_sfx_bits / 8;
    format.bytesPerSecond = format.sampleRate * format.blockAlign;
    format.tag = 1;
    channels = (CA3DSoundChannel*)AllocateAviObject(g_nSound_total_channels * sizeof(*channels));
    // The original clears only one dword per channel here.
    memset(channels, 0, sizeof(channels) * g_nSound_total_channels);
    // Keep the slot relative to the first channel for VC6's indexed addressing.
    int first = 0;
    for (int i = first; i < g_nSound_total_channels; ++i) {
        int index = i - first;
        channels[index].active = 0;
        // The 3D and non-3D paths both request the default source mode.
        long result;
        if (i < g_nSound_3d_channels)
            result = a3d->NewSource(0, &channels[index].source);
        else
            result = a3d->NewSource(0, &channels[index].source);
        if (result < 0 || !channels[index].source) {
            g_pEngineHost->PrintFormatted(4, "...Failed to Create New Source in A3D\n");
            return 0;
        }
        if (i == g_nSound_last_channel_index) {
            format.tag = 1;
            format.channels = g_nSound_stereo_music_channels;
            format.sampleRate = g_nSound_mus_freq;
            format.bits = g_nSound_mus_bits;
            format.blockAlign = format.channels * (g_nSound_mus_bits / 8);
            format.bytesPerSecond = format.sampleRate * format.blockAlign;
        }
        if (channels[index].source->SetWaveFormat(&format) < 0) {
            g_pEngineHost->PrintFormatted(4, "...Failed to SetWaveFormat for A3D source\n");
            return 0;
        }
    }
    g_pEngineHost->PrintFormatted(4, "...Aureal A3D System initialized Ok\n");
    return 1;
}

void CA3DSoundBackend::ClearChannel(CA3DSoundChannel* ch) {
    ch->active = 0;
}

void CA3DSoundBackend::ClearA3DSoundChannels() {
    if (channels) {
        for (int i = 0; i < g_nSound_total_channels; ++i) {
            channels[i].active = 0;
            if (channels[i].source) {
                channels[i].source->Stop();
                channels[i].source->Release();
                channels[i].source = 0;
            }
        }
    }
}

void CA3DSoundBackend::ApplyA3DConsoleVariables() {
    if (g_cvar_a3d_DopplerFactor.flags & 2) {
        if (g_cvar_a3d_DopplerFactor.numericValue < 0)
            g_cvar_a3d_DopplerFactor.ConsoleVariableSetStringValue("0");
        g_cvar_a3d_DopplerFactor.flags &= ~2;
        a3d->SetDopplerScale(CvarFloat(g_cvar_a3d_DopplerFactor));
    }
    if (g_cvar_a3d_RefDelay.flags & 2) {
        g_cvar_a3d_RefDelay.flags &= ~2;
        if (geometry)
            geometry->SetReflectionDelay(CvarFloat(g_cvar_a3d_RefDelay));
    }
    if (g_cvar_a3d_RefGain.flags & 2) {
        g_cvar_a3d_RefGain.flags &= ~2;
        if (geometry)
            geometry->SetReflectionGain(CvarFloat(g_cvar_a3d_RefGain));
    }
    if (g_cvar_a3d_Bloat.flags & 2) {
        g_cvar_a3d_Bloat.flags &= ~2;
        bloat = CvarFloat(g_cvar_a3d_Bloat);
        if (geometry)
            geometry->SetBloat(CvarFloat(g_cvar_a3d_Bloat));
    }
    if (g_cvar_a3d_Distance.flags & 2) {
        if (g_cvar_a3d_Distance.numericValue < 0)
            g_cvar_a3d_Distance.ConsoleVariableSetStringValue("0");
        g_cvar_a3d_Distance.flags &= ~2;
        float distance = CvarFloat(g_cvar_a3d_Distance);
        a3d->SetOption(1011, *(unsigned*)&distance);
        inverseDistanceFactor = 1.0f / distance;
    }
    if (g_cvar_a3d_PolyKeep.flags & 2) {
        if (g_cvar_a3d_PolyKeep.numericValue != polyKeepSq) {
            polyKeepSq = g_cvar_a3d_PolyKeep.numericValue * 10000;
            geometryDirty = 1;
        }
        g_cvar_a3d_PolyKeep.flags &= ~2;
    }
    if (g_cvar_a3d_PolySize.flags & 2) {
        if (g_cvar_a3d_PolySize.numericValue != polySizeSq) {
            polySizeSq = g_cvar_a3d_PolySize.numericValue * 10000;
            geometryDirty = 1;
        }
        g_cvar_a3d_PolySize.flags &= ~2;
    }
    if (g_cvar_a3d_PolyReflectSize.flags & 2) {
        if (g_cvar_a3d_PolyReflectSize.numericValue != polyReflectSizeSq) {
            polyReflectSizeSq = g_cvar_a3d_PolyReflectSize.numericValue * 10000;
            geometryDirty = 1;
        }
        g_cvar_a3d_PolyReflectSize.flags &= ~2;
    }
    if (g_cvar_a3d_NumPolys.flags & 2) {
        if (g_cvar_a3d_NumPolys.integerValue != maxPolys) {
            maxPolys = g_cvar_a3d_NumPolys.integerValue;
            geometryDirty = 1;
        }
        g_cvar_a3d_NumPolys.flags &= ~2;
    }
    if (g_cvar_a3d_UseReflections.flags & 2) {
        if (g_cvar_a3d_UseReflections.integerValue != useReflections) {
            useReflections = g_cvar_a3d_UseReflections.integerValue;
            if (!useReflections)
                geometry->Disable(2);
            else
                geometry->Enable(2);
        }
        g_cvar_a3d_UseReflections.flags &= ~2;
    }
    if (g_cvar_a3d_UseOcclusions.flags & 2) {
        if (g_cvar_a3d_UseOcclusions.integerValue != useOcclusions) {
            useOcclusions = g_cvar_a3d_UseOcclusions.integerValue;
            if (!useOcclusions)
                geometry->Disable(0x40);
            else
                geometry->Enable(0x40);
        }
        g_cvar_a3d_UseOcclusions.flags &= ~2;
    }
    // Both material properties compare the float value but store the integer.
    if (g_cvar_a3d_OccFactor.flags & 2) {
        if (g_cvar_a3d_OccFactor.numericValue != occlusionFactor) {
            occlusionFactor = (float)g_cvar_a3d_OccFactor.integerValue;
            geometryDirty = 1;
            if (material && geometry)
                material->SetTransmittance(occlusionFactor, occlusionEq);
        }
        g_cvar_a3d_OccFactor.flags &= ~2;
    }
    if (g_cvar_a3d_Occ_Eq.flags & 2) {
        if (g_cvar_a3d_Occ_Eq.numericValue != occlusionEq) {
            occlusionEq = (float)g_cvar_a3d_Occ_Eq.integerValue;
            geometryDirty = 1;
            if (material && geometry)
                material->SetTransmittance(occlusionFactor, occlusionEq);
        }
        g_cvar_a3d_Occ_Eq.flags &= ~2;
    }
}

static inline void CopyVector(const float* src, float* dst) {
    dst[0] = src[0];
    dst[1] = src[1];
    dst[2] = src[2];
}

int CA3DSoundBackend::SyncA3DSoundChannelWithEntity(CA3DSoundChannel* ch) {
    if (ch->entity > 0) {
        A3DClientObject* object = g_ppClientMoveObjects[ch->entity];
        if (object) {
            if (fabs(object->origin[0] - ch->origin[0]) > 0.031 ||
                fabs(object->origin[1] - ch->origin[1]) > 0.031 ||
                fabs(object->origin[2] - ch->origin[2]) > 0.031) {
                CopyVector(object->origin, ch->origin);
                ch->flags |= 0x1000;
            }
            unsigned flags = ch->flags;
            if ((flags & 4) &&
                (fabs(ch->angles[0] - object->angles[0]) > 0.031 ||
                 fabs(ch->angles[1] - object->angles[1]) > 0.031 ||
                 fabs(ch->angles[2] - object->angles[2]) > 0.031)) {
                CopyVector(object->angles, ch->angles);
                ch->flags = flags | 0x1000;
            }
        }
    }
    return 1;
}

int CA3DSoundBackend::UpdateA3DListenerTransform(const float* pos, const float* vel,
                                                const float* angles) {
    int valid = listener && fabs(pos[0]) < 100000.0;
    if (valid) {
        float orientation[6];
        AnglesToForwardRightUpVectors(angles, orientation, 0, orientation + 3);
        geometry->LoadIdentity();
        geometry->Rotate3f(90, 1, 0, 0);
        geometry->PushMatrix();
        float posX = pos[0] * inverseDistanceFactor;
        listener->SetPosition(posX, pos[1] * inverseDistanceFactor, pos[2] * inverseDistanceFactor);
        listener->SetOrientation(orientation);
        float velX = vel[0] * inverseDistanceFactor;
        listener->SetVelocity(velX, vel[1] * inverseDistanceFactor, vel[2] * inverseDistanceFactor);
    }
    return valid;
}

static inline float ClampGain(float gain) {
    return gain < 0 ? 0 : (gain < 1 ? gain : 1);
}

void CA3DSoundBackend::UpdateA3DChannelVolume(CA3DSoundChannel* ch, float) {
    float gain;
    if (ch->flags & 0x2000)
        gain = ClampGain(g_cvar_s_MusVolume.numericValue * ch->baseVolume);
    else
        gain = ClampGain(g_cvar_s_SfxVolume.numericValue * ch->baseVolume);
    if (gain != ch->currentVolume) {
        ch->currentVolume = gain;
        long result;
        if (ch->flags & 0x2000)
            result = ch->source->SetGain(gain);
        else
            result = ch->source->SetGain(gain);
        if (result < 0)
            g_pEngineHost->PrintFormatted(3, "...Failed to SetGain for A3D source\n");
    }
}

void CA3DSoundBackend::UpdateA3DSourcePlayState(CA3DSoundChannel* ch) {
    if (!(ch->flags & 0x100)) {
        if (ch->lastFrame != g_nClient_frame_count) {
            ch->lastStopTime = g_uiSeconds;
            ClearChannel(ch);
            return;
        }
        long result = ch->source->Play(1);
        ch->flags |= 0x100;
        if (result < 0)
            g_pEngineHost->PrintFormatted(3, "...Failed to Playing A3D source\n");
    } else if (ch->lastFrame != g_nClient_frame_count) {
        ch->lastStopTime = g_uiSeconds;
        ClearChannel(ch);
        ch->flags &= ~0x100;
        ch->source->Stop();
    }
}

void CA3DSoundBackend::SoftwareSoundMixerSetListener(const float* pos, const float* vel,
                                                     const float* angles) {
    UpdateA3DListenerTransform(pos, vel, angles);
    CopyVector(pos, g_a3dListenerOrigin);
}

void CA3DSoundBackend::SoftwareSoundMixerUpdate() {
    int valid = 0;
    ApplyA3DConsoleVariables();
    if (listener && fabs(g_a3dListenerOrigin[0]) < 100000.0)
        valid = 1;
    float eq = 1, gain = 1;
    if (valid) {
        listenerContents = g_a3dViewContents;
        if (g_a3dViewFlags & 0x38) {
            eq = g_cvar_a3d_WaterEq.numericValue;
            gain = 0.5f;
        } else if (g_a3dViewFlags & 0x80) {
            eq = g_cvar_a3d_FogEq.numericValue;
            gain = 0.8f;
        }
    }
    for (int i = 0; i < g_nSound_total_channels; ++i) {
        CA3DSoundChannel* ch = channels;
        ch += i;
        if (!ch->active)
            continue;
        if (ch->flags & 0x4000) {
            ch->lastStopTime = g_uiSeconds;
            ClearChannel(ch);
            ch->flags &= ~0x100;
            ch->source->Stop();
            continue;
        }
        if (ch->flags & 0x10) {
            UpdateA3DSourcePlayState(ch);
            if (!ch->active)
                continue;
        } else if (!(ch->flags & 0x100)) {
            if (ch->source->Play(0) < 0) {
                g_pEngineHost->PrintFormatted(3, "...Failed to Playing A3D source\n");
                continue;
            }
            ch->flags |= 0x100;
        } else {
            unsigned status;
            if (ch->source->GetStatus(&status) < 0) {
                g_pEngineHost->PrintFormatted(3, "...Failed to GetStatus for A3D source\n");
                continue;
            }
            if (!(status & 1)) {
                ch->lastStopTime = g_uiSeconds;
                ch->flags &= ~0x100;
                ClearChannel(ch);
                continue;
            }
        }
        if (ch->flags & 0x200) {
            if (ch->source->SetEq(eq) < 0) {
                g_pEngineHost->PrintFormatted(3, "...Failed to SetEq for A3D source\n");
                continue;
            }
            SyncA3DSoundChannelWithEntity(ch);
            if (ch->flags & 0x1000) {
                if (ch->source->SetPosition(ch->origin[0] * inverseDistanceFactor,
                        ch->origin[1] * inverseDistanceFactor, ch->origin[2] * inverseDistanceFactor) < 0)
                    g_pEngineHost->PrintFormatted(3, "...Failed to SetPosition for A3D source\n");
                if (ch->flags & 4) {
                    float orientation[6];
                    AnglesToForwardRightUpVectors(ch->angles, orientation, 0, orientation + 3);
                    if (ch->source->SetOrientation(orientation) < 0)
                        g_pEngineHost->PrintFormatted(3, "...Failed to SetOrientation for A3D source\n");
                }
            }
            UpdateA3DChannelVolume(ch, gain);
        } else {
            UpdateA3DChannelVolume(ch, 1);
        }
    }
    if (valid && g_bspVisibilityStamp && g_a3dViewFrame == g_nEngine_frame_counter)
        FlushA3DGeometryFrame(g_a3dListenerOrigin);
    a3d->FlushChannels();
}

void CA3DSoundBackend::ShutdownDirectSoundComObjects() {
    ClearA3DSoundChannels();
    if (listener) {
        listener->Release();
        listener = 0;
    }
    if (geometry) {
        geometry->Release();
        geometry = 0;
    }
    if (a3d) {
        a3d->Release();
        a3d = 0;
    }
    CoUninitialize();
}

int CA3DSoundBackend::AllocateWaveOutBufferAndDoppler(int, CA3DSoundChannel* ch, SoundEntry* sound) {
    ch->size = sound->byteLength;
    ch->rate = sound->rate;
    ch->bits = sound->bits;
    if (ch->source->AllocateWaveData(sound->byteLength) < 0) {
        g_pEngineHost->PrintFormatted(3, "...Failed to AllocateWaveData for A3D source\n");
        return -1;
    }
    float doppler = CvarFloat(g_cvar_a3d_DopplerFactor);
    long result = ch->source->SetDopplerScale(doppler);
    if (result < 0) {
        g_pEngineHost->PrintFormatted(3, "...Failed to SetDopplerScale for A3D source\n");
        return -1;
    }
    return result;
}

int CA3DSoundBackend::AllocateWaveOutChannelSlot(int spatial, SoundEntry* sound, int slot) {
    if (slot >= 0) {
        CA3DSoundChannel* ch = &channels[slot];
        if (!ch->active) {
            AllocateWaveOutBufferAndDoppler(slot, ch, sound);
            return slot;
        }
        ClearChannel(ch);
        AllocateWaveOutBufferAndDoppler(slot, ch, sound);
        return slot;
    }
    int first, limit;
    if (spatial) {
        first = 0;
        limit = g_nSound_3d_channels;
    } else {
        first = g_nSound_3d_channels;
        limit = g_nSound_total_channels - 1;
    }
    float oldest = g_uiSeconds;
    int best = -1;
    for (int i = first; i < limit; ++i) {
        CA3DSoundChannel* ch = &channels[i];
        if (!ch->active) {
            if (ch->lastStopTime == 0) {
                AllocateWaveOutBufferAndDoppler(i, ch, sound);
                return i;
            }
            if (oldest > ch->lastStopTime) {
                oldest = ch->lastStopTime;
                best = i;
            }
        }
    }
    if (best >= 0)
        AllocateWaveOutBufferAndDoppler(best, &channels[best], sound);
    return best;
}

int CA3DSoundBackend::ClearSoundChannelsByEntityAndChannel(int slot, int entity, int, unsigned mask) {
    if (slot >= 0 && slot < g_nSound_total_channels) {
        CA3DSoundChannel* ch = &channels[slot];
        if (entity < 0 || (ch->entity == entity && (mask & ch->channelFlags)))
            ch->flags |= 0x4000;
    } else {
        for (int i = 0; i < g_nSound_total_channels; ++i) {
            CA3DSoundChannel* ch = &channels[i];
            if (entity < 0 || (ch->entity == entity && (ch->channelFlags & mask)))
                ch->flags |= 0x4000;
        }
        if (entity == -2)
            cachedWorld = 0;
    }
    for (int j = 0; j < g_nSound_total_channels; ++j) {
        CA3DSoundChannel* ch = &channels[j];
        if (ch->active && (ch->flags & 0x4000)) {
            ch->lastStopTime = g_uiSeconds;
            ClearChannel(ch);
            ch->flags &= ~0x100;
            ch->source->Stop();
        }
    }
    a3d->FlushChannels();
    return 1;
}

#ifndef NULL
#define NULL 0
#endif
#define A3D_ASSERT(condition, line) \
    if (!(condition)) g_pEngineHost->ErrorFormatted( \
        "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d", #condition, \
        "F:\\prejects\\shine2\\ShineDll\\System\\Win32\\A3d\\A3Ddrv.cpp", line)

// The common backend declaration uses float slots for these two vector pointers.
static inline const float* VectorArg(const float& slot) {
    return *(const float**)&slot;
}

int CA3DSoundBackend::SoftwareSoundMixerPlay(int sound, int slot, int entity, unsigned flags,
        const float* origin, float velocityArg, float anglesArg, unsigned channelFlags, int volume) {
    CA3DSoundChannel* ch;
    long result;
    void *pbWrite1 = 0, *pbWrite2 = 0;
    int cbLen1, cbLen2;
    SoundEntry* sample = ((SoundEntry**)g_soundEntries.data)[sound];
    if (!sample->loaded)
        return 1;
    int spatial = (flags & 1) == 1;
    if ((flags & 0x10) && !(flags & 0x2000)) {
        for (int i = 0; i < g_nSound_3d_channels; ++i) {
            ch = &channels[i];
            if (ch->active && !(ch->flags & 0x4000) &&
                (ch->flags & 0x10) && ch->entity == entity) {
                if (ch->soundIndex == sound) {
                    ch->lastFrame = g_nClient_frame_count;
                    return 0;
                }
                ClearSoundChannelsByEntityAndChannel(ch - channels, entity, 0, ~0u);
            }
        }
    }
    int index;
    if (!(flags & 8)) {
        index = AllocateWaveOutChannelSlot(spatial, sample, -1);
    } else {
        int requested = slot;
        if (!spatial && requested < g_nSound_3d_channels)
            requested += g_nSound_3d_channels;
        if (requested < 0 || requested >= g_nSound_total_channels)
            return 0;
        index = AllocateWaveOutChannelSlot(spatial, sample, requested);
    }
    if (index < 0)
        return 0;
    ch = &channels[index];
    ch->flags = flags;
    ch->entity = entity;
    ch->channelFlags = channelFlags;
    ch->soundIndex = sound;
    ch->lastStopTime = 0;
    ch->lastFrame = g_nClient_frame_count;
    if (spatial) {
        ch->flags |= 0x200;
        CopyVector(origin, ch->origin);
        if (VectorArg(anglesArg))
            CopyVector(VectorArg(anglesArg), ch->angles);
        else
            ch->angles[0] = ch->angles[1] = ch->angles[2] = 0;
    }
    result = ch->source->Lock(0, ch->size, &pbWrite1, &cbLen1, &pbWrite2, &cbLen2, 0);
    if (result < 0) {
        g_pEngineHost->PrintFormatted(3, "...Failed to Lock A3D source\n");
        return 0;
    }
    A3D_ASSERT(pbWrite1 != NULL, 887);
    A3D_ASSERT(cbLen1 == ch->size, 888);
    memcpy(pbWrite1, sample->samples, sample->byteLength);
    A3D_ASSERT(0 == cbLen2, 892);
    A3D_ASSERT(NULL == pbWrite2, 893);
    result = ch->source->Unlock(pbWrite1, cbLen1, pbWrite2, 0);
    if (result < 0) {
        g_pEngineHost->PrintFormatted(3, "...Failed to UnLock A3D source\n");
        return 0;
    }
    if (flags & 0x20)
        ch->baseVolume = volume * (1.0f / 255.0f);
    else
        ch->baseVolume = 1;
    ch->currentVolume = -1;
    if (spatial) {
        result = ch->source->SetPosition(origin[0] * inverseDistanceFactor,
            origin[1] * inverseDistanceFactor, origin[2] * inverseDistanceFactor);
        if (result < 0) {
            g_pEngineHost->PrintFormatted(3, "...Failed to SetPosition for A3D source\n");
            return 0;
        }
        if (flags & 2)
            result = ch->source->SetVelocity(VectorArg(velocityArg)[0] * inverseDistanceFactor,
                VectorArg(velocityArg)[1] * inverseDistanceFactor,
                VectorArg(velocityArg)[2] * inverseDistanceFactor);
        else
            result = ch->source->SetVelocity(0, 0, 0);
        if (result < 0) {
            g_pEngineHost->PrintFormatted(3, "...Failed to SetVelocity for A3D source\n");
            return 0;
        }
        if (flags & 4) {
            float orientation[6];
            AnglesToForwardRightUpVectors(VectorArg(anglesArg), orientation, 0, orientation + 3);
            result = ch->source->SetOrientation(orientation);
            if (result < 0) {
                g_pEngineHost->PrintFormatted(3, "...Failed to SetOrientation for A3D source\n");
                return 0;
            }
            result = ch->source->SetCone(90, 120, 0);
            if (result < 0) {
                g_pEngineHost->PrintFormatted(3, "...Failed to SetCone for A3D source\n");
                return 0;
            }
        }
        float maxDistance = CvarFloat(g_cvar_a3d_MaxDistance);
        float minDistance = CvarFloat(g_cvar_a3d_MinDistance);
        result = ch->source->SetMinMaxDistance(minDistance, maxDistance, 0);
        if (result < 0) {
            g_pEngineHost->PrintFormatted(3, "...Failed to SetMinMaxDistance for A3D source\n");
            return 0;
        }
    } else if (index != g_nSound_last_channel_index) {
        result = ch->source->SetRenderMode(1);
        if (result < 0) {
            g_pEngineHost->PrintFormatted(3, "...Failed to SetRenderMode for A3D source\n");
            return 0;
        }
    } else {
        result = ch->source->SetRenderMode(0x20);
        if (result < 0) {
            g_pEngineHost->PrintFormatted(3, "...Failed to SetRenderMode for A3D source\n");
            return 0;
        }
    }
    ch->active = 1;
    return 1;
}
