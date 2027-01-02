#include "factories/server_objects.h"
#include "ideal_event_types.h"
#include "server_movement.h"
#include "server_services.h"
#include "server_waypoints.h"
#include "loading_text.h"
#include "console_variables.h"

extern "C" {
extern NetworkCvar g_cvar_sv_gravity, g_cvar_sv_PrecacheModels, g_cvar_ai_create_MGM_links;
extern NetworkCvar g_cvar_sv_ScoreBlue, g_cvar_sv_ScoreRed, g_cvar_sv_DomStat, g_cvar_sv_DomPoints;
extern CWorldEventHeap g_Ideal_ai_event_heap;
extern float g_flServer_game_time;
extern ShineIntrusiveLink g_moverList;
double __cdecl sqrt(double);
}
extern ShineIntrusiveLink g_botList;
extern CReferenceMap g_sBotWaypointGraph;
void VectorToPitchYawAngles(const float*, float*);
float WrapAngle360(float);

CSTorchObject::CSTorchObject() {}
CSTorchObject::~CSTorchObject() {}
int CSMovedObject::GetClassSize() { return sizeof(*this); }

void CSTorchObject::OnSpawn() {
    mass = 0;
    movementType = 0;
    velocity[0] = velocity[1] = velocity[2] = 0;
    angularVelocity[0] = angularVelocity[1] = angularVelocity[2] = 0;
    force[0] = force[1] = force[2] = 0;
    torque[0] = torque[1] = torque[2] = 0;
    flags |= 0x4000;
    solidType = 0;
    ServerObjectSetModelByName("decor\\torch.smd");
    if (!(spawnFlags & 0x1000)) OrientDecorTorchToWall();
    g_idealFallbackPool.ServerBroadcastSoundMessage("Ambient/torch.wav", 0, 0x81, this, origin, 0, 0, 0, 0);
    LinkToWorld();
}

static float torchOffsets[8][3] = {
    {64, 0, 0}, {0, 64, 0}, {-64, 0, 0}, {0, -64, 0},
    {48, 48, 0}, {-48, 48, 0}, {48, -48, 0}, {-48, -48, 0}
};

void CSTorchObject::OrientDecorTorchToWall() {
    float best = 1000;
    if (g_sServerCollisionWorld.CheckEntityStuckInWorld(this)) return;
    float point[3], end[3], normal[3];
    int hit = -1;
    for (int i = 0; i < 8; ++i) {
        float* v = torchOffsets[i];
        end[0] = origin[0];
        end[1] = origin[1];
        end[2] = origin[2];
        end[0] += v[0];
        end[1] += v[1];
        end[2] += v[2];
        ServerTraceResult trace;
        trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(origin, 0, 0, end, this, 0x103, 0);
        if (trace.fraction < 1.0) {
            float distance = (float)sqrt(v[2]*v[2] + v[0]*v[0] + v[1]*v[1]) * trace.fraction;
            if (distance < best) {
                hit = i;
                point[0] = trace.endPosition[0];
                point[1] = trace.endPosition[1];
                point[2] = trace.endPosition[2];
                normal[0] = trace.plane.normal[0];
                normal[1] = trace.plane.normal[1];
                normal[2] = trace.plane.normal[2];
                best = distance;
            }
        }
    }
    if (hit != -1) {
        origin[0] = point[0];
        origin[1] = point[1];
        origin[2] = point[2];
        float rotation[3];
        VectorToPitchYawAngles(normal, rotation);
        angles[1] = rotation[1] + 180;
        angles[1] = WrapAngle360(angles[1]);
        if (spawnFlags & 0x2000) angles[0] = rotation[0];
    }
}

static ShineTypedFieldDescriptor worldFields[] = {
    {"FogType", 0x46c, 3}, {"FogDensity", 0x47c, 2}, {"FogColor", 0x470, 5},
    {"SunColor", 0, 41}, {"SunOrg", 0, 41}, {"SkyColor", 0, 41}, {0, 0, 41}
};

