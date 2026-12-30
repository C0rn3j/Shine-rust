#include "eng_types.h"

extern "C" {
extern ShineEngineHost* g_pEngineHost;
extern int g_nServer_max_clients;
extern int g_nNetActiveTransportDriver;
void* __cdecl memset(void*, int, unsigned int);
__declspec(dllimport) int __cdecl atoi(const char*);
#pragma intrinsic(memset)
}

// The message methods use the network subsystem base (0x1019c6d8).
// The separately constructed CNet data starts at +0x38 (0x1019c710).
extern CNet g_networkMessages;
extern CNet g_net;

struct CUserCmd {
    float serverTime;
    short angles[3];
    char forwardMove, rightMove, upMove;
    short buttons;
};

typedef char UserCmdSize[(sizeof(CUserCmd) == 16) ? 1 : -1];

struct EntityDeltaState;
struct PlayerDeltaState;

// Local method declarations for the network message receiver. The readers
// call the global bit reader, while both state writers pass through this.
struct NetworkDelta : CNet {
    void NetworkMessageParseDeltaObject(ShineSizeBuffer*, EntityDeltaState*, EntityDeltaState*, int);
    void NetworkMessageWriteDeltaObject(ShineSizeBuffer*, EntityDeltaState*, EntityDeltaState*, int);
    void NetworkWritePlayerStateDelta(ShineSizeBuffer*, PlayerDeltaState*, PlayerDeltaState*);
    void NetworkReadPlayerStateDelta(ShineSizeBuffer*, PlayerDeltaState*, PlayerDeltaState*);
    void NetworkWriteCompactRecordDelta(ShineSizeBuffer*, CUserCmd*, CUserCmd*);
    void NetworkReadCompactRecordDelta(ShineSizeBuffer*, CUserCmd*, CUserCmd*);
};

// 0x10002510
void NetworkDelta::NetworkWriteCompactRecordDelta(
    ShineSizeBuffer* msg, CUserCmd* baseline, CUserCmd* cmd) {
    g_networkMessages.NetworkMessageWriteBits(msg, 0, 1);
    g_networkMessages.NetworkMessageWrite32Bits_100011d0(msg, cmd->serverTime);

#define WRITE_DELTA(field, writer) \
    if (cmd->field == baseline->field) { \
        g_networkMessages.NetworkMessageWriteBits(msg, 0, 1); \
    } else { \
        g_networkMessages.NetworkMessageWriteBits(msg, 1, 1); \
        g_networkMessages.writer(msg, cmd->field); \
    }

    WRITE_DELTA(angles[0], NetworkMessageWrite16Bits)
    WRITE_DELTA(angles[1], NetworkMessageWrite16Bits)
    WRITE_DELTA(angles[2], NetworkMessageWrite16Bits)
    WRITE_DELTA(forwardMove, NetworkMessageWriteByte)
    WRITE_DELTA(rightMove, NetworkMessageWriteByte)
    WRITE_DELTA(upMove, NetworkMessageWriteByte)
    WRITE_DELTA(buttons, NetworkMessageWrite16Bits)
#undef WRITE_DELTA
}

// 0x100026d0
void NetworkDelta::NetworkReadCompactRecordDelta(
    ShineSizeBuffer* msg, CUserCmd* baseline, CUserCmd* cmd) {
    if (g_networkMessages.NetworkMessageReadBits(msg, 1))
        cmd->serverTime = baseline->serverTime + g_networkMessages.NetworkMessageReadBits(msg, 8) * 0.001f;
    else
        cmd->serverTime = g_networkMessages.NetworkMessageReadFloat32(msg);

#define READ_DELTA(field, reader) \
    if (!g_networkMessages.NetworkMessageReadBits(msg, 1)) \
        cmd->field = baseline->field; \
    else \
        cmd->field = g_networkMessages.reader(msg);

    READ_DELTA(angles[0], NetworkMessageReadSigned16)
    READ_DELTA(angles[1], NetworkMessageReadSigned16)
    READ_DELTA(angles[2], NetworkMessageReadSigned16)
    READ_DELTA(forwardMove, NetworkMessageReadUnsignedByte)
    READ_DELTA(rightMove, NetworkMessageReadUnsignedByte)
    READ_DELTA(upMove, NetworkMessageReadUnsignedByte)
    READ_DELTA(buttons, NetworkMessageReadSigned16)
#undef READ_DELTA
}

struct NetFieldDesc {
    int offset;
    char* name;
    int bits;
    unsigned int flags;
};

