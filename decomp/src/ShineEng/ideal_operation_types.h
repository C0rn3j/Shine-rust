#ifndef SHINE_IDEAL_OPERATION_TYPES_H
#define SHINE_IDEAL_OPERATION_TYPES_H

// Selection policies observed in the six-bit CIdealOperationEntry::type field.
namespace IdealOp {
    enum Selection { CascadeInactive = 1, BestNonnegative = 2, Direct = 3, BestAnyScore = 5 };
}

#endif
