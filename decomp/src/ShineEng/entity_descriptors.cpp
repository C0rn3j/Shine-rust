#include "shine_object.h"

// Map keys and save records use the same descriptor layout. Type 41 ends each table.

ShineTypedFieldDescriptor g_entityMapFields[] = {
    {"classname", 0x8c, 3},
    {"origin", 0x1c, 5},
    {"message", 0xcc, 3},
    {"spawnflags", 0x44, 0},
    {"renderfx", 0x2c8, 0},
    {"flags", 0x48, 0},
    {"clefname", 0xc4, 3},
    {"target", 0x38, 3},
    {"targetname", 0x90, 3},
    {"model", 0xf4, 3},
    {"team", 0x394, 0},
    {"style", 0x344, 1},
    {"angles", 0x5c, 5},
    {"mangle", 0x5c, 5},
    {"angle", 0x5c, 8},
    {"color", 0x2cc, 6},
    {"alpha", 0x2cf, 7},
    {"speed", 0x88, 2},
    {"wait", 0xec, 2},
    {"dmg", 0x18, 2},
    {0, 0, 41}
};

ShineTypedFieldDescriptor g_entitySaveFields[] = {
    {"classname", 0x8c, 3},
    {"ObjectSubType", 0x460, 0},
    {"ObjectType", 0x464, 0},
    {"targetname", 0x90, 3},
    {"target", 0x38, 3},
    {"teamchain", 0xc, 34},
    {"touch_debounce_time", 0x10, 2},
    {"enemy", 0x14, 34},
    {"dmg", 0x18, 2},
    {"origin", 0x1c, 5},
    {"velocity", 0x28, 5},
    {"nextthink", 0x34, 2},
    {"target_obj", 0x3c, 34},
    {"back_target_obj", 0x40, 34},
    {"spawnflags", 0x44, 0},
    {"flags", 0x48, 0},
    {"health", 0x4c, 2},
    {"avelocity", 0x50, 5},
    {"angles", 0x5c, 5},
    {"owner", 0x68, 34},
    {"mins", 0x6c, 5},
    {"maxs", 0x78, 5},
    {"waterlevel", 0x84, 18},
    {"movetype", 0x86, 20},
    {"solid", 0x87, 20},
    {"speed", 0x88, 2},
    {"takedamage", 0x94, 2},
    {"max_health", 0x98, 2},
    {"clipmask", 0x9c, 0},
    {"absmin", 0xa0, 5},
    {"absmax", 0xac, 5},
    {"mass", 0xb8, 2},
    {"groundobject", 0xbc, 34},
    {"gib_health", 0xc0, 2},
    {"clefname", 0xc4, 3},
    {"activator", 0xc8, 34},
    {"message", 0xcc, 3},
    {"radius", 0xd0, 2},
    {"touch", 0xd4, 38},
    {"use", 0xd8, 38},
    {"think", 0xdc, 38},
    {"blocked", 0xe0, 38},
    {"pain", 0xe4, 38},
    {"die", 0xe8, 38},
    {"wait", 0xec, 2},
    {"watertype", 0xf0, 0},
    {"modelinfo.ModelName", 0xf4, 3},
    {"modelinfo.FlagsAct", 0xf8, 0},
    {"modelinfo.Pos", 0xfc, 5},
    {"s.Id", 0x2a8, 0},
    {"s.clefindex", 0x2c4, 0},
    {"s.renderfx", 0x2c8, 0},
    {"s.icolor", 0x2cc, 0},
    {"s.solid", 0x2d0, 0},
    {"s.eCLOBType", 0x2dc, 0},
    {"s.mCLOBFlags", 0x2e0, 0},
    {"s.ModEfNum", 0x33e, 1},
    {"s.spawncount", 0x340, 1},
    {"s.weapon", 0x341, 1},
    {"s.weapon_switch", 0x342, 1},
    {"s.loopSound", 0x343, 1},
    {"s.lightstyle", 0x344, 1},
    {"s.powerupBits", 0x354, 0},
    {"ps->frags", 0x0, 0, 2},
    {"ps->timeupdate", 0x4, 2, 2},
    {"ps->pain_debounce_time", 0x8, 2, 2},
    {"ps->pm_flags", 0x18, 0, 2},
    {"ps->pm_time", 0x1c, 2, 2},
    {"ps->numObj", 0x20, 0, 2},
    {"ps->mName", 0x24, 40, 2},
    {"ps->origin", 0xa4, 5, 2},
    {"ps->old_origin", 0xb0, 5, 2},
    {"ps->origin", 0xa4, 5, 2},
    {"ps->delta_angles", 0xd0, 12, 2, 3},
    {"ps->groundObjectNum", 0xe8, 0, 2},
    {"ps->bOnLadder", 0xec, 1, 2},
    {"ps->bHaveMedicalPack", 0xed, 1, 2},
    {"ps->DeathType", 0xee, 1, 2},
    {"ps->rfFlags", 0xf4, 0, 2},
    {"ps->viewangles", 0x124, 5, 2},
    {"ps->viewheight", 0x130, 0, 2},
    {"ps->stats", 0x164, 17, 2, 16},
    {"ps->persistant", 0x184, 17, 2, 16},
    {"ps->powerups", 0x1a4, 13, 2, 16},
    {"ps->ammo", 0x1e4, 17, 2, 16},
    {"ps->cmd.viewangles", 0x20c, 17, 2, 3},
    {"ps->cmd.forwardmove", 0x212, 19, 2},
    {"ps->cmd.sidemove", 0x213, 19, 2},
    {"ps->cmd.upmove", 0x214, 19, 2},
    {"ps->weapon_switchto", 0x228, 0, 2},
    {"ps->weapon_state", 0x3e4, 0, 2},
    {"ps->oldweapon_state", 0x3e8, 0, 2},
    {"ps->airOutTime", 0x44c, 2},
    {"client", 0x35c, 39},
    {"svflags", 0x360, 0},
    {"DropOfBlood", 0x370, 2},
    {"mTeam", 0x394, 0},
    {"global_id", 0x398, 0},
    {"deadflag", 0x419, 19},
    {"Cargo_Origin", 0x424, 5},
    {"Cargo_Angles", 0x430, 5},
    {"think_func_id", 0x45c, 0},
    {0, 0, 41}
};