enum NetFieldFlags {
    FIELD_MODEL = 1,
    FIELD_SOUND = 2,
    FIELD_BYTE = 4
};

struct NetObjectMask {
    unsigned int low, high;
    int uses;
};

struct NetTrajectory {
    int type;
    float time, duration, base[3], delta[3], gravity;
};

// Local layouts for the field tables and the full baseline copies.
struct EntityDeltaState {
    int number;
    float origin2[3], angles2[3];
    int clefIndex, renderFx, color, solid;
    float time, time2;
    int type, flags;
    NetTrajectory position, rotation;
    unsigned char groupEffects[8], model, model2, effects, boneEffects;
    unsigned char spawnCount, weapon, weaponSwitch, loopSound, lightStyle;
    int event, eventParm, groundObject, powerupBits;
};

// The baseline copy includes all four action slots and eight bone overrides.
struct PlayerActionSlot {
    int action, currentFrame, nextFrame;
    unsigned int flags;
    int rangeStart, rangeEnd, loopStart, loopEnd;
    float frameTime, startTime, currentKeyTime, nextKeyTime, blendTime;
    void* frameEvents;
    void* completionCallback;
    int blendMode;
};

struct PlayerModelAnimation {
    void* reserved;
    unsigned int combinedFlags;
    float position[3];
    PlayerActionSlot slots[4];
};

struct PlayerBoneRotation {
    float damage;
    int bone;
    float angles[3];
};

struct PlayerDeltaState {
    int frags;
    float regenTime, painTime, commandTime;
    int moveType, bobCycle, moveFlags;
    float moveTime;
    int number;
    char name[128];
    float origin[3], savedOrigin[3], velocity[3], gravity, speed;
    int deltaAngles[3];
    float grapple[3];
    int groundObject;
    unsigned char onLadder, autoHealActive, deathType;
    int moveDir, renderFx;
    int eventSequence, events[2], eventParms[2], externalEvent, externalEventParm, field114;
    unsigned char groupEffects[8], model, model2, effects, boneEffects;
    float viewAngles[3];
    int viewHeight, damageEvent, damageYaw, damagePitch, damageCount;
    int damageArmor, damageBlood, damageKnockback;
    float damageFrom[3];
    int damageFromWorld;
    int loopSound; // The network table names the weapon slot at +0x160 "loopSound".
    short stats[16], persistant[16];
    float powerups[16];
    short ammo[16];
    int field204;
    CUserCmd command;
    float quakeKick;
    short muzzleEvent;
    int organState;
    float weaponStateTime;
    int pendingWeapon, weaponModel;
    PlayerModelAnimation viewModelAnimation;
    PlayerBoneRotation boneRotationOverrides[8];
    int weaponState, oldWeaponState, field3ec, buttons, oldButtons, latchedButtons;
    int fields3fc[3];
    float kickOrigin[3], kickAngles[3];
    int fields420[2], autoSwitch;
    float legsAngles[3], groundFlagExpiry, respawnTime;
    int field440;
    float inactivityTime;
    int inactivityWarning;
    float airFinished;
    int intermissionReady, field454;
    char modelName[64];
    int smoothMoveCursor;
    float weights[24], directions[24][3], times[24];
};

typedef char EntityDeltaSize[(sizeof(EntityDeltaState) == 176) ? 1 : -1];
typedef char PlayerDeltaSize[(sizeof(PlayerDeltaState) == 1660) ? 1 : -1];

