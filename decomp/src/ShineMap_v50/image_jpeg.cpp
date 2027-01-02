#include "../ShineMap/image.h"

#ifdef SHINEMAP_V51

// IJL 1.5 JPEG_CORE_PROPERTIES. Only the fields used by the loader are named.
struct CJpegProperties {
    uint use_ijg;
    uchar* dib;
    int dib_width, dib_height, dib_pad, dib_channels, dib_color;
    int dib_subsampling;
    char* filename;
    uchar* input;
    int input_length;
    int jpg_width, jpg_height, jpg_channels, jpg_color;
    uchar library_state[0x4e68 - 0x3c];
};
typedef char CheckCJpegProperties[sizeof(CJpegProperties) == 0x4e68 ? 1 : -1];

extern "C" {
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)
int __stdcall ijlInit(CJpegProperties*);
int __stdcall ijlRead(CJpegProperties*, int);
int __stdcall ijlFree(CJpegProperties*);
}

// @va name=CImageJpeg::CImageJpeg_DecodeBuffer v51=0x00444d50
CImageJpeg::CImageJpeg(uchar* data, int length) {
    CJpegProperties jpg;
    memset(&jpg, 0, sizeof(jpg));
    format = 3;
    if (ijlInit(&jpg)) {
        CImageFile_SetError(3, "Cannot initialize Intel JPEG library");
        return;
    }
    jpg.input = data;
    jpg.input_length = length;
    if (ijlRead(&jpg, 1)) {
        CImageFile_SetError(3, "Cannot read JPEG file header");
        return;
    }
    switch (jpg.jpg_channels) {
    case 1:
        jpg.jpg_color = 4;
        jpg.dib_color = 1;
        jpg.dib_channels = 3;
        break;
    case 3:
        jpg.jpg_color = 3;
        jpg.dib_color = 1;
        jpg.dib_channels = 3;
        break;
    case 4:
        jpg.jpg_color = 6;
        jpg.dib_channels = 4;
        jpg.dib_color = 5;
        break;
    default:
        jpg.dib_channels = jpg.jpg_channels;
        jpg.jpg_color = jpg.dib_color = 255;
    }
    jpg.dib_width = jpg.jpg_width;
    jpg.dib_height = jpg.jpg_height;
    int bytes = jpg.dib_width * jpg.dib_channels;
    jpg.dib_pad = ((bytes + 3) & ~3) - bytes;
    AllocatePixels(jpg.dib_width, jpg.dib_height);
    CImagePixel* dst = rgba_pixels;
    int total = (jpg.dib_width * jpg.dib_channels + jpg.dib_pad) * jpg.dib_height;
    uchar* decoded = new uchar[total];
    if (!decoded) {
        CImageFile_SetError(2, "Cannot allocate memory for image");
        ijlFree(&jpg);
        return;
    }
    jpg.dib = decoded;
    if (ijlRead(&jpg, 3)) {
        CImageFile_SetError(1, "Cannot read image data");
        ijlFree(&jpg);
        return;
    }
    if (ijlFree(&jpg)) {
        CImageFile_SetError(1, "Cannot free Intel(R) JPEG library");
        return;
    }
    int w = jpg.dib_width;
    int h = jpg.dib_height;
    int pad = ((w * 4 + 3) & ~3) - w * 4;
    if (jpg.dib_color == 5) {
        int stride = w * 4 + pad;
        for (int y = 0; y < h; ++y) {
            uint* src = (uint*)(decoded + stride * y);
            for (int x = 0; x < w; ++x)
                (dst++)->rgba = *src++;
        }
    } else {
        int stride = w * 3 + pad;
        for (int y = 0; y < h; ++y) {
            uchar* src = decoded + stride * y;
            for (int x = 0; x < w; ++x) {
                ((uchar*)dst)[0] = src[0];
                ((uchar*)dst)[1] = src[1];
                ((uchar*)dst)[2] = src[2];
                ((uchar*)dst)[3] = 255;
                ++dst;
                src += 3;
            }
        }
    }
    delete[] decoded;
}

#else

typedef int jmp_buf[16];

struct jpeg_decompress_struct;

