#include "cd_audio.h"
#include "commands.h"
#include "console_variables.h"
#include "static_arrays.h"

struct MciStatus {
    void* callback;
    unsigned result, item, track;
};

struct MciPlay {
    void* callback;
    unsigned from, to;
};

struct MciOpen {
    void* callback;
    unsigned deviceId;
    const char *deviceType, *elementName, *alias;
};

struct MciSet {
    void* callback;
    unsigned timeFormat, audio;
};

// WinMM's 32-bit ANSI mixer records.
struct MixerCaps {
    unsigned short manufacturer, product;
    unsigned version;
    char name[32];
    unsigned support, destinations;
};

struct MixerLine {
    unsigned size, destination, source, lineId, flags, user, component, channels, connections, controls;
    char shortName[16], name[64];
    struct {
        unsigned type, deviceId;
        unsigned short manufacturer, product;
        unsigned version;
        char name[32];
    } target;
};

struct MixerControl {
    unsigned size, controlId, type, flags, multipleItems;
    char shortName[16], name[64];
    unsigned bounds[6];
    unsigned steps, metrics[5];
};

struct MixerLineControls {
    unsigned size, lineId, controlId, count, controlSize;
    MixerControl* controls;
};

struct MixerDetails {
    unsigned size, controlId, channels, multipleItems, detailSize;
    unsigned* values;
};

typedef char CheckMixerLineSize[sizeof(MixerLine) == 0xa8 ? 1 : -1];
typedef char CheckMixerControlSize[sizeof(MixerControl) == 0x94 ? 1 : -1];

enum {
    MCI_OPEN = 0x803, MCI_CLOSE = 0x804, MCI_PLAY = 0x806, MCI_STOP = 0x808,
    MCI_PAUSE = 0x809, MCI_SET = 0x80d, MCI_STATUS = 0x814,
    MCI_NOTIFY = 1, MCI_WAIT = 2, MCI_FROM = 4, MCI_TO = 8, MCI_TRACK = 0x10,
    MCI_STATUS_ITEM = 0x100, MCI_STATUS_LENGTH = 1, MCI_STATUS_NUMBER_OF_TRACKS = 3,
    MCI_STATUS_READY = 7, MCI_CDA_STATUS_TYPE_TRACK = 0x4001, MCI_CDA_TRACK_AUDIO = 0x440,
    MCI_SET_DOOR_OPEN = 0x100, MCI_SET_DOOR_CLOSED = 0x200,
    MCI_SET_TIME_FORMAT = 0x400, MCI_FORMAT_TMSF = 10,
    MCI_OPEN_TYPE = 0x2000, MCI_OPEN_SHAREABLE = 0x100,
    MCI_NOTIFY_SUCCESSFUL = 1, MCI_NOTIFY_SUPERSEDED = 2, MCI_NOTIFY_ABORTED = 4,
    MCI_NOTIFY_FAILURE = 8,
    CALLBACK_WINDOW = 0x10000, MIXER_DEST_SPEAKERS = 4, MIXER_SRC_COMPACTDISC = 0x1005,
    MIXER_GETLINE_DESTINATION = 0, MIXER_GETLINE_SOURCE = 1, MIXER_GETLINE_LINEID = 2,
    MIXER_GETCONTROLS_ALL = 0, MIXER_GETCONTROLS_ONEBYID = 1,
    MIXER_CONTROL_VOLUME = 0x50030001, MIXER_CONTROL_UNIFORM = 1, MIXER_CONTROL_MULTIPLE = 2
};

static const unsigned MIXER_LINE_SOURCE = 0x80000000;
static const unsigned MIXER_CONTROL_DISABLED = 0x80000000;
static const unsigned MIXER_CLASS_MASK = 0xf0000000;
static const unsigned MIXER_CLASS_FADER = 0x50000000;

