#include "eng_types.h"

extern "C" {

// External engine host pointer (0x1046cbe0 in ShineEng.dll).
extern ShineEngineHost* g_pEngineHost;

// External range-warning counter incremented by NetworkMessageWriteBits (0x1019c5c8).
extern int g_nNetMsgRangeWarnings;

// External empty string literal used when NetworkMessageWriteString receives NULL (0x101a12f0).
extern char g_szEmptyString[];

// External static 2048-byte buffer returned by NetworkMessageReadString (0x1019bdc8).
extern char g_szNetMsgStringBuf[2048];

// External SizeBufferWrite helper (0x10124d40 in ShineEng.dll).
extern void __cdecl SizeBufferWrite(ShineSizeBuffer* msg, const void* data, int len);

// Inline strlen intrinsic matching MSVC 6.0 repnz scasb without CRT headers.
extern unsigned int __cdecl strlen(const char*);
#pragma intrinsic(strlen)

} // extern "C"

// 0x10001070: CNet::NetworkMessageWriteBits
void CNet::NetworkMessageWriteBits(ShineSizeBuffer* msg, int value, int num_bits) {
    if (msg->capacity - msg->used < 4) {
        msg->overflowed = 1;
        return;
    }

    if (num_bits == 0 || num_bits < -31 || num_bits > 32) {
        g_pEngineHost->vtable->ErrorFormatted(
            g_pEngineHost,
            "CNet::mfMSG_WriteBits: bad numbits: %i",
            num_bits
        );
    }

    if (num_bits != 32) {
        if (num_bits > 0 && (value > (1 << num_bits) || value < 0)) {
            g_nNetMsgRangeWarnings++;
        } else if (num_bits < 0) {
            int shift = num_bits - 1;
            if (value > (1 << shift) || value < (-1 << shift))
                g_nNetMsgRangeWarnings++;
        }
    }

    if (num_bits < 0)
        num_bits = -num_bits;

    int bitOffset;
    int freeBits;
    while (num_bits != 0) {
        if (msg->bit_offset == 0) {
            msg->data[msg->used] = 0;
            msg->used++;
        }
        bitOffset = msg->bit_offset;
        freeBits = 8 - bitOffset;
        if (freeBits > num_bits)
            freeBits = num_bits;
        num_bits -= freeBits;
        msg->data[msg->used - 1] |= (((1 << freeBits) - 1) & value) << bitOffset;
        value >>= freeBits;
        msg->bit_offset = (freeBits + bitOffset) & 7;
    }
}

// 0x10001170: CNet::NetworkMessageWriteByte
void CNet::NetworkMessageWriteByte(ShineSizeBuffer* msg, int value) {
    NetworkMessageWriteBits(msg, value, 8);
}

// 0x10001190: CNet::NetworkMessageWrite16Bits
void CNet::NetworkMessageWrite16Bits(ShineSizeBuffer* msg, int value) {
    NetworkMessageWriteBits(msg, value, 16);
}

// 0x100011b0: CNet::NetworkMessageWrite32Bits_100011b0
void CNet::NetworkMessageWrite32Bits_100011b0(ShineSizeBuffer* msg, int value) {
    NetworkMessageWriteBits(msg, value, 32);
}

// 0x100011d0: CNet::NetworkMessageWrite32Bits_100011d0
void CNet::NetworkMessageWrite32Bits_100011d0(ShineSizeBuffer* msg, float value) {
    union {
        float f;
        int i;
    } dat;
    dat.f = value;
    NetworkMessageWriteBits(msg, dat.i, 32);
}

// 0x100011f0: CNet::NetworkMessageWriteString
void CNet::NetworkMessageWriteString(ShineSizeBuffer* msg, char* text) {
    if (text == 0) {
        if (msg->bit_offset != 0) {
            msg->bit_offset = 0;
            msg->used++;
        }
        SizeBufferWrite(msg, g_szEmptyString, 1);
        return;
    }

    int len = (int)strlen(text) + 1;
    if (len >= 0x800) {
        g_pEngineHost->vtable->ErrorFormatted(
            g_pEngineHost,
            "CNet::mfMSG_WriteString: MAX_STRING_CHARS"
        );
    }
    if (msg->bit_offset != 0) {
        msg->bit_offset = 0;
        msg->used++;
    }
    SizeBufferWrite(msg, text, len);
}

// 0x10001280: CNet::NetworkMessageWriteScaledFloatAs24Bits
void CNet::NetworkMessageWriteScaledFloatAs24Bits(ShineSizeBuffer* msg, float value) {
    int scaled = (int)(value * 256.0);
    NetworkMessageWrite16Bits(msg, scaled >> 8);
    NetworkMessageWriteByte(msg, scaled);
}

// 0x100012c0: CNet::NetworkMessageWriteScaledFloatAs16Bits
void CNet::NetworkMessageWriteScaledFloatAs16Bits(ShineSizeBuffer* msg, float value) {
    NetworkMessageWrite16Bits(msg, (int)(value * 64.0f));
}

