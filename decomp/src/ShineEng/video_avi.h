#ifndef SHINE_VIDEO_AVI_H
#define SHINE_VIDEO_AVI_H

#ifndef SHINE_WIN_RECT_DEFINED
#define SHINE_WIN_RECT_DEFINED
struct WinRect { int left, top, right, bottom; };
#endif
struct AviStreamInfo {
    unsigned type, handler, flags, caps;
    unsigned short priority, language;
    unsigned scale, rate, start, length, initialFrames, suggestedBufferSize, quality, sampleSize;
    WinRect frame;
    unsigned editCount, formatChangeCount;
    char name[64];
};

struct AviCompressOptions {
    unsigned type, handler, keyFrameEvery, quality, bytesPerSecond, flags;
    void* format;
    unsigned formatSize;
    void* parameters;
    unsigned parameterSize, interleaveEvery;
};

struct AviBitmapHeader {
    unsigned size;
    int width, height;
    unsigned short planes, bits;
    unsigned compression, imageSize;
    int xPixelsPerMeter, yPixelsPerMeter;
    unsigned colorsUsed, importantColors;
};

struct CAviRecorder {
    int frameCount, state;
    AviStreamInfo info;
    void *file, *video, *compressed;
    AviCompressOptions options;

    CAviRecorder();
    virtual ~CAviRecorder();
    bool AviRecorderInitializeLibrary();
    bool AviRecorderOpenCompressedStream(const char*, unsigned, AviBitmapHeader*);
    bool AviRecorderWriteVideoFrame(AviBitmapHeader*);
    void AviRecorderCloseAndExitLibrary();
};

struct WaveHeader;
struct ShineAviPlayer {
    void *decoder, *file, *video, *audio, *window;
    int playing, paused;
    float rate, originalRate;
    unsigned timerPeriod;
    int startTicks, endTime, startTime, startSampleCopy;
    int videoState, sourceBits, width, height, formatSize, stretch;
    void *bitmap, *pixels, *previousBitmap, *screenDC, *memoryDC;
    int startSample, previousSample, unknown6c[2], firstSample, lastSample;
    void* texture;
    int fullscreen;
    void* waveOut;
    int audioStartTime, firstBlock, lastBlock, initialFrames;
    unsigned sampleRate, bytesPerSecond;
    int sampleSize, samplesPerBlock, nextBlock;
    WaveHeader* headers[64];
    int readIndex, writeIndex, queued;

    ShineAviPlayer();
    ~ShineAviPlayer();
    int AviPlayerOpenFile(const char*);
    int AviPlayerCloseFile();
    int AviPlayerOpenStreams(void*);
    int AviPlayerCloseStreams();
    int AviPlayerStart();
    int AviPlayerStop();
    int CAviPlay_mfMovieUpdate();
    int AviPlayerInvalidateVideoClock();
    int AviPlayerPrepareVideo();
    int AviPlayerStartVideoClock(int);
    int AviPlayerCloseDecoderAndTexture();
    int AviPlayerPrepareAudio(void*);
    int AviPlayerCloseAudio();
    int AviPlayerStartAudio(int, int, int);
    int AviPlayerStopAudio();
    int AviPlayerResumeAudio();
    int AviPlayerReadAudioBlocks(int);
    int AviPlayerQueueAudioBlocks();
    int AviPlayerOnAudioComplete();
};

extern ShineAviPlayer* g_active_avi_player;
void AviPlayerDispatchAudioComplete();
void CommandPlayAvi();

#endif
