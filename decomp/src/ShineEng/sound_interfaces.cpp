#include "guard.h"
#include "sound_interfaces.h"

extern "C" const SoundGuid IID_IDirectSound3DListener = {
    0x279afa84, 0x4981, 0x11ce, {0xa5, 0x21, 0, 0x20, 0xaf, 0x0b, 0xe5, 0x60}
};

struct IDirectSound3DBuffer : IUnknown {
    virtual void Slot0c() = 0;
    virtual void Slot10() = 0;
    virtual void Slot14() = 0;
    virtual void Slot18() = 0;
    virtual void Slot1c() = 0;
    virtual void Slot20() = 0;
    virtual void Slot24() = 0;
    virtual void Slot28() = 0;
    virtual void Slot2c() = 0;
    virtual void Slot30() = 0;
    virtual int __stdcall SetConeAngles(unsigned, unsigned, unsigned) = 0;
    virtual int __stdcall SetConeOrientation(float, float, float, unsigned) = 0;
    virtual void Slot3c() = 0;
    virtual int __stdcall SetMaxDistance(float, unsigned) = 0;
    virtual int __stdcall SetMinDistance(float, unsigned) = 0;
    virtual int __stdcall SetMode(unsigned, unsigned) = 0;
    virtual int __stdcall SetPosition(float, float, float, unsigned) = 0;
    virtual int __stdcall SetVelocity(float, float, float, unsigned) = 0;
};

struct IDirectSound3DListener : IUnknown {
    virtual void Slot0c() = 0;
    virtual void Slot10() = 0;
    virtual void Slot14() = 0;
    virtual void Slot18() = 0;
    virtual void Slot1c() = 0;
    virtual void Slot20() = 0;
    virtual void Slot24() = 0;
    virtual void Slot28() = 0;
    virtual int __stdcall SetDistanceFactor(float, unsigned) = 0;
    virtual int __stdcall SetDopplerFactor(float, unsigned) = 0;
    virtual int __stdcall SetOrientation(float, float, float, float, float, float, unsigned) = 0;
    virtual int __stdcall SetPosition(float, float, float, unsigned) = 0;
    virtual int __stdcall SetRolloffFactor(float, unsigned) = 0;
    virtual int __stdcall SetVelocity(float, float, float, unsigned) = 0;
    virtual int __stdcall CommitDeferredSettings() = 0;
};

#define SOUND_CHECK(ptr, text, line)                                          \
    if (!(ptr)) g_pEngineHost->ErrorFormatted(                                \
        "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d", text,       \
        "F:\\prejects\\shine2\\ShineDll\\system\\win32\\directx\\DirectSound3D.cpp", line)

int CDirectSound3DBackend::ResetDirectSoundInterface(IDirectSound* value) {
    ShutdownDirectSoundMixer();
    if (value)
        device = value;
    return 0;
}

int CDirectSound3DBackend::InitializeDirectSoundInterface(const SoundGuid* guid) {
    SOUND_CHECK(device, "m_lpDirectSound", 1065);
    return SetDirectXErrorCodeAndDescription(device->Initialize(guid));
}

int CDirectSound3DBackend::CreateDirectSoundBuffer(SoundBufferDesc* desc, CDirectSoundBuffer* buffer) {
    SOUND_CHECK(device, "m_lpDirectSound", 1072);
    IDirectSoundBuffer* result;
    int error = SetDirectXErrorCodeAndDescription(device->CreateSoundBuffer(desc, &result, 0));
    if (error)
        return error;
    return buffer->Replace(result);
}

int CDirectSound3DBackend::SetDirectSoundCooperativeLevel(void* window, unsigned level) {
    SOUND_CHECK(device, "m_lpDirectSound", 1091);
    return device->SetCooperativeLevel(window, level);
}

CDirectSoundBuffer::CDirectSoundBuffer() {
    object = 0;
}

void DirectSoundInterface::Release() {
    if (object) {
        object->Release();
        object = 0;
    }
}

CDirectSoundBuffer::~CDirectSoundBuffer() {
    Release();
}

int DirectSoundInterface::Replace(IUnknown* value) {
    Release();
    if (value)
        object = value;
    return 0;
}

#define BUFFER_CALL(line, method)                                             \
    SOUND_CHECK(object, "m_lpDirectSoundBuffer", line);                        \
    return SetDirectXErrorCodeAndDescription(((IDirectSoundBuffer*)object)->method)

int CDirectSoundBuffer::GetCaps(SoundBufferCaps* caps) {
    BUFFER_CALL(1141, GetCaps(caps));
}

int CDirectSoundBuffer::GetStatus(unsigned* status) {
    BUFFER_CALL(1154, GetStatus(status));
}

int CDirectSoundBuffer::SetFormat(const WaveFormat* format) {
    BUFFER_CALL(1160, SetFormat(format));
}

