// These diagnostic names survive in .rdata without an absolute reference.
// Keep distinct copies where the same context occurs more than once.
// Their original enclosing functions and linkage are unknown.
extern "C" {
extern const char g_localPlayContext[] = "CSound::mfLocalPlay";
extern const char g_localPlayContext2[] = "CSound::mfLocalPlay";
extern const char g_resetSoundContext[] = "CSound::mfReset";
extern const char g_unbindContext[] = "CEvent::mfUnBind";
extern const char g_flagStateContext[] = "FlagState";
extern const char g_itemStateThinkContext[] = "C_ItemState_Think";
extern const char g_originControlEventContext[] = "AIF_OBJ_OriginControl_event_entry";
extern const char g_landingCheckContext[] = "AIF_OBJ_Landing_Check";
extern const char g_walkCheckContext[] = "AIF_OBJ_Walk_Check";
extern const char g_resetWorldContext[] = "CIdeal_AI_World::mfResetAIWorld";
extern const char g_clearFlagsContext[] = "CIdeal_AI_World::mfClearFlags";
extern const char g_pageBreakContext[] = "CIdeal_AI_World::mfWriteOutputPageBreak";
extern const char g_wallTraceContext[] = "CIdeal_AI_World::mfBuildTraceWithOneGettingUpOnAWall";
extern const char g_findTemplateContext[] = "CIdeal_AI_World::mfFindTemplate";
extern const char g_checkActorsContext[] = "CWorld_Event::mfCheckActors()";
extern const char g_fastStepTraceContext[] = "FastStepTrace";
extern const char g_fastTraceContext[] = "CReferenceMapPoint::mfFastTraceReconstruction";
extern const char g_patchFacetsContext[] = "CCurvWorld::mfCreatePatchFacets";
extern const char g_messagePumpContext[] = "MessagePump";
extern const char g_endGameContext[] = "CRealShineApp::mfEndGame";
}
