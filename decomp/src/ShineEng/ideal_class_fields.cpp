#include "ideal_classes.h"

extern "C" void* __cdecl memset(void*, int, unsigned);
#pragma intrinsic(memset)
struct IdealSerializedFields;
extern IdealSerializedFields g_idealSave;
extern ShineTypedFieldDescriptor g_idealSaveFields[];

ShineTypedFieldDescriptor CIdealCircumstance::script[] = {
    {"recalc_flags", 0x6e, 18}, {"min_dist", 0xd8, 2},
    {"min_pause", 0x10c, 2}, {"calc_procedure", 0xd0, 3}, {0, 0, 41}
};
ShineTypedFieldDescriptor CIdealCircumstance::saved[] = {
    {"NOfPoints", 0x6c, 20}, {"LastPoint", 0x6d, 20},
    {"recalc_flags", 0x6e, 18}, {"mPoints", 0x70, 15},
    {"calc_procedure_name", 0xd0, 3}, {"calc_procedure", 0xd4, 35},
    {"min_dist", 0xd8, 2}, {"min_angle_dist", 0xdc, 2},
    {"last_AO_pos", 0xe0, 5}, {"last_self_pos", 0xec, 5},
    {"last_self_angles", 0xf8, 5}, {"last_value", 0x104, 2},
    {"last_time", 0x108, 2}, {"min_pause", 0x10c, 2}, {0, 0, 41}
};

ShineTypedFieldDescriptor CIdealInstructionObject::script[] = {
    {"eventtypes", 0x70, 16}, {"event0subtypes", 0x76, 16},
    {"event1subtypes", 0x86, 16}, {"event2subtypes", 0x96, 16},
    {"event3subtypes", 0xa6, 16}, {"event4subtypes", 0xb6, 16},
    {"event5subtypes", 0xc6, 16}, {"sentences", 0x150, 33}, {0, 0, 41}
};
ShineTypedFieldDescriptor CIdealInstructionObject::saved[] = {
    {"NOfProcessing_Events", 0x6c, 0}, {"Processing_Events_Types", 0x70, 16, 0, 6},
    {"Processing_Events_Sub_Types", 0x76, 16, 0, 96},
    {"Sentence_names", 0x150, 33, 0, 4}, {"Sentences", 0x158, 36, 0, 4},
    {0, 0, 41}
};

ShineTypedFieldDescriptor CIdealObjective::script[] = {
    {"instructions", 0xc8, 33}, {"rules", 0xec, 33}, {"circumstances", 0x104, 33},
    {"gettargetsfild_procedure", 0xb4, 32}, {"autorun_procedure", 0xb6, 32},
    {"check_procedure", 0xc0, 3}, {"check_child_procedure", 0x72, 32},
    {"event_entry_procedure", 0x70, 32}, {0, 0, 41}
};
ShineTypedFieldDescriptor CIdealObjective::saved[] = {
    {"event_entry_procedure", 0x6c, 35}, {"event_entry_procedure_name", 0x70, 32},
    {"processing_of_child_procedure_name", 0x72, 32}, {"processing_of_child_procedure", 0x74, 35},
    {"TargetsFild.move_to", 0x78, 20}, {"TargetsFild.used_fields", 0x79, 20},
    {"TargetsFild.user_flags", 0x7a, 20}, {"TargetsFild.targ_poi", 0x7c, 5},
    {"TargetsFild.targ_value", 0x88, 2}, {"TargetsFild.targ_time", 0x8c, 2},
    {"TargetsFild.RPoint", 0x90, 37}, {"TargetsFild.Carrying", 0x94, 34},
    {"TargetsFild.Enemy", 0x98, 34}, {"TargetsFild.Defended", 0x9c, 34},
    {"TargetsFild.TargItem", 0xa0, 34}, {"parent_objective", 0xa4, 35},
    {"prev_objective", 0xa8, 35}, {"prev_main_objective", 0xac, 35},
    {"gettargetsfild_procedure", 0xb0, 35}, {"gettargetsfild_procedure_name", 0xb4, 32},
    {"autorun_procedure_name", 0xb6, 32}, {"autorun_procedure", 0xb8, 35},
    {"check_procedure", 0xbc, 35}, {"check_procedure_name", 0xc0, 3},
    {"BuildTraceCounter", 0, 20, 3}, {"InaccessibleTraceCounter", 1, 20, 3},
    {"NOfInstructions", 2, 20, 3}, {"NOfRules", 3, 20, 3},
    {"NOfCircumstances", 4, 20, 3}, {"InstructionsNames", 0xc8, 33, 0, 6},
    {"Instructions", 0xd4, 36, 0, 6}, {"RulesNames", 0xec, 33, 0, 4},
    {"Rules", 0xf4, 36, 0, 4}, {"CircumstancesNames", 0x104, 33, 0, 4},
    {"Circumstances", 0x10c, 36, 0, 4}, {0, 0, 41}
};