extern "C" {
// The field indices are wire positions. Log names follow the original
// descriptors, including spelling and capitalization shared by both tables.
#define NET_FIELD(type, member, name, bits, flags) \
    { (int)&((type*)0)->member, name, bits, flags }
#define MODEL_FIELDS(type) \
    NET_FIELD(type, groupEffects[0], "ModGroupEfs[0]", 8, FIELD_BYTE), \
    NET_FIELD(type, groupEffects[1], "ModGroupEfs[1]", 8, FIELD_BYTE), \
    NET_FIELD(type, groupEffects[2], "ModGroupEfs[2]", 8, FIELD_BYTE), \
    NET_FIELD(type, groupEffects[3], "ModGroupEfs[3]", 8, FIELD_BYTE), \
    NET_FIELD(type, groupEffects[4], "ModGroupEfs[4]", 8, FIELD_BYTE), \
    NET_FIELD(type, groupEffects[5], "ModGroupEfs[5]", 8, FIELD_BYTE), \
    NET_FIELD(type, groupEffects[6], "ModGroupEfs[6]", 8, FIELD_BYTE), \
    NET_FIELD(type, groupEffects[7], "ModGroupEfs[7]", 8, FIELD_BYTE), \
    NET_FIELD(type, model, "ModIndex", 8, FIELD_BYTE | FIELD_MODEL), \
    NET_FIELD(type, model2, "ModIndex2", 8, FIELD_BYTE | FIELD_MODEL), \
    NET_FIELD(type, effects, "ModEfNum", 8, FIELD_BYTE), \
    NET_FIELD(type, boneEffects, "ModBonesEfNum", 8, FIELD_BYTE)
#define ENTITY(member, name, bits) NET_FIELD(EntityDeltaState, member, name, bits, 0)
#define TRAJECTORY(member, name) \
    ENTITY(member.type, name ".trType", 3), \
    ENTITY(member.time, name ".trTime", 0), \
    ENTITY(member.duration, name ".trDuration", 0), \
    ENTITY(member.base[0], name ".trBase[0]", 0), \
    ENTITY(member.base[1], name ".trBase[1]", 0), \
    ENTITY(member.base[2], name ".trBase[2]", 0), \
    ENTITY(member.delta[0], name ".trDelta[0]", 0), \
    ENTITY(member.delta[1], name ".trDelta[1]", 0), \
    ENTITY(member.delta[2], name ".trDelta[2]", 0)

NetFieldDesc g_entityFields[54] = {
    ENTITY(type, "eCLOBType", 8),
    NET_FIELD(EntityDeltaState, flags, "mCLOBFlags", 8, FIELD_BYTE),
    TRAJECTORY(position, "tPos"),
    TRAJECTORY(rotation, "tAngles"),
    ENTITY(time, "time", 0),
    ENTITY(time2, "time2", 0),
    ENTITY(origin2[0], "origin2[0]", 0),
    ENTITY(origin2[1], "origin2[1]", 0),
    ENTITY(origin2[2], "origin2[2]", 0),
    ENTITY(angles2[0], "angles2[0]", 0),
    ENTITY(angles2[1], "angles2[1]", 0),
    ENTITY(angles2[2], "angles2[2]", 0),
    ENTITY(renderFx, "renderfx", 32),
    ENTITY(clefIndex, "clefindex", 8),
    NET_FIELD(EntityDeltaState, loopSound, "loopSound", 8, FIELD_BYTE | FIELD_SOUND),
    ENTITY(solid, "solid", 24),
    MODEL_FIELDS(EntityDeltaState),
    NET_FIELD(EntityDeltaState, weapon, "weapon", 8, FIELD_BYTE),
    ENTITY(color, "icolor", 32),
    ENTITY(groundObject, "groundObjectNum", 10),
    ENTITY(powerupBits, "powerupBits", 16),
    ENTITY(event, "eEvent", 10),
    ENTITY(eventParm, "eventParm", 16),
    ENTITY(position.gravity, "tPos.trGravity", 0),
    NET_FIELD(EntityDeltaState, spawnCount, "spawncount", 8, FIELD_BYTE),
    NET_FIELD(EntityDeltaState, lightStyle, "lightstyle", 8, FIELD_BYTE),
    NET_FIELD(EntityDeltaState, weaponSwitch, "weapon_switch", 8, FIELD_BYTE)
};
#undef TRAJECTORY
#undef ENTITY

// Selector 31 encodes an explicit mask. The third word counts preset hits.
NetObjectMask g_commonChanges[31] = {
    { 0x000080e0, 0x00000000, 0 },
    { 0x000000e0, 0x00000000, 0 },
    { 0x0000c0e0, 0x00000000, 0 },
    { 0x00000000, 0x00030000, 0 },
    { 0x040080e0, 0x00000000, 0 },
    { 0x000000e1, 0x00020000, 0 },
    { 0x00000080, 0x00000000, 0 },
    { 0x0400c0e0, 0x00000000, 0 },
    { 0x00008060, 0x00000000, 0 },
    { 0x000080e0, 0x00004000, 0 },
    { 0x000080e0, 0x00010000, 0 },
    { 0x01c000e1, 0x00020000, 0 },
    { 0x0000c0e0, 0x00004000, 0 },
    { 0x8000c7ed, 0x00001000, 0 },
    { 0x00000000, 0x00010000, 0 },
    { 0x00000060, 0x00000000, 0 },
    { 0x040000e0, 0x00000000, 0 },
    { 0x000000e0, 0x00004000, 0 },
    { 0x0000c0e0, 0x00010000, 0 },
    { 0x040080e0, 0x00004000, 0 },
    { 0x04008060, 0x00000000, 0 },
    { 0x000040e0, 0x00000000, 0 },
    { 0x040080e0, 0x00010000, 0 },
    { 0x0000c000, 0x00000000, 0 },
    { 0x0400c0e0, 0x00004000, 0 },
    { 0x0000c0e0, 0x00030000, 0 },
    { 0x100000e1, 0x00000100, 0 },
    { 0x0000c060, 0x00000000, 0 },
    { 0x000000e0, 0x00010000, 0 },
    { 0x0400c0e0, 0x00010000, 0 },
    { 0x9000c8e4, 0x002b127f, 0 }
};

#define PLAYER(member, name, bits) NET_FIELD(PlayerDeltaState, member, name, bits, 0)
NetFieldDesc g_playerFields[52] = {
    PLAYER(commandTime, "commandTime", 0),
    PLAYER(moveType, "ePM", 8),
    PLAYER(bobCycle, "bobCycle", 8),
    PLAYER(moveFlags, "pm_flags", 12),
    PLAYER(moveTime, "pm_time", 0),
    PLAYER(number, "numObj", 10),
    PLAYER(origin[0], "origin[0]", 0),
    PLAYER(origin[1], "origin[1]", 0),
    PLAYER(origin[2], "origin[2]", 0),
    PLAYER(velocity[0], "velocity[0]", 0),
    PLAYER(velocity[1], "velocity[1]", 0),
    PLAYER(velocity[2], "velocity[2]", 0),
    PLAYER(gravity, "gravity", 0),
    PLAYER(speed, "speed", 0),
    PLAYER(deltaAngles[0], "delta_angles[0]", 16),
    PLAYER(deltaAngles[1], "delta_angles[1]", 16),
    PLAYER(deltaAngles[2], "delta_angles[2]", 16),
    PLAYER(eventSequence, "eventSequence", 16),
    PLAYER(events[0], "events[0]", 8),
    PLAYER(events[1], "events[1]", 8),
    PLAYER(eventParms[0], "eventParms[0]", 8),
    PLAYER(eventParms[1], "eventParms[1]", 8),
    PLAYER(externalEvent, "externalEvent", 10),
    PLAYER(externalEventParm, "externalEventParm", 8),
    PLAYER(viewAngles[0], "viewangles[0]", 0),
    PLAYER(viewAngles[1], "viewangles[1]", 0),
    PLAYER(viewAngles[2], "viewangles[2]", 0),
    PLAYER(viewHeight, "viewheight", -8),
    PLAYER(damageEvent, "damageEvent", 8),
    PLAYER(damageYaw, "damageYaw", 8),
    PLAYER(damagePitch, "damagePitch", 8),
    PLAYER(damageCount, "damageCount", 8),
    PLAYER(grapple[0], "grapplePoint[0]", 0),
    PLAYER(grapple[1], "grapplePoint[1]", 0),
    PLAYER(grapple[2], "grapplePoint[2]", 0),
    PLAYER(groundObject, "groundObjectNum", 10),
    MODEL_FIELDS(PlayerDeltaState),
    NET_FIELD(PlayerDeltaState, loopSound, "loopSound", 8, FIELD_SOUND),
    PLAYER(renderFx, "rfFlags", 32),
    PLAYER(organState, "organ_state", 16),
    PLAYER(autoSwitch, "autoswitch", 1)
};
#undef PLAYER
#undef MODEL_FIELDS
#undef NET_FIELD

extern unsigned char g_modelIndices[];
extern int g_precachedModels[], g_precachedModelCount;
extern char*** g_modelTable;
extern int g_showNet, g_explicitChanges, g_indexedChanges;
extern int g_clientModels[], g_clientSounds[];
}

