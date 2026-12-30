#ifndef SHINE_ENGINE_SERVER_TRACE_H
#define SHINE_ENGINE_SERVER_TRACE_H

#include "world_collision.h"
#include "registry.h"
#include "server_waypoints.h"

struct ServerAreaNode {
    int axis;
    float distance;
    ServerAreaNode* children[2];
    ShineIntrusiveLink triggers, solids;
};

struct CWorld {
    int state, field04;
    int queryCount, queryLimit, queryType;
    const float *queryMins, *queryMaxs;
    CEntity** queryList;
    ServerAreaNode nodes[32];
    int nodeCount;
    // The constructor at 0x10058fa0 initializes the waypoint graph at
    // +0x424 and the seven list heads at +0xb570.
    CReferenceMap waypointGraph;
    ShineIntrusiveLink lists[7];

    ServerAreaNode* ServerWorldBuildAreaTreeNode(int, const float*, const float*);
    void ServerWorldInitializeAreaTree();
    CEntity* CheckEntityStuckInWorld(CEntity*);
    void ServerWorldCollectAreaObjectsRecursive(ServerAreaNode*);
    int ServerWorldQueryAreaObjects(const float*, const float*, CEntity**, int, int);
    int SetEntityAreaPortalState(CEntity*, int);
    unsigned ServerWorldPointContents(float*);
    int ServerObjectGetCollisionModel(CEntity*);
    ServerTraceResult ServerTraceBoxAgainstTransformedObject(const float*, const float*, const float*,
                                                             const float*, int, unsigned, const float*,
                                                             const float*, CEntity*);
    void ServerClipBoxTraceToAreaObjects(ServerMoveClipWorkspace*);
    ServerTraceResult ServerTraceBoxWorldAndObjects(float*, float*, float*, float*, CEntity*, unsigned, int);
    void ServerWorldLinkObject(CEntity*);
    void ServerWorldUnlinkObject(CEntity*);
    void InitializeSevenListSentinels();
    ServerTraceResult ServerTraceSphereWorldAndObjects(float*, float, float*, CEntity*, unsigned);
    void ServerClipSphereTraceToAreaObjects(ServerMoveClipWorkspace*);
    ServerTraceResult ServerTraceSphereAgainstTransformedObject(const float*, const float*, float, int,
                                                                unsigned, const float*, const float*,
                                                                CEntity*);
    CEntity* ServerTraceSphereStartSolidWorldObject(CEntity*, float*, float);
    unsigned ServerTracePointObjectsReturnHit(float*);
    ServerTraceResult ServerTraceBoxAgainstObjectsOnly(float*, float*, float*, float*, CEntity*, unsigned,
                                                       int);
};

extern CWorld g_sServerCollisionWorld;

typedef char CheckServerAreaNode[sizeof(ServerAreaNode) == 0x20 ? 1 : -1];
typedef char CheckServerWorld[sizeof(CWorld) == 0xb5a8 ? 1 : -1];

#endif