struct jpeg_error_mgr {
    void (__cdecl *error_exit)(jpeg_decompress_struct* cinfo);
    void (__cdecl *emit_message)(jpeg_decompress_struct* cinfo, int msg_level);
    void (__cdecl *output_message)(jpeg_decompress_struct* cinfo);
    void (__cdecl *format_message)(jpeg_decompress_struct* cinfo, char* buffer);
    uchar pad[0x84 - 0x10];
};
typedef char CheckJpegErrorMgrSize[sizeof(jpeg_error_mgr) == 0x84 ? 1 : -1];

struct jpeg_memory_mgr {
    void* (__cdecl *alloc_small)(jpeg_decompress_struct* cinfo, int pool_id, uint sizeofobject);
    void* (__cdecl *alloc_large)(jpeg_decompress_struct* cinfo, int pool_id, uint sizeofobject);
    uchar** (__cdecl *alloc_sarray)(jpeg_decompress_struct* cinfo, int pool_id, uint samplesperrow, uint numrows);
};

struct jpeg_source_mgr {
    const uchar* next_input_byte;
    uint bytes_in_buffer;
    void (__cdecl *init_source)(jpeg_decompress_struct* cinfo);
    int (__cdecl *fill_input_buffer)(jpeg_decompress_struct* cinfo);
    void (__cdecl *skip_input_data)(jpeg_decompress_struct* cinfo, long num_bytes);
    int (__cdecl *resync_to_restart)(jpeg_decompress_struct* cinfo, int desired);
    void (__cdecl *term_source)(jpeg_decompress_struct* cinfo);
};

struct my_source_mgr {
    jpeg_source_mgr pub;
    void* infile;
    const uchar* buffer;
    int start_of_file;
};
typedef char CheckMySourceMgrSize[sizeof(my_source_mgr) == 0x28 ? 1 : -1];

struct jpeg_decompress_struct {
    jpeg_error_mgr* err;
    jpeg_memory_mgr* mem;
    void* progress;
    void* client_data;
    int is_decompressor;
    jpeg_source_mgr* src;
    uchar pad18[0x70 - 0x18];
    uint output_width;
    uint output_height;
    int out_color_components;
    int output_components;
    uchar pad80[0x8c - 0x80];
    uint output_scanline;
    uchar pad90[0x1d0 - 0x90];
};
typedef char CheckJpegDecompressSize[sizeof(jpeg_decompress_struct) == 0x1d0 ? 1 : -1];

struct my_error_mgr {
    jpeg_error_mgr pub;
    jmp_buf setjmp_buffer;
};

extern "C" {
int __cdecl _setjmp(jmp_buf);
__declspec(noreturn) void __cdecl longjmp(jmp_buf, int);
char* __cdecl strcpy(char*, const char*);
#pragma intrinsic(strcpy)

jpeg_error_mgr* __cdecl jpeg_std_error(jpeg_error_mgr* err);
void __cdecl jpeg_CreateDecompress(jpeg_decompress_struct* cinfo, int version, uint structsize);
void __cdecl jpeg_destroy_decompress(jpeg_decompress_struct* cinfo);
int __cdecl jpeg_read_header(jpeg_decompress_struct* cinfo, int require_image);
int __cdecl jpeg_start_decompress(jpeg_decompress_struct* cinfo);
uint __cdecl jpeg_read_scanlines(jpeg_decompress_struct* cinfo, uchar** scanlines, uint max_lines);
int __cdecl jpeg_finish_decompress(jpeg_decompress_struct* cinfo);
int __cdecl jpeg_resync_to_restart(jpeg_decompress_struct* cinfo, int desired);

char g_szJpegError[256];
}

// @va v50=0x0043e8e0
extern "C" void __cdecl JpegMemSourceCallbackA(jpeg_decompress_struct* cinfo) {
    my_source_mgr* src = (my_source_mgr*)cinfo->src;
    src->start_of_file = 1;
}

// @va v50=0x0043e8f0
extern "C" int __cdecl JpegMemSourceReturnTrue(jpeg_decompress_struct* cinfo) {
    return 1;
}

