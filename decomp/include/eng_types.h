#ifndef SHINE_DECOMP_ENG_TYPES_H
#define SHINE_DECOMP_ENG_TYPES_H

struct ShineSizeBuffer {
    int allow_overflow;
    int overflowed;
    unsigned char* data;
    int capacity;
    int used;
    int read_byte_position;
    int bit_offset;
    int read_overflow;
};

// VC6-compatible compile-time size check for ShineSizeBuffer (32 bytes).
typedef char ShineSizeBuffer_size_check[(sizeof(ShineSizeBuffer) == 32) ? 1 : -1];

struct ShineEngineHostVtable {
    void* _slots[15];
    void (__cdecl* PrintFormatted)(void* self, int level, const char* fmt, ...);
    void (__cdecl* ErrorFormatted)(void* self, const char* fmt, ...);
    void* slot44;
    void (__cdecl* ReportException)(void* self, const char* context, ...);
};

struct ShineEngineHost {
    ShineEngineHostVtable* vtable;
};

class CNet {
public:
    void NetworkMessageWriteBits(ShineSizeBuffer* msg, int value, int num_bits);
    void NetworkMessageWriteByte(ShineSizeBuffer* msg, int value);
    void NetworkMessageWrite16Bits(ShineSizeBuffer* msg, int value);
    void NetworkMessageWrite32Bits_100011b0(ShineSizeBuffer* msg, int value);
    void NetworkMessageWrite32Bits_100011d0(ShineSizeBuffer* msg, float value);
    void NetworkMessageWriteString(ShineSizeBuffer* msg, char* text);
    void NetworkMessageWriteScaledFloatAs24Bits(ShineSizeBuffer* msg, float value);
    void NetworkMessageWriteScaledFloatAs16Bits(ShineSizeBuffer* msg, float value);
    void NetworkMessageWriteThree32BitValues(ShineSizeBuffer* msg, float* values);
    void NetworkMessageResetReadCursor(ShineSizeBuffer* msg);
    int NetworkMessageReadBits(ShineSizeBuffer* msg, int num_bits);
    int NetworkMessageReadSignedByte(ShineSizeBuffer* msg);
    int NetworkMessageReadUnsignedByte(ShineSizeBuffer* msg);
    int NetworkMessageReadSigned16(ShineSizeBuffer* msg);
    int NetworkMessageRead32(ShineSizeBuffer* msg);
    float NetworkMessageReadFloat32(ShineSizeBuffer* msg);
    char* NetworkMessageReadString(ShineSizeBuffer* msg);
    float NetworkMessageReadFixed24(ShineSizeBuffer* msg);
    float NetworkMessageReadScaledSigned16(ShineSizeBuffer* msg);
    void NetworkMessageReadVector3Float(ShineSizeBuffer* msg, float* out_vec3);
};

#endif