#define INT_AT(p) (*(int*)((char*)(p) + field->offset))
#define BYTE_AT(p) (*((unsigned char*)(p) + field->offset))
#define FLOAT_AT(p) (*(float*)((char*)(p) + field->offset))
#define READ_BITS(bits) g_networkMessages.NetworkMessageReadBits(msg, bits)
#define READ_POS (msg->bit_offset == 0 ? msg->read_byte_position * 8 - 10 : \
                  msg->read_byte_position * 8 + msg->bit_offset - 17)

// 0x10001600
void NetworkDelta::NetworkMessageParseDeltaObject(ShineSizeBuffer* msg, EntityDeltaState* from,
                                                  EntityDeltaState* to, int number) {
    if (number < 0 || number >= 1024)
        g_pEngineHost->ErrorFormatted(
            "CNet::mfParseDeltaObject: bad delta object num (%i)", number);
    int start, value;
    if (g_showNet == 1)
        start = READ_POS;
    if (READ_BITS(1) == 1) {
        memset(to, 0, sizeof(*to));
        to->number = 0;
        if (g_showNet == 1)
            g_pEngineHost->PrintFormatted(5, " %3i: #%-3i remove\n", msg->read_byte_position, number);
        return;
    }
    if (!READ_BITS(1)) {
        *to = *from;
        to->number = number;
        return;
    }
    if (g_showNet == 1)
        g_pEngineHost->PrintFormatted(5, " %3i: #%-3i ", msg->read_byte_position, number);

    // Selector 31 carries all 54 change bits. The other selectors index presets.
    int index = READ_BITS(5);
    NetObjectMask mask;
    unsigned char* explicitBits = (unsigned char*)&mask;
    unsigned char* changed;
    int i;
    if (index == 31) {
        ++g_explicitChanges;
        for (i = 0; i + 8 <= 54; i += 8)
            explicitBits[i >> 3] = msg->read_byte_position + 1 > msg->used ? -1 : (unsigned char)READ_BITS(8);
        explicitBits[i >> 3] = READ_BITS(6);
        changed = explicitBits;
        if (g_showNet == 1)
            g_pEngineHost->PrintFormatted(5, "<cm> ");
    } else {
        ++g_indexedChanges;
        changed = (unsigned char*)&g_commonChanges[index];
        if (g_showNet == 1)
            g_pEngineHost->PrintFormatted(5, "<%2i> ", index);
    }

    to->number = number;
    NetFieldDesc* field;
    for (i = 0; i < 54; ++i) {
        field = &g_entityFields[i];
        int flags = field->flags;
        if (!(changed[i >> 3] & (1 << (i & 7)))) {
            if (!(flags & FIELD_BYTE))
                INT_AT(to) = INT_AT(from);
            else
                BYTE_AT(to) = BYTE_AT(from);
        } else if (field->bits == 0) {
            if (!READ_BITS(1)) {
                value = READ_BITS(13) - 4096;
                FLOAT_AT(to) = value;
                if (g_showNet == 1)
                    g_pEngineHost->PrintFormatted(5, " %s:%i", field->name, value);
            } else {
                value = READ_BITS(32);
                INT_AT(to) = value;
                if (g_showNet == 1) {
                    int copy = value;
                    g_pEngineHost->PrintFormatted(5, " %s:%f", field->name, *(float*)&copy);
                }
            }
        } else {
            value = READ_BITS(field->bits);
            if (flags & FIELD_MODEL)
                value = g_clientModels[value];
            else if (flags & FIELD_SOUND)
                value = g_clientSounds[value];
            if (flags & FIELD_BYTE)
                BYTE_AT(to) = value;
            else
                INT_AT(to) = value;
            if (g_showNet == 1)
                g_pEngineHost->PrintFormatted(5, " %s:%i", field->name, value);
        }
    }
    if (g_showNet == 1)
        g_pEngineHost->PrintFormatted(5, " (%i bits)\n", READ_POS - start);
}

