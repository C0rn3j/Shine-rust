#ifndef SHINE_ENGINE_PHYSICS_MOVER_H
#define SHINE_ENGINE_PHYSICS_MOVER_H

#include "factories/server_objects.h"

struct PhysicsMover : CSMovedObject {
    void ServerPhysicsIntegrateVelocityAndDamping(float);
    void ComputeRotatedEntityVectorsAndAngles(void*, Vector3*, Vector3*, float*, float*, float);
    void ComputeRotatedBasisAndWrapAngles(void*, float*, float*, float*, float*, float, int);
    void ServerObjectBakeRotationIntoBaseAngles();
    void ServerObjectUpdateAnglesFromAxisRotation();
};

#endif