extern "C" {
extern void* ghWnd;
extern ShineEngineHost* g_pEngineHost;
extern NetworkCvar g_cvar_s_CDVolume;
int __cdecl CommandLineFindArgument(char*);
void __cdecl StatusPrintToLocalConsole(char*, ...);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl atoi(const char*);
__declspec(dllimport) unsigned __stdcall mciSendCommandA(unsigned, unsigned, unsigned, void*);
__declspec(dllimport) unsigned __stdcall mixerGetNumDevs();
__declspec(dllimport) unsigned __stdcall mixerOpen(void**, unsigned, void*, unsigned, unsigned);
__declspec(dllimport) unsigned __stdcall mixerClose(void*);
__declspec(dllimport) unsigned __stdcall mixerGetDevCapsA(unsigned, MixerCaps*, unsigned);
__declspec(dllimport) unsigned __stdcall mixerGetLineInfoA(void*, MixerLine*, unsigned);
__declspec(dllimport) unsigned __stdcall mixerGetLineControlsA(void*, MixerLineControls*, unsigned);
__declspec(dllimport) unsigned __stdcall mixerGetControlDetailsA(void*, MixerDetails*, unsigned);
__declspec(dllimport) unsigned __stdcall mixerSetControlDetails(void*, MixerDetails*, unsigned);

int g_cdMixerAvailable;
unsigned* g_cdMixerValues;
unsigned g_cdMixerItems;
int g_cdMixerPage, g_cdMixerRange;
unsigned g_cdMixerControlId;
float g_cdMixerOriginalVolume;
MixerControl g_cdMixerControl;
MixerLine g_cdMixerLine;
void* g_cdMixer;
int g_cdMixerChecked;
}

CMciCdAudio g_cdAudio;

int MixerSetCdVolume(float volume);
void* MixerOpenDeviceReplacingHandle(void* window, void* oldMixer, unsigned device);
int MixerFindCdAudioSourceLine(void* window);
int MixerFindCdVolumeControl();
float MixerGetCdVolume();

// 0x1012bfd0
void CMciCdAudio::MciOpenDiscTray() {
    unsigned error = mciSendCommandA(deviceId, MCI_SET, MCI_SET_DOOR_OPEN, 0);
    if (error)
        g_pEngineHost->PrintFormatted(3, "MCI_SET_DOOR_OPEN failed (%i)\n", error);
}

// 0x1012c010
void CMciCdAudio::MciCloseDiscTray() {
    unsigned error = mciSendCommandA(deviceId, MCI_SET, MCI_SET_DOOR_CLOSED, 0);
    if (error)
        g_pEngineHost->PrintFormatted(3, "MCI_SET_DOOR_CLOSED failed (%i)\n", error);
}

// 0x1012c050
int CMciCdAudio::MciQueryDiscAndTrackCount() {
    MciStatus status;
    discValid = 0;
    status.item = MCI_STATUS_READY;
    if (mciSendCommandA(deviceId, MCI_STATUS, MCI_STATUS_ITEM | MCI_WAIT, &status)) {
        g_pEngineHost->PrintFormatted(3, "CDAudio: drive ready test - get status failed\n");
        return -1;
    }
    if (!status.result) {
        g_pEngineHost->PrintFormatted(3, "CDAudio: drive not ready\n");
        return -1;
    }
    status.item = MCI_STATUS_NUMBER_OF_TRACKS;
    if (mciSendCommandA(deviceId, MCI_STATUS, MCI_STATUS_ITEM | MCI_WAIT, &status)) {
        g_pEngineHost->PrintFormatted(3, "CDAudio: get tracks - status failed\n");
        return -1;
    }
    if (status.result < 1) {
        g_pEngineHost->PrintFormatted(3, "CDAudio: no music tracks\n");
        return -1;
    }
    discValid = 1;
    maxTrack = (unsigned char)status.result;
    return 0;
}

// 0x1012c150
void CMciCdAudio::MciPlayAudioTrack(unsigned char track, int loop) {
    if (!enabled)
        return;
    if (!discValid) {
        MciQueryDiscAndTrackCount();
        if (!discValid)
            return;
    }
    // The original checks the mapped track only after indexing the table.
    track = remap[track];
    if (track < 1 || track > maxTrack) {
        g_pEngineHost->PrintFormatted(3, "CDAudio: Bad track number %u.\n", track);
        return;
    }
    MciStatus status;
    status.item = MCI_CDA_STATUS_TYPE_TRACK;
    status.track = track;
    unsigned error = mciSendCommandA(deviceId, MCI_STATUS, MCI_STATUS_ITEM | MCI_WAIT | MCI_TRACK, &status);
    if (error) {
        g_pEngineHost->PrintFormatted(3, "MCI_STATUS failed (%i)\n", error);
        return;
    }
    if (status.result != MCI_CDA_TRACK_AUDIO) {
        g_pEngineHost->PrintFormatted(3, "CDAudio: track %i is not audio\n", track);
        return;
    }
    status.item = MCI_STATUS_LENGTH;
    status.track = track;
    error = mciSendCommandA(deviceId, MCI_STATUS, MCI_STATUS_ITEM | MCI_WAIT | MCI_TRACK, &status);
    if (error) {
        g_pEngineHost->PrintFormatted(3, "MCI_STATUS failed (%i)\n", error);
        return;
    }
    if (playing) {
        if (currentTrack == track)
            return;
        MciStopPlayback();
    }
    MciPlay play;
    play.from = track;
    play.to = (status.result << 8) | track;
    play.callback = ghWnd;
    error = mciSendCommandA(deviceId, MCI_PLAY, MCI_NOTIFY | MCI_FROM | MCI_TO, &play);
    if (error) {
        g_pEngineHost->PrintFormatted(3, "CDAudio: MCI_PLAY failed (%i)\n", error);
        return;
    }
    currentTrack = track;
    looping = loop;
    playing = 1;
    if (volume == 0.0)
        MciPausePlayback();
}