// 0x10001990
void NetworkDelta::NetworkMessageWriteDeltaObject(ShineSizeBuffer* msg, EntityDeltaState* from,
                                                  EntityDeltaState* to, int force) {
    if (!to) {
        if (!from)
            return;
        NetworkMessageWriteBits(msg, from->number, 10);
        NetworkMessageWriteBits(msg, 1, 1);
        return;
    }
    // The writer accepts 1024 and reports the baseline number on error.
    if (to->number < 0 || to->number > 1024)
        g_pEngineHost->ErrorFormatted(
            "CNet::mfMSG_WriteDeltaObject: bad object number: %i", from->number);
    NetObjectMask changes;
    changes.low = changes.high = 0;
    int i;
    NetFieldDesc* field;
    for (i = 0; i < 54; ++i) {
        field = &g_entityFields[i];
        if ((!(field->flags & FIELD_BYTE) && INT_AT(to) != INT_AT(from)) ||
            ((field->flags & FIELD_BYTE) && BYTE_AT(to) != BYTE_AT(from)))
            ((unsigned char*)&changes)[i >> 3] |= 1 << (i & 7);
    }
    if (!changes.low && !changes.high) {
        if (!force)
            return;
        NetworkMessageWriteBits(msg, to->number, 10);
        NetworkMessageWriteBits(msg, 0, 1);
        NetworkMessageWriteBits(msg, 0, 1);
        return;
    }
    int index;
    for (i = 0; i < 31; ++i) {
        if (changes.low == g_commonChanges[i].low && changes.high == g_commonChanges[i].high) {
            index = i;
            ++g_commonChanges[i].uses;
            goto found;
        }
    }
    index = -1;
found:
    NetworkMessageWriteBits(msg, to->number, 10);
    NetworkMessageWriteBits(msg, 0, 1);
    NetworkMessageWriteBits(msg, 1, 1);
    NetworkMessageWriteBits(msg, index, 5);
    if (index == -1) {
        for (i = 0; i + 8 <= 54; i += 8)
            NetworkMessageWriteBits(msg, ((unsigned char*)&changes)[i >> 3], 8);
        NetworkMessageWriteBits(msg, ((unsigned char*)&changes)[i >> 3], 6);
    }
    for (i = 0; i < 54; ++i) {
        field = &g_entityFields[i];
        if ((!(field->flags & FIELD_BYTE) && INT_AT(to) != INT_AT(from)) ||
            ((field->flags & FIELD_BYTE) && BYTE_AT(to) != BYTE_AT(from))) {
            if (!field->bits) {
                float value = FLOAT_AT(to);
                int integer = (int)value;
                if (integer == value && integer + 4096 > 0 && integer + 4096 < 8192) {
                    NetworkMessageWriteBits(msg, 0, 1);
                    NetworkMessageWriteBits(msg, integer + 4096, 13);
                } else {
                    NetworkMessageWriteBits(msg, 1, 1);
                    NetworkMessageWriteBits(msg, INT_AT(to), 32);
                }
            } else if (field->flags & FIELD_MODEL) {
                NetworkMessageWriteBits(msg, g_modelIndices[BYTE_AT(to)], field->bits);
            } else {
                NetworkMessageWriteBits(msg, INT_AT(to), field->bits);
            }
        }
    }
}

