#include "ogl_proc.h"

extern "C" __declspec(dllimport) void* __cdecl memmove(void*, const void*, uint);

void OGLSparksProcedure::UpdateSparkType22PixelOverrides() {
    if (bFirst_frame_flag) {
        int found = 0;
        for (int i = 0; i < active_count; ++i) {
            OGLSpark& spark = records[i];
            if (spark.type == 22) {
                int offset = (spark.y << width_shift) + spark.x;
                found = 1;
                spark.vert_speed = pixel_data[offset];
                if (spark.vert_speed < 38) pixel_data[offset] = spark.hor_speed;
            }
        }
        if (!found) bFirst_frame_flag = 0;
    }
}

static inline void RemoveSparks(OGLTArray<OGLSpark>& records, int remove, int index) {
    if (remove) {
        int end = index + remove;
        memmove(records.data + index, records.data + end, (records.count - end) * sizeof(OGLSpark));
        records.count -= remove;
    }
}

void OGLSparksProcedure::InitTextureProcedureDimensions() {
    try {
        OGLTextureProcedure::InitTextureProcedureDimensions();
        width_mask = width - 1;
        height_mask = height - 1;
        if (heat != cached_heat) {
            for (int i = 0; i < 1024; ++i) {
                float value = (float)(i * 0.25 + 1.0 - (255 - heat) * 0.0625);
                if (value < 0) heat_lookup[i] = 0;
                else if (value > 255) heat_lookup[i] = 255;
                else heat_lookup[i] = (uchar)(int)value;
            }
        }
        cached_heat = heat;
        if (records.Count() != active_limit) {
            if (active_limit > 8192) active_limit = 8192;
            else if (active_limit < 4) active_limit = 4;
            if (records.Count() > active_limit) {
                int index = active_count;
                while (index > active_limit) {
                    while (index--) {
                        if (records[index].type >= 31) {
                            records[--active_count] = records[index];
                            break;
                        }
                    }
                }
                if (active_count > active_limit) active_count = active_limit;
                RemoveSparks(records, records.count - active_limit, active_limit);
            } else records.Grow(active_limit - records.Count());
        }
    } OGL_CATCH("CSparksProcedure::mfPostLoad")
}