// 0x1012c340
void CMciCdAudio::MciStopPlayback() {
    if (!enabled || !playing)
        return;
    unsigned error = mciSendCommandA(deviceId, MCI_STOP, 0, 0);
    if (error)
        g_pEngineHost->PrintFormatted(3, "MCI_STOP failed (%i)", error);
    wasPlaying = 0;
    playing = 0;
}

// 0x1012c3a0
void CMciCdAudio::MciPausePlayback() {
    if (!enabled || !playing)
        return;
    void* callback = ghWnd;
    unsigned error = mciSendCommandA(deviceId, MCI_PAUSE, 0, &callback);
    if (error)
        g_pEngineHost->PrintFormatted(3, "MCI_PAUSE failed (%i)\n", error);
    wasPlaying = playing;
    playing = 0;
}

// 0x1012c400
void CMciCdAudio::MciResumePlayback() {
    if (!enabled || !discValid || !wasPlaying)
        return;
    MciPlay play;
    play.from = currentTrack;
    play.to = (unsigned char)(currentTrack + 1);
    play.callback = ghWnd;
    // Omitting MCI_FROM resumes from the current position.
    unsigned error = mciSendCommandA(deviceId, MCI_PLAY, MCI_NOTIFY | MCI_TO, &play);
    if (error) {
        g_pEngineHost->PrintFormatted(3, "CDAudio: MCI_PLAY failed (%i)\n", error);
        return;
    }
    playing = 1;
}