// 0x10001cc0
void NetworkDelta::NetworkWritePlayerStateDelta(ShineSizeBuffer* msg, PlayerDeltaState* from,
                                                PlayerDeltaState* to) {
    PlayerDeltaState empty;
    if (!from) {
        memset(&empty, 0, sizeof(empty));
        from = &empty;
    }
    int i;
    NetFieldDesc* field;
    for (i = 0; i < 52; ++i) {
        field = &g_playerFields[i];
        int flags = field->flags;
        if ((!(flags & FIELD_BYTE) && INT_AT(to) != INT_AT(from)) ||
            ((flags & FIELD_BYTE) && BYTE_AT(to) != BYTE_AT(from))) {
            NetworkMessageWriteBits(msg, 1, 1);
            if (!field->bits) {
                float value = FLOAT_AT(to);
                int integer = (int)value;
                if (integer == value && integer + 4096 > 0 && integer + 4096 < 8192) {
                    NetworkMessageWriteBits(msg, 0, 1);
                    NetworkMessageWriteBits(msg, integer + 4096, 13);
                } else {
                    NetworkMessageWriteBits(msg, 1, 1);
                    NetworkMessageWriteBits(msg, INT_AT(to), 32);
                }
            } else if (flags & FIELD_MODEL) {
                int model = BYTE_AT(to);
                int index = 0;
                for (int j = 0; j < g_precachedModelCount; ++j) {
                    if (g_precachedModels[j] == model) {
                        index = j;
                        break;
                    }
                }
                if (!index && model)
                    g_pEngineHost->ErrorFormatted(
                        "Model '%s' not precached", (*g_modelTable)[model] + 4);
                NetworkMessageWriteBits(msg, index, field->bits);
            } else {
                NetworkMessageWriteBits(msg, INT_AT(to), field->bits);
            }
        } else {
            NetworkMessageWriteBits(msg, 0, 1);
        }
    }

    // Powerup times are compared as floats and transmitted as integers.
    int changed;
#define WRITE_ARRAY(member, bits) \
    changed = 0; \
    for (i = 0; i < 16; ++i) \
        if (from->member[i] != to->member[i]) \
            changed |= 1 << i; \
    if (changed) { \
        NetworkMessageWriteBits(msg, 1, 1); \
        NetworkMessageWriteBits(msg, changed, 16); \
        for (i = 0; i < 16; ++i) \
            if (changed & (1 << i)) \
                NetworkMessageWriteBits(msg, (int)to->member[i], bits); \
    } else { \
        NetworkMessageWriteBits(msg, 0, 1); \
    }
    WRITE_ARRAY(stats, 16)
    WRITE_ARRAY(persistant, 16)
    WRITE_ARRAY(ammo, 16)
    WRITE_ARRAY(powerups, 32)
#undef WRITE_ARRAY
}

