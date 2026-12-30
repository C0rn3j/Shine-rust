#include "video_avi.h"
#include "commands.h"
#include "console_variables.h"
#include "cycle_timer.h"
#include "guard.h"
#include "path_host.h"
#include "sound_dispatch.h"
#include "ui_control.h"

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

struct AviTimerCaps { unsigned minimum, maximum; };
struct WinPoint { int x, y; };
struct WinMessage {
    void* window;
    unsigned message, wParam, lParam, time;
    WinPoint point;
};

typedef char CheckRecorder[sizeof(CAviRecorder) == 208 ? 1 : -1];
typedef char CheckPlayer[sizeof(ShineAviPlayer) == 440 ? 1 : -1];
typedef char CheckStreamInfo[sizeof(AviStreamInfo) == 140 ? 1 : -1];
typedef char CheckBitmapHeader[sizeof(AviBitmapHeader) == 40 ? 1 : -1];
typedef char CheckAudioHeader[sizeof(WaveHeader) == 32 ? 1 : -1];

// Only the interface slots used by the AVI player.
struct AviDisplay {
    struct Methods {
        void* beforeDraw[28];
        void (AviDisplay::*draw)(void*, int, int, int, int, int);
        void* beforeScaled[3];
        void (AviDisplay::*drawScaled)(void*, UIRect*, UIRect*, float*, int);
        void* beforeCreate[22];
        void* (AviDisplay::*create)(int, int, int, int*, int*);
        void (AviDisplay::*release)(void*);
        void (AviDisplay::*upload)(void*, int, void*);
    } *methods;
    int width, height;
};

struct LogScreen {
    void RenderGameFrame(int flags);
    void SetSystemOverlayStatusMessage(char* message);
};
extern LogScreen g_logScreen;
extern int g_eKey_dest;
extern float g_uiHeight;
void UpdateUiStateAfterMovie();

extern "C" {
extern void* ghWnd;
extern int g_nIs_dedicated_server;
extern char g_szMovies_resource_path[];
extern NetworkCvar g_cvar_vid_Width;
extern AviDisplay* g_pIRender3D;
void* __cdecl AllocateAviObject(unsigned);
void __cdecl EngineFreeIfNonNull(void*);
void* __cdecl memset(void*, int, unsigned);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);

// VfW calls use import thunks. GDI, USER and WinMM use the IAT directly.
unsigned __stdcall VideoForWindowsVersion();
void __stdcall AVIFileInit();
void __stdcall AVIFileExit();
int __stdcall AVIFileOpenA(void**, const char*, unsigned, void*);
unsigned __stdcall AVIFileRelease(void*);
int __stdcall AVIFileCreateStreamA(void*, void**, AviStreamInfo*);
int __stdcall AVISaveOptions(void*, unsigned, int, void**, AviCompressOptions**);
int __stdcall AVIMakeCompressedStream(void**, void*, AviCompressOptions*, void*);
int __stdcall AVIStreamSetFormat(void*, int, void*, int);
int __stdcall AVIStreamWrite(void*, int, int, void*, int, unsigned, int*, int*);
unsigned __stdcall AVIStreamRelease(void*);
int __stdcall AVIFileGetStream(void*, void**, unsigned, int);
int __stdcall AVIStreamInfoA(void*, AviStreamInfo*, int);
int __stdcall AVIStreamTimeToSample(void*, int);
int __stdcall AVIStreamSampleToTime(void*, int);
int __stdcall AVIStreamStart(void*);
int __stdcall AVIStreamLength(void*);
int __stdcall AVIStreamReadFormat(void*, int, void*, int*);
void* __stdcall AVIStreamGetFrameOpen(void*, AviBitmapHeader*);
AviBitmapHeader* __stdcall AVIStreamGetFrame(void*, int);
int __stdcall AVIStreamGetFrameClose(void*);
int __stdcall AVIStreamRead(void*, int, int, void*, int, int*, int*);
__declspec(dllimport) int __stdcall SetRect(WinRect*, int, int, int, int);
__declspec(dllimport) void* __stdcall GetDC(void*);
__declspec(dllimport) void* __stdcall CreateCompatibleDC(void*);
__declspec(dllimport) void* __stdcall CreateDIBSection(void*, void*, unsigned, void**, void*, unsigned);
__declspec(dllimport) void* __stdcall SelectObject(void*, void*);
__declspec(dllimport) int __stdcall SetStretchBltMode(void*, int);
__declspec(dllimport) int __stdcall StretchDIBits(void*, int, int, int, int, int, int, int, int,
                                                 void*, void*, unsigned, unsigned);
