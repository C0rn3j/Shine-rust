#ifndef SHINEMAP_VISIBILITY_H
#define SHINEMAP_VISIBILITY_H

struct VisHeader {
    int clusterCount;
    int offsets[1][2]; // PVS and PHS offsets per cluster
};

extern "C" {
extern VisHeader* g_pVisibilityHeader;
int CompressVisibilityRow(unsigned char* row, unsigned char* output);
}
#endif
