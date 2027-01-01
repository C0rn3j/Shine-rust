#include "ideal_classes.h"
#include "bot_movement.h"
#include "entity_client.h"
#include "guard.h"
#include "console_variables.h"

extern "C" {
extern float g_flServer_game_time;
extern unsigned g_aFastSqrtMantissaTable[];
extern NetworkCvar g_cvar_pl_jump_speed, g_cvar_pl_AirAccelerate, g_cvar_pl_maxairspeed;
extern NetworkCvar g_cvar_pl_Accelerate, g_cvar_pl_maxspeed, g_cvar_sv_gravity;
extern NetworkCvar g_cvar_w_missile_damage, g_cvar_w_missile_size, g_cvar_w_missile_speed;
extern NetworkCvar g_cvar_tct_buhhh_kick_factor, g_cvar_tct_self_radius_damage_factor;
extern NetworkCvar g_cvar_ai_accuracy_correct;
__declspec(dllimport) int __cdecl rand();
double __cdecl fabs(double);
double __cdecl sqrt(double);
}
#pragma intrinsic(fabs, sqrt)
void VectorToPitchYawAngles(const float*, float*);
void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);
int g_nBotControlsDebugLine;

using namespace BotMovement;

// The original evaluates each vector component in assignment order.
#define Copy(out, v) do { (out)[0] = (v)[0]; (out)[1] = (v)[1]; (out)[2] = (v)[2]; } while (0)
#define Sub(out, a, b) do { (out)[0] = (a)[0] - (b)[0]; (out)[1] = (a)[1] - (b)[1]; (out)[2] = (a)[2] - (b)[2]; } while (0)
#define Add(out, a, b) do { (out)[0] = (a)[0] + (b)[0]; (out)[1] = (a)[1] + (b)[1]; (out)[2] = (a)[2] + (b)[2]; } while (0)
static __forceinline void AddVectors(float* out, const float* a, const float* b) {
    Add(out, a, b);
}

static __forceinline void Scale(float* out, const float* v, float scale) {
    out[0] = v[0] * scale;
    out[1] = v[1] * scale;
    out[2] = v[2] * scale;
}
#define Negate(out, v) do { (out)[0] = -(v)[0]; (out)[1] = -(v)[1]; (out)[2] = -(v)[2]; } while (0)
#define Dot(a, b) ((a)[2]*(b)[2] + (a)[1]*(b)[1] + (a)[0]*(b)[0])
#define SquareXY(v) ((v)[1]*(v)[1] + (v)[0]*(v)[0])
static __forceinline float FastSqrt(float square) {
    unsigned& bits = *(unsigned*)&square;
    if (!bits) return 0;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return *(float*)&bits;
}

static __forceinline float Normalize(float* v, bool flat = false, bool dbl = false) {
    float length = FastSqrt(flat ? SquareXY(v) : Dot(v, v));
    if (length == 0) return 0;
    if (dbl) {
        double inv = 1.0f / length;
        v[0] *= inv;
        v[1] *= inv;
        if (!flat) v[2] *= inv;
    } else {
        float inv = 1 / length;
        v[0] *= inv;
        v[1] *= inv;
        if (!flat) v[2] *= inv;
        else v[2] = 0;
    }
    return length;
}

static __forceinline double HorizontalDistance(float* v, float& distance) {
    double len = Normalize(v);
    return distance = len;
}
// The 3D and XY paths use different operand orders for the final multiply.
static __forceinline float FlatInvSqrt(float value) {
    float y = value;
    float half = y * 0.5f;
    unsigned bits = 0x5f3759df - (*(unsigned*)&y >> 1);
    float& scale = *(float*)&bits;
    return scale * (1.5f - half * scale * scale);
}

static __forceinline float InvSqrt(float value) {
    float y = value;
    float half = y * 0.5f;
    unsigned bits = 0x5f3759df - (*(unsigned*)&y >> 1);
    float& scale = *(float*)&bits;
    scale *= 1.5f - scale * (scale * half);
    return scale;
}

static __forceinline void FastNormalize(float* v) {
    float inv = InvSqrt(Dot(v, v));
    if (inv) {
        v[0] *= inv;
        v[1] *= inv;
        v[2] *= inv;
    }
}

static __forceinline float DirectionInvSqrt(float value) {
    float y = value;
    unsigned bits = 0x5f3759df - (*(unsigned*)&y >> 1);
    float scale = *(float*)&bits;
    float half = y * 0.5f;
    return scale * (1.5f - half * scale * scale);
}

static __forceinline void NormalizeForward(float* v) {
    float inv = FlatInvSqrt(Dot(v, v));
    if (inv) {
        v[0] *= inv;
        v[1] *= inv;
        v[2] *= inv;
    }
}

static __forceinline float InvSqrtSq(float* v) {
    float sq = v[2]*v[2] + v[1]*v[1] + v[0]*v[0];
    return DirectionInvSqrt(sq);
}

static __forceinline void FastNormalizeXY(float* v) { v[2] = 0; FastNormalize(v); }

static __forceinline float ViewScale(float square) {
    return square * 0.0001f * 0.8 + 0.2;
}