__declspec(dllimport) int __stdcall PeekMessageA(WinMessage*, void*, unsigned, unsigned, unsigned);
__declspec(dllimport) unsigned __stdcall timeGetDevCaps(AviTimerCaps*, unsigned);
__declspec(dllimport) unsigned __stdcall timeGetTime();
__declspec(dllimport) unsigned __stdcall timeBeginPeriod(unsigned);
__declspec(dllimport) unsigned __stdcall timeEndPeriod(unsigned);
__declspec(dllimport) unsigned __stdcall waveOutOpen(void**, unsigned, const WaveFormat*, unsigned, unsigned, unsigned);
__declspec(dllimport) unsigned __stdcall waveOutClose(void*);
__declspec(dllimport) unsigned __stdcall waveOutReset(void*);
__declspec(dllimport) unsigned __stdcall waveOutPause(void*);
__declspec(dllimport) unsigned __stdcall waveOutRestart(void*);
__declspec(dllimport) unsigned __stdcall waveOutPrepareHeader(void*, WaveHeader*, unsigned);
__declspec(dllimport) unsigned __stdcall waveOutUnprepareHeader(void*, WaveHeader*, unsigned);
__declspec(dllimport) unsigned __stdcall waveOutWrite(void*, WaveHeader*, unsigned);
}

ShineAviPlayer* g_active_avi_player;
int g_aviUpdateLine;

enum {
    AVI_VIDEO = 0x73646976, AVI_AUDIO = 0x73647561, AVI_KEYFRAME = 0x10,
    AVI_CREATE_WRITE = 0x1001, AVI_SHARE_DENY_WRITE = 0x20,
    WM_KEYDOWN = 0x100, MM_WOM_DONE = 0x3bd, VK_ESCAPE = 27,
    CALLBACK_WINDOW = 0x10000, WAVE_FORMAT_PCM = 1, AUDIO_BUFFERS = 64
};
static const unsigned AVIERR_NODATA = 0x80044073;

// 0x10018cf0
CAviRecorder::CAviRecorder() {
    state = 0;
    file = 0;
    video = 0;
    compressed = 0;
}

// 0x10018d30; VC6 emits the deleting destructor at 0x10018d10.
CAviRecorder::~CAviRecorder() {
    AviRecorderCloseAndExitLibrary();
}

// 0x10018d40
bool CAviRecorder::AviRecorderInitializeLibrary() {
    unsigned short version = (unsigned short)(VideoForWindowsVersion() >> 16);
    if (version < 0x10a)
        return false;
    AVIFileInit();
    return true;
}

// 0x10018d60
bool CAviRecorder::AviRecorderOpenCompressedStream(const char* name, unsigned fps, AviBitmapHeader* format) {
    AviCompressOptions* selected = &options;
    frameCount = 0;
    if (AVIFileOpenA(&file, name, AVI_CREATE_WRITE, 0))
        return false;
    memset(&info, 0, sizeof(info));
    info.type = AVI_VIDEO;
    info.handler = 0;
    info.scale = 1;
    info.rate = fps;
    info.suggestedBufferSize = format->imageSize;
    SetRect(&info.frame, 0, 0, format->width, format->height);
    if (AVIFileCreateStreamA(file, &video, &info))
        return false;
    memset(&options, 0, sizeof(options));
    if (!AVISaveOptions(0, 0, 1, &video, &selected))
        return false;
    if (AVIMakeCompressedStream(&compressed, video, &options, 0))
        return false;
    if (AVIStreamSetFormat(compressed, 0, format, format->size + format->colorsUsed * 4))
        return false;
    return true;
}

// 0x10018e80
bool CAviRecorder::AviRecorderWriteVideoFrame(AviBitmapHeader* frame) {
    // The recorder advances the stream position by two for each single sample.
    if (AVIStreamWrite(compressed, frameCount * 2, 1,
                       (char*)frame + (frame->size + frame->colorsUsed * 4),
                       frame->imageSize, AVI_KEYFRAME, 0, 0))
        return false;
    ++frameCount;
    return true;
}

