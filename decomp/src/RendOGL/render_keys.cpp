#include "ogl_render_key.h"
#include "ogl_effector.h"
#include "ogl_renderer.h"
#include "ogl_shader_eval.h"
#include "ogl_fan.h"

extern "C" {
OGLRenderKeyPair g_aRender_key_queue[65536];
extern int g_nQueued_2d_fan_count;
void __cdecl BeginEffectorRenderBuffers(OGLEffector*);
}

typedef OGLRenderKeyPair Pair;

static inline void SwapPair(Pair* a, Pair* b) {
    Pair temp = *a;
    *a = *b;
    *b = temp;
}

static inline int CompareKey(Pair* a, Pair* b) {
    if (a->key < b->key) return -1;
    if (a->key > b->key) return 1;
    return 0;
}

extern "C" void __cdecl SortRenderKeyPointerPairs(Pair* pairs, int count) {
    if (count < 2) return;
    struct Range { Pair *lo, *hi; };
    Range stack[32] = {{pairs, pairs + count - 1}};
    Range* top = stack;
    do {
        Pair* lo = top->lo;
        Pair* hi = top->hi;
        int size;
        while ((size = hi - lo + 1) > 8) {
            SwapPair(lo + size / 2, lo);
            Pair* left = lo;
            Pair* right = hi + 1;
            for (;;) {
                while (++left <= hi && CompareKey(left, lo) <= 0) {}
                while (--right > lo && CompareKey(right, lo) >= 0) {}
                if (left > right) break;
                SwapPair(left, right);
            }
            SwapPair(lo, right);
            // Defer the larger partition and work on the smaller one immediately.
            if (right - 1 - lo >= hi - left) {
                if (lo + 1 < right) {
                    top->lo = lo;
                    top->hi = right - 1;
                    ++top;
                }
                if (hi <= left) goto done;
                lo = left;
            } else {
                if (hi > left) {
                    top->lo = left;
                    top->hi = hi;
                    ++top;
                }
                if (lo + 1 >= right) goto done;
                hi = right - 1;
            }
        }
        while (hi > lo) {
            Pair* largest = lo;
            for (Pair* p = lo + 1; p <= hi; ++p)
                if (CompareKey(p, largest) > 0) largest = p;
            SwapPair(largest, hi--);
        }
    done:
        --top;
    } while (top >= stack);
}

struct OGLBatchElement {
    virtual void Reserved();
    virtual void AppendToBatch();
};

void OGLRendererBase::SortAndRenderQueuedEffectors(int sort) {
    for (int i = 0; i < g_nQueued_2d_fan_count; ++i) {
        OGLQueuedFan2D* fan = &OGLQueuedFan2D::queue[i];
        uint idx = g_render_key_queue_count++ & 0xffff;
        g_aRender_key_queue[idx].key = fan->effector->render_sort_key;
        g_aRender_key_queue[idx].element = (uint)fan;
    }
    if (!g_render_key_queue_count) return;
    if (sort) SortRenderKeyPointerPairs(g_aRender_key_queue, g_render_key_queue_count);
    OGLEffector* active = 0;
    uint previous = ~0u;
    for (i = 0; i < (int)g_render_key_queue_count; ++i) {
        Pair* pair = &g_aRender_key_queue[i];
        uint key = pair->key;
        if (pair->key != previous) {
            previous = key;
            OGLEffector* effect = g_effectorRegistry[(key >> 7) & 0x7ff];
            if (effect != active) {
                if (active) EndEffectorRenderBuffers();
                BeginEffectorRenderBuffers(effect);
                active = effect;
            }
        }
        ((OGLBatchElement*)pair->element)->AppendToBatch();
    }
    if (active) EndEffectorRenderBuffers();
    ResetAndFlushEffectorRenderQueue();
}
