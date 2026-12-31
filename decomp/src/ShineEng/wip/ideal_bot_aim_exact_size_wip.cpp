#include "ideal_classes.h"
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
void GetTargetDescriptorPosition(float*, CWaypointTargetDescriptor*);
void VectorToPitchYawAngles(const float*, float*);
void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);
int g_nBotControlsDebugLine;

enum {
    Grounded = 0x200, OnLadder = 0x100000, Ladder = 7,
    Airborne = 8, AirLatch = 16,
    MoveEnemy = 128, MoveObjective = 256, FollowPath = 512,
    Descending = 1024, FaceLadder = 2048, AimEnemy = 16384, AimPoint = 32768, LookAhead = 65536,
    ForwardButton = 4, BackButton = 8, LeftButton = 64, RightButton = 128,
    SpeedButton = 512, JumpButton = 2048, AttackButton = 4096, UpButton = 8192, DownButton = 16384
};

// The original evaluates each vector component in assignment order.
#define Copy(out, v) do { (out)[0] = (v)[0]; (out)[1] = (v)[1]; (out)[2] = (v)[2]; } while (0)
#define Sub(out, a, b) do { (out)[0] = (a)[0] - (b)[0]; (out)[1] = (a)[1] - (b)[1]; (out)[2] = (a)[2] - (b)[2]; } while (0)
#define Add(out, a, b) do { (out)[0] = (a)[0] + (b)[0]; (out)[1] = (a)[1] + (b)[1]; (out)[2] = (a)[2] + (b)[2]; } while (0)
static __forceinline void Scale(float* out, const float* v, float scale) {
    out[0] = v[0] * scale;
    out[1] = v[1] * scale;
    out[2] = v[2] * scale;
}
#define Negate(out, v) do { (out)[0] = -(v)[0]; (out)[1] = -(v)[1]; (out)[2] = -(v)[2]; } while (0)
#define Dot(a, b) ((a)[2]*(b)[2] + (a)[1]*(b)[1] + (a)[0]*(b)[0])
#define SquareXY(v) ((v)[1]*(v)[1] + (v)[0]*(v)[0])
static __forceinline float Normalize(float* v, bool flat = false, bool dbl = false) {
    float length = flat ? SquareXY(v) : Dot(v, v);
    unsigned bits = *(unsigned*)&length;
    if (!bits) goto zero;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    length = *(float*)&bits;
    if (!length) {
    zero:
        return 0;
    }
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
// The 3D and XY paths use different operand orders for the final multiply.
static __forceinline float InvSqrt(float y) {
    float x2 = y * 0.5f;
    *(unsigned*)&y = 0x5f3759df - (*(unsigned*)&y >> 1);
    return y * (1.5f - x2 * y * y);
}
static __forceinline void FastNormalize(float* v) {
    float inv = InvSqrt(Dot(v, v));
    if (inv) {
        v[0] *= inv;
        v[1] *= inv;
        v[2] *= inv;
    }
}
static __forceinline float InvSqrtSq(float* v) {
    float sq = v[2]*v[2] + v[1]*v[1] + v[0]*v[0];
    return InvSqrt(sq);
}
static __forceinline void FastNormalizeXY(float* v) { v[2] = 0; FastNormalize(v); }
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
static __forceinline void CopyEnt(float* out, CEntity* e) { unsigned x=((unsigned*)e->origin)[0], y=((unsigned*)e->origin)[1], z=((unsigned*)e->origin)[2]; ((unsigned*)out)[0]=x; ((unsigned*)out)[1]=y; ((unsigned*)out)[2]=z; }
static __forceinline void CopyNode(float* out, CWaypointNode* n) { unsigned x=((unsigned*)n->origin)[0], y=((unsigned*)n->origin)[1], z=((unsigned*)n->origin)[2]; ((unsigned*)out)[0]=x; ((unsigned*)out)[1]=y; ((unsigned*)out)[2]=z; }
static __forceinline void CopyObjPt(float* out, CIdealObjective* o) { unsigned x=((unsigned*)o->point)[0], y=((unsigned*)o->point)[1], z=((unsigned*)o->point)[2]; ((unsigned*)out)[0]=x; ((unsigned*)out)[1]=y; ((unsigned*)out)[2]=z; }
static __forceinline void GetEnvironmentPoint(CWaypointNode* node, int index, float* out) {
    if (node->groundObject) {
        out[0] = node->origin[0] - node->cargoOrigin[0] + node->envPoints[index][0];
        out[1] = node->origin[1] - node->cargoOrigin[1] + node->envPoints[index][1];
        out[2] = node->origin[2] - node->cargoOrigin[2] + node->envPoints[index][2];
    } else
        Copy(out, node->envPoints[index]);
}
static __forceinline void AdjustWater(float* p, CWaypointNode* node, CEntity* bot) {
    float lift = (node->waterLevel - node->averagePoi[2]) * 0.5;
    if (bot->playerState->airFinishedTime < g_flServer_game_time + 2.0)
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

void CIdealWorld::UpdateBotMovementAndAimControls() {
    SHINE_GUARD("CIdeal_AI_World::mfKnockOnKeys") {
        // Reuse the landing vectors for waypoint and step calculations.
        Vector3 offset;
        Vector3 correction;
        unsigned computed = 0;
        bool slow = false, enteringLadder = false;
        CPlayerState* ps = owner->playerState;
        ps->deltaAngles[0] = ps->deltaAngles[1] = ps->deltaAngles[2] = 0;
        Vector3 view = {0, 0, 0}, target, wish;
        Copy(view, ps->viewAngles);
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
                        case 0:
                            CopyEnt(target, owner);
                            break;
                        case 1:
                            g_nBotControlsDebugLine = 2523;
                            CopyObjPt(target, mainObjective);
                            break;
                        case 2:
                            if (mainObjective->waypoint) {
                                g_nBotControlsDebugLine = 2530;
                                CopyNode(target, (CWaypointNode*)mainObjective->waypoint);
                            }
                            break;
                        case 3:
                            if (mainObjective->carrying) {
                                g_nBotControlsDebugLine = 2537;
                                CopyEnt(target, (CEntity*)mainObjective->carrying);
                            }
                            break;
                        case 4:
                            g_nBotControlsDebugLine = 2544;
                            mainObjective->ValidateEnemy();
                            g_nBotControlsDebugLine = 2545;
                            if (mainObjective->enemy)
                                CopyEnt(target, (CEntity*)mainObjective->enemy);
                            break;
                        case 5:
                            if (mainObjective->defended) {
                                g_nBotControlsDebugLine = 2553;
                                CopyEnt(target, (CEntity*)mainObjective->defended);
                            }
                            break;
                        case 6:
                            g_nBotControlsDebugLine = 2560;
                            mainObjective->ValidateItem();
                            if (mainObjective->item) {
                                g_nBotControlsDebugLine = 2563;
                                CopyEnt(target, (CEntity*)mainObjective->item);
                                g_nBotControlsDebugLine = 2565;
                            } else CopyEnt(target, owner);
                            break;
                        }
                    }
                } else if (path.count > 0) {
                    CWaypointTargetDescriptor& desc = path.targets[path.cursor];
                    switch (desc.type) {
                    case 0:
                    case 1: {
                        CWaypointNode* node = desc.node;
                        if (motionFlags & Airborne) {
                            if (Near(node->origin, owner->origin, 192.0f) &&
                                fabs(owner->velocity[2]) < g_cvar_pl_jump_speed.numericValue &&
                                !(node->envFlags[desc.subIndex] & 3))
                                GetEnvironmentPoint(node, desc.subIndex, target);
                            else Copy(target, node->origin);
                        } else {
                            GetEnvironmentPoint(node, desc.subIndex, target);
                            if (node->envFlags[desc.subIndex] & 3) slow = true;
                        }
                        target[2] -= 30;
                        if (owner->flags & 0x400) slow = true;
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
                    case 2:
                        if (owner->flags & 0x400) slow = true;
                        // fall through
                    case 4:
                        target[0] = desc.position[0];
                        target[1] = desc.position[1];
                        target[2] = path.targets[path.cursor].position[2];
                        break;
                    case 5:
                    case 6:
                        if (owner->flags & 0x400) slow = true;
                        // fall through
                    default:
                        GetEnvironmentPoint(desc.node, desc.subIndex, target);
                        target[2] -= 30;
                    }
                    if (desc.node->hasWater) AdjustWater(target, desc.node, owner);
                    if (path.wait) Copy(target, owner->origin);
                } else Copy(target, owner->origin);
            } else Copy(target, owner->origin);
            Sub(wish, target, owner->origin);
        } else if ((flags & MoveEnemy) && owner->enemy) {
            g_nBotControlsDebugLine = 2664;
            Copy(target, owner->enemy->origin);
            g_nBotControlsDebugLine = 2665;
            Sub(wish, owner->enemy->origin, owner->origin);
        } else if ((flags & MoveObjective) && mainObjective) {
            g_nBotControlsDebugLine = 2669;
            Sub(wish, mainObjective->point, owner->origin);
        } else wish[0] = wish[1] = wish[2] = 0;

        bool restrictAir = false;
        float minAlignment = -1;
        if (!(motionFlags & Airborne)) {
            motionFlags &= ~AirLatch;
            if (!(controlFlags & FollowPath) && ((controlFlags & MoveEnemy) || !(controlFlags & MoveObjective)))
                Sub(wish, target, owner->origin);
        } else if (Dot(wish, wish) > 100) {
            Vector3 landing;
            float seconds = 0;
            if (PredictBotDescentAtHeight(landing, target[2], &seconds)) {
                float x = target[0] - landing[0];
                float y = target[1] - landing[1];
                offset[0] = x;
                offset[1] = y;
                offset[2] = target[2] - landing[2];
                if (Dot(offset, offset) < 200) {
                    wish[0] = wish[1] = wish[2] = 0;
                } else {
                    Vector3 side, travel;
                    side[0] = 0;
                    side[1] = 0;
                    side[2] = 0;
                    float distance = Normalize(offset);
                    float rate = distance / seconds;
                    float maximum = g_cvar_pl_maxairspeed.numericValue;
                    if (rate < g_cvar_pl_AirAccelerate.numericValue * 12.0) {
                        Vector3 cand;
                        Scale(cand, offset, rate);
                        Add(cand, cand, owner->velocity);
                        if (SquareXY(cand) <= maximum * maximum) {
                            Copy(owner->velocity, cand);
                            wish[0] = wish[1] = wish[2] = 0;
                            goto chooseView;
                        }
                    }
                    Sub(travel, landing, owner->origin);
                    float range = Normalize(travel, true);
                    Sub(correction, target, owner->origin);
                    float needed = Normalize(correction, true);
                    if (needed < range + 16 && distance < 100 && seconds > 2.2 && !(motionFlags & AirLatch)) {
                        wish[0] = wish[1] = wish[2] = 0;
                        motionFlags |= AirLatch;
                    } else {
                        motionFlags &= ~AirLatch;
                        float projection = Dot(travel, offset);
                        if (Dot(correction, travel) > 0.4) {
                            if (projection < -0.7) {
                                Copy(offset, owner->velocity);
                                offset[2] = 0;
                                if (!TooFast(offset, maximum)) {
                                    wish[0] = x;
                                    wish[1] = y;
                                    wish[2] = 0;
                                    goto chooseView;
                                }
                            }
                            Copy(offset, owner->velocity);
                            offset[2] = 0;
                            bool speeding = false;
                            if (TooFast(offset, maximum)) speeding = true;
                            float gap = (float)fabs(needed - range);
                            if (gap < 0.5) gap = 0.5f;
                            float reach = g_cvar_pl_AirAccelerate.numericValue * seconds * 12.0;
                            if (reach < 32) reach = 32;
                            float along = 0;
                            if (needed > range) {
                                if (speeding) {
                                    restrictAir = true;
                                    minAlignment = 0;
                                }
                                if (gap > reach) along = 1;
                                else if (gap > 8) along = (gap - 8) / (reach - 8);
                            } else if (gap > reach) along = -1;
                            else {
                                restrictAir = true;
                                if (gap > 8) along = -((gap - 8) / (reach - 8));
                                minAlignment = along * 0.8;
                            }
                            if (projection < 0.995) {
                                Scale(landing, travel, projection);
                                Sub(side, correction, landing);
                                Normalize(side, false, true);
                            }
                            float residual = distance * distance - gap * gap;
                            if (residual < 0) residual = 0;
                            float across = (float)sqrt(residual) / gap;
                            if (across > 10) across = 10;
                            Scale(travel, travel, along);
                            Scale(side, side, across);
                            Add(wish, travel, side);
                            Scale(wish, wish, 48);
                        } else {
                            wish[0] = x;
                            wish[1] = y;
                            wish[2] = 0;
                            goto chooseView;
                        }
                    }
                }
            } else Sub(wish, target, owner->origin);
        }
    chooseView:
        bool keepView = false, face = false;
        float turnLimit = GetIndexedClampedDigitFromAIString(4) + 2.0f;
        turnLimit = turnLimit * turnLimit * 0.5 + 8.0;
        if ((((controlFlags >> 1 & 0x200000) | (controlFlags & 0x200000)) >> 1) | (controlFlags & 0x100000)) {
            actionButtons &= ~0x8000;
            Vector3 end;
            if ((owner->flags & Grounded) && !path.direct && path.cursor > 0 && !path.stuck) {
                GetTargetDescriptorPosition(offset, &path.targets[path.cursor - 1]);
                GetTargetDescriptorPosition(end, &path.targets[path.cursor]);
                correction[0] = end[0] - offset[0];
                correction[1] = end[1] - offset[1];
                float distance = Normalize(correction, true, true);
                float vertical = owner->velocity[2];
                float jumpSpeed = owner->GetEntityJumpSpeed();
                vertical += jumpSpeed;
                float impact = g_cvar_tct_buhhh_kick_factor.numericValue *
                               g_cvar_tct_self_radius_damage_factor.numericValue *
                               g_cvar_w_missile_damage.numericValue;
                float mass = owner->mass;
                if (mass < 50) mass = 50;
                vertical += impact * (1600.0 / mass);
                float gravity = g_cvar_sv_gravity.numericValue;
                float height, rise;
                if (vertical > 0) {
                    height = vertical * vertical / (2 * gravity);
                    rise = (float)sqrt(2 * height / gravity);
                } else {
                    height = rise = 0;
                }
                height -= end[2] - owner->origin[2];
                float speed = distance / (rise + (float)sqrt(2 * height / gravity));
                if (speed > g_cvar_pl_maxspeed.numericValue) speed = g_cvar_pl_maxspeed.numericValue;
                correction[0] *= speed; correction[1] *= speed;
                owner->velocity[0] = (correction[0] + owner->velocity[0]) * 0.5;
                owner->velocity[1] = (correction[1] + owner->velocity[1]) * 0.5;
                actionButtons |= JumpButton;
            }
            end[0] = owner->velocity[0];
            end[1] = owner->velocity[1];
            float flight = (owner->playerState->viewHeight - g_cvar_w_missile_size.numericValue) /
                           g_cvar_w_missile_speed.numericValue;
            correction[0] = end[0] * flight + owner->origin[0];
            correction[1] = flight * end[1] + owner->origin[1];
            correction[2] = owner->origin[2];
            Add(correction, correction, owner->origin);
            Scale(correction, correction, 0.5f);
            Sub(view, correction, owner->origin);
            view[2] -= owner->playerState->viewHeight;
            Normalize(view);
            VectorToPitchYawAngles(view, view);
            Sub(correction, view, ps->viewAngles);
            WrapDelta(correction);
            Turn(input, correction);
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
                    Vector3 next, outgoing, incoming;
                    GetTargetDescriptorPosition(view, &path.targets[path.cursor]);
                    if (path.cursor < path.count - 1)
                        GetTargetDescriptorPosition(next, &path.targets[path.cursor + 1]);
                    else Copy(next, view);
                    Sub(outgoing, next, view);
                    float outLength = Normalize(outgoing, false, true);
                    Sub(incoming, view, owner->origin);
                    float inLength = Normalize(incoming, false, true);
                    double halfOut = outLength * 0.5;
                    outgoing[0] = (float)(outgoing[0] * halfOut);
                    outgoing[1] = (float)(outgoing[1] * halfOut);
                    outgoing[2] = (float)(outgoing[2] * halfOut);
                    Scale(incoming, incoming, inLength);
                    Add(view, incoming, outgoing);
                    Scale(view, view, 0.5f);
                } else {
                    g_nBotControlsDebugLine = 2996;
                    GetTargetDescriptorPosition(view, &path.targets[path.cursor]);
                    if (path.targets[path.cursor].node->hasWater && path.targets[path.cursor].node->poiType != Ladder && path.targets[path.cursor].type != 1 && path.targets[path.cursor].type != 2)
                        AdjustWater(view, path.targets[path.cursor].node, owner);
                    Sub(view, view, owner->origin);
                }
            }
            float xy = SquareXY(view);
            if (xy < 10000) view[2] *= xy * 0.0001f * 0.8 + 0.2;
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
            else if (path.count > 0) {
                int i = path.cursor;
                Vector3 previous, before;
                path.targets[i].node->ComputeWaypointDirectionAlignment(owner->origin);
                if (i > 0) {
                    path.targets[i - 1].node->ComputeWaypointDirectionAlignment(owner->origin);
                    GetTargetDescriptorPosition(correction, &path.targets[i]);
                    GetTargetDescriptorPosition(previous, &path.targets[i - 1]);
                    if (i < path.count - 1 && path.targets[i].node->poiType == Ladder) {
                        path.targets[i + 1].node->ComputeWaypointDirectionAlignment(owner->origin);
                        GetTargetDescriptorPosition(offset, &path.targets[i + 1]);
                    } else Copy(offset, correction);
                    if (i > 1) {
                        path.targets[i - 2].node->ComputeWaypointDirectionAlignment(owner->origin);
                        GetTargetDescriptorPosition(before, &path.targets[i - 2]);
                    } else Copy(before, previous);
                    if (fabs(correction[2] - owner->origin[2]) > 12.0) view[2] = correction[2] - owner->origin[2];
                    else if (fabs(correction[2] - previous[2]) > 12.0) view[2] = correction[2] - previous[2];
                    else if (fabs(offset[2] - correction[2]) > 12.0) view[2] = offset[2] - correction[2];
                    else if (fabs(offset[2] - previous[2]) > 12.0) view[2] = offset[2] - previous[2];
                    else if (fabs(offset[2] - before[2]) > 12.0) view[2] = offset[2] - before[2];
                    else view[2] = correction[2] - previous[2];
                } else {
                    GetTargetDescriptorPosition(correction, &path.targets[i]);
                    view[2] = correction[2] - owner->origin[2];
                }
                if (view[2] > 0.5) view[2] = 10;
                else if (view[2] < -0.5) view[2] = -10;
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
                    // Both samples write pitch in the original.
                    headAngles[0] = (rand() - 16383.0f) * headRotation[1] * (1.0f / 32767);
                    nextHeadAngleTime = g_flServer_game_time + headAnglePause;
                }
                Add(view, view, headAngles);
            }
        }
        Vector3 angles, forward, right, up, aim, forwardRight, forwardLeft;
        Copy(angles, ps->viewAngles);
        if (!keepView) {
            Vector3 turn;
            Copy(angles, view);
            Sub(turn, view, ps->viewAngles);
            if (g_cvar_ai_accuracy_correct.integerValue) {
                float aimError = 10.0f - GetIndexedClampedDigitFromAIString(0);
                float gain = aimError * (aimError * 0.2 + 1.0) * 0.008;
                float wobble = aimError * (aimError * 0.1 + 1.0) * 0.5;
                for (int axis = 0; axis < 2; ++axis) {
                    turn[axis] *= ((rand() & 32767) * (1.0f / 32767) - 0.7f) * gain + 1;
                    turn[axis] += ((rand() & 32767) * (1.0f / 32767) - 0.5f) * wobble;
                }
            }
            WrapDelta(turn);
            if (turn[1] > turnLimit) turn[1] = turnLimit;
            else if (turn[1] < -turnLimit) turn[1] = -turnLimit;
            if (turn[0] > turnLimit) turn[0] = turnLimit;
            else if (turn[0] < -turnLimit) turn[0] = -turnLimit;
            Add(angles, turn, ps->viewAngles);
            Turn(input, turn);
        }
        AnglesToForwardRightUpVectors(angles, forward, right, up);
        Copy(aim, forward);
        FastNormalizeXY(forward);
        FastNormalizeXY(right);
        Add(forwardRight, right, forward);
        FastNormalize(forwardRight);
        Sub(forwardLeft, forward, right);
        FastNormalize(forwardLeft);
        if ((controlFlags & 8) && (((unsigned)(owner->enemy != 0) & (controlFlags >> 18)) & 1)) {
            g_nBotControlsDebugLine = 3248;
            Vector3 enemyDir;
            Sub(enemyDir, owner->enemy->origin, owner->origin);
            FastNormalize(enemyDir);
            // The comparison loads field1408 as a single-precision value.
            if (Dot(enemyDir, aim) > *(float*)&field1408) computed |= AttackButton;
        }
        if (Dot(wish, wish) > 100) {
            bool ladder = false;
            Normalize(wish);
            // The path target now holds the ladder direction when available.
            if (((controlFlags & FaceLadder) || (owner->flags & OnLadder)) && owner->currentWaypoint) {
                if (owner->currentWaypoint->poiType != Ladder && !(owner->flags & OnLadder)) {
                    if (!path.direct && path.count > 0) {
                        short cursor = path.cursor;
                        if (path.targets[cursor].node->poiType == Ladder) {
                            Copy(target, path.targets[cursor].node->ladderDir);
                            ApproachLadder(wish, target);
                            ladder = true;
                        } else if (cursor < path.count - 1 && path.targets[cursor + 1].node->poiType == Ladder) {
                            Copy(target, path.targets[cursor + 1].node->ladderDir);
                            ApproachLadder(wish, target);
                            ladder = true;
                        } else if (cursor > 0 && path.targets[cursor - 1].node->poiType == Ladder) {
                            Copy(target, path.targets[cursor - 1].node->ladderDir);
                            ApproachLadder(wish, target);
                            ladder = true;
                        }
                    }
                } else {
                    g_nBotControlsDebugLine = 3267;
                    path.GetActiveLadderOrJumpDir(target, 0);
                    ApproachLadder(wish, target);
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
                speed = Normalize(velocity);
            }
            if (ladder && Dot(target, wish) > -0.05) {
                Add(direction, target, wish);
                direction[2] = 0;
                float inv = InvSqrtSq(direction);
                if (inv) { direction[0] *= inv; direction[1] *= inv; direction[2] *= inv; }
            } else {
                Copy(direction, wish);
                direction[2] = 0;
                float inv = InvSqrtSq(direction);
                if (inv) { direction[0] *= inv; direction[1] *= inv; direction[2] *= inv; }
            }
            float alignment = Dot(direction, velocity);
            Copy(samples[0], forwardLeft);
            Copy(samples[1], forward);
            Copy(samples[2], forwardRight);
            Copy(samples[3], right);
            float desired[4], moving[4];
            desired[0] = Dot(direction, forwardLeft);
            desired[1] = Dot(direction, forward);
            desired[2] = Dot(direction, forwardRight);
            desired[3] = Dot(direction, right);
            moving[0] = Dot(velocity, forwardLeft);
            moving[1] = Dot(velocity, forward);
            moving[2] = Dot(velocity, forwardRight);
            moving[3] = Dot(velocity, right);
            Vector3 stepDir;
            bool probe = false;
            if (!ladder && (owner->flags & Grounded) && !(motionFlags & Airborne) &&
                !(actionButtons & JumpButton) && !path.stuck && !path.direct && path.count > 0) {
                unsigned char type = path.targets[path.cursor].type;
                if (type != 4 && type != 7 && type != 9) probe = true;
            }
            float best = -1;
            int choice = -1;
            bool reverse = false, leaving = false;
            if (!path.stuck && ladder && !path.direct && path.count > 0 &&
                path.targets[path.cursor].node->poiType != Ladder) {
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
                        if (score > best && (freeMove || Dot(target, samples[i]) >= 0) &&
                            (!probe || TraceAndSlideBotStep(samples[i]))) {
                            choice = i;
                            best = score;
                            reverse = false;
                        }
                    }
                    if (minus <= alignment && minus <= -desired[i]) {
                        if (fabs(alignment) > 0.25 || slow) score = minus;
                        else score = 1 - (alignment + desired[i]);
                        if (score > best && (freeMove || Dot(target, samples[i]) <= 0)) {
                            bool supported = true;
                            if (probe) {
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
                            float dot = Dot(target, samples[i]);
                            if ((desired[i] < 0 && dot > 0) || (desired[i] > 0 && dot < 0)) continue;
                        }
                        if (probe) {
                            if (desired[i] >= 0) {
                                if (!TraceAndSlideBotStep(samples[i])) continue;
                            } else {
                                Negate(correction, samples[i]);
                                if (!TraceAndSlideBotStep(correction)) continue;
                            }
                        }
                        second = (float)fabs(desired[i]);
                        fallback = i;
                        fallbackReverse = desired[i] < 0;
                    }
                }
            } else {
                for (i = 0; i <= 3; ++i) {
                    if (fabs(desired[i]) > best) {
                        if (restrictAir) {
                            if (desired[i] > 0) {
                                if (moving[i] < minAlignment) continue;
                            } else if (-moving[i] > minAlignment) continue;
                        }
                        if (!freeMove) {
                            float dot = Dot(target, samples[i]);
                            if ((desired[i] < 0 && dot > 0) || (desired[i] > 0 && dot < 0)) continue;
                        }
                        if (probe) {
                            if (desired[i] >= 0) {
                                if (!TraceAndSlideBotStep(samples[i])) goto unsupported;
                            } else {
                                Negate(stepDir, samples[i]);
                                if (!TraceAndSlideBotStep(stepDir)) goto unsupported;
                            }
                        }
                        choice = i;
                        best = (float)fabs(desired[i]);
                        if (desired[i] < 0) reverse = true;
                        else reverse = false;
                        continue;
                    unsupported:
                        // This path changes the primary index but only the fallback sign.
                        if (choice == -1 && fabs(desired[i]) > second) {
                            if (desired[i] < 0) {
                                if (!TraceAndSlideBotStep(samples[i])) continue;
                                second = desired[i];
                                choice = i;
                                fallbackReverse = false;
                            } else {
                                Negate(correction, samples[i]);
                                if (!TraceAndSlideBotStep(correction)) continue;
                                second = -desired[i];
                                choice = i;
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
