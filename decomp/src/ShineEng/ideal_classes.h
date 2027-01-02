#ifndef SHINE_ENGINE_IDEAL_CLASSES_H
#define SHINE_ENGINE_IDEAL_CLASSES_H

#include "ideal_object.h"
#include "ideal_subscriptions.h"

#define IDEAL_CLASS(T) \
    T(); \
    virtual ~T(); \
    virtual ShineClassHierarchyNode* GetNode(); \
    virtual void PrintHierarchy(_iobuf*); \
    virtual void LinkToTypeBucket()

#define IDEAL_SAVE_FIELDS \
    static ShineTypedFieldDescriptor saved[]; \
    virtual void WriteFields(void*); \
    virtual int ReadFields(char*, char*); \
    virtual void ResolveSerializedFields(); \
    virtual void Slot08(int); \
    virtual int GetClassSize(); \
    virtual void UnlinkAndDestroy()

#define IDEAL_SCRIPT_FIELDS \
    static ShineTypedFieldDescriptor script[]; \
    virtual int ParseKeyValue(char*, char*)

struct CIdealCircumstance : CIdealObject {
    IDEAL_CLASS(CIdealCircumstance);
    IDEAL_SAVE_FIELDS;
    IDEAL_SCRIPT_FIELDS;
    virtual void ClearReferences(CIdealObject*);
    virtual void CopyTo(CIdealObject*);
    virtual int SerializedSize();
    void Calculate();
    float UpdateIdealObjectCachedScore();

    unsigned char pointCount, lastPoint;
    unsigned short recalcFlags;
    float points[8][3];
    char* calcName;
    CIdealProcedure* calc;
    float minDistance, minAngle;
    float lastAttached[3], lastPosition[3], lastAngles[3];
    float lastValue, lastTime, minPause;
};

struct CIdealInstructionObject : CIdealObject {
    IDEAL_CLASS(CIdealInstructionObject);
    IDEAL_SAVE_FIELDS;
    IDEAL_SCRIPT_FIELDS;
    virtual void Slot18(int);
    virtual void Slot70();
    virtual void ClearReferences(CIdealObject*);
    virtual void CopyTo(CIdealObject*);
    virtual int SerializedSize();
    virtual void Dispatch(void*);
    void PrepareSubscriptions();

    int eventCount;
    unsigned char types[6], subtypes[6][16];
    CIdealSubscriptionList subscriptions[6];
    short sentenceNames[4];
    CIdealObject* sentences[4];
};

struct CIdealObjective : CIdealObject {
    IDEAL_CLASS(CIdealObjective);
    IDEAL_SAVE_FIELDS;
    IDEAL_SCRIPT_FIELDS;
    virtual void ClearReferences(CIdealObject*);
    virtual void CopyTo(CIdealObject*);
    virtual int SerializedSize();
    virtual void Slot70();
    virtual void Slot24();
    virtual int Slot28();
    virtual int Slot2c();
    virtual int Slot30();
    void RunFrameProcedure();
    void RunAutorun();
    void RunActionStep(int, void*);
    int CheckCompletion();
    void ValidateEnemy();
    void ValidateItem();
    void RunEvent(void*, CIdealInstructionObject*);

    CIdealProcedure* eventEntry;
    short eventName, childName;
    CIdealProcedure* child;
    unsigned char moveTo, usedFields, userFlags;
    float point[3], value, time;
    CWaypointNode* waypoint;
    CEntity *carrying, *enemy, *defended, *item;
    CIdealObject *parentGoal, *prevGoal, *prevMainGoal;
    CIdealProcedure* getTargets;
    short getTargetsName, autorunName;
    CIdealProcedure *autorun, *check;
    char* checkName;
    unsigned buildCounter : 8;
    unsigned inaccessibleCounter : 8;
    unsigned instructionCount : 5;
    unsigned ruleCount : 5;
    unsigned circumstanceCount : 5;
    short instructionNames[6];
    CIdealObject* instructions[6];
    short ruleNames[4];
    CIdealObject* rules[4];
    short circumstanceNames[4];
    CIdealObject* circumstances[4];
};

struct CIdealProcedure : CIdealObject {
    IDEAL_CLASS(CIdealProcedure);
    IDEAL_SAVE_FIELDS;
    virtual void Slot18(int);
    void Invoke(CIdealObject*, void*);

    signed char procedureType;
    short sharing;
    int result;
    char* text;
    IdealCallback callback;
};

struct CIdealRule : CIdealObject {
    IDEAL_CLASS(CIdealRule);
    IDEAL_SAVE_FIELDS;
    IDEAL_SCRIPT_FIELDS;
    virtual void Slot18(int);
    virtual void ClearReferences(CIdealObject*);
    virtual void CopyTo(CIdealObject*);
    void PrepareSubscriptions();
    void Evaluate(CIdealOperationEntry*);

    CIdealProcedure* evaluation;
    char* evaluationName;
    CIdealOperationEntry* operation;
    short sentenceCount;
    unsigned char types[6], subtypes[6][16];
    CIdealSubscriptionList subscriptions[6];
};

struct CIdealSentence : CIdealObject {
    IDEAL_CLASS(CIdealSentence);
    IDEAL_SAVE_FIELDS;
    IDEAL_SCRIPT_FIELDS;
    virtual void ClearReferences(CIdealObject*);
    virtual void CopyTo(CIdealObject*);

    void QueueOperation(void*, CIdealInstructionObject*, ShineIntrusiveLink*);
    void RunSentence();
    enum Flags { AllowNegativeScore = 1, RequireBestInCategory = 2 };
    CIdealOperationEntry* operation;
    int flags;
    char* procedureName;
    CIdealProcedure* procedure;
};

struct CIdealWorldSpawn : CIdealObject {
    IDEAL_CLASS(CIdealWorldSpawn);
    IDEAL_SCRIPT_FIELDS;

    char* model;
    float channelCapacity;
    int skin;
    char *include, *botName;
};

typedef char CheckCircumstance[sizeof(CIdealCircumstance) == 0x110 ? 1 : -1];
typedef char CheckInstruction[sizeof(CIdealInstructionObject) == 0x168 ? 1 : -1];
typedef char CheckRule[sizeof(CIdealRule) == 0x158 ? 1 : -1];
typedef char CheckObjective[sizeof(CIdealObjective) == 0x11c ? 1 : -1];
typedef char CheckProcedure[sizeof(CIdealProcedure) == 0x7c ? 1 : -1];
typedef char CheckSentence[sizeof(CIdealSentence) == 0x7c ? 1 : -1];
typedef char CheckWorldSpawn[sizeof(CIdealWorldSpawn) == 0x80 ? 1 : -1];

#undef IDEAL_CLASS
#undef IDEAL_SAVE_FIELDS
#undef IDEAL_SCRIPT_FIELDS

#endif