// 0x100020d0
void NetworkDelta::NetworkReadPlayerStateDelta(ShineSizeBuffer* msg, PlayerDeltaState* from,
                                               PlayerDeltaState* to) {
    int value;
    int start;
    if (g_showNet == 1)
        start = READ_POS;
    PlayerDeltaState empty;
    if (!from) {
        memset(&empty, 0, sizeof(empty));
        from = &empty;
    }
    *to = *from;
    int i;
    NetFieldDesc* field;
    for (i = 0; i < 52; ++i) {
        field = &g_playerFields[i];
        if (!READ_BITS(1))
            continue;
        if (!field->bits) {
            if (!READ_BITS(1)) {
                value = READ_BITS(13) - 4096;
                FLOAT_AT(to) = value;
                if (g_showNet == 1)
                    g_pEngineHost->PrintFormatted(5, " %s:%i", field->name, value);
            } else {
                value = READ_BITS(32);
                INT_AT(to) = value;
                if (g_showNet == 1) {
                    int copy = value;
                    g_pEngineHost->PrintFormatted(5, " %s:%f", field->name, *(float*)&copy);
                }
            }
        } else {
            int flags = field->flags;
            value = READ_BITS(field->bits);
            if (!(flags & FIELD_BYTE))
                INT_AT(to) = value;
            else
                BYTE_AT(to) = value;
            if (g_showNet == 1)
                g_pEngineHost->PrintFormatted(5, " %s:%i", field->name, value);
            if (flags & FIELD_MODEL) {
                if (flags & FIELD_BYTE)
                    BYTE_AT(to) = g_clientModels[BYTE_AT(to)];
                else
                    INT_AT(to) = g_clientModels[INT_AT(to)];
            } else if (flags & FIELD_SOUND) {
                if (flags & FIELD_BYTE)
                    BYTE_AT(to) = g_clientSounds[BYTE_AT(to)];
                else
                    INT_AT(to) = g_clientSounds[INT_AT(to)];
            }
        }
    }

#define READ_ARRAY(member, bits) \
    if (READ_BITS(1)) { \
        if (g_showNet == 1) \
            g_pEngineHost->PrintFormatted(5, " " #member); \
        int changed = READ_BITS(16); \
        for (i = 0; i < 16; ++i) \
            if (changed & (1 << i)) \
                to->member[i] = READ_BITS(bits); \
    }
    READ_ARRAY(stats, 16)
    READ_ARRAY(persistant, 16)
    READ_ARRAY(ammo, 16)
    READ_ARRAY(powerups, 32)
#undef READ_ARRAY
    if (g_showNet == 1)
        g_pEngineHost->PrintFormatted(5, " (%i bits)\n", READ_POS - start);
}

#undef INT_AT
#undef BYTE_AT
#undef FLOAT_AT
#undef READ_BITS
#undef READ_POS

struct SocketChannel {
    int field00, obfuscationConfigured, peerSetting, droppedPackets, loopback;
    int incomingSequence, incomingAcknowledged, incomingReliableAck, incomingReliableSequence;
    int outgoingSequence, outgoingReliableSequence, lastReliableSendSequence;
    ShineSizeBuffer outgoing;
    unsigned char outgoingStorage[8192];
    ShineSizeBuffer queuedReliable;
    unsigned char queuedStorage[8192];
    ShineSizeBuffer incoming;
    unsigned char incomingStorage[65536];
    int unacknowledgedSize;
    unsigned char unacknowledgedData[8192];
    ShineSizeBuffer fragment;
    unsigned char fragmentStorage[65536];
    unsigned short localPort, peerPort;
};

struct NetworkSocketAddress {
    unsigned short family;
    char data[14];
};

struct ShineNetworkSocket {
    ShineNetworkSocket* next;
    double connectTime, lastMessageTime, lastSendTime;
    int inactive, canSend, sendNext, transportDriver, lanDriver, udpSocket;
    int driverData, ackSequence, sendSequence, sendLength;
    unsigned char sendMessage[8192];
    int unreliableSendSequence, unreliableReceiveSequence, receiveLength;
    unsigned char receiveMessage[8192];
    NetworkSocketAddress peerAddress;
    char peerText[128];
    SocketChannel channel;
};

typedef char NetworkSocketSize[(sizeof(ShineNetworkSocket) == 0x2a1a0) ? 1 : -1];
typedef char NetworkChannelSize[(sizeof(SocketChannel) == 0x260b8) ? 1 : -1];

struct CNetworkSubsystem {
    int activeClients, field04;
    double netTime;
    ShineSizeBuffer message;
    ShineNetworkSocket *freeSockets, *activeSockets;

    ShineNetworkSocket* NetworkAllocateSocketRecord();
    void NetworkFreeSocketRecord(ShineNetworkSocket* socket);
};

// 0x10002890
ShineNetworkSocket* CNetworkSubsystem::NetworkAllocateSocketRecord() {
    ShineNetworkSocket* socket = freeSockets;
    if (!socket)
        return 0;
    if (activeClients >= g_nServer_max_clients)
        return 0;
    freeSockets = socket->next;
    socket->next = activeSockets;
    activeSockets = socket;
    socket->inactive = 0;
    socket->connectTime = netTime;
    memset(&socket->peerAddress, 0, sizeof(socket->peerAddress));
    char* dest = socket->peerText;
    const char* text = "UNSET ADDRESS";
    while (*text)
        *dest++ = *text++;
    *dest = 0;
    socket->transportDriver = g_nNetActiveTransportDriver;
    socket->udpSocket = 0;
    socket->driverData = 0;
    socket->canSend = 1;
    socket->sendNext = 0;
    socket->lastMessageTime = netTime;
    socket->ackSequence = 0;
    socket->sendSequence = 0;
    socket->sendLength = 0;
    socket->unreliableSendSequence = 0;
    socket->unreliableReceiveSequence = 0;
    socket->receiveLength = 0;

    memset(&socket->channel, 0, sizeof(SocketChannel));
    socket->channel.incomingSequence = 0;
    socket->channel.outgoingSequence = 1;
    // The incoming buffer advertises 64 KiB, but this second clear spans 8 KiB.
    memset(socket->channel.incomingStorage, 0, 8192);
    memset(&socket->channel.incoming, 0, sizeof(ShineSizeBuffer));
    socket->channel.incoming.data = socket->channel.incomingStorage;
    socket->channel.incoming.capacity = 65536;
    memset(socket->channel.outgoingStorage, 0, 8192);
    memset(&socket->channel.outgoing, 0, sizeof(ShineSizeBuffer));
    socket->channel.outgoing.data = socket->channel.outgoingStorage;
    socket->channel.outgoing.capacity = 8192;
    memset(socket->channel.queuedStorage, 0, 8192);
    memset(&socket->channel.queuedReliable, 0, sizeof(ShineSizeBuffer));
    socket->channel.queuedReliable.data = socket->channel.queuedStorage;
    socket->channel.queuedReliable.capacity = 8192;
    memset(socket->channel.fragmentStorage, 0, 65536);
    memset(&socket->channel.fragment, 0, sizeof(ShineSizeBuffer));
    socket->channel.fragment.data = socket->channel.fragmentStorage;
    socket->channel.fragment.capacity = 65536;
    return socket;
}

// 0x10002a20
void CNetworkSubsystem::NetworkFreeSocketRecord(ShineNetworkSocket* socket) {
    if (socket == activeSockets) {
        activeSockets = activeSockets->next;
    } else {
        ShineNetworkSocket* prev;
        for (prev = activeSockets; prev; prev = prev->next) {
            if (prev->next == socket) {
                prev->next = socket->next;
                break;
            }
        }
        if (!prev)
            g_pEngineHost->ErrorFormatted("CNet::mfFreeSSocket: not active\n");
    }
    socket->next = freeSockets;
    freeSockets = socket;
    socket->inactive = 1;
}

struct NetworkDriverView {
    virtual int Initialize();
    virtual void Listen(int enable);
    int field04, initialized;
};

struct NetworkCommandView {
    int CommandArgumentsGetCount();
    char* CommandArgumentsGetByIndex(int);
};

struct CCommandBuffer;
extern CCommandBuffer g_commandBuffer;
extern "C" NetworkDriverView* g_networkDrivers[];
extern "C" int g_networkDriverCount;

// 0x10002a90
extern "C" void __cdecl NetworkListenCommand() {
    NetworkCommandView* commands = reinterpret_cast<NetworkCommandView*>(&g_commandBuffer);
    if (commands->CommandArgumentsGetCount() != 2) {
        g_pEngineHost->PrintFormatted(5, "\"listen\" is \"%u\"\n", 1);
        return;
    }
    g_net.listen = (bool)atoi(commands->CommandArgumentsGetByIndex(1));
    for (g_nNetActiveTransportDriver = 0; g_nNetActiveTransportDriver < g_networkDriverCount;
         ++g_nNetActiveTransportDriver) {
        NetworkDriverView* driver = g_networkDrivers[g_nNetActiveTransportDriver];
        if (driver->initialized)
            driver->Listen(g_net.listen);
    }
}
