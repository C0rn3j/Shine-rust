#include "startup.h"
#include "cycle_timer.h"
#include "guard.h"

struct PerformanceCount {
    unsigned low;
    int high;
    double Value() const { return high * 4294967296i64 + low; }
};

extern "C" {
char* __cdecl strcpy(char*, const char*);
__declspec(dllimport) int __stdcall QueryPerformanceFrequency(PerformanceCount*);
__declspec(dllimport) int __stdcall QueryPerformanceCounter(PerformanceCount*);
__declspec(dllimport) void __stdcall Sleep(unsigned);
}

unsigned CpuReadVersionSignature();
int CpuHasMmx();
int CpuHasSse();

inline unsigned ReadLowCounter() {
    __asm {
        xor eax, eax
        rdtsc
        xor edx, edx
    }
}

void ShineCpuInfo::DetectCpuAndCalibrateTimer() {
    features = 0;
    vendor = 1;
    unsigned signature = CpuReadVersionSignature();
    features |= CpuHasMmx() ? 2 : 0;
    features |= CpuHasSse() ? 8 : 0;
    unsigned type, baseFamily, model, stepping, processor;
    if (vendor == 1) {
        type = signature >> 12 & 3;
        baseFamily = signature >> 8 & 15;
        model = signature >> 4 & 15;
        stepping = signature & 15;
        processor = signature & 0xff0;
        if (baseFamily == 5) {
            family = 1;
            name = "Intel Pentium";
        } else if (baseFamily == 6 && model == 1) {
            family = 2;
            name = "Intel Pentium Pro";
        } else if (baseFamily == 6 && model == 5) {
            family = 3;
            name = "Intel Pentium II";
        } else if (baseFamily == 6 && model >= 7) {
            family = 4;
            name = "Intel Pentium III";
        } else {
            switch (processor) {
            case 0x400: name = "AMD 486/Am5x86"; break;
            case 0x500: name = "AMD K5 Model 0"; break;
            case 0x510: name = "AMD K5 Model 1"; break;
            case 0x520: name = "AMD K5 Model 2"; break;
            case 0x530: name = "AMD K5 Model 3"; break;
            case 0x560: name = "AMD K6"; break;
            }
        }
    }

    char description[256];
    switch (family) {
    case 1: strcpy(description, "Pentium"); break;
    case 2: strcpy(description, "Pentium Pro"); break;
    case 3: strcpy(description, "Pentium II"); break;
    case 4: strcpy(description, "Pentium III"); break;
    default: strcpy(description, "Unknown CPU"); break;
    }
    g_pEngineHost->PrintFormatted(4, "\nCPU Detected: %s (%s)\n", name, description);
    g_pEngineHost->PrintFormatted(4, "Type: %d, Family: %d, Model: %d, Stepping: %d (Signature: 0x%x)\n",
                                  type, baseFamily, model, stepping, processor);
    if (features & 2)
        g_pEngineHost->PrintFormatted(4, "  Support MMX instructions\n");
    else
        g_pEngineHost->PrintFormatted(4, "  Not Support MMX instructions\n");
    if (features & 8)
        g_pEngineHost->PrintFormatted(4, "  Support SSE instructions\n");
    else
        g_pEngineHost->PrintFormatted(4, "  Not Support SSE instructions\n");

    PerformanceCount rate, finish, start;
    QueryPerformanceFrequency(&rate);
    double frequency = rate.Value();
    if (!frequency)
        g_pEngineHost->ErrorFormatted("Assert: Shine fatal error <%s>. Module: <%s>. Line: %d",
            "Frequency!=0", "F:\\prejects\\shine2\\ShineDll\\System\\CpuDetect.cpp", 246);

    // VC6 lacks an RDTSC intrinsic. Calibration uses only the low word
    // and unsigned subtraction, unlike the later full-width clock reads.
    unsigned before, after;
    QueryPerformanceCounter(&start);
    before = ReadLowCounter();
    Sleep(100);
    after = ReadLowCounter();
    QueryPerformanceCounter(&finish);
    g_dRdtsc_seconds_per_tick = (finish.Value() / frequency - start.Value() / frequency) /
                               (after - before);
    g_pEngineHost->PrintFormatted(4, "CPU Speed = %f MHz\n\n", 1.0e-6 / g_dRdtsc_seconds_per_tick);
}

// Probe leaf 1 under SEH for processors without CPUID. Only the MMX
// probe also tests whether the OS permits execution of an instruction.
unsigned CpuReadVersionSignature() {
    volatile unsigned signature;
    __try {
        __asm {
            mov eax, 1
            cpuid
            and eax, 3fffh
            mov signature, eax
        }
    } __except (1) {
        signature = 0;
    }
    return signature;
}

int CpuHasMmx() {
    volatile int supported = 1;
    unsigned flags;
    __try {
        __asm {
            mov eax, 1
            cpuid
            mov flags, edx
        }
    } __except (1) {
        supported = 0;
    }
    if (!supported || !(flags & (1 << 23)))
        return 0;
    __try {
        __asm emms
    } __except (1) {
        supported = 0;
    }
    return supported;
}

int CpuHasSse() {
    volatile int supported = 1;
    unsigned flags;
    __try {
        __asm {
            mov eax, 1
            cpuid
            mov flags, edx
        }
    } __except (1) {
        supported = 0;
    }
    if (!supported || !(flags & (1 << 25)))
        return 0;
    return supported;
}