// 0x100012f0: CNet::NetworkMessageWriteThree32BitValues
void CNet::NetworkMessageWriteThree32BitValues(ShineSizeBuffer* msg, float* values) {
    for (int i = 0; i < 3; i++) {
        NetworkMessageWrite32Bits_100011d0(msg, values[i]);
    }
}

// 0x10001320: CNet::NetworkMessageResetReadCursor
void CNet::NetworkMessageResetReadCursor(ShineSizeBuffer* msg) {
    msg->read_overflow = 0;
    msg->read_byte_position = 0;
    msg->bit_offset = 0;
}

// 0x10001340: CNet::NetworkMessageReadBits
int CNet::NetworkMessageReadBits(ShineSizeBuffer* msg, int num_bits) {
    int nbits = 0;
    int value = 0;
    int sgn;

    if (num_bits < 0) {
        num_bits = -num_bits;
        sgn = 1;
    } else {
        sgn = 0;
    }

    while (num_bits > nbits) {
        int bitOffset = msg->bit_offset;
        if (bitOffset == 0)
            msg->read_byte_position++;
        int get = 8 - bitOffset;
        int left = num_bits - nbits;
        if (get > left)
            get = left;
        int shift = nbits;
        int t = (msg->data[msg->read_byte_position - 1] >> bitOffset) & ((1 << get) - 1);
        nbits += get;
        msg->bit_offset = (get + bitOffset) & 7;
        value |= (t << shift);
    }

    if (sgn) {
        if (value & (1 << (num_bits - 1))) {
            // Preserves OG bug at 0x100013e8..0x100013f7: logical ! instead of bitwise ~.
            value |= !((1 << num_bits) - 1);
        }
    }

    return value;
}

// 0x10001410: CNet::NetworkMessageReadSignedByte
int CNet::NetworkMessageReadSignedByte(ShineSizeBuffer* msg) {
    if (msg->read_byte_position + 1 > msg->used) {
        msg->read_overflow = 1;
        return -1;
    }
    return (signed char)NetworkMessageReadBits(msg, 8);
}

// 0x10001440: CNet::NetworkMessageReadUnsignedByte
int CNet::NetworkMessageReadUnsignedByte(ShineSizeBuffer* msg) {
    if (msg->read_byte_position + 1 > msg->used) {
        msg->read_overflow = 1;
        return -1;
    }
    return (unsigned char)NetworkMessageReadBits(msg, 8);
}

// 0x10001470: CNet::NetworkMessageReadSigned16
int CNet::NetworkMessageReadSigned16(ShineSizeBuffer* msg) {
    if (msg->read_byte_position + 2 > msg->used) {
        msg->read_overflow = 1;
        return -1;
    }
    return (short)NetworkMessageReadBits(msg, 16);
}

// 0x100014a0: CNet::NetworkMessageRead32
int CNet::NetworkMessageRead32(ShineSizeBuffer* msg) {
    if (msg->read_byte_position + 4 > msg->used) {
        msg->read_overflow = 1;
        return -1;
    }
    return NetworkMessageReadBits(msg, 32);
}

// 0x100014d0: CNet::NetworkMessageReadFloat32
float CNet::NetworkMessageReadFloat32(ShineSizeBuffer* msg) {
    if (msg->read_byte_position + 4 > msg->used) {
        msg->read_overflow = 1;
        return -1.0f;
    }
    union {
        int i;
        float f;
    } dat;
    dat.i = NetworkMessageReadBits(msg, 32);
    return dat.f;
}

// 0x10001510: CNet::NetworkMessageReadString
char* CNet::NetworkMessageReadString(ShineSizeBuffer* msg) {
    if (msg->bit_offset != 0) {
        msg->bit_offset = 0;
        msg->read_byte_position++;
    }

    unsigned int len = 0;
    int c = NetworkMessageReadBits(msg, 8);
    while (c != 0) {
        g_szNetMsgStringBuf[len++] = (char)c;
        if (len >= 0x7ff)
            break;
        c = NetworkMessageReadBits(msg, 8);
    }
    g_szNetMsgStringBuf[len] = '\0';
    return g_szNetMsgStringBuf;
}

// 0x10001570: CNet::NetworkMessageReadFixed24
float CNet::NetworkMessageReadFixed24(ShineSizeBuffer* msg) {
    float hi = (float)NetworkMessageReadSigned16(msg);
    return (float)NetworkMessageReadUnsignedByte(msg) * (1.0f / 256.0f) + hi;
}

// 0x100015b0: CNet::NetworkMessageReadScaledSigned16
float CNet::NetworkMessageReadScaledSigned16(ShineSizeBuffer* msg) {
    return (float)NetworkMessageReadSigned16(msg) * (1.0f / 64.0f);
}

// 0x100015d0: CNet::NetworkMessageReadVector3Float
void CNet::NetworkMessageReadVector3Float(ShineSizeBuffer* msg, float* out_vec3) {
    for (int i = 0; i < 3; i++) {
        out_vec3[i] = NetworkMessageReadFloat32(msg);
    }
}