extern "C" {

ShineTypedFieldDescriptor itemFields[] = {
    {"Int_Item_Count", 0x4f8, 0},
    {"respawn_delay", 0x4fc, 2},
    {"random_respawn_delay", 0x500, 2},
    {0, 0, 41}
};

ShineTypedFieldDescriptor botFields[] = {
    {"mangle", 0x5c, 5},
    {"team", 0x394, 2},
    {0, 0, 41}
};

ShineTypedFieldDescriptor botSaveFields[] = {
    {"LastCheckPARTIALGROUND_Time", 0x4ec, 2},
    {"BotInterfaceNum", 0x4f0, 0},
    {"bot_skill", 0x4fc, 2},
    {"bot_plan", 0x500, 0},
    {"bot_action", 0x504, 0},
    {0, 0, 41}
};

ShineTypedFieldDescriptor movedSaveFields[] = {
    {"init_angles", 0x468, 5},
    {"rotation_angle", 0x474, 2},
    {"rotation_ace", 0x478, 5},
    {"rotation_speed", 0x484, 2},
    {"buseMaximumLinearSpeed", 0x48c, 1},
    {"MaximumLinearSpeed", 0x490, 2},
    {"old_aspeeds", 0x494, 5},
    {"old_speeds", 0x4a0, 5},
    {"vdeccel", 0x4ac, 2},
    {"Deceleration", 0x4b0, 2},
    {"avdeccel", 0x4b4, 2},
    {"aDeceleration", 0x4b8, 2},
    {"Prev_vdeccel", 0x4bc, 2},
    {"Prev_Deceleration", 0x4c0, 2},
    {"Prev_avdeccel", 0x4c4, 2},
    {"Prev_aDeceleration", 0x4c8, 2},
    {"forces", 0x4cc, 5},
    {"decceltype", 0x4d8, 0},
    {"aforces", 0x4dc, 5},
    {"adecceltype", 0x4e8, 0},
    {0, 0, 41}
};

ShineTypedFieldDescriptor landingFields[] = {
    {"mangle", 0x5c, 5},
    {"landing_platform", 0x508, 3},
    {0, 0, 41}
};

ShineTypedFieldDescriptor airPathFields[] = {
    {"ltarget", 0x4fc, 3},
    {"lweight", 0x504, 0},
    {"max_norm_speed", 0x4f0, 2},
    {0, 0, 41}
};

ShineTypedFieldDescriptor birthFields[] = {
    {"model_donor", 0x474, 3},
    {"birthfreq1", 0x490, 2},
    {"birthfreq2", 0x48c, 2},
    {"cartype", 0x498, 0},
    {"carweight", 0x49c, 0},
    {"cartype1", 0x4a0, 0},
    {"carweight1", 0x4a4, 0},
    {"cartype2", 0x4a8, 0},
    {"carweight2", 0x4ac, 0},
    {"cartype3", 0x4b0, 0},
    {"carweight3", 0x4b4, 0},
    {"cartype4", 0x4b8, 0},
    {"carweight4", 0x4bc, 0},
    {"cartype5", 0x4c0, 0},
    {"carweight5", 0x4c4, 0},
    {"cartype6", 0x4c8, 0},
    {"carweight6", 0x4cc, 0},
    {"cartype7", 0x4d0, 0},
    {"carweight7", 0x4d4, 0},
    {"cartype8", 0x4d8, 0},
    {"carweight8", 0x4dc, 0},
    {"cartype9", 0x4e0, 0},
    {"carweight9", 0x4e4, 0},
    {0, 0, 41}
};

ShineTypedFieldDescriptor stackFields[] = {
    {"nbox", 0x470, 0},
    {"maxnbox", 0x474, 0},
    {0, 0, 41}
};

ShineTypedFieldDescriptor pathFields[] = {
    {"atarget", 0x470, 3},
    {"aweight", 0x478, 0},
    {"atarget0", 0x470, 3},
    {"aweight0", 0x478, 0},
    {"atarget1", 0x47c, 3},
    {"aweight1", 0x484, 0},
    {"atarget2", 0x488, 3},
    {"aweight2", 0x490, 0},
    {"atarget3", 0x494, 3},
    {"aweight3", 0x49c, 0},
    {"atarget4", 0x4a0, 3},
    {"aweight4", 0x4a8, 0},
    {"atarget5", 0x4ac, 3},
    {"aweight5", 0x4b4, 0},
    {"atarget6", 0x4b8, 3},
    {"aweight6", 0x4c0, 0},
    {"atarget7", 0x4c4, 3},
    {"aweight7", 0x4cc, 0},
    {"atarget8", 0x4d0, 3},
    {"aweight8", 0x4d8, 0},
    {"atarget9", 0x4dc, 3},
    {"aweight9", 0x4e4, 0},
    {0, 0, 41}
};

ShineTypedFieldDescriptor serviceFields[] = {
    {"tradius", 0x468, 5},
    {"touchradius", 0x468, 5},
    {0, 0, 41}
};

ShineTypedFieldDescriptor jumpFields[] = {
    {"mangle", 0x7b0, 5},
    {0, 0, 41}
};

ShineTypedFieldDescriptor triggerFields[] = {
    {"name", 0x7a0, 3},
    {0, 0, 41}
};

ShineTypedFieldDescriptor pushFields[] = {
    {"mangle", 0x7ac, 5},
    {"gamma", 0x7a4, 2},
    {0, 0, 41}
};

ShineTypedFieldDescriptor pushSaveFields[] = {
    {"exp_factor", 0x7a8, 2},
    {"push_vector_n", 0x7b8, 5},
    {"push_vector", 0x7ac, 5},
    {"gamma", 0x7a4, 2},
    {0, 0, 41}
};

ShineTypedFieldDescriptor breakableFields[] = {
    {"inithealth", 0x7a0, 2},
    {"init_health", 0x7a0, 2},
    {"ndebris", 0x7ac, 0},
    {"respawntime", 0x7a4, 2},
    {"respawn_time", 0x7a4, 2},
    {0, 0, 41}
};

ShineTypedFieldDescriptor craneFields[] = {
    {"pausize", 0x7a4, 2},
    {"speed_free", 0x7a8, 2},
    {"speed_tp1", 0x7ac, 2},
    {"speed_tp2", 0x7b0, 2},
    {"speed_tp3", 0x7b4, 2},
    {"speed_tp4", 0x7b8, 2},
    {"speed_tp5", 0x7bc, 2},
    {"speed_tp6", 0x7c0, 2},
    {"speed_tp7", 0x7c4, 2},
    {"speed_tp8", 0x7c8, 2},
    {"speed_tp9", 0x7cc, 2},
    {"speed_full", 0x7d0, 2},
    {"speed_ap1", 0x7d4, 2},
    {"speed_ap2", 0x7d8, 2},
    {"speed_ap3", 0x7dc, 2},
    {"speed_ap4", 0x7e0, 2},
    {"speed_ap5", 0x7e4, 2},
    {"speed_ap6", 0x7e8, 2},
    {"speed_ap7", 0x7ec, 2},
    {"speed_ap8", 0x7f0, 2},
    {"speed_ap9", 0x7f4, 2},
    {0, 0, 41}
};

// Adjacent to the floor and real-lift metadata. No direct code references identified.

ShineTypedFieldDescriptor floorFields[] = {
    {"door1", 0x58c, 3},
    {"door2", 0x5a8, 3},
    {"door3", 0x5c4, 3},
    {"door4", 0x5e0, 3},
    {"door5", 0x5fc, 3},
    {"door6", 0x618, 3},
    {"door7", 0x634, 3},
    {"button", 0x570, 3},
    {"door1_o_delay", 0x594, 2},
    {"door2_o_delay", 0x5b0, 2},
    {"door3_o_delay", 0x5cc, 2},
    {"door4_o_delay", 0x5e8, 2},
    {"door5_o_delay", 0x604, 2},
    {"door6_o_delay", 0x620, 2},
    {"door7_o_delay", 0x63c, 2},
    {"door1_c_delay", 0x598, 2},
    {"door2_c_delay", 0x5b4, 2},
    {"door3_c_delay", 0x5d0, 2},
    {"door4_c_delay", 0x5ec, 2},
    {"door5_c_delay", 0x608, 2},
    {"door6_c_delay", 0x624, 2},
    {"door7_c_delay", 0x640, 2},
    {0, 0, 41}
};

ShineTypedFieldDescriptor platformFields[] = {
    {"height", 0x7a0, 2},
    {0, 0, 41}
};

ShineTypedFieldDescriptor realLiftFields[] = {
    {"startfloor", 0x7b0, 0},
    {"floor0", 0x7bc, 3},
    {"floor1", 0x7c8, 3},
    {"floor2", 0x7d4, 3},
    {"floor3", 0x7e0, 3},
    {"floor4", 0x7ec, 3},
    {"floor5", 0x7f8, 3},
    {"floor6", 0x804, 3},
    {"floor7", 0x810, 3},
    {"floor8", 0x81c, 3},
    {"floor9", 0x828, 3},
    {"floor10", 0x834, 3},
    {"floor11", 0x840, 3},
    {"floor12", 0x84c, 3},
    {"floor13", 0x858, 3},
    {"floor14", 0x864, 3},
    {"floor15", 0x870, 3},
    {"floor16", 0x87c, 3},
    {"floor17", 0x888, 3},
    {"floor18", 0x894, 3},
    {"floor19", 0x8a0, 3},
    {"door1", 0x58c, 3},
    {"door2", 0x5a8, 3},
    {"door3", 0x5c4, 3},
    {"door4", 0x5e0, 3},
    {"door5", 0x5fc, 3},
    {"door6", 0x618, 3},
    {"door7", 0x634, 3},
    {"button", 0x570, 3},
    {"door1_o_delay", 0x594, 2},
    {"door2_o_delay", 0x5b0, 2},
    {"door3_o_delay", 0x5cc, 2},
    {"door4_o_delay", 0x5e8, 2},
    {"door5_o_delay", 0x604, 2},
    {"door6_o_delay", 0x620, 2},
    {"door7_o_delay", 0x63c, 2},
    {"door1_c_delay", 0x598, 2},
    {"door2_c_delay", 0x5b4, 2},
    {"door3_c_delay", 0x5d0, 2},
    {"door4_c_delay", 0x5ec, 2},
    {"door5_c_delay", 0x608, 2},
    {"door6_c_delay", 0x624, 2},
    {"door7_c_delay", 0x640, 2},
    {"loadingwait", 0x7a0, 2},
    {0, 0, 41}
};

ShineTypedFieldDescriptor rotationFields[] = {
    {"distance", 0x7a4, 2},
    {0, 0, 41}
};

ShineTypedFieldDescriptor moverFields[] = {
    {"lip", 0x4f8, 2},
    {"cargo0", 0x508, 3},
    {"cargo1", 0x50c, 3},
    {"cargo2", 0x510, 3},
    {"cargo3", 0x514, 3},
    {"cargo4", 0x518, 3},
    {"cargo5", 0x51c, 3},
    {"cargo6", 0x520, 3},
    {"cargo7", 0x524, 3},
    {"cargo8", 0x528, 3},
    {"cargo9", 0x52c, 3},
    {"cargo10", 0x530, 3},
    {"cargo11", 0x534, 3},
    {"cargo12", 0x538, 3},
    {"cargo13", 0x53c, 3},
    {"cargo14", 0x540, 3},
    {"cargo15", 0x544, 3},
    {"sound", 0x548, 3},
    {"runsound", 0x548, 3},
    {"noise", 0x548, 3},
    {"stopsound", 0x54c, 3},
    {"startsound", 0x550, 3},
    {"staisound", 0x554, 3},
    {"staysound", 0x554, 3},
    {"blocksound", 0x558, 3},
    {"blocksoundpause", 0x560, 2},
    {0, 0, 41}
};

ShineTypedFieldDescriptor moverSaveFields[] = {
    {"last_move_time", 0x468, 2},
    {"movedir", 0x46c, 5},
    {"moveinfo.start_origin", 0x478, 5},
    {"moveinfo.start_angles", 0x484, 5},
    {"moveinfo.end_origin", 0x490, 5},
    {"moveinfo.end_angles", 0x49c, 5},
    {"moveinfo.final_poi", 0x4a8, 5},
    {"moveinfo.accel", 0x4b4, 2},
    {"moveinfo.speed", 0x4b8, 2},
    {"moveinfo.decel", 0x4bc, 2},
    {"moveinfo.distance", 0x4c0, 2},
    {"moveinfo.wait", 0x4c4, 2},
    {"moveinfo.state", 0x4c8, 0},
    {"moveinfo.dir", 0x4cc, 5},
    {"moveinfo.current_speed", 0x4d8, 2},
    {"moveinfo.move_speed", 0x4dc, 2},
    {"moveinfo.next_speed", 0x4e0, 2},
    {"moveinfo.remaining_distance", 0x4e4, 2},
    {"moveinfo.decel_distance", 0x4e8, 2},
    {"moveinfo.endfunc", 0x4ec, 38},
    {"moveinfo.endfunc_id", 0x4f0, 0},
    {"moveinfo.lip", 0x4f4, 2},
    {"lip", 0x4f8, 2},
    {"Ostanovka", 0x4fc, 1},
    {"cargo0name", 0x508, 3},
    {"cargo1name", 0x50c, 3},
    {"cargo2name", 0x510, 3},
    {"cargo3name", 0x514, 3},
    {"cargo4name", 0x518, 3},
    {"cargo5name", 0x51c, 3},
    {"cargo6name", 0x520, 3},
    {"cargo7name", 0x524, 3},
    {"cargo8name", 0x528, 3},
    {"cargo9name", 0x52c, 3},
    {"cargo10name", 0x530, 3},
    {"cargo11name", 0x534, 3},
    {"cargo12name", 0x538, 3},
    {"cargo13name", 0x53c, 3},
    {"cargo14name", 0x540, 3},
    {"cargo15name", 0x544, 3},
    {"runsound", 0x548, 3},
    {"stopsound", 0x54c, 3},
    {"startsound", 0x550, 3},
    {"staisound", 0x554, 3},
    {"blocksound", 0x558, 3},
    {0, 0, 41}
};
}