// 0x1012c490
void MciCdConsoleCommand() {
    if (g_commandBuffer.CommandArgumentsGetCount() < 2) {
        StatusPrintToLocalConsole("\nUsage: cd command\n\n");
        StatusPrintToLocalConsole("  \\b0/255/255|Commands:\n");
        StatusPrintToLocalConsole("on\n");
        StatusPrintToLocalConsole("off\n");
        StatusPrintToLocalConsole("reset\n");
        StatusPrintToLocalConsole("remap [#...]\n");
        StatusPrintToLocalConsole("close\n");
        StatusPrintToLocalConsole("play #track\n");
        StatusPrintToLocalConsole("loop #track\n");
        StatusPrintToLocalConsole("stop\n");
        StatusPrintToLocalConsole("pause\n");
        StatusPrintToLocalConsole("resume\n");
        StatusPrintToLocalConsole("eject\n");
        StatusPrintToLocalConsole("info\n\n");
        return;
    }
    char* command = g_commandBuffer.CommandArgumentsGetByIndex(1);
    if (!_stricmp(command, "on")) {
        g_cdAudio.enabled = 1;
        return;
    }
    if (!_stricmp(command, "off")) {
        if (g_cdAudio.playing)
            g_cdAudio.MciStopPlayback();
        g_cdAudio.enabled = 0;
        return;
    }
    if (!_stricmp(command, "reset")) {
        g_cdAudio.enabled = 1;
        if (g_cdAudio.playing)
            g_cdAudio.MciStopPlayback();
        for (int i = 0; i < 100; ++i)
            g_cdAudio.remap[i] = (unsigned char)i;
        g_cdAudio.MciQueryDiscAndTrackCount();
        return;
    }
    if (!_stricmp(command, "remap")) {
        int count = g_commandBuffer.CommandArgumentsGetCount() - 2;
        if (count <= 0) {
            for (int i = 1; i < 100; ++i)
                if (g_cdAudio.remap[i] != i)
                    g_pEngineHost->PrintFormatted(5, "  %u -> %u\n", i, g_cdAudio.remap[i]);
            return;
        }
        // The command uses the argument count without clamping it to the table size.
        for (int i = 1; i <= count; ++i)
            g_cdAudio.remap[i] = (unsigned char)atoi(g_commandBuffer.CommandArgumentsGetByIndex(i + 1));
        return;
    }
    if (!_stricmp(command, "close")) {
        g_cdAudio.MciCloseDiscTray();
        return;
    }
    if (!g_cdAudio.discValid) {
        g_cdAudio.MciQueryDiscAndTrackCount();
        if (!g_cdAudio.discValid) {
            g_pEngineHost->PrintFormatted(5, "No CD in player.\n");
            return;
        }
    }
    if (!_stricmp(command, "play")) {
        g_cdAudio.MciPlayAudioTrack((unsigned char)atoi(g_commandBuffer.CommandArgumentsGetByIndex(2)), 0);
        return;
    }
    if (!_stricmp(command, "loop")) {
        g_cdAudio.MciPlayAudioTrack((unsigned char)atoi(g_commandBuffer.CommandArgumentsGetByIndex(2)), 1);
        return;
    }
    if (!_stricmp(command, "stop")) {
        g_cdAudio.MciStopPlayback();
        return;
    }
    if (!_stricmp(command, "pause")) {
        g_cdAudio.MciPausePlayback();
        return;
    }
    if (!_stricmp(command, "resume")) {
        g_cdAudio.MciResumePlayback();
        return;
    }
    if (!_stricmp(command, "eject")) {
        if (g_cdAudio.playing)
            g_cdAudio.MciStopPlayback();
        g_cdAudio.MciOpenDiscTray();
        g_cdAudio.discValid = 0;
        return;
    }
    if (!_stricmp(command, "info")) {
        g_pEngineHost->PrintFormatted(5, "%u tracks\n", g_cdAudio.maxTrack);
        if (g_cdAudio.playing)
            g_pEngineHost->PrintFormatted(5, "Currently %s track %u\n",
                g_cdAudio.looping ? "looping" : "playing", g_cdAudio.currentTrack);
        else if (g_cdAudio.wasPlaying)
            g_pEngineHost->PrintFormatted(5, "Paused %s track %u\n",
                g_cdAudio.looping ? "looping" : "playing", g_cdAudio.currentTrack);
        g_pEngineHost->PrintFormatted(5, "Volume is %f\n", g_cdAudio.volume);
    }
}

// 0x1012c880
int MciHandlePlaybackNotification(void*, unsigned, unsigned event, long device) {
    if ((unsigned)device != g_cdAudio.deviceId)
        return 1;
    switch (event) {
    case MCI_NOTIFY_SUCCESSFUL:
        if (g_cdAudio.playing) {
            g_cdAudio.playing = 0;
            // Looping feeds the already mapped track back through the remap table.
            if (g_cdAudio.looping)
                g_cdAudio.MciPlayAudioTrack(g_cdAudio.currentTrack, 1);
        }
        break;
    case MCI_NOTIFY_ABORTED:
    case MCI_NOTIFY_SUPERSEDED:
        break;
    case MCI_NOTIFY_FAILURE:
        g_pEngineHost->PrintFormatted(3, "MCI_NOTIFY_FAILURE\n");
        g_cdAudio.MciStopPlayback();
        g_cdAudio.discValid = 0;
        break;
    default:
        g_pEngineHost->PrintFormatted(3, "Unexpected MM_MCINOTIFY type (%i)\n", event);
        return 1;
    }
    return 0;
}

// 0x1012c940
void CMciCdAudio::MciUpdateVolumeAndPlayback() {
    if (!enabled || g_cvar_s_CDVolume.numericValue == volume)
        return;
    if (g_cvar_s_CDVolume.numericValue != 0.0f) {
        if (volume == 0.0f)
            MciResumePlayback();
    } else if (volume != 0.0f) {
        MciPausePlayback();
    }
    float newVolume = g_cvar_s_CDVolume.numericValue;
    volume = newVolume;
    if (g_cdMixerAvailable) {
        if (volume < 0.0) {
            g_cvar_s_CDVolume.ConsoleVariableSetFloatValue(g_cdMixerOriginalVolume);
            newVolume = g_cvar_s_CDVolume.numericValue;
            volume = newVolume;
        }
        MixerSetCdVolume(volume);
    }
}

