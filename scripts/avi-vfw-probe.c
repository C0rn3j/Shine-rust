/* Standalone 32-bit VfW probe: no game or renderer hooks. */
#include <windows.h>
#include <vfw.h>
#include <stdio.h>

int main(int argc, char **argv)
{
    PAVIFILE file = NULL;
    PAVISTREAM stream = NULL;
    PGETFRAME decoder = NULL;
    LONG start, length, end_ms, sample;
    HRESULT hr;
    int offsets[] = {-80, -41, -40, -1, 0, 1, 40};
    unsigned int i;
    if (argc != 2) {
        fprintf(stderr, "usage: avi-vfw-probe.exe path-to-avi\n");
        return 2;
    }
    AVIFileInit();
    hr = AVIFileOpenA(&file, argv[1], OF_READ | OF_SHARE_DENY_WRITE, NULL);
    printf("open=%08lx\n", (unsigned long)hr);
    if (hr != 0) goto fail;
    hr = AVIFileGetStream(file, &stream, streamtypeVIDEO, 0);
    printf("stream=%08lx\n", (unsigned long)hr);
    if (hr != 0) goto fail;
    start = AVIStreamStart(stream);
    length = AVIStreamLength(stream);
    end_ms = AVIStreamSampleToTime(stream, start + length);
    printf("start=%ld length=%ld end_ms=%ld\n", start, length, end_ms);
    decoder = AVIStreamGetFrameOpen(stream, NULL);
    printf("decoder=%p\n", decoder);
    if (!decoder) goto fail;
    for (i = 0; i < sizeof(offsets) / sizeof(offsets[0]); ++i) {
        LONG ms = end_ms + offsets[i];
        BITMAPINFOHEADER *frame;
        sample = AVIStreamTimeToSample(stream, ms);
        frame = AVIStreamGetFrame(decoder, sample);
        printf("ms=%ld sample=%ld frame=%p", ms, sample, frame);
        if (frame)
            printf(" size=%lu width=%ld height=%ld bitcount=%u",
                   (unsigned long)frame->biSize, frame->biWidth,
                   frame->biHeight, frame->biBitCount);
        putchar('\n');
    }
    AVIStreamGetFrameClose(decoder);
    AVIStreamRelease(stream);
    AVIFileRelease(file);
    AVIFileExit();
    return 0;
fail:
    if (decoder) AVIStreamGetFrameClose(decoder);
    if (stream) AVIStreamRelease(stream);
    if (file) AVIFileRelease(file);
    AVIFileExit();
    return 1;
}
