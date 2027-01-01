extern "C" void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)

static inline void* PatchAllocZero(uint size) {
    void* p = !size ? 0 : g_ppMemory_allocator->allocate(size, "malloc");
    memset(p, 0, size);
    return p;
}

inline OGLWinding* CCurvWorld::AllocWinding(int points) {
    winding_allocs++;
    winding_points += points + 4;
    active_windings++;
    if (active_windings > peak_windings)
        peak_windings = active_windings;
    return (OGLWinding*)PatchAllocZero(points * 12 + 0x34);
}