static __forceinline bool BelowSpeed(double limit, double velocity) {
    return limit > fabs(velocity);
}

static __forceinline bool Near(float* a, float* b, float radius) {
    float x = a[0] - b[0];
    if (fabs(x) > radius) return false;
    float y = a[1] - b[1];
    if (fabs(y) > radius) return false;
    float z = a[2] - b[2];
    if (fabs(z) > radius) return false;
    if (z*z + y*y + x*x > radius*radius) return false;
    return true;
}

static __forceinline bool TooFast(const float* v, float limit) {
    return v[0] > limit || v[0] < -limit || v[1] > limit || v[1] < -limit ||
           v[2] > limit || v[2] < -limit || SquareXY(v) > limit * limit;
}

static __forceinline bool TooFastFlat(const float* v, float limit) {
    return v[0] > limit || v[0] < -limit || v[1] > limit || v[1] < -limit ||
           0.0f > limit || 0.0f < -limit || SquareXY(v) > limit * limit;
}

static __forceinline void CopyFlat(float* out, const float* v) {
    out[0] = v[0];
    out[1] = v[1];
}

static __forceinline void CopyItem(float* out, CEntity* e) {
    unsigned x = ((unsigned*)e->origin)[0], y = ((unsigned*)e->origin)[1], z = ((unsigned*)e->origin)[2];
    ((unsigned*)out)[0] = x;
    ((unsigned*)out)[1] = y;
    ((unsigned*)out)[2] = z;
}

static __forceinline void CopyEnt(float* out, CEntity* e) {
    Copy(out, e->origin);
}

static __forceinline void CopyNode(float* out, CWaypointNode* n) {
    Copy(out, n->origin);
}

static __forceinline void CopyObjPt(float* out, CIdealObjective* o) {
    Copy(out, o->point);
}

static __forceinline void GetEnvironmentPoint(CWaypointNode* node, int index, float* out) {
    if (node->groundObject) {
        out[0] = node->origin[0] - node->cargoOrigin[0] + node->envPoints[index][0];
        out[1] = node->origin[1] - node->cargoOrigin[1] + node->envPoints[index][1];
        out[2] = node->origin[2] - node->cargoOrigin[2] + node->envPoints[index][2];
    } else
        Copy(out, node->envPoints[index]);
}

static __forceinline void AdjustWater(float* p, CWaypointNode* node, CIdealWorld* world) {
    float lift = (node->waterLevel - node->averagePoi[2]) * 0.5;
    if (world->owner->playerState->airFinishedTime < g_flServer_game_time + 2.0)
        lift = lift * 2 + 40;
    p[2] += lift;
}

static __forceinline void WrapDelta(float* delta) {
    for (int i = 0; i < 3; ++i) {
        if (delta[i] < -180) delta[i] += 360;
        else if (delta[i] > 180) delta[i] -= 360;
    }
}

static __forceinline void Turn(CBotInputController& input, const float* delta) {
    if (delta[1] > 0) input.buttons[1].value = delta[1] * 1600;
    else input.buttons[2].value = delta[1] * -1600;
    if (delta[0] > 0) input.buttons[6].value = delta[0] * 1600;
    else input.buttons[5].value = delta[0] * -1600;
}

static __forceinline void ApproachLadder(float* wish, const float* ladder) {
    if (wish[2] > 0 && Dot(ladder, wish) > 0) {
        Add(wish, ladder, wish);
        FastNormalize(wish);
    }
}

// Keep both assignments: VC6 counts them separately before merging the tails.
static __forceinline void FollowLadder(float* wish, const float* ladder, bool& found) {
    if (!(wish[2] > 0)) {
        found = true;
    } else {
        if (Dot(ladder, wish) > 0) {
            Add(wish, ladder, wish);
            FastNormalize(wish);
        }
        found = true;
    }
}