ShineTypedFieldDescriptor CIdealProcedure::saved[] = {
    {"Procedure_Type", 0x6c, 19}, {"SharingCounter", 0x6e, 18},
    {"ResultFrame.i_result", 0x70, 0}, {"ResultFrame.s_result", 0x74, 3}, {0, 0, 41}
};

ShineTypedFieldDescriptor CIdealRule::script[] = {
    {"senttypes", 0x7a, 16}, {"sent0subtypes", 0x80, 16},
    {"sent1subtypes", 0x90, 16}, {"sent2subtypes", 0xa0, 16},
    {"sent3subtypes", 0xb0, 16}, {"evaluation_procedure", 0x70, 3}, {0, 0, 41}
};
ShineTypedFieldDescriptor CIdealRule::saved[] = {
    {"evaluation_procedure", 0x6c, 35}, {"evaluation_procedure_name", 0x70, 3},
    {"NOfProcessing_Sentences", 0x78, 18}, {"Processing_Sentences_Types", 0x7a, 16, 0, 6},
    {"Processing_Sentences_Sub_Types", 0x80, 16, 0, 96}, {0, 0, 41}
};

ShineTypedFieldDescriptor CIdealSentence::script[] = {
    {"sentenceprocedure", 0x74, 3}, {"sentflags", 0x70, 0}, {0, 0, 41}
};
ShineTypedFieldDescriptor CIdealSentence::saved[] = {
    {"SentFlags", 0x70, 0}, {"SentenceProcedureName", 0x74, 3},
    {"SentenceProcedure", 0x78, 35}, {0, 0, 41}
};
ShineTypedFieldDescriptor CIdealWorldSpawn::script[] = {
    {"include", 0x78, 3}, {"botname", 0x7c, 3}, {"skin", 0x74, 0},
    {"model", 0x6c, 3}, {"i_channel_capacity", 0x70, 2}, {0, 0, 41}
};

// Only objectives need a second save buffer for their packed counters.
struct ObjectiveCounters {
    unsigned char build, inaccessible, instructions, rules, circumstances;
};
ObjectiveCounters g_objectiveCounters;

int CIdealObjective::Slot2c() { return (int)&g_objectiveCounters; }

void CIdealObjective::Slot24() {
    memset(&g_objectiveCounters, 0, sizeof(g_objectiveCounters));
    CIdealObject::Slot24();
}

int CIdealObjective::Slot30() {
    memset(&g_objectiveCounters, 0, sizeof(g_objectiveCounters));
    g_objectiveCounters.build = buildCounter;
    g_objectiveCounters.inaccessible = inaccessibleCounter;
    g_objectiveCounters.instructions = instructionCount;
    g_objectiveCounters.rules = ruleCount;
    g_objectiveCounters.circumstances = circumstanceCount;
    return (int)&g_objectiveCounters;
}

int CIdealObjective::Slot28() {
    buildCounter = g_objectiveCounters.build;
    inaccessibleCounter = g_objectiveCounters.inaccessible;
    instructionCount = g_objectiveCounters.instructions;
    ruleCount = g_objectiveCounters.rules;
    circumstanceCount = g_objectiveCounters.circumstances;
    CIdealObject::Slot28();
    return (int)&g_objectiveCounters;
}

#define SCRIPT_METHODS(T) \
    int T::ParseKeyValue(char* key, char* value) { \
        int result = FindCaseInsensitiveEntry(key, value, script, 0); \
        if (result == -1) return CIdealObject::ParseKeyValue(key, value); \
        return result; \
    }

#define SAVE_METHODS(T, scratch) \
    void T::WriteFields(void* file) { \
        WriteFieldTable((_iobuf*)file, g_idealSaveFields, (void*)CIdealObject::Slot30()); \
        WriteFieldTable((_iobuf*)file, saved, (void*)T::Slot30()); \
    } \
    int T::ReadFields(char* key, char* value) { \
        if (!FindCaseInsensitiveEntry(key, value, saved, &scratch)) return 0; \
        return CIdealObject::ReadFields(key, value); \
    } \
    void T::ResolveSerializedFields() { \
        ResolveReferences(saved); \
        CIdealObject::ResolveSerializedFields(); \
    }

SCRIPT_METHODS(CIdealCircumstance)
SCRIPT_METHODS(CIdealInstructionObject)
SCRIPT_METHODS(CIdealObjective)
SCRIPT_METHODS(CIdealRule)
SCRIPT_METHODS(CIdealSentence)
SCRIPT_METHODS(CIdealWorldSpawn)
SAVE_METHODS(CIdealCircumstance, g_idealSave)
SAVE_METHODS(CIdealInstructionObject, g_idealSave)
SAVE_METHODS(CIdealObjective, g_objectiveCounters)
SAVE_METHODS(CIdealProcedure, g_idealSave)
SAVE_METHODS(CIdealRule, g_idealSave)
SAVE_METHODS(CIdealSentence, g_idealSave)