int CDirectSoundBuffer::Lock(unsigned offset, unsigned size, void** first, unsigned* firstSize,
                             void** second, unsigned* secondSize, unsigned flags) {
    BUFFER_CALL(1188, Lock(offset, size, first, firstSize, second, secondSize, flags));
}

int CDirectSoundBuffer::Play(unsigned flags) {
    BUFFER_CALL(1195, Play(0, 0, flags));
}

int CDirectSoundBuffer::Stop() {
    BUFFER_CALL(1207, Stop());
}

int CDirectSoundBuffer::Unlock(void* first, unsigned firstSize, void* second, unsigned secondSize) {
    BUFFER_CALL(1214, Unlock(first, firstSize, second, secondSize));
}

int CDirectSoundBuffer::SetVolume(int volume) {
    BUFFER_CALL(1250, SetVolume(volume));
}

CDirectSound3DBuffer::CDirectSound3DBuffer() {
    object = 0;
}

CDirectSound3DBuffer::~CDirectSound3DBuffer() {
    Release();
}

#define BUFFER3D_CALL(line, method)                                           \
    SOUND_CHECK(object, "m_lpDirectSound3DBuffer", line);                      \
    return SetDirectXErrorCodeAndDescription(((IDirectSound3DBuffer*)object)->method)

int CDirectSound3DBuffer::SetMaxDistance(float distance, unsigned apply) {
    BUFFER3D_CALL(1307, SetMaxDistance(distance, apply));
}

int CDirectSound3DBuffer::SetMinDistance(float distance, unsigned apply) {
    BUFFER3D_CALL(1313, SetMinDistance(distance, apply));
}

int CDirectSound3DBuffer::SetMode(unsigned mode, unsigned apply) {
    BUFFER3D_CALL(1325, SetMode(mode, apply));
}

int CDirectSound3DBuffer::SetPosition(float x, float y, float z, unsigned apply) {
    BUFFER3D_CALL(1337, SetPosition(x, y, z, apply));
}

int CDirectSound3DBuffer::SetConeAngles(unsigned inside, unsigned outside, unsigned apply) {
    BUFFER3D_CALL(1361, SetConeAngles(inside, outside, apply));
}

int CDirectSound3DBuffer::SetConeOrientation(float x, float y, float z, unsigned apply) {
    BUFFER3D_CALL(1367, SetConeOrientation(x, y, z, apply));
}

int CDirectSound3DBuffer::SetVelocity(float x, float y, float z, unsigned apply) {
    BUFFER3D_CALL(1385, SetVelocity(x, y, z, apply));
}

CDirectSound3DListener::CDirectSound3DListener() {
    object = 0;
}

CDirectSound3DListener::~CDirectSound3DListener() {
    Release();
}

int CDirectSound3DListener::Acquire(CDirectSoundBuffer* primary) {
    IUnknown* listener;
    int error = primary->object->QueryInterface(IID_IDirectSound3DListener, &listener);
    if (error) {
        SetDirectXErrorCodeAndDescription(error);
        g_pEngineHost->PrintFormatted(4, "...Failed to get 3DListener Interface\n", g_pszDirectXError);
        return 0;
    }
    Replace(listener);
    error = primary->Play(1);
    if (error) {
        SetDirectXErrorCodeAndDescription(error);
        g_pEngineHost->PrintFormatted(4, "...Couldn't play primary buffer (%s)\n", g_pszDirectXError);
        return 0;
    }
    return 1;
}

#define LISTENER_CALL(line, method)                                           \
    SOUND_CHECK(object, "m_lpDirectSound3DListener", line);                    \
    return SetDirectXErrorCodeAndDescription(((IDirectSound3DListener*)object)->method)

int CDirectSound3DListener::CommitDeferredSettings() {
    LISTENER_CALL(1455, CommitDeferredSettings());
}

int CDirectSound3DListener::SetDistanceFactor(float factor, unsigned apply) {
    LISTENER_CALL(1468, SetDistanceFactor(factor, apply));
}

int CDirectSound3DListener::SetDopplerFactor(float factor, unsigned apply) {
    LISTENER_CALL(1481, SetDopplerFactor(factor, apply));
}

int CDirectSound3DListener::SetOrientation(float fx, float fy, float fz,
                                         float tx, float ty, float tz, unsigned apply) {
    LISTENER_CALL(1494, SetOrientation(fx, fy, fz, tx, ty, tz, apply));
}

int CDirectSound3DListener::SetPosition(float x, float y, float z, unsigned apply) {
    LISTENER_CALL(1507, SetPosition(x, y, z, apply));
}

int CDirectSound3DListener::SetVelocity(float x, float y, float z, unsigned apply) {
    LISTENER_CALL(1519, SetVelocity(x, y, z, apply));
}

int CDirectSound3DListener::SetRolloffFactor(float factor, unsigned apply) {
    LISTENER_CALL(1532, SetRolloffFactor(factor, apply));
}