// 0x10018ed0
void CAviRecorder::AviRecorderCloseAndExitLibrary() {
    if (video)
        AVIStreamRelease(video);
    video = 0;
    if (compressed)
        AVIStreamRelease(compressed);
    compressed = 0;
    if (file)
        AVIFileRelease(file);
    file = 0;
    AVIFileExit();
}

// 0x10018f30
ShineAviPlayer::ShineAviPlayer() {
    AVIFileInit();
    decoder = 0;
    file = 0;
    audio = 0;
    video = 0;
    waveOut = 0;
    texture = 0;
    for (int i = 0; i < AUDIO_BUFFERS; ++i)
        headers[i] = 0;
}

// 0x10018f70
ShineAviPlayer::~ShineAviPlayer() {
    AviPlayerCloseStreams();
    AviPlayerCloseFile();
    AVIFileExit();
}

// 0x10018f90
int ShineAviPlayer::AviPlayerOpenFile(const char* name) {
    if (file)
        AviPlayerCloseFile();
    video = audio = 0;
    int error = AVIFileOpenA(&file, name, AVI_SHARE_DENY_WRITE, 0);
    if (error) {
        AviPlayerCloseFile();
        return error;
    }
    return 0;
}

// 0x10018fe0
int ShineAviPlayer::AviPlayerCloseFile() {
    if (file) {
        AVIFileRelease(file);
        file = 0;
    }
    return 0;
}

// 0x10019000
int ShineAviPlayer::AviPlayerOpenStreams(void*) {
    if (video || audio)
        AviPlayerCloseStreams();
    playing = paused = 0;
    window = ghWnd;
    decoder = 0;
    waveOut = 0;
    if (AVIFileGetStream(file, &video, AVI_VIDEO, 0) == AVIERR_NODATA) {
        video = 0;
        return -1;
    }
    if (AVIFileGetStream(file, &audio, AVI_AUDIO, 0) == AVIERR_NODATA)
        audio = 0;
    AviStreamInfo info;
    AVIStreamInfoA(video, &info, sizeof(info));
    rate = originalRate = (float)info.rate / info.scale;
    return AviPlayerPrepareVideo();
}

// 0x100190d0
int ShineAviPlayer::AviPlayerCloseStreams() {
    AviPlayerStop();
    AviPlayerCloseDecoderAndTexture();
    AviPlayerCloseAudio();
    if (video)
        AVIStreamRelease(video);
    if (audio)
        AVIStreamRelease(audio);
    video = audio = 0;
    return 0;
}

// 0x10019120
int ShineAviPlayer::AviPlayerStart() {
    if (!video)
        return -1;
    if (playing)
        return -4;
    playing = 1;
    AviTimerCaps caps;
    timeGetDevCaps(&caps, sizeof(caps));
    timerPeriod = caps.minimum < 1 ? 1 : caps.minimum;
    timeBeginPeriod(timerPeriod);
    if (paused) {
        if (audio)
            AviPlayerResumeAudio();
    } else if (audio) {
        int sample = AVIStreamTimeToSample(audio, AVIStreamSampleToTime(video, startSample));
        AviPlayerStartAudio(sample, 0, 1);
    }
    paused = 0;
    AviPlayerStartVideoClock(0);
    return 0;
}

// 0x100191d0
int ShineAviPlayer::AviPlayerStop() {
    playing = 0;
    paused = 0;
    AviPlayerStopAudio();
    AviPlayerInvalidateVideoClock();
    timeEndPeriod(timerPeriod);
    return 0;
}