// 0x1012ca00
int MixerSetCdVolume(float volume) {
    MixerDetails details;
    details.size = sizeof(details);
    details.controlId = g_cdMixerControl.controlId;
    details.channels = 1;
    details.multipleItems = g_cdMixerControl.multipleItems;
    details.detailSize = sizeof(unsigned);
    details.values = g_cdMixerValues;
    if (mixerGetControlDetailsA(g_cdMixer, &details, 0))
        return 0;
    g_cdMixerValues[0] = (unsigned)(volume * 65535.0f);
    return mixerSetControlDetails(g_cdMixer, &details, 0) == 0;
}

// 0x1012ca90
int CMciCdAudio::MciInitializeCdAudio() {
    if (CommandLineFindArgument("-nocdaudio"))
        return -1;
    volume = -2.0f;
    MciOpen open;
    open.deviceType = "cdaudio";
    maxTrack = 0;
    unsigned error = mciSendCommandA(0, MCI_OPEN, MCI_OPEN_TYPE | MCI_OPEN_SHAREABLE, &open);
    if (error) {
        g_pEngineHost->PrintFormatted(3, "CCDAudio::mfInit: MCI_OPEN failed (%i)\n", error);
        return -1;
    }
    deviceId = open.deviceId;
    MciSet set;
    set.timeFormat = MCI_FORMAT_TMSF;
    error = mciSendCommandA(deviceId, MCI_SET, MCI_SET_TIME_FORMAT, &set);
    if (error) {
        g_pEngineHost->PrintFormatted(3, "MCI_SET_TIME_FORMAT failed (%i)\n", error);
        mciSendCommandA(deviceId, MCI_CLOSE, 0, 0);
        return -1;
    }
    for (int i = 0; i < 100; ++i)
        remap[i] = (unsigned char)i;
    initialized = 1;
    enabled = 1;
    if (MciQueryDiscAndTrackCount()) {
        g_pEngineHost->PrintFormatted(3, "CCDAudio::mfInit: No CD in player.\n");
        discValid = 0;
        enabled = 0;
    }
    g_commandBuffer.CommandRegister("cd", MciCdConsoleCommand);
    if (!g_cdMixerChecked) {
        g_cdMixerChecked = 1;
        if (mixerGetNumDevs()) {
            g_cdMixer = MixerOpenDeviceReplacingHandle(ghWnd, 0, 0);
            if (MixerFindCdAudioSourceLine(ghWnd) && MixerFindCdVolumeControl()) {
                g_cdMixerAvailable = 1;
                g_cdMixerOriginalVolume = MixerGetCdVolume();
            }
        }
        if (g_cdMixerAvailable)
            g_pEngineHost->PrintFormatted(4, "  CD Audio volume control is initialized.\n");
        else
            g_pEngineHost->PrintFormatted(3, "  CD Audio volume control not supported.\n");
    }
    g_pEngineHost->PrintFormatted(4, "  CD Audio Initialized.\n");
    return 0;
}

// 0x1012cc60
void* MixerOpenDeviceReplacingHandle(void* window, void* oldMixer, unsigned device) {
    MixerCaps caps;
    void* newMixer;
    if (mixerGetDevCapsA(device, &caps, sizeof(caps)))
        return oldMixer;
    if (mixerOpen(&newMixer, device, window, 0, CALLBACK_WINDOW))
        return oldMixer;
    if (oldMixer)
        mixerClose(oldMixer);
    return newMixer;
}

// 0x1012ccc0
int MixerFindCdAudioSourceLine(void*) {
    MixerCaps caps;
    MixerLine line;
    if (mixerGetDevCapsA((unsigned)g_cdMixer, &caps, sizeof(caps)))
        caps.destinations = 0;
    unsigned dest;
    for (dest = 0; dest < caps.destinations; ++dest) {
        line.size = sizeof(line);
        line.destination = dest;
        if (mixerGetLineInfoA(g_cdMixer, &line, MIXER_GETLINE_DESTINATION) || (line.flags & MIXER_LINE_SOURCE) ||
                line.component != MIXER_DEST_SPEAKERS)
            continue;
        unsigned sources = line.connections;
        unsigned source;
        for (source = 0; source < sources; ++source) {
            line.size = sizeof(line);
            line.destination = dest;
            line.source = source;
            if (!mixerGetLineInfoA(g_cdMixer, &line, MIXER_GETLINE_SOURCE) && (line.flags & MIXER_LINE_SOURCE) &&
                    line.component == MIXER_SRC_COMPACTDISC)
                break;
        }
        if (source != sources)
            break;
    }
    if (dest == caps.destinations)
        return 0;
    g_cdMixerLine = line;
    return 1;
}

