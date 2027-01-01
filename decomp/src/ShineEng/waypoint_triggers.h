#ifndef SHINE_ENGINE_WAYPOINT_TRIGGERS_H
#define SHINE_ENGINE_WAYPOINT_TRIGGERS_H

// CEntity::entityType on a waypoint's triggers. The door code creates
// its proximity trigger directly, without registering a map class.
enum WaypointTriggerType {
    ENT_JUMP_PAD = 0x46, ENT_DOOR_TRIGGER = 0x47, ENT_TELEPORT = 0x48
};

// CWaypointNode::contents aggregates all triggers attached to the node.
// The hurt bit comes from the class name, after the three type checks.
enum EWaypointSpecialMask {
    WP_JUMP_PAD = 1, WP_TRIGGER_HURT = 2, WP_TELEPORT = 4, WP_DOOR_TRIGGER = 16
};

extern "C" __declspec(dllimport) int __cdecl _stricmp(const char*, const char*);

static inline bool IsHurtTriggerName(const char* name) {
    return name && !_stricmp(name, "trigger_hurt");
}

#endif