// 0x10019200
int ShineAviPlayer::CAviPlay_mfMovieUpdate() {
    SHINE_GUARD("CAviPlay::mfMovieUpdate") {
        int elapsed = timeGetTime() - startTicks;
        if (elapsed > endTime)
            return 0;
        g_aviUpdateLine = 371;
        int sample = AVIStreamTimeToSample(video, elapsed);
        g_aviUpdateLine = 373;
        AviBitmapHeader* frame = AVIStreamGetFrame(decoder, sample);
        // The original accepts the exact end time and does not check frame here.
        void* data;
        if (stretch) {
            g_aviUpdateLine = 376;
            StretchDIBits(memoryDC, 0, 0, width, height, 0, 0, frame->width, frame->height,
                          (char*)frame + formatSize, frame, 0, 0xcc0020);
            data = pixels;
        } else {
            data = (char*)frame + formatSize;
        }
        g_aviUpdateLine = 383;
        (g_pIRender3D->*g_pIRender3D->methods->upload)(texture, sourceBits, data);
        if (!fullscreen) {
            g_aviUpdateLine = 386;
            // VC6 keeps the widened intermediate on the x87 stack.
            double displayHeight = g_uiHeight;
            float screenHeight = (float)displayHeight;
            (g_pIRender3D->*g_pIRender3D->methods->draw)(texture, (g_cvar_vid_Width.integerValue - width) / 2,
                (int)((screenHeight - height) * 0.5f), width, height, 0);
        } else {
            UIRect dest, source;
            float color[4];
            // VC6 interleaves the first color store with the display size reads.
            dest.x = dest.y = 0;
            int displayWidth = g_pIRender3D->width;
            dest.width = displayWidth;
            color[0] = 0.988235f;
            int displayHeight = g_pIRender3D->height;
            dest.height = displayHeight;
            source.x = source.y = 0;
            source.width = source.height = -1;
            color[1] = 0.988235f;
            color[2] = 0.988235f;
            color[3] = 1.0f;
            g_aviUpdateLine = 397;
            (g_pIRender3D->*g_pIRender3D->methods->drawScaled)(texture, &dest, &source, color, 0);
        }
        return 1;
    } catch (char* message) {
        throw message;
    } catch (...) {
        g_pEngineHost->ReportContext("%s at line %i", functionName, g_aviUpdateLine);
        throw;
    }
}

// 0x10019410
int ShineAviPlayer::AviPlayerInvalidateVideoClock() {
    startTicks = -1;
    return 0;
}

// 0x10019420
int ShineAviPlayer::AviPlayerPrepareVideo() {
    if (!video)
        return -20;
    startTicks = -1;
    AviStreamInfo info;
    AVIStreamInfoA(video, &info, sizeof(info));
    startSample = info.start;
    firstSample = info.start;
    lastSample = info.start + info.length - 1;
    previousSample = startSample - 1;
    unsigned char format[1024];
    AviBitmapHeader* header = (AviBitmapHeader*)format;
    AVIStreamReadFormat(video, 0, 0, &formatSize);
    AVIStreamReadFormat(video, 0, format, &formatSize);
    decoder = AVIStreamGetFrameOpen(video, 0);
    if (!decoder)
        goto failed;
    AviBitmapHeader* frame;
    frame = AVIStreamGetFrame(decoder, 0);
    if (!frame)
        goto failed;
    int w, h;
    texture = (g_pIRender3D->*g_pIRender3D->methods->create)(frame->width, frame->height, frame->bits, &w, &h);
    if (!texture)
        goto failed;
    // Both dimensions take the returned width, even for a non-square video.
    width = w;
    height = w;
    sourceBits = header->bits;
    if (w != frame->width || h != frame->height) {
        stretch = 1;
        screenDC = GetDC(0);
        memoryDC = CreateCompatibleDC(screenDC);
        header->width = width;
        header->height = height;
        header->compression = 0;
        header->imageSize = 0;
        bitmap = CreateDIBSection(memoryDC, format, 0, &pixels, 0, 0);
        if (!bitmap || !pixels)
            goto failed;
        previousBitmap = SelectObject(memoryDC, bitmap);
        SetStretchBltMode(memoryDC, 3);
    } else {
        stretch = 0;
    }
    videoState = 0;
    return 0;
failed:
    AviPlayerCloseDecoderAndTexture();
    return -21;
}

// 0x100195d0
int ShineAviPlayer::AviPlayerStartVideoClock(int sample) {
    if (sample >= 0)
        startSample = sample;
    startTicks = timeGetTime();
    startTime = AVIStreamSampleToTime(video, startSample);
    endTime = AVIStreamSampleToTime(video, AVIStreamStart(video) + AVIStreamLength(video));
    startSampleCopy = startSample;
    return 0;
}

