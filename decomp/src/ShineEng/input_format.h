#ifndef SHINE_INPUT_FORMAT_H
#define SHINE_INPUT_FORMAT_H

struct InputGuid {
    unsigned data1;
    unsigned short data2, data3;
    unsigned char data4[8];
};
struct InputObjectFormat {
    const InputGuid* guid;
    unsigned offset, type, flags;
};
struct InputDataFormat {
    unsigned size, objectSize, flags, dataSize, count;
    const InputObjectFormat* objects;
};

typedef char CheckInputGuid[sizeof(InputGuid) == 16 ? 1 : -1];
typedef char CheckInputObjectFormat[sizeof(InputObjectFormat) == 16 ? 1 : -1];
typedef char CheckInputDataFormat[sizeof(InputDataFormat) == 24 ? 1 : -1];
extern "C" {
extern const InputGuid IID_IDirectInputDevice2A, GUID_SysMouse;
extern const InputDataFormat c_dfDIMouse, c_dfDIJoystick;
}

#endif
