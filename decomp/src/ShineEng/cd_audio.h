#ifndef SHINE_ENGINE_CD_AUDIO_H
#define SHINE_ENGINE_CD_AUDIO_H

struct CMciCdAudio {
    int discValid, playing, wasPlaying, initialized, enabled, looping;
    float volume;
    unsigned char remap[100];
    unsigned char unknown80, currentTrack, maxTrack, unknown83;
    unsigned deviceId;

    void MciOpenDiscTray();
    void MciCloseDiscTray();
    int MciQueryDiscAndTrackCount();
    void MciPlayAudioTrack(unsigned char track, int loop);
    void MciStopPlayback();
    void MciPausePlayback();
    void MciResumePlayback();
    void MciUpdateVolumeAndPlayback();
    int MciInitializeCdAudio();
    void MciShutdownCdAudio();
};

typedef char CheckMciCdAudioSize[sizeof(CMciCdAudio) == 0x88 ? 1 : -1];
extern CMciCdAudio g_cdAudio;
int __cdecl MciHandlePlaybackNotification(void* window, unsigned message, unsigned event, long device);

#endif