static inline void* MixerAllocate(unsigned size) {
    if (!size)
        return 0;
    return g_pMemoryAllocator->Allocate(size, (unsigned)"malloc");
}

// 0x1012cdc0
int MixerFindCdVolumeControl() {
    if (mixerGetLineInfoA(g_cdMixer, &g_cdMixerLine, MIXER_GETLINE_LINEID))
        return 0;
    if (!g_cdMixerLine.controls)
        return 0;
    MixerControl* controls = (MixerControl*)MixerAllocate(g_cdMixerLine.controls * sizeof(MixerControl));
    if (!controls)
        return 0;
    MixerLineControls query;
    query.size = sizeof(query);
    query.lineId = g_cdMixerLine.lineId;
    query.count = g_cdMixerLine.controls;
    query.controlSize = sizeof(MixerControl);
    query.controls = controls;
    if (mixerGetLineControlsA(g_cdMixer, &query, MIXER_GETCONTROLS_ALL)) {
        g_pMemoryAllocator->Free(controls);
        return 0;
    }
    unsigned i;
    for (i = 0; i < query.count; ++i)
        if (controls[i].type == MIXER_CONTROL_VOLUME)
            break;
    if (i == query.count) {
        g_pMemoryAllocator->Free(controls);
        return 0;
    }
    g_cdMixerControl = controls[i];
    g_pMemoryAllocator->Free(controls);
    query.size = sizeof(query);
    query.controlId = g_cdMixerControl.controlId;
    query.controlSize = sizeof(MixerControl);
    query.controls = &g_cdMixerControl;
    if (mixerGetLineControlsA(g_cdMixer, &query, MIXER_GETCONTROLS_ONEBYID))
        return 0;
    if (g_cdMixerControl.flags & MIXER_CONTROL_DISABLED)
        return 0;
    g_cdMixerControlId = g_cdMixerControl.controlId;
    if ((g_cdMixerControl.type & MIXER_CLASS_MASK) != MIXER_CLASS_FADER)
        return 0;
    unsigned channels = g_cdMixerLine.channels;
    if (g_cdMixerControl.flags & MIXER_CONTROL_UNIFORM)
        channels = 1;
    g_cdMixerItems = 1;
    if (g_cdMixerControl.flags & MIXER_CONTROL_MULTIPLE) {
        g_cdMixerItems = g_cdMixerControl.multipleItems;
        if (!g_cdMixerItems)
            return 0;
    }
    unsigned range = g_cdMixerControl.steps - 1;
    g_cdMixerRange = range > 32767 ? 32767 : range;
    g_cdMixerPage = g_cdMixerRange / 10;
    if (!g_cdMixerPage)
        g_cdMixerPage = 1;
    g_cdMixerValues = (unsigned*)MixerAllocate(channels * g_cdMixerItems * sizeof(unsigned));
    return g_cdMixerValues != 0;
}

// 0x1012d000
float MixerGetCdVolume() {
    MixerDetails details;
    details.size = sizeof(details);
    details.controlId = g_cdMixerControl.controlId;
    details.channels = 1;
    details.multipleItems = g_cdMixerControl.multipleItems;
    details.detailSize = sizeof(unsigned);
    details.values = g_cdMixerValues;
    if (mixerGetControlDetailsA(g_cdMixer, &details, 0))
        return 0.0f;
    return g_cdMixerValues[0] * (1.0f / 65535.0f);
}

// 0x1012d080
void CMciCdAudio::MciShutdownCdAudio() {
    if (!initialized)
        return;
    MciStopPlayback();
    if (mciSendCommandA(deviceId, MCI_CLOSE, MCI_WAIT, 0))
        g_pEngineHost->PrintFormatted(3, "CCDAudio::mfShutdown: MCI_CLOSE failed\n");
    if (g_cdMixerAvailable)
        MixerSetCdVolume(g_cdMixerOriginalVolume);
}