// @va v50=0x0043e900..0x0043e91e
extern "C" void __cdecl JpegMemSourceSkipBytes(jpeg_decompress_struct* cinfo, long num_bytes) {
    my_source_mgr* src = (my_source_mgr*)cinfo->src;
    if (num_bytes > 0) {
        src->pub.next_input_byte += num_bytes;
        src->pub.bytes_in_buffer -= num_bytes;
    }
}

extern "C" void __cdecl JpegMemSourceTerm(jpeg_decompress_struct* cinfo) {
}

// @va v50=0x0043ebf0
extern "C" void __cdecl JpegErrorExit(jpeg_decompress_struct* cinfo) {
    my_error_mgr* myerr = (my_error_mgr*)cinfo->err;
    char buf[256];
    (*cinfo->err->format_message)(cinfo, buf);
    strcpy(g_szJpegError, buf);
    longjmp(myerr->setjmp_buffer, 1);
}

static inline void jpeg_mem_src(jpeg_decompress_struct* cinfo, const uchar* data, uint size) {
    my_source_mgr* src;
    if (cinfo->src == 0) {
        cinfo->src = (jpeg_source_mgr*)(*cinfo->mem->alloc_small)(cinfo, 0, sizeof(my_source_mgr));
        src = (my_source_mgr*)cinfo->src;
        src->buffer = data;
    }
    src = (my_source_mgr*)cinfo->src;
    src->pub.init_source = JpegMemSourceCallbackA;
    src->pub.fill_input_buffer = JpegMemSourceReturnTrue;
    src->pub.skip_input_data = JpegMemSourceSkipBytes;
    src->pub.resync_to_restart = jpeg_resync_to_restart;
    src->pub.term_source = JpegMemSourceTerm;
    src->infile = 0;
    src->pub.bytes_in_buffer = size;
    src->pub.next_input_byte = data;
}

// @va name=CImageFile::CImageJpeg_DecodeBuffer v50=0x0043e960
CImageJpeg::CImageJpeg(uchar* data, int length) {
    jpeg_decompress_struct cinfo;
    my_error_mgr jerr;
    format = 3;
    cinfo.err = jpeg_std_error(&jerr.pub);
    jerr.pub.error_exit = JpegErrorExit;
    if (_setjmp(jerr.setjmp_buffer)) {
        jpeg_destroy_decompress(&cinfo);
        CImageFile_SetError(3, g_szJpegError);
        return;
    }
    jpeg_CreateDecompress(&cinfo, 61, sizeof(jpeg_decompress_struct));
    jpeg_mem_src(&cinfo, data, length);
    jpeg_read_header(&cinfo, 1);
    jpeg_start_decompress(&cinfo);
    AllocatePixels(cinfo.output_width, cinfo.output_height);
    int pos = 0;
    int row_stride = cinfo.output_width * cinfo.output_components;
    CImagePixel* dst = rgba_pixels;
    uchar** buffer = (*cinfo.mem->alloc_sarray)(&cinfo, 1, row_stride, 1);
    while (cinfo.output_scanline < cinfo.output_height) {
        jpeg_read_scanlines(&cinfo, buffer, 1);
        if (cinfo.output_components == 1) {
            for (int x = 0; x < row_stride; x++) {
                ((uchar*)&dst[pos])[0] = buffer[0][x];
                ((uchar*)&dst[pos])[1] = buffer[0][x];
                ((uchar*)&dst[pos])[2] = buffer[0][x];
                pos++;
            }
        } else {
            for (int x = 0; x < (int)cinfo.output_width; x++) {
                ((uchar*)&dst[pos])[0] = buffer[0][x * 3];
                ((uchar*)&dst[pos])[1] = buffer[0][x * 3 + 1];
                ((uchar*)&dst[pos])[2] = buffer[0][x * 3 + 2];
                pos++;
            }
        }
    }
    jpeg_finish_decompress(&cinfo);
    jpeg_destroy_decompress(&cinfo);
}

#endif

// @va name=CImageJpeg_Destroy v50=0x0043e930 v51=0x00444d20
// @va sym=??_GCImageJpeg@@UAEPAXI@Z name=CImageFile::CImageJpeg_Delete v50=0x0043e940 v51=0x00444d30
CImageJpeg::~CImageJpeg() {}