CWorldspawn::CWorldspawn() {
    fogType = "None";
    fogColor[0] = fogColor[1] = fogColor[2] = fogDensity = 1;
    gravity = g_cvar_sv_gravity.numericValue;
}
CWorldspawn::~CWorldspawn() {}
int CWorldspawn::GetClassSize() { return sizeof(*this); }

int CWorldspawn::ParseKeyValue(char* key, char* value) {
    if (!key || !value || !FindCaseInsensitiveEntry(key, value, worldFields, 0)) return 0;
    return CEntity::ParseKeyValue(key, value);
}

void CWorldspawn::PrintFieldDescriptors(_iobuf* file) {
    if (file) {
        PrintTypedFieldDescriptors(file, worldFields);
        CEntity::PrintFieldDescriptors(file);
    }
}

void CWorldspawn::OnSpawn() {
    PrecacheWorldspawnResources();
    CEntity::OnSpawn();
    nextThinkTime = g_flServer_game_time + 10;
}

void CWorldspawn::OnThink() {
    for (ShineIntrusiveLink* link = g_moverList.next; link != &g_moverList; link = link->next) {
        CSMovedGeomModelObject* mover = (CSMovedGeomModelObject*)((char*)link - 0x500);
        mover->QueueEvent(
            &g_Ideal_ai_event_heap, AI_EVT_MGM_WORKING, IdealEvent::MoverDuty, 0.15f, 1, 0, 0, 1024, 256);
        if (g_cvar_ai_create_MGM_links.integerValue && g_sBotWaypointGraph.nodeCount > 0)
            g_sBotWaypointGraph.BuildMoverNavigationLinks(mover);
    }

    // Sort the bots by their existing deadlines, then spread them over one tick.
    CEntity* first = 0;
    int count = 0;
    ShineIntrusiveLink* cursor = g_botList.next;
    while (cursor != &g_botList) {
        CEntity* bot = (CSBotObject*)((char*)cursor - 0x4f4);
        cursor = cursor->next;
        ++count;
        bot->chain = 0;
        if (first) {
            CEntity* prev = 0;
            for (CEntity* p = first; p; p = p->chain) {
                if (p->nextThinkTime >= bot->nextThinkTime) {
                    if (p && p != bot) bot->chain = p;
                    break;
                }
                prev = p;
            }
            if (prev) {
                if (prev != bot) prev->chain = bot;
            } else first = bot;
        } else first = bot;
    }
    if (count > 0) {
        float step = (float)(0.1 / count);
        float time = first->nextThinkTime;
        for (CEntity* p = first; p; p = p->chain) {
            p->nextThinkTime = time;
            time += step;
        }
    }
    if (g_serverServices.GameRulesGetCurrentType() >= 3) {
        g_cvar_sv_ScoreBlue.ConsoleVariableMarkModified();
        g_cvar_sv_ScoreRed.ConsoleVariableMarkModified();
        if (g_serverServices.GameRulesGetCurrentType() == 5) {
            g_cvar_sv_DomStat.ConsoleVariableMarkModified();
            g_cvar_sv_DomPoints.ConsoleVariableMarkModified();
        }
    }
    if (g_cvar_ai_create_MGM_links.integerValue) {
        int seconds = g_cvar_ai_create_MGM_links.integerValue;
        if (seconds > 10) seconds = 10;
        else if (seconds < 1) seconds = 1;
        nextThinkTime = g_flServer_game_time + seconds;
    } else nextThinkTime = g_flServer_game_time + 5;
}

