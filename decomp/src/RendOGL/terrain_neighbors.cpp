extern "C" {
int DAT_20214578[16];

// 0x20028550: BuildRoundedCenterAndNeighborPoints
int __cdecl BuildRoundedCenterAndNeighborPoints(
    float rx, float ry, float cx, float cy, int ix, int iy)
{
    DAT_20214578[0] = ix;
    DAT_20214578[1] = iy;
    int count = 1;
    int x = (int)(cx - rx);
    if (x != ix) {
        DAT_20214578[2] = x;
        DAT_20214578[3] = iy;
        count = 2;
        int y = (int)(cy - ry);
        if (y != iy) {
            DAT_20214578[4] = x;
            DAT_20214578[5] = y;
            count = 3;
        }
        y = (int)(cy + ry);
        if (y != iy) {
            DAT_20214578[count * 2] = x;
            DAT_20214578[count * 2 + 1] = y;
            ++count;
        }
    }
    x = (int)(cx + rx);
    if (x != ix) {
        DAT_20214578[count * 2] = x;
        DAT_20214578[count * 2 + 1] = iy;
        ++count;
        int y = (int)(cy - ry);
        if (y != iy) {
            DAT_20214578[count * 2] = x;
            DAT_20214578[count * 2 + 1] = y;
            ++count;
        }
        y = (int)(cy + ry);
        if (y != iy) {
            DAT_20214578[count * 2] = x;
            DAT_20214578[count * 2 + 1] = y;
            ++count;
        }
    }
    int y = (int)(cy - ry);
    if (y != iy) {
        DAT_20214578[count * 2] = ix;
        DAT_20214578[count * 2 + 1] = y;
        ++count;
    }
    y = (int)(cy + ry);
    if (y != iy) {
        DAT_20214578[count * 2] = ix;
        DAT_20214578[count * 2 + 1] = y;
        ++count;
    }
    return count;
}
}
