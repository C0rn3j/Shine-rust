#include "ogl_targa.h"

extern "C" {
int g_targaBlue, g_targaRed, g_targaIndex, g_targaGreen, g_targaAlpha;
int g_targaRle, g_targaMapped, g_targaRemaining, g_targaRepeat;
}

void __cdecl ReadTargaHeader(uchar** cursor, OGLTargaHeaderDecoded* h) {
    h->id_length = ReadByteAdvanceCursor(cursor);
    h->color_map_type = ReadByteAdvanceCursor(cursor);
    h->image_type = ReadByteAdvanceCursor(cursor);
    h->color_map_origin[0] = ReadByteAdvanceCursor(cursor);
    h->color_map_origin[1] = ReadByteAdvanceCursor(cursor);
    h->color_map_length[0] = ReadByteAdvanceCursor(cursor);
    h->color_map_length[1] = ReadByteAdvanceCursor(cursor);
    h->color_map_depth = ReadByteAdvanceCursor(cursor);
    h->x_origin[0] = ReadByteAdvanceCursor(cursor);
    h->x_origin[1] = ReadByteAdvanceCursor(cursor);
    h->y_origin[0] = ReadByteAdvanceCursor(cursor);
    h->y_origin[1] = ReadByteAdvanceCursor(cursor);
    h->width[0] = ReadByteAdvanceCursor(cursor);
    h->width[1] = ReadByteAdvanceCursor(cursor);
    h->height[0] = ReadByteAdvanceCursor(cursor);
    h->height[1] = ReadByteAdvanceCursor(cursor);
    h->pixel_depth = ReadByteAdvanceCursor(cursor);
    uchar descriptor = ReadByteAdvanceCursor(cursor);
    h->attribute_bits = descriptor & 15;
    h->right_to_left = (descriptor >> 4) & 1;
    h->top_origin = (descriptor >> 5) & 1;
    h->interleave_mode = descriptor >> 6;
    if (h->id_length) *cursor += h->id_length;
}

void __cdecl ReadTargaPaletteColor(uchar** cursor, uint* color, int bits) {
    uchar r, g, b, low, high;
    switch (bits) {
    case 8:
        r = g = b = ReadByteAdvanceCursor(cursor);
        break;
    case 15: case 16:
        low = ReadByteAdvanceCursor(cursor);
        high = ReadByteAdvanceCursor(cursor);
        r = (high >> 2) & 31;
        g = ((high & 3) << 3) + (low >> 5);
        b = low & 31;
        break;
    case 24: case 32:
        b = ReadByteAdvanceCursor(cursor);
        g = ReadByteAdvanceCursor(cursor);
        r = ReadByteAdvanceCursor(cursor);
        if (bits == 32) ReadByteAdvanceCursor(cursor);
        break;
    default:
        return;
    }
    ((uchar*)color)[0] = r;
    ((uchar*)color)[1] = g;
    ((uchar*)color)[2] = b;
}

void __cdecl ReadTargaPixel(uchar** cursor, uint* pixel, int bits) {
    uchar low, high;
    g_targaAlpha = 255;
    if (g_targaRle) {
        if (g_targaRemaining == 0) {
            uchar packet = ReadByteAdvanceCursor(cursor);
            g_targaRepeat = packet & 128;
            if (!g_targaRepeat) g_targaRemaining = packet + 1;
            else g_targaRemaining = packet - 127;
            --g_targaRemaining;
        } else {
            --g_targaRemaining;
            if (g_targaRepeat) goto emit;
        }
    }
    switch (bits) {
    case 8:
        g_targaRed = g_targaIndex = ReadByteAdvanceCursor(cursor);
        g_targaGreen = g_targaBlue = g_targaIndex;
        break;
    case 15: case 16:
        low = ReadByteAdvanceCursor(cursor);
        high = ReadByteAdvanceCursor(cursor);
        g_targaIndex = (high << 8) + low;
        g_targaRed = (high >> 2) & 31;
        g_targaGreen = ((high & 3) << 3) + (low >> 5);
        g_targaBlue = low & 31;
        break;
    case 24: case 32:
        g_targaBlue = ReadByteAdvanceCursor(cursor);
        g_targaGreen = ReadByteAdvanceCursor(cursor);
        g_targaRed = ReadByteAdvanceCursor(cursor);
        if (bits == 32) g_targaAlpha = ReadByteAdvanceCursor(cursor);
        g_targaIndex = 0;
        break;
    default:
        return;
    }
emit:
    if (g_targaMapped) {
        *pixel = g_aDefault_opaque_black_image.pixels[g_targaIndex];
    } else {
        ((uchar*)pixel)[0] = (uchar)g_targaRed;
        ((uchar*)pixel)[1] = (uchar)g_targaGreen;
        ((uchar*)pixel)[2] = (uchar)g_targaBlue;
        ((uchar*)pixel)[3] = (uchar)g_targaAlpha;
    }
}

uchar __cdecl ReadByteAdvanceCursor(uchar** cursor) {
    return *(*cursor)++;
}

OGLTargaImage::OGLTargaImage(uchar* data, int length) {
    OGLTargaHeaderDecoded h;
    ReadTargaHeader(&data, &h);
    int rows = (h.height[1] << 8) + h.height[0];
    int w = (h.width[1] << 8) + h.width[0];
    format = 2;
    switch (h.image_type) {
    case 1: case 2: case 3: case 9: case 10: case 11:
        break;
    default:
        SetImageLoaderStatus(3, "Unknown Targa image type");
        return;
    }
    if (h.image_type != 1 && h.image_type != 9 && h.image_type != 32 && h.image_type != 33) {
        g_targaMapped = 0;
        switch (h.pixel_depth) {
        case 8: case 15: case 16: case 24: case 32:
            break;
        default:
            SetImageLoaderStatus(3, "Unknown pixel size");
            return;
        }
    } else {
        if (h.color_map_type != 1) {
            SetImageLoaderStatus(3, "Mapped image with bad color map type");
            return;
        }
        g_targaMapped = 1;
        switch (h.color_map_depth) {
        case 8: case 15: case 16: case 24: case 32:
            break;
        default:
            SetImageLoaderStatus(3, "Unknown colormap pixel size");
            return;
        }
    }
    bits_or_data_size = h.pixel_depth;
    if (h.color_map_type) {
        int first = (h.color_map_origin[1] << 8) + h.color_map_origin[0];
        int len = (h.color_map_length[1] << 8) + h.color_map_length[0];
        int end = first + len;
        if ((uint)(end + 1) >= 16384) {
            SetImageLoaderStatus(3, "Too many colors in colormap");
            return;
        }
        for (int i = first; i < first + len; i++)
            ReadTargaPaletteColor(&data, &g_aDefault_opaque_black_image.pixels[i], h.color_map_depth);
    }
    if (h.image_type == 9 || h.image_type == 10 || h.image_type == 11)
        g_targaRle = 1;
    else
        g_targaRle = 0;
    AllocateImagePixelBuffers(w, rows);
    OGLImagePixel* pixels = rgba_pixels;
    int y = 0, pass = 0;
    for (int row = 0; row < rows; row++) {
        int dst = y;
        if (!h.top_origin) dst = rows - y - 1;
        for (int x = 0; x < w; x++)
            ReadTargaPixel(&data, &pixels[dst * w + x].rgba, h.pixel_depth);
        if (h.interleave_mode == 2) y += 4;
        else if (h.interleave_mode == 1) y += 2;
        else ++y;
        if (y >= rows) y = ++pass;
    }
}
