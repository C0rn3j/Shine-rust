// A single-inheritance member pointer makes VC6 invoke the callback in ECX.
struct Element {};
typedef void (Element::*Method)();
struct ExceptionPointers {
    unsigned* record;
    void* context;
};
extern "C" void* __cdecl _exception_info();
__declspec(noreturn) void __cdecl terminate();

extern "C" {
void __stdcall UnwindArray(char* cursor, unsigned width, int count, Method destruct);

void __stdcall ConstructArray(char* cursor, unsigned width, int count, Method construct, Method destruct) {
    int i;
    int success = 0;
    __try {
        for (i = 0; i < count; ++i) {
            (((Element*)cursor)->*construct)();
            cursor += width;
        }
        success = 1;
    } __finally {
        if (!success) UnwindArray(cursor, width, i, destruct);
    }
}

void __stdcall DestroyArray(char* cursor, unsigned width, int count, Method destruct) {
    int complete = 0;
    cursor += width * count;
    __try {
        while (--count >= 0) {
            cursor -= width;
            (((Element*)cursor)->*destruct)();
        }
        complete = 1;
    } __finally {
        if (!complete) UnwindArray(cursor, width, count, destruct);
    }
}

int __cdecl FilterArrayException(ExceptionPointers*);
void __stdcall UnwindArray(char* cursor, unsigned width, int count, Method destruct) {
    __try {
        while (--count >= 0) {
            cursor -= width;
            (((Element*)cursor)->*destruct)();
        }
    } __except(FilterArrayException((ExceptionPointers*)_exception_info())) {
    }
}

int __cdecl FilterArrayException(ExceptionPointers* exception) {
    if (*exception->record != 0xe06d7363) return 0;
    terminate();
}
}
