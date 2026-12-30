#ifndef SHINE_ENGINE_GUARD_H
#define SHINE_ENGINE_GUARD_H

#include "eng_types.h"

extern "C" ShineEngineHost* g_pEngineHost;

// Most engine functions with catch blocks have this pair. A char* is
// thrown again by value. Other exceptions get a context line and a rethrow.
#define SHINE_GUARD(context) static const char functionName[] = context; try
#define SHINE_UNGUARD                                                         \
    catch (char* message) { throw message; }                                 \
    catch (...) {                                                            \
        g_pEngineHost->ReportContext("%s", functionName);                     \
        throw;                                                               \
    }

#endif