// 0x10019630
int ShineAviPlayer::AviPlayerCloseDecoderAndTexture() {
    if (decoder) {
        AVIStreamGetFrameClose(decoder);
        decoder = 0;
    }
    if (texture) {
        (g_pIRender3D->*g_pIRender3D->methods->release)(texture);
        texture = 0;
    }
    return 0;
}

// 0x10019670
int ShineAviPlayer::AviPlayerPrepareAudio(void* callback) {
    audioStartTime = -1;
    if (!audio)
        return -10;
    if (waveOut)
        AviPlayerCloseAudio();
    AviStreamInfo info;
    AVIStreamInfoA(audio, &info, sizeof(info));
    // The original multiplies by sampleSize again when sizing the wave headers.
    samplesPerBlock = info.suggestedBufferSize * info.sampleSize;
    sampleSize = info.sampleSize;
    firstBlock = info.start;
    lastBlock = firstBlock + info.length / samplesPerBlock;
    initialFrames = info.initialFrames;
    if (initialFrames >= AUDIO_BUFFERS) {
        AviPlayerCloseAudio();
        return -11;
    }
    WaveFormat format;
    format.extraSize = 0;
    format.bits = sampleSize == 1 ? 8 : 16;
    int size;
    AVIStreamReadFormat(audio, 0, 0, &size);
    AVIStreamReadFormat(audio, 0, &format, &size);
    if (format.tag != WAVE_FORMAT_PCM) {
        AviPlayerCloseAudio();
        return -12;
    }
    sampleRate = format.sampleRate;
    bytesPerSecond = format.bytesPerSecond;
    if (waveOutOpen(&waveOut, -1, &format, (unsigned)callback, 0, CALLBACK_WINDOW)) {
        AviPlayerCloseAudio();
        return -13;
    }
    for (int i = 0; i < AUDIO_BUFFERS; ++i) {
        headers[i] = (WaveHeader*)AllocateAviObject(sizeof(WaveHeader) + samplesPerBlock * sampleSize);
        if (!headers[i])
            g_pEngineHost->ErrorFormatted("Not enough memory for audio buffer");
        headers[i]->length = samplesPerBlock * sampleSize;
        headers[i]->flags = 0;
        headers[i]->data = (unsigned char*)(headers[i] + 1);
        if (waveOutPrepareHeader(waveOut, headers[i], sizeof(WaveHeader))) {
            AviPlayerCloseAudio();
            return -14;
        }
    }
    return 0;
}

// 0x10019910
int ShineAviPlayer::AviPlayerCloseAudio() {
    audioStartTime = -1;
    for (int i = 0; i < AUDIO_BUFFERS; ++i) {
        if (headers[i]) {
            waveOutUnprepareHeader(waveOut, headers[i], sizeof(WaveHeader));
            EngineFreeIfNonNull(headers[i]);
            headers[i] = 0;
        }
    }
    if (waveOut) {
        waveOutClose(waveOut);
        waveOut = 0;
    }
    return 0;
}

// 0x10019980
int ShineAviPlayer::AviPlayerStartAudio(int start, int, int inBlocks) {
    if (paused) {
        AviPlayerResumeAudio();
        return 0;
    }
    int error = AviPlayerPrepareAudio(window);
    if (error)
        return error;
    if (inBlocks)
        nextBlock = start;
    else
        nextBlock = start / samplesPerBlock;
    audioStartTime = AVIStreamSampleToTime(audio, nextBlock * samplesPerBlock);
    waveOutPause(waveOut);
    readIndex = 0;
    writeIndex = 0;
    queued = 0;
    if (initialFrames > 7)
        AviPlayerReadAudioBlocks(initialFrames);
    else
        AviPlayerReadAudioBlocks(7);
    AviPlayerQueueAudioBlocks();
    waveOutRestart(waveOut);
    return 0;
}

// 0x10019a50
int ShineAviPlayer::AviPlayerStopAudio() {
    if (waveOut) {
        waveOutReset(waveOut);
        nextBlock -= queued;
        if (nextBlock < 0)
            nextBlock = 0;
        readIndex = 0;
        writeIndex = 0;
        queued = 0;
        AviPlayerCloseAudio();
        return 0;
    }
    return -10;
}

