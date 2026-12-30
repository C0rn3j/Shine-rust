#ifndef SHINE_ENGINE_GAME_COMMANDS_H
#define SHINE_ENGINE_GAME_COMMANDS_H

struct CConsole;

// Console callbacks are registered as no-argument functions. The dispatcher
// supplies the argument vector and execution source through g_commandBuffer.
extern "C" {
void __cdecl StatusPrintToLocalConsole(char* format, ...);
void __cdecl ConsoleAppendNotification(CConsole*, const char*, ...);
void __cdecl ServerHandleChatCommand(int teamOnly);
void __cdecl PrintConsoleGradientText(int, int, int, int, int, int, int, int, char*);
void __cdecl PrintWaypointReferenceMapHelp();
void __cdecl PrintBotCreationBanner();
void __cdecl DeleteDirectoryRecursive(char*, int);
void __cdecl HandleStatusCommand();
void __cdecl HandleQuitCommand();
void __cdecl HandleGodCommand();
void __cdecl HandleNoTargetCommand();
void __cdecl HandleFlyCommand();
void __cdecl HandleLevCommand();
void __cdecl HandleMapsLoopCommand();
void __cdecl HandleNextMapCommand();
void __cdecl HandleRestartCommand();
void __cdecl HandleChangeLevelCommand();
void __cdecl HandleConnectCommand();
void __cdecl HandleDisconnectCommand();
void __cdecl ClientReconnectCommand();
void __cdecl NetworkPlayerNameCommand();
void __cdecl HandleNoclipCommand();
void __cdecl HandleVersionCommand();
void __cdecl HandleSayCommand();
void __cdecl HandleSayTeamCommand();
void __cdecl HandleMessageCommand();
void __cdecl HandleTeamMessageCommand();
void __cdecl HandleJoinMenuCommand();
void __cdecl HandleBotCommand();
void __cdecl HandleTauntCommand();
void __cdecl HandleTellCommand();
void __cdecl GameCmdColor();
void __cdecl HandleKillCommand();
void __cdecl HandlePauseCommand();
void __cdecl ServerSpawnClientCommand();
void __cdecl HandleBeginClientGameCommand();
void __cdecl HandlePrespawnCommand();
void __cdecl HandleKickCommand();
void __cdecl HandlePingCommand();
void __cdecl ServerGetScoreCommand();
void __cdecl SPI_jnmInit();
void __cdecl CmdGiveItem();
void __cdecl HandleDropCommand();
void __cdecl HandleBindCommand();
void __cdecl InputUnbindCommand();
void __cdecl InputIsBoundCommand();
void __cdecl HandleStartDemosCommand();
void __cdecl HandleDemosCommand();
void __cdecl HandleStopDemoCommand();
void __cdecl HandleStatMemCommand();
void __cdecl ListMapsCommand();
void __cdecl HandleToggleMenuCommand();
void __cdecl ServerScoreCommand();
void __cdecl HandleSelectPreviousWeaponCommand();
void __cdecl HandleSelectNextWeaponCommand();
void __cdecl HandleSelectWeaponByIndexCommand();
void __cdecl HandleZoomOnCommand();
void __cdecl HandleZoomOffCommand();
void __cdecl HandleGetMasterDataCommand();
void __cdecl HandleStopMasterDataCommand();
void __cdecl HandleScreenshotCommand();
void __cdecl BuildAllWaypointMaps();
void __cdecl CmdWriteWaypointMap();
void __cdecl CmdLoadWaypointMap();
void __cdecl CmdSaveWaypointMap();
void __cdecl CmdLinkSpecialEntitiesToWaypoints();
void __cdecl CmdClearAllWaypointNodeLinks();
void __cdecl SpawnBotFromConsoleCommand();
void __cdecl SpawnBornBotFromConsoleCommand();
void __cdecl RemoveBotFromConsoleCommand();
void __cdecl DumpBotStateFromConsoleCommand();
void __cdecl HandleObserverCommand();
void __cdecl HandleUseMedipackCommand();
void __cdecl HandleVrResetTrackersCommand();
void __cdecl HandleSetTeamCommand();
void __cdecl HandleSaveGameCommand();
void __cdecl HandleLoadGameCommand();
void __cdecl HandleClearCacheCommand();
void __cdecl HandlePlayIntroCommand();
void __cdecl RegisterGameCommands();
}
void CommandPlayAvi();

#endif