void CIdealWorld::UpdateBotMovementAndAimControls() {
    SHINE_GUARD("CIdeal_AI_World::mfKnockOnKeys") {
        Vector3 correction;
        unsigned computed = 0;
        CPlayerState* ps = owner->playerState;
        ps->deltaAngles[0] = ps->deltaAngles[1] = ps->deltaAngles[2] = 0;
        Vector3 view = {0, 0, 0}, target, wish;
        Copy(view, ps->viewAngles);
        bool slow = false, enteringLadder = false;
        Copy(target, owner->origin);
        unsigned flags = controlFlags;
        if (flags & FollowPath) {
            if (!path.stuck) {
                if (!path.direct && path.count > 0 && path.cursor >= path.count)
                    path.direct = 1;
                if (path.direct) {
                    g_nBotControlsDebugLine = 2514;
                    if (mainObjective) {
                        switch (mainObjective->moveTo) {
                        case MOVE_TO_NONE:
                            CopyEnt(target, owner);
                            break;
                        case MOVE_TO_TARG_POI:
                            g_nBotControlsDebugLine = 2523;
                            CopyObjPt(target, mainObjective);
                            break;
                        case MOVE_TO_RPOINT:
                            if (mainObjective->waypoint) {
                                g_nBotControlsDebugLine = 2530;
                                CopyNode(target, (CWaypointNode*)mainObjective->waypoint);
                            }
                            break;
                        case MOVE_TO_CARRYING:
                            if (mainObjective->carrying) {
                                g_nBotControlsDebugLine = 2537;
                                CopyEnt(target, (CEntity*)mainObjective->carrying);
                            }
                            break;
                        case MOVE_TO_ENEMY:
                            g_nBotControlsDebugLine = 2544;
                            mainObjective->ValidateEnemy();
                            g_nBotControlsDebugLine = 2545;
                            if (mainObjective->enemy)
                                CopyEnt(target, (CEntity*)mainObjective->enemy);
                            break;
                        case MOVE_TO_DEFENDED:
                            if (mainObjective->defended) {
                                g_nBotControlsDebugLine = 2553;
                                CopyEnt(target, (CEntity*)mainObjective->defended);
                            }
                            break;
                        case MOVE_TO_TARGITEM:
                            g_nBotControlsDebugLine = 2560;
                            mainObjective->ValidateItem();
                            if (mainObjective->item) {
                                g_nBotControlsDebugLine = 2563;
                                CopyItem(target, (CEntity*)mainObjective->item);
                                g_nBotControlsDebugLine = 2565;
                            } else CopyEnt(target, owner);
                            break;
                        }
                    }
                    goto targetSelected;
                } else if (path.count > 0) {
                    CWaypointTargetDescriptor& desc = path.targets[path.cursor];
                    switch (desc.type) {
                    case CHANGE_BY_RPOINT:
                    case CHANGE_BY_ENVPOINT: {
                        CWaypointNode* node;
                        if (motionFlags & Airborne) {
                            node = desc.node;
                            if (Near(node->origin, owner->origin, 192.0f) &&
                                BelowSpeed(g_cvar_pl_jump_speed.numericValue, owner->velocity[2]) &&
                                !(node->envFlags[desc.subIndex] & 3))
                                GetEnvironmentPoint(node, desc.subIndex, target);
                            else Copy(target, node->origin);
                        } else {
                            int index = desc.subIndex;
                            node = desc.node;
                            GetEnvironmentPoint(node, index, target);
                            if (node->envFlags[index] & 3) slow = true;
                        }
                        target[2] -= 30;
                        if (owner->flags & PartialGround) slow = true;
                        if (path.cursor > 0) {
                            bool ground = false;
                            if (owner->flags & Grounded) ground = true;
                            else slow = false;
                            bool swimming = false;
                            if (owner->inWater > 0) {
                                swimming = true;
                                slow = false;
                            }
                            bool onLadder = false;
                            if (owner->flags & OnLadder) onLadder = true;
                            if ((ground || swimming) && !onLadder && node->poiType == Ladder &&
                                path.targets[path.cursor - 1].node->poiType != Ladder) {
                                slow = true;
                                enteringLadder = true;
                            }
                        }
                        break;
                    }
                    case CHANGE_BY_POINT:
                        if (owner->flags & PartialGround) slow = true;
                        // fall through
                    case CHANGE_BY_POINT_AND_FLY:
                        target[0] = desc.position[0];
                        target[1] = desc.position[1];
                        target[2] = path.targets[path.cursor].position[2];
                        break;
                    case CHANGE_BY_MGM_LINK:
                    case CHANGE_BY_MGM_FRAME:
                        if (owner->flags & PartialGround) slow = true;
                        // fall through
                    default:
                        GetEnvironmentPoint(desc.node, desc.subIndex, target);
                        target[2] -= 30;
                    }
                    if (desc.node->hasWater) AdjustWater(target, desc.node, this);
                    if (path.wait) Copy(target, owner->origin);
                } else Copy(target, owner->origin);
            } else Copy(target, owner->origin);
        targetSelected:
            Sub(wish, target, owner->origin);
        } else if ((flags & MoveEnemy) && owner->enemy) {
            g_nBotControlsDebugLine = 2664;
            CopyEnt(target, owner->enemy);
            g_nBotControlsDebugLine = 2665;
            Sub(wish, owner->enemy->origin, owner->origin);
        } else if ((flags & MoveObjective) && mainObjective) {
            g_nBotControlsDebugLine = 2669;
            Sub(wish, mainObjective->point, owner->origin);
        } else wish[0] = wish[1] = wish[2] = 0;

        // The airborne correction and rocket jump share scalar storage.
        float launchSpeed, along;
        bool restrictAir = false;
        float minAlignment = -1;
        bool keepView;
        float turnLimit;
        {
            Vector3 offset, side;
            if (!(motionFlags & Airborne)) {
                motionFlags &= ~AirLatch;
                if (!(controlFlags & FollowPath) && ((controlFlags & MoveEnemy) || !(controlFlags & MoveObjective)))
                    Sub(wish, target, owner->origin);
            } else if (Dot(wish, wish) > 100) {
                Vector3 landing;
                float seconds = 0;
                if (PredictBotDescentAtHeight(landing, target[2], &seconds)) {
                    Sub(offset, target, landing);
                    if (Dot(offset, offset) < 200) {
                        wish[0] = wish[1] = wish[2] = 0;
                    } else {
                        Vector3 travel;
                        side[0] = 0;
                        side[1] = 0;
                        side[2] = 0;
                        float distance = Normalize(offset);
                        float rate = distance / seconds;
                        float limit = g_cvar_pl_maxairspeed.numericValue;
                        double acceleration = g_cvar_pl_AirAccelerate.numericValue;
                        if (rate < acceleration * 12.0) {
                            Vector3 candidate;
                            Scale(candidate, offset, rate);
                            Add(candidate, candidate, owner->velocity);
                            if (SquareXY(candidate) <= limit * limit) {
                                Copy(owner->velocity, candidate);
                                wish[0] = wish[1] = wish[2] = 0;
                                goto chooseView;
                            }
                        }
                        Sub(travel, landing, owner->origin);
                        travel[2] = 0;
                        float range = Normalize(travel);
                        Sub(correction, target, owner->origin);
                        correction[2] = 0;
                        float needed;
                        double test = HorizontalDistance(correction, needed);
                        if (test < range + 16 && distance < 100 && seconds > 2.2 && !(motionFlags & AirLatch)) {
                            wish[0] = wish[1] = wish[2] = 0;
                            motionFlags |= AirLatch;
                        } else {
                            motionFlags &= ~AirLatch;
                            float projection = Dot(travel, offset);
                            if (Dot(correction, travel) > 0.4) {
                                Vector3 flat;
                                CopyFlat(flat, owner->velocity);
                                if (projection < -0.7) {
                                    if (!TooFastFlat(flat, limit)) {
                                        wish[0] = target[0] - landing[0];
                                        wish[1] = target[1] - landing[1];
                                        wish[2] = 0;
                                        goto chooseView;
                                    }
                                }
                                CopyFlat(flat, owner->velocity);
                                bool speeding = false;
                                if (TooFastFlat(flat, limit)) speeding = true;
                                limit = (float)fabs(needed - range);
                                if (limit < 0.5) limit = 0.5f;
                                float reach = g_cvar_pl_AirAccelerate.numericValue * seconds * 12.0;
                                if (reach < 32) reach = 32;
                                along = 0;
                                if (needed > range) {
                                    if (speeding) {
                                        restrictAir = true;
                                        minAlignment = 0;
                                    }
                                    if (limit > reach) along = 1;
                                    else if (limit > 8) along = (limit - 8) / (reach - 8);
                                } else if (limit > reach) along = -1;
                                else {
                                    restrictAir = true;
                                    if (limit > 8) along = -((limit - 8) / (reach - 8));
                                    minAlignment = along * 0.8;
                                }
                                if (projection < 0.995) {
                                    Vector3 projected;
                                    Scale(projected, travel, projection);
                                    Sub(side, correction, projected);
                                    Normalize(side, false, true);
                                }
                                float residual = distance * distance - limit * limit;
                                if (residual < 0) residual = 0;
                                float across = (float)sqrt(residual) / limit;
                                if (across > 10) across = 10;
                                Scale(travel, travel, along);
                                Scale(side, side, across);
                                Add(wish, travel, side);
                                Scale(wish, wish, 48);
                            } else {
                                wish[0] = target[0] - landing[0];
                                wish[1] = target[1] - landing[1];
                                wish[2] = 0;
                                goto chooseView;
                            }
                        }
                    }
                } else Sub(wish, target, owner->origin);
            }
        chooseView:
            keepView = false;
            bool face = false;
            turnLimit = GetIndexedClampedDigitFromAIString(4) + 2.0f;
            turnLimit = turnLimit * turnLimit * 0.5 + 8.0;
            // VC6: folding the two previous requests into the current bit
            // emits the release shifts. Testing a combined mask loses them.
            if (((((controlFlags >> 1) & PreviousRocketJump) | (controlFlags & PreviousRocketJump)) >> 1) |
                (controlFlags & RocketJump)) {
                actionButtons &= ~Weapon0Button;
                Vector3 jump;
                Vector3 startPoint;
                Vector3 launch;
                if ((owner->flags & Grounded) && !path.direct && path.cursor > 0 && !path.stuck) {
                    Vector3 end;
                    GetTargetDescriptorPosition(startPoint, &path.targets[path.cursor - 1]);
                    GetTargetDescriptorPosition(end, &path.targets[path.cursor]);
                    launch[0] = end[0] - startPoint[0];
                    launch[1] = end[1] - startPoint[1];
                    float distance = Normalize(launch, true, true);
                    side[2] = owner->velocity[2];
                    double vertical = side[2] + owner->GetEntityJumpSpeed();
                    double damage = g_cvar_w_missile_damage.numericValue;
                    double radius = g_cvar_tct_self_radius_damage_factor.numericValue;
                    launchSpeed = g_cvar_tct_buhhh_kick_factor.numericValue * radius * damage;
                    float mass = owner->mass;
                    if (mass < 50) mass = 50;
                    vertical += launchSpeed * (1600.0 / mass);
                    float gravity = g_cvar_sv_gravity.numericValue;
                    float height, rise;
                    if ((float)vertical > 0) {
                        height = vertical * vertical / (2 * gravity);
                        rise = (float)sqrt(2 * height / gravity);
                    } else {
                        height = rise = 0;
                    }
                    height -= end[2] - owner->origin[2];
                    launchSpeed = distance / (rise + (float)sqrt(2 * height / gravity));
                    double maximum = g_cvar_pl_maxspeed.numericValue;
                    if (launchSpeed > maximum) launchSpeed = g_cvar_pl_maxspeed.numericValue;
                    launch[0] *= launchSpeed;
                    launch[1] *= launchSpeed;
                    owner->velocity[0] = (launch[0] + owner->velocity[0]) * 0.5;
                    owner->velocity[1] = (launch[1] + owner->velocity[1]) * 0.5;
                    actionButtons |= JumpButton;
                }
                Vector3 motion;
                along = owner->velocity[0];
                motion[1] = owner->velocity[1];
                double missileSize = g_cvar_w_missile_size.numericValue;
                double missileSpeed = g_cvar_w_missile_speed.numericValue;
                float flight = (owner->playerState->viewHeight - missileSize) / missileSpeed;
                jump[2] = owner->origin[2];
                jump[0] = along * flight + owner->origin[0];
                jump[1] = flight * motion[1] + owner->origin[1];
                AddVectors(jump, jump, owner->origin);
                Scale(jump, jump, 0.5f);
                Sub(view, jump, owner->origin);
                view[2] -= owner->playerState->viewHeight;
                Normalize(view);
                VectorToPitchYawAngles(view, view);
                Vector3 delta;
                Sub(delta, view, ps->viewAngles);
                WrapDelta(delta);
                if (delta[1] > 0) input.buttons[1].value = delta[1] * 1600;
                else input.buttons[2].value = delta[1] * -1600;
                if (delta[0] > 0) input.buttons[6].value = delta[0] * 1600;
                else input.buttons[5].value = delta[0] * -1600;
                actionButtons |= AttackButton | JumpButton;
                goto emitCommand;
            }
            if (owner->currentWaypoint) {
                if (!path.stuck) {
                    char ground = (owner->flags >> 9) & 1;
                    if (!path.direct) face = path.GetActiveLadderOrJumpDir(0, ground);
                } else if (owner->currentWaypoint->poiType == Ladder && !(owner->flags & Grounded))
                    face = true;
            }
            if ((controlFlags & AimEnemy) && owner->enemy) {
                g_nBotControlsDebugLine = 2960;
                Sub(view, owner->enemy->origin, owner->origin);
            } else if (controlFlags & AimPoint) {
                Sub(view, aimTarget, owner->origin);
                view[2] -= 55;
            } else if (controlFlags & LookAhead) {
                if (path.direct && mainObjective) {
                    g_nBotControlsDebugLine = 2971;
                    Sub(view, mainObjective->point, owner->origin);
                } else if (path.count > 0) {
                    if (path.cursor < path.count - 1 && !path.targets[path.cursor].node->hasWater) {
                        g_nBotControlsDebugLine = 2979;
                        Vector3 outgoing;
                        Vector3 nextPoint;
                        GetTargetDescriptorPosition(view, &path.targets[path.cursor]);
                        if (path.cursor < path.count - 1)
                            GetTargetDescriptorPosition(nextPoint, &path.targets[path.cursor + 1]);
                        else Copy(nextPoint, view);
                        Sub(outgoing, nextPoint, view);
                        float outLength = Normalize(outgoing, false, true);
                        Vector3 incoming;
                        Sub(incoming, view, owner->origin);
                        float inLength = Normalize(incoming, false, true);
                        outgoing[0] = (float)(outgoing[0] * (outLength * 0.5));
                        outgoing[1] = (float)(outgoing[1] * (outLength * 0.5));
                        outgoing[2] = (float)(outgoing[2] * (outLength * 0.5));
                        Scale(incoming, incoming, inLength);
                        AddVectors(view, incoming, outgoing);
                        Scale(view, view, 0.5f);
                    } else {
                        g_nBotControlsDebugLine = 2996;
                        GetTargetDescriptorPosition(view, &path.targets[path.cursor]);
                        if (path.targets[path.cursor].node->hasWater &&
                            path.targets[path.cursor].node->poiType != Ladder &&
                            path.targets[path.cursor].type != CHANGE_BY_ENVPOINT &&
                            path.targets[path.cursor].type != CHANGE_BY_POINT)
                            AdjustWater(view, path.targets[path.cursor].node, this);
                        Sub(view, view, owner->origin);
                    }
                }
                if (SquareXY(view) < 10000) view[2] = view[2] * ViewScale(SquareXY(view));
                if (view[2] > 0) {
                    view[2] -= 64;
                    if (view[2] < 0) view[2] = 0;
                } else {
                    view[2] += 64;
                    if (view[2] > 0) view[2] = 0;
                }
            } else keepView = true;

            if (((controlFlags >> 11) & (unsigned)face) & 1) {
                keepView = false;
                if (owner->currentWaypoint->poiType == Ladder) {
                    view[0] = owner->currentWaypoint->ladderDir[0];
                    view[1] = owner->currentWaypoint->ladderDir[1];
                } else {
                    char ground = (owner->flags >> 9) & 1;
                    if (!path.direct && path.count > 0)
                        path.GetActiveLadderOrJumpDir(view, ground);
                }
                FastNormalizeXY(view);
                if (path.direct) view[2] = mainObjective->point[2] - (owner->origin[2] + 15);
                else {
                    int i = path.cursor;
                    if (path.count > 0) {
                        Vector3 previous;
                        Vector3 current, following, before;
                        path.targets[i].node->ComputeWaypointDirectionAlignment(owner->origin);
                        if (i > 0) {
                            path.targets[i - 1].node->ComputeWaypointDirectionAlignment(owner->origin);
                            GetTargetDescriptorPosition(current, &path.targets[i]);
                            GetTargetDescriptorPosition(previous, &path.targets[i - 1]);
                            if (i < path.count - 1 && path.targets[i].node->poiType == Ladder) {
                                path.targets[i + 1].node->ComputeWaypointDirectionAlignment(owner->origin);
                                GetTargetDescriptorPosition(following, &path.targets[i + 1]);
                            } else Copy(following, current);
                            if (i > 1) {
                                path.targets[i - 2].node->ComputeWaypointDirectionAlignment(owner->origin);
                                GetTargetDescriptorPosition(before, &path.targets[i - 2]);
                            } else Copy(before, previous);
                            if (fabs(current[2] - owner->origin[2]) > 12.0) view[2] = current[2] - owner->origin[2];
                            else if (fabs(current[2] - previous[2]) > 12.0) view[2] = current[2] - previous[2];
                            else if (fabs(following[2] - current[2]) > 12.0) view[2] = following[2] - current[2];
                            else if (fabs(following[2] - previous[2]) > 12.0) view[2] = following[2] - previous[2];
                            else if (fabs(following[2] - before[2]) > 12.0) view[2] = following[2] - before[2];
                            else view[2] = current[2] - previous[2];
                        } else {
                            GetTargetDescriptorPosition(current, &path.targets[i]);
                            view[2] = current[2] - owner->origin[2];
                        }
                        if (view[2] > 0.5) view[2] = 10;
                        else if (view[2] < -0.5) view[2] = -10;
                    }
                }
                if (view[2] > 0.3) actionButtons |= UpButton;
                else if (!(owner->flags & Grounded) && view[2] < -0.3) actionButtons |= DownButton;
            }
            if (!keepView) {
                FastNormalize(view);
                VectorToPitchYawAngles(view, view);
                if (~(controlFlags >> 23) & controlFlags & 1) {
                    if (nextHeadAngleTime < g_flServer_game_time) {
                        headAngles[0] = (rand() - 16383.0f) * headRotation[0] * (1.0f / 32767);
                        // Original bug: the yaw sample overwrites pitch. Both rand() calls matter.
                        headAngles[0] = (rand() - 16383.0f) * headRotation[1] * (1.0f / 32767);
                        nextHeadAngleTime = g_flServer_game_time + headAnglePause;
                    }
                    AddVectors(view, view, headAngles);
                }
            }
        }
        Vector3 angles, forward, right, up, aim, forwardRight, forwardLeft;
        Copy(angles, ps->viewAngles);
        if (!keepView) {
            Copy(angles, view);
            Sub(target, view, ps->viewAngles);
            if (g_cvar_ai_accuracy_correct.integerValue) {
                float aimError = 10.0f - GetIndexedClampedDigitFromAIString(0);
                float gain = aimError * (aimError * 0.2 + 1.0) * 0.008;
                float wobble = aimError * (aimError * 0.1 + 1.0) * 0.5;
                for (int axis = 0; axis < 2; ++axis) {
                    target[axis] *= ((rand() & 32767) * (1.0f / 32767) - 0.7f) * gain + 1;
                    target[axis] += ((rand() & 32767) * (1.0f / 32767) - 0.5f) * wobble;
                }
            }
            WrapDelta(target);
            if (target[1] > turnLimit) target[1] = turnLimit;
            else if (target[1] < -turnLimit) target[1] = -turnLimit;
            if (target[0] > turnLimit) target[0] = turnLimit;
            else if (target[0] < -turnLimit) target[0] = -turnLimit;
            Add(angles, target, ps->viewAngles);
            Turn(input, target);
        }
        AnglesToForwardRightUpVectors(angles, forward, right, up);
        aim[0] = forward[0];
        {
            const float* yz = forward + 1;
            aim[1] = yz[0];
            aim[2] = yz[1];
        }
        forward[2] = 0;
        NormalizeForward(forward);
        right[2] = 0;
        FastNormalize(right);
        Add(forwardRight, forward, right);
        FastNormalize(forwardRight);
        Sub(forwardLeft, forward, right);
        FastNormalize(forwardLeft);
        if ((controlFlags & 8) && (((unsigned)(owner->enemy != 0) & (controlFlags >> 18)) & 1)) {
            g_nBotControlsDebugLine = 3248;
            Vector3 enemyDir;
            Sub(enemyDir, owner->enemy->origin, owner->origin);
            FastNormalize(enemyDir);
            if (Dot(enemyDir, aim) > attackDotThreshold) computed |= AttackButton;
        }
        if (Dot(wish, wish) > 100) {
            bool ladder = false;
            Normalize(wish);
            Vector3 ladderDir;
            if (((controlFlags & FaceLadder) || (owner->flags & OnLadder)) && owner->currentWaypoint) {
                if (owner->currentWaypoint->poiType != Ladder && !(owner->flags & OnLadder)) {
                    if (!path.direct && path.count > 0) {
                        if (path.targets[path.cursor].node->poiType == Ladder) {
                            Copy(ladderDir, path.targets[path.cursor].node->ladderDir);
                            FollowLadder(wish, ladderDir, ladder);
                        } else if (path.cursor < path.count - 1 && path.targets[path.cursor + 1].node->poiType == Ladder) {
                            Copy(ladderDir, path.targets[path.cursor + 1].node->ladderDir);
                            ApproachLadder(wish, ladderDir);
                            ladder = true;
                        } else if (path.cursor > 0 && path.targets[path.cursor - 1].node->poiType == Ladder) {
                            Copy(ladderDir, path.targets[path.cursor - 1].node->ladderDir);
                            ApproachLadder(wish, ladderDir);
                            ladder = true;
                        }
                    }
                } else {
                    g_nBotControlsDebugLine = 3267;
                    path.GetActiveLadderOrJumpDir(ladderDir, 0);
                    ApproachLadder(wish, ladderDir);
                    ladder = true;
                }
            }
            if (wish[2] > 0.8) owner->QueueEvent(&eventHeap, 33, 4, 0.11f, 1, 2, 0, 1024, 256);

            Vector3 velocity, direction, samples[4];
            float speed;
            if (owner->velocity[0]*owner->velocity[0] + owner->velocity[1]*owner->velocity[1] +
                owner->velocity[2]*owner->velocity[2] < 16) {
                Copy(velocity, forward);
                speed = 0;
            } else {
                Copy(velocity, owner->velocity);
                velocity[2] = 0;
                float length = FastSqrt(Dot(velocity, velocity));
                if (length == 0) speed = 0;
                else {
                    speed = length;
                    length = 1 / length;
                    velocity[0] *= length;
                    velocity[1] *= length;
                    velocity[2] *= length;
                }
            }
            // Preserve the descending flag read even though the second ladder test subsumes it.
            if (((ladder &&
                ((owner->flags & OnLadder) ||
                 ((controlFlags & Descending) && Dot(ladderDir, wish) > -0.05))) || ladder) && Dot(ladderDir, wish) > -0.05) {
                Add(direction, ladderDir, wish);
                direction[2] = 0;
                float square = direction[0] * direction[0];
                square += direction[1] * direction[1];
                float inv = DirectionInvSqrt(square);
                if (inv) {
                    direction[0] *= inv;
                    direction[1] *= inv;
                    direction[2] *= inv;
                }
            } else {
                Copy(direction, wish);
                direction[2] = 0;
                float inv = InvSqrtSq(direction);
                if (inv) {
                    direction[0] *= inv;
                    direction[1] *= inv;
                    direction[2] *= inv;
                }
            }
            float alignment = Dot(direction, velocity);
            Copy(samples[0], forwardLeft);
            Copy(samples[1], forward);
            Copy(samples[2], forwardRight);
            Copy(samples[3], right);
            // Staging the forward products keeps the VC6 x87 evaluation order.
            float desired[4], moving[4];
            desired[0] = Dot(direction, forwardLeft);
            desired[1] = direction[2] * forward[2];
            desired[1] += direction[1] * forward[1];
            desired[1] += direction[0] * forward[0];
            desired[2] = direction[2] * forwardRight[2] + direction[1] * forwardRight[1] + direction[0] * forwardRight[0];
            desired[3] = direction[2] * right[2] + direction[1] * right[1];
            desired[3] += direction[0] * right[0];
            moving[0] = Dot(velocity, forwardLeft);
            moving[1] = velocity[2] * forward[2];
            moving[1] += velocity[1] * forward[1];
            moving[1] += velocity[0] * forward[0];
            moving[2] = velocity[2] * forwardRight[2] + velocity[1] * forwardRight[1] + velocity[0] * forwardRight[0];
            moving[3] = Dot(velocity, right);
            Vector3 reverseStep;
            bool probe = false;
            if (!ladder && (owner->flags & Grounded) && !(motionFlags & Airborne) &&
                !(actionButtons & JumpButton) && !path.stuck && !path.direct && path.count > 0) {
                unsigned char type = path.targets[path.cursor].type;
                if (type != CHANGE_BY_POINT_AND_FLY && type != CHANGE_BY_POINT_AND_JUMP &&
                    type != CHANGE_BY_POINT_AND_ROCKETJUMP) probe = true;
            }
            float best = -1;
            int choice = -1;
            bool reverse = false, leaving = false;
            if (!path.stuck && ladder && !path.direct && path.count > 0 &&
                path.targets[path.cursor].node->poiType != Ladder) {
                Vector3 stepDir;
                GetTargetDescriptorPosition(stepDir, &path.targets[path.cursor]);
                leaving = true;
            }
            float second = -1;
            int fallback = -1;
            bool fallbackReverse = false, freeMove = true;
            if (!(owner->flags & Grounded) && !owner->inWater && ladder && !(controlFlags & Descending) &&
                (owner->flags & OnLadder) && !leaving) freeMove = false;
            float accel = g_cvar_pl_Accelerate.numericValue * 128 * 0.1;
            accel *= 0.5;
            int i;
            if (alignment < 0.995 && !(motionFlags & Airborne) && (speed > accel || (slow && speed > accel * 0.5))) {
                for (i = 0; i <= 3; ++i) {
                    float minus = -moving[i];
                    float score;
                    if (moving[i] <= alignment && moving[i] <= desired[i]) {
                        if (fabs(alignment) > 0.25 || slow) score = moving[i];
                        else score = 1 - (alignment - desired[i]);
                        if (score > best && (freeMove || Dot(ladderDir, samples[i]) >= 0) &&
                            (!probe || TraceAndSlideBotStep(samples[i]))) {
                            choice = i;
                            best = score;
                            reverse = false;
                        }
                    }
                    if (minus <= alignment && minus <= -desired[i]) {
                        if (fabs(alignment) > 0.25 || slow) score = minus;
                        else score = 1 - (alignment + desired[i]);
                        if (score > best && (freeMove || Dot(ladderDir, samples[i]) <= 0)) {
                            bool supported = true;
                            if (probe) {
                                Vector3 stepDir;
                                Negate(stepDir, samples[i]);
                                if (!TraceAndSlideBotStep(stepDir)) supported = false;
                            }
                            if (supported) {
                                choice = i;
                                best = score;
                                reverse = true;
                                continue;
                            }
                        }
                    }
                    if (choice == -1 && fabs(desired[i]) > second) {
                        if (!freeMove) {
                            float dot = Dot(ladderDir, samples[i]);
                            if ((desired[i] < 0 && dot > 0) || (desired[i] > 0 && dot < 0)) continue;
                        }
                        if (probe) {
                            if (desired[i] >= 0) {
                                if (!TraceAndSlideBotStep(samples[i])) continue;
                            } else {
                                Negate(reverseStep, samples[i]);
                                if (!TraceAndSlideBotStep(reverseStep)) continue;
                            }
                        }
                        second = (float)fabs(desired[i]);
                        fallback = i;
                        fallbackReverse = desired[i] < 0;
                    }
                }
            } else {
                for (int j = 0; j <= 3; ++j) {
                    if (fabs(desired[j]) > best) {
                        if (restrictAir) {
                            if (desired[j] > 0) {
                                if (moving[j] < minAlignment) continue;
                            } else if (-moving[j] > minAlignment) continue;
                        }
                        if (!freeMove) {
                            float dot = Dot(ladderDir, samples[j]);
                            if ((desired[j] < 0 && dot > 0) || (desired[j] > 0 && dot < 0)) continue;
                        }
                        if (probe) {
                            if (desired[j] >= 0) {
                                if (!TraceAndSlideBotStep(samples[j])) goto unsupported;
                            } else {
                                Vector3 stepDir;
                                Negate(stepDir, samples[j]);
                                if (!TraceAndSlideBotStep(stepDir)) goto unsupported;
                            }
                        }
                        choice = j;
                        best = (float)fabs(desired[j]);
                        if (desired[j] < 0) reverse = true;
                        else reverse = false;
                        continue;
                    unsupported:
                        // This path changes the primary index but only the fallback sign.
                        if (choice == -1 && fabs(desired[j]) > second) {
                            if (desired[j] < 0) {
                                if (!TraceAndSlideBotStep(samples[j])) continue;
                                second = desired[j];
                                choice = j;
                                fallbackReverse = false;
                            } else {
                                Negate(reverseStep, samples[j]);
                                if (!TraceAndSlideBotStep(reverseStep)) continue;
                                second = -desired[j];
                                choice = j;
                                fallbackReverse = true;
                            }
                        }
                    }
                }
            }
            if (choice == -1) {
                choice = fallback;
                reverse = fallbackReverse;
            }
            if (slow && (!ladder || enteringLadder)) computed |= SpeedButton;
            switch (choice) {
            case 0:
                if (!reverse) computed |= ForwardButton | LeftButton;
                else computed |= BackButton | RightButton;
                break;
            case 1:
                if (!reverse) computed |= ForwardButton;
                else computed |= BackButton;
                break;
            case 2:
                if (!reverse) computed |= ForwardButton | RightButton;
                else computed |= BackButton | LeftButton;
                break;
            case 3:
                if (!reverse) computed |= RightButton;
                else computed |= LeftButton;
                break;
            }
        }
    emitCommand:
        g_nBotControlsDebugLine = 3677;
        // Forced actions bypass the mask on calculated movement and attacks.
        computed = (computed & allowedButtons) | actionButtons;
        g_nBotControlsDebugLine = 3678;
        input.UpdateBotCommandButtonStates(computed, owner->playerState, owner);
        g_nBotControlsDebugLine = 3679;
        input.BuildBotUserCmd(&((CSVPIdealBotObject*)owner)->command, (int)owner->playerState, owner);
    } catch (char* message) {
        throw message;
    } catch (...) {
        g_pEngineHost->ReportContext("%s at line %i", functionName, g_nBotControlsDebugLine);
        throw;
    }
}

#undef Copy
#undef Sub
#undef Add
#undef Dot
#undef SquareXY
#undef Negate
