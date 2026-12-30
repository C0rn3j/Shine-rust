struct Pixel {
    unsigned int argb;
    Pixel() : argb(0xff000000) {}
};

Pixel g_pixels[0x4000];
