#include "ideal_cache_impl.h"
#include "ideal_cache_tables.inc"

template<int N> IdealObjectCache<N>::IdealObjectCache() {
    for (int i = 0; i < N; ++i) {
        links[i].head = links[i].prev = links[i].next = Empty;
        links[i].object = 0;
        identities[i] = 0;
        state.Clear(i);
    }
    state.Reset();
}

template<> IdealObjectCache<4>::~IdealObjectCache() {}
template<> IdealObjectCache<8>::~IdealObjectCache() {}
template<> IdealObjectCache<12>::~IdealObjectCache() {}
template<> IdealObjectCache<16>::~IdealObjectCache() {}
template<> IdealObjectCache<24>::~IdealObjectCache() {}
template<> IdealObjectCache<32>::~IdealObjectCache() {}
template<> IdealObjectCache<41>::~IdealObjectCache() {}
template<> IdealObjectCache<48>::~IdealObjectCache() {}
template<> IdealObjectCache<56>::~IdealObjectCache() {}

template struct IdealObjectCache<4>;
template struct IdealObjectCache<8>;
template struct IdealObjectCache<12>;
template struct IdealObjectCache<16>;
template struct IdealObjectCache<24>;
template struct IdealObjectCache<32>;
template struct IdealObjectCache<41>;
template struct IdealObjectCache<48>;
template struct IdealObjectCache<56>;
