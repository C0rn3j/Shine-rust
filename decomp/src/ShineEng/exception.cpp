// Shared filter used by the engine's __except handlers, including ShineRun.
extern "C" int __cdecl EngineExceptionFilter(unsigned long code, void* exceptionInfo) {
    return 1;   // EXCEPTION_EXECUTE_HANDLER
}