// 0x10019ab0
int ShineAviPlayer::AviPlayerResumeAudio() {
    if (!waveOut)
        return -10;
    waveOutRestart(waveOut);
    return 0;
}

// 0x10019ad0
int ShineAviPlayer::AviPlayerReadAudioBlocks(int count) {
    // A short read returns immediately, before the nextBlock adjustment.
    int i;
    for (i = 0; i < count && nextBlock <= lastBlock; ++i) {
        int bytes;
        if (AVIStreamRead(audio, (nextBlock + i) * samplesPerBlock, samplesPerBlock,
                          headers[readIndex]->data, samplesPerBlock * sampleSize, &bytes, 0)
            || bytes != samplesPerBlock * sampleSize)
            return i;
        readIndex = (readIndex + 1) % AUDIO_BUFFERS;
    }
    nextBlock += i;
    return i;
}

// 0x10019b70
int ShineAviPlayer::AviPlayerQueueAudioBlocks() {
    int i;
    for (i = 0; i < AUDIO_BUFFERS && queued < AUDIO_BUFFERS && writeIndex != readIndex; ++i) {
        waveOutWrite(waveOut, headers[writeIndex], sizeof(WaveHeader));
        ++queued;
        writeIndex = (writeIndex + 1) % AUDIO_BUFFERS;
    }
    return i;
}

// 0x10019be0
int ShineAviPlayer::AviPlayerOnAudioComplete() {
    if (audioStartTime < 0)
        return -1;
    AviPlayerReadAudioBlocks(1);
    --queued;
    AviPlayerQueueAudioBlocks();
    return 0;
}

// 0x10019c20
void AviPlayerDispatchAudioComplete() {
    if (g_active_avi_player)
        g_active_avi_player->AviPlayerOnAudioComplete();
}

// 0x10019c30
void CommandPlayAvi() {
    if (g_commandBuffer.CommandArgumentsGetCount() < 2 || g_nIs_dedicated_server)
        return;
    char path[128];
    g_pRealShineApp->BuildPath(g_commandBuffer.CommandArgumentsGetByIndex(1), g_szMovies_resource_path, path);
    g_active_avi_player = new ShineAviPlayer;
    if (g_active_avi_player->AviPlayerOpenFile(path)) {
        g_pEngineHost->PrintFormatted(3, "Can't play Video file '%s'\n", path);
        delete g_active_avi_player;
        g_active_avi_player = 0;
        return;
    }
    g_sound.SoundShutdownBackend();
    if (g_active_avi_player->AviPlayerOpenStreams(ghWnd)) {
        // The stream failure path also restores the configured sound backend.
        delete g_active_avi_player;
        g_active_avi_player = 0;
        g_sound.SoundInitializeConfiguredBackend();
        return;
    } else {
        if (g_commandBuffer.CommandArgumentsGetCount() >= 3 &&
            !_stricmp(g_commandBuffer.CommandArgumentsGetByIndex(2), "full"))
            g_active_avi_player->fullscreen = 1;
        else
            g_active_avi_player->fullscreen = 0;
        g_active_avi_player->AviPlayerStart();
        g_eKey_dest = 4;
        unsigned lo, hi;
        SHINE_READ_COUNTER(lo, hi)
        float last = (float)SHINE_COUNTER_SECONDS(lo, hi);
        while (g_eKey_dest == 4) {
            unsigned nextLo, nextHi;
            SHINE_READ_COUNTER(nextLo, nextHi)
            float now = (float)SHINE_COUNTER_SECONDS(nextLo, nextHi);
            if (now - last > 1.2) {
                last = now;
                WinMessage msg;
                if (PeekMessageA(&msg, 0, WM_KEYDOWN, MM_WOM_DONE, 1)) {
                    if (msg.message == WM_KEYDOWN) {
                        if (msg.wParam == VK_ESCAPE)
                            break;
                    } else if (msg.message == MM_WOM_DONE) {
                        AviPlayerDispatchAudioComplete();
                    }
                }
            }
            g_logScreen.RenderGameFrame(16);
        }
        UpdateUiStateAfterMovie();
    }
    delete g_active_avi_player;
    g_active_avi_player = 0;
    g_sound.SoundInitializeConfiguredBackend();
}
