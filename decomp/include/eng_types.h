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

// The variadic members use the VC6 stack-based member calling convention.
// Signatures preceding PrintFormatted remain provisional.
struct __declspec(novtable) ShineEngineHost {
    virtual ~ShineEngineHost() {}
    virtual void InitDevices(int, char**);
    virtual int Slot08(int, char**);
    virtual int ConstructInput();
    virtual int LoadInputConfig();
    virtual void Slot14();
    virtual void CopyOrFormatString(const char* filename, const char* dir, char* out);
    virtual int Slot1c(int, int, int);
    virtual void Slot20();
    virtual void PumpFrame() = 0;
    virtual void RunEngineMainFrame(double);
    virtual void StartupConfig();
    virtual void LogMessage();
    virtual unsigned GetTimeMs();
    virtual int AppendConsoleEdit(const char* fmt, ...);
    virtual void PrintFormatted(int level, const char* fmt, ...);
    virtual void ErrorFormatted(const char* fmt, ...);
    virtual void ReportContext(const char* fmt, ...);
    virtual void ReportException(const char* context, ...);
};

class CNet {
public:
    CNet() {
        field13c = -1;
        listen = 0;
        hostCount = 0;
        field140 = 0;
        reliableSent = 0;
        reliableReceived = 0;
        unreliableSent = 0;
        unreliableReceived = 0;
        field00 = 0;
        masterQueryActive = 0;
        masterListEntries = 0;
        masterServerAddress = 0;
        field18 = 1;
        field8fc = 0;
        field900 = 0;
        field904 = 0;
    }

    int field00, field04, listen;
    int fields0c[3];
    int field18, field1c, connectAttemptActive, field24, pendingConnectSocket;
    unsigned char fields2c[0x110];
    int field13c, field140, hostCount;
    unsigned char hosts[8][0xf0];
    int reliableSent, reliableReceived, unreliableSent, unreliableReceived;
    int masterQueryActive, field8dc;
    void* masterListEntries;
    int masterListSocket;
    void* masterListCursor;
    int masterListEntryCount, masterListCapacity, field8f4;
    unsigned int masterServerAddress;
    int field8fc, field900, field904;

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
