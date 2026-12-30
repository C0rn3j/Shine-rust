#include "ogl_proc.h"

extern "C" {
extern uint g_dwProcedureRandomIndex;
extern uchar g_abProcedureRandomTable[512];

uint __cdecl NextProcedureRandomWord() {
    uint lag = (g_dwProcedureRandomIndex - 128) & 0xfc;
    g_dwProcedureRandomIndex = (g_dwProcedureRandomIndex + 4) & 0xfc;
    uint word = *(uint*)(g_abProcedureRandomTable + lag);
    *(uint*)(g_abProcedureRandomTable + g_dwProcedureRandomIndex) ^= word;
    return word;
}
}

void OGLWaterProcedure::AppendWaterDropAtPosition(int x, int y) {
    if (x < 0 || x >= width || y < 0 || y >= height || nDrop_count >= 256) return;
    OGLWaterDrop& drop = drops[nDrop_count++];
    drop.x_half = (uchar)(x >> 1);
    drop.y_half = (uchar)(y >> 1);
    drop.kind = drop_kind;
    ++sequence_counter;
    switch (drop.kind) {
    case 0:
        drop.depth = bDrop_depth;
        break;
    case 1: case 2: case 3:
        drop.phase = (frame_counter * bDrop_speed + bDrop_phase) << 8;
        drop.phase_step = bDrop_speed << 8;
        break;
    case 7: case 8: case 9: case 10:
        drop.depth = bDrop_depth;
        drop.size_x = drop.size_y = bDrop_size;
        break;
    case 11: case 12: case 13: case 14:
        drop.phase = (frame_counter * bDrop_speed + bDrop_phase) << 8;
        drop.phase_step = bDrop_speed << 8;
        drop.size_x = drop.size_y = bDrop_size;
        break;
    case 15:
        drop.depth = bDrop_depth;
        drop.size_x = bDrop_size_x;
        drop.size_y = bDrop_size_y;
        break;
    case 16:
        drop.depth = bDrop_depth;
        drop.size_x = bDrop_size_x;
        drop.size_y = bDrop_size_y;
        if (drop.size_x < 2) drop.size_x = 2;
        if (drop.size_y < 2) drop.size_y = 2;
        break;
    case 6: {
        drop.depth = bDrop_depth;
        int speed = bDrop_speed;
        if (speed > 127) {
            drop.kind = 19;
            speed = 255 - speed;
        }
        int step = 65535 / (128 - speed);
        drop.phase_step = (unsigned short)step;
        drop.phase = (bDrop_phase << 8) + frame_counter * step;
        drop.size_x = bDrop_size_x;
        drop.size_y = bDrop_size_y;
        break;
    }
    case 17:
        drop.depth = bDrop_depth;
        drop.phase = (frame_counter * bDrop_speed + bDrop_phase) << 8;
        drop.phase_step = bDrop_speed >> 2;
        break;
    case 18:
        drop.depth = bDrop_depth;
        drop.phase = (unsigned short)NextProcedureRandomWord();
        drop.phase_step = bDrop_speed >> 2;
        break;
    }
}