void CWorldspawn::PrecacheWorldspawnResources() {
    fogType = "None";
    fogColor[0] = fogColor[1] = fogColor[2] = fogDensity = 1;
    gravity = g_cvar_sv_gravity.numericValue;

    g_appScreen.ClientSetAndDrawLoadingText(Localized(NameHandle("PrecacheWorldData", 0)),
                                           4, 1, -1, g_loadingProgress);
    g_loadingProgress += 5;

    g_appScreen.ClientSetAndDrawLoadingText(Localized(NameHandle("PrecachePistol", 0)),
                                           5, 1, -1, g_loadingProgress);
    g_serverServices.ServerPrecacheModel("pistol/pistol.smd");
    g_serverServices.ServerPrecacheModel("level/pistol.smd");
    g_serverServices.ServerPrecacheModel("hands/pistol.smd");
    g_serverServices.ServerPrecacheSound("weapon/pistol/shot_2.wav");

    g_appScreen.ClientSetAndDrawLoadingText(Localized(NameHandle("PrecacheMachinegun", 0)),
                                           5, 1, -1, g_loadingProgress);
    g_serverServices.ServerPrecacheModel("machinegun/machinegun.smd");
    g_serverServices.ServerPrecacheModel("level/machinegun.smd");
    g_serverServices.ServerPrecacheModel("hands/machinegun.smd");
    g_serverServices.ServerPrecacheSound("weapon/mg/mg_1.wav");
    g_serverServices.ServerPrecacheSound("weapon/mg/mg_2.wav");
    g_serverServices.ServerPrecacheEffector("FlashGun", 0);
    g_serverServices.ServerPrecacheEffector("LittleFlashGun", 0);

    g_appScreen.ClientSetAndDrawLoadingText(Localized(NameHandle("PrecacheShotgun", 0)),
                                           5, 1, -1, g_loadingProgress);
    g_serverServices.ServerPrecacheModel("shotgun/shotgun.smd");
    g_serverServices.ServerPrecacheModel("level/shotgun.smd");
    g_serverServices.ServerPrecacheModel("hands/shotgun.smd");
    g_serverServices.ServerPrecacheSound("weapon/shotgun/shot_1.wav");
    g_serverServices.ServerPrecacheSound("weapon/shotgun/shotgun_reload.wav");

    g_appScreen.ClientSetAndDrawLoadingText(Localized(NameHandle("PrecacheGrenadeLauncher", 0)),
                                           5, 1, -1, g_loadingProgress);
    g_serverServices.ServerPrecacheModel("glauncher/glauncher.smd");
    g_serverServices.ServerPrecacheModel("level/glauncher.smd");
    g_serverServices.ServerPrecacheModel("hands/glauncher.smd");
    g_serverServices.ServerPrecacheModel("level/gbox.smd");
    g_serverServices.ServerPrecacheSound("weapon/gl/reload.wav");
    g_serverServices.ServerPrecacheSound("weapon/gl/hgrenb1a.wav");
    g_serverServices.ServerPrecacheSound("weapon/gl/hgrenb2a.wav");

    g_appScreen.ClientSetAndDrawLoadingText(Localized(NameHandle("PrecacheSniperRifle", 0)),
                                           5, 1, -1, g_loadingProgress);
    g_serverServices.ServerPrecacheModel("level/rifle.smd");
    g_serverServices.ServerPrecacheModel("rifle/rifle.smd");
    g_serverServices.ServerPrecacheModel("hands/rifle.smd");
    g_serverServices.ServerPrecacheModel("level/ammob3.smd");
    g_serverServices.ServerPrecacheSound("weapon/rifle/shot.wav");

    g_appScreen.ClientSetAndDrawLoadingText(Localized(NameHandle("PrecacheRocketLauncher", 0)),
                                           5, 1, -1, g_loadingProgress);
    g_serverServices.ServerPrecacheModel("rlauncher/rlauncher.smd");
    g_serverServices.ServerPrecacheModel("level/rlauncher.smd");
    g_serverServices.ServerPrecacheModel("hands/rlauncher.smd");
    g_serverServices.ServerPrecacheModel("level/rbox.smd");
    g_serverServices.ServerPrecacheModel("level/rocket.smd");
    g_serverServices.ServerPrecacheSound("weapon/rl/rl_6_1.wav");
    g_serverServices.ServerPrecacheSound("weapon/rl/rl_3.wav");

    g_appScreen.ClientSetAndDrawLoadingText(Localized(NameHandle("PrecacheHyperblaster", 0)),
                                           5, 1, -1, g_loadingProgress);
    g_serverServices.ServerPrecacheModel("hyperblaster/hyperblaster.smd");
    g_serverServices.ServerPrecacheModel("level/hyperblaster.smd");
    g_serverServices.ServerPrecacheModel("hands/hyperblaster.smd");
    g_serverServices.ServerPrecacheModel("level/cells.smd");
    g_serverServices.ServerPrecacheSound("weapon/hyperblaster/shot.wav");
    g_serverServices.ServerPrecacheSound("weapon/hyperblaster/start_1.wav");
    g_serverServices.ServerPrecacheSound("weapon/hyperblaster/rotate.wav");
    g_serverServices.ServerPrecacheSound("weapon/hyperblaster/stop.wav");
    g_serverServices.ServerPrecacheSound("weapon/elektra/elektra_fire_loop.wav");

    g_appScreen.ClientSetAndDrawLoadingText(Localized(NameHandle("PrecacheSupersonic", 0)),
                                           5, 1, -1, g_loadingProgress);
    g_serverServices.ServerPrecacheModel("supersonic/supersonic.smd");
    g_serverServices.ServerPrecacheModel("level/supersonic.smd");
    g_serverServices.ServerPrecacheModel("hands/supersonic.smd");
    g_serverServices.ServerPrecacheModel("level/cells.smd");
    g_serverServices.ServerPrecacheSound("weapon/supersonic/shot.wav");
    g_serverServices.ServerPrecacheSound("weapon/supersonic/expl.wav");
    g_serverServices.ServerPrecacheSound("weapon/supersonic/hum.wav");
    g_serverServices.ServerPrecacheSound("weapon/supersonic/fly.wav");
    g_serverServices.ServerPrecacheEffector("SonicProjectile", 2);
    g_serverServices.ServerPrecacheModel("elektra/elektra.smd");

    g_appScreen.ClientSetAndDrawLoadingText(Localized(NameHandle("PrecacheModels", 0)),
                                           5, 1, -1, g_loadingProgress);
    g_serverServices.ServerPrecacheModel("players/soldier.smd");
    if (g_cvar_sv_PrecacheModels.integerValue) {
        g_serverServices.ServerPrecacheModel("players/lr300.smd");
        g_serverServices.ServerPrecacheModel("players/ron.smd");
        g_serverServices.ServerPrecacheModel("players/baster.smd");
        g_serverServices.ServerPrecacheModel("players/cat.smd");
        g_serverServices.ServerPrecacheModel("players/fatman.smd");
        g_serverServices.ServerPrecacheModel("players/paul.smd");
        g_serverServices.ServerPrecacheModel("players/kc_301f.smd");
        g_serverServices.ServerPrecacheModel("players/rock_ray.smd");
        g_serverServices.ServerPrecacheModel("players/rd_600m.smd");
    }

    g_appScreen.ClientSetAndDrawLoadingText(Localized(NameHandle("PrecacheItems", 0)),
                                           5, 1, -1, g_loadingProgress);
    g_serverServices.ServerPrecacheModel("level/armor_titanium.smd");
    g_serverServices.ServerPrecacheModel("level/armor_kevlar.smd");

    g_appScreen.ClientSetAndDrawLoadingText(Localized(NameHandle("PrecacheSounds", 0)),
                                           5, 1, -1, g_loadingProgress);
    g_serverServices.ServerPrecacheSound("player/pain_8.wav");
    g_serverServices.ServerPrecacheSound("player/pain_7.wav");
    g_serverServices.ServerPrecacheSound("player/pain_6.wav");
    g_serverServices.ServerPrecacheSound("player/pain_5.wav");
    g_serverServices.ServerPrecacheSound("player/pain_4.wav");
    g_serverServices.ServerPrecacheSound("player/pain_3.wav");
    g_serverServices.ServerPrecacheSound("player/pain_2.wav");
    g_serverServices.ServerPrecacheSound("player/pain_1.wav");
    g_serverServices.ServerPrecacheSound("player/jump.wav");
    g_serverServices.ServerPrecacheSound("player/uhg.wav");
    g_serverServices.ServerPrecacheSound("player/new/metal_walk_r.wav");
    g_serverServices.ServerPrecacheSound("misc/tele_out.wav");
    g_serverServices.ServerPrecacheSound("misc/tele_in.wav");
    g_serverServices.ServerPrecacheSound("misc/glass_1.wav");
    g_serverServices.ServerPrecacheSound("misc/glass_2.wav");
    g_serverServices.ServerPrecacheSound("taunts/taunt1.wav");
    g_serverServices.ServerPrecacheSound("taunts/taunt2.wav");
    g_serverServices.ServerPrecacheSound("taunts/taunt3.wav");
    g_serverServices.ServerPrecacheSound("taunts/taunt4.wav");
    g_serverServices.ServerPrecacheSound("taunts/taunt5.wav");
    g_serverServices.ServerPrecacheSound("items/am_pickup.wav");
    g_serverServices.ServerPrecacheSound("items/ar_pickup.wav");
    g_serverServices.ServerPrecacheSound("items/mega_pickup.wav");
    g_serverServices.ServerPrecacheSound("items/mh_pickup.wav");
    g_serverServices.ServerPrecacheSound("items/midh_pickup.wav");
    g_serverServices.ServerPrecacheSound("items/poweruprespawn.wav");
    g_serverServices.ServerPrecacheSound("items/poweruprespawn1.wav");
    g_serverServices.ServerPrecacheSound("items/fatality.wav");
    g_serverServices.ServerPrecacheSound("items/boomer.wav");
    g_serverServices.ServerPrecacheSound("items/protector.wav");
    g_serverServices.ServerPrecacheSound("weapon/change.wav");
    g_serverServices.ServerPrecacheSound("weapon/noammo.wav");
    g_serverServices.ServerPrecacheSound("weapon/w_pickup.wav");
    g_serverServices.ServerPrecacheSound("teamplay/flagcapture.wav");
    g_serverServices.ServerPrecacheSound("teamplay/flagtake.wav");
    g_serverServices.ServerPrecacheSound("teamplay/flagreturn.wav");
    g_serverServices.ServerPrecacheModel("level/blueflag.smd");
    g_serverServices.ServerPrecacheModel("level/redflag.smd");
    g_serverServices.ServerPrecacheModel("level/fatality.smd");
    g_serverServices.ServerPrecacheModel("decor/flag.smd");
    g_serverServices.ServerPrecacheModel("decor/torch.smd");
    g_serverServices.ServerPrecacheSound("elevator/big_end.wav");
    g_serverServices.ServerPrecacheSound("elevator/big_start.wav");
    g_serverServices.ServerPrecacheSound("elevator/big_go.wav");
    g_serverServices.ServerPrecacheSound("misc/jumppad_1.wav");
    g_serverServices.ServerPrecacheSound("items/boomer.wav");
    g_serverServices.ServerPrecacheSound("items/fatality.wav");
    g_serverServices.ServerPrecacheSound("items/protector.wav");
    g_serverServices.ServerPrecacheSound("coment/1flag.wav");
    g_serverServices.ServerPrecacheSound("coment/1frag.wav");
    g_serverServices.ServerPrecacheSound("coment/1min.wav");
    g_serverServices.ServerPrecacheSound("coment/redleads.wav");
    g_serverServices.ServerPrecacheSound("coment/blueleads.wav");
    g_serverServices.ServerPrecacheSound("coment/nowin.wav");
    g_serverServices.ServerPrecacheSound("coment/fight.wav");
    g_serverServices.ServerPrecacheSound("coment/start.wav");
    g_serverServices.ServerPrecacheSound("coment/gamebegin.wav");
    g_serverServices.ServerPrecacheModel("level/bluemark.smd");
    g_serverServices.ServerPrecacheModel("level/redmark.smd");
    g_serverServices.ServerPrecacheModel("level/whitemark.smd");
}
