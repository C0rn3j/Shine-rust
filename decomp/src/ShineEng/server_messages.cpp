#include "startup.h"
#include "server_services.h"
#include "server_movement.h"
#include "player_move.h"
#include "network_schedule.h"
#include "guard.h"

extern CNet g_networkMessages;
extern CClient* g_currentServerClient;
extern CServer g_server;

extern "C" {
extern CClient* g_pServer_clients;
extern CEntity **g_ppServer_entities, *g_pServerCurrentClientEntity;
extern int g_nServer_max_clients, g_readClientLine, g_pollClientsLine;
extern NetworkCvar g_cvar_sv_timeout, g_cvar_sv_loadtimeout;
void* __cdecl memset(void*, int, unsigned);
}

static inline CNetworkSubsystem& Network() {
    return (CNetworkSubsystem&)g_networkMessages;
}

// Keep the converted timeout on the x87 stack through the comparison.
static inline int TimedOut(double elapsed, const double& timeout) {
    return elapsed > timeout;
}

int ClientMovementProcessor::ServerReadClientMessages() {
    SHINE_GUARD("CServerPlayer::mfReadClientMessage") {
        CClient* client = g_currentServerClient;
nextMessage:
        g_readClientLine = 639;
        int result = Network().NetworkReceiveSocketMessage(g_currentServerClient->connection);
        if (result == -1) {
            g_pEngineHost->PrintFormatted(3, "CServerPlayer::mfReadClientMessage failed\n");
            return 0;
        }
        if (client->connection->lastMessageTime == 0.0)
            client->connection->lastMessageTime = Network().netTime;
        double elapsed = Network().netTime - client->connection->lastMessageTime;
        if (!result) {
            if ((TimedOut(elapsed, g_cvar_sv_timeout.numericValue) && client->active) ||
                (TimedOut(elapsed, g_cvar_sv_loadtimeout.numericValue) && !client->active)) {
                g_pEngineHost->PrintFormatted(3, "Client '%s' timeout\n", client->playerState->netName);
                return 0;
            }
            return 1;
        }
        client->connection->lastMessageTime = Network().netTime;
        for (;;) {
            if (!client->state) return 0;
            if (client->connection->channel.incoming.read_overflow) {
                g_pEngineHost->PrintFormatted(3, "CServerPlayer::mfReadClientMessage: badread\n");
                return 0;
            }
            g_readClientLine = 688;
            int command = g_networkMessages.NetworkMessageReadSignedByte(&client->connection->channel.incoming);
            switch (command) {
            case -1:
                goto nextMessage;
            case 1:
                break;
            case 5: {
                g_readClientLine = 704;
                char* text = g_networkMessages.NetworkMessageReadString(&client->connection->channel.incoming);
                g_readClientLine = 705;
                g_commandBuffer.CommandExecuteText(text, 0);
                break;
            }
            case 2: {
                g_readClientLine = 710;
                int immediate = g_networkMessages.NetworkMessageReadUnsignedByte(&client->connection->channel.incoming);
                g_readClientLine = 711;
                char* reason = g_networkMessages.NetworkMessageReadString(&client->connection->channel.incoming);
                g_readClientLine = 712;
                g_server.ServerDropCurrentClient(immediate, reason);
                return 0;
            }
            case 7:
                g_readClientLine = 717;
                g_networkMessages.NetworkMessageRead32(&client->connection->channel.incoming);
                g_readClientLine = 718;
                client->lastServerMessage = g_networkMessages.NetworkMessageRead32(&client->connection->channel.incoming);
                g_readClientLine = 719;
                client->serverCommandSequence = g_networkMessages.NetworkMessageRead32(&client->connection->channel.incoming);
                break;
            case 6:
                g_readClientLine = 723;
                ServerApplyClientUserInfo(client, g_networkMessages.NetworkMessageReadString(&client->connection->channel.incoming));
                break;
            case 3:
                g_readClientLine = 727;
                ServerReadDeltaMoveCommands(client, 1);
                break;
            case 4:
                g_readClientLine = 731;
                ServerReadDeltaMoveCommands(client, 0);
                break;
            default:
                g_pEngineHost->PrintFormatted(3, "CServerPlayer::mfReadClientMessage: unknown command %d\n", command);
                return 0;
            }
        }
    } catch (char* message) { throw message; }
    catch (...) {
        g_pEngineHost->ReportContext("%s at line %i", functionName, g_readClientLine);
        throw;
    }
}

void ClientMovementProcessor::ServerPollClientMessages() {
    SHINE_GUARD("CServerPlayer::mfRunClients") {
        g_currentServerClient = g_pServer_clients;
        for (int i = 0; i < g_nServer_max_clients; ++i, ++g_currentServerClient) {
            if (!g_currentServerClient->state) continue;
            g_pServerCurrentClientEntity = g_ppServer_entities[g_currentServerClient->playerState->clientEntityIndex];
            g_pollClientsLine = 759;
            if (!ServerReadClientMessages()) {
                g_pollClientsLine = 761;
                g_server.ServerDropCurrentClient(0, "Dropped due to read fail");
                continue;
            }
            if (!g_currentServerClient->active) {
                g_pollClientsLine = 768;
                memset(&g_pServerCurrentClientEntity->playerState->command, 0, sizeof(CUserCmd));
            }
        }
    } catch (char* message) { throw message; }
    catch (...) {
        g_pEngineHost->ReportContext("%s at line %i", functionName, g_pollClientsLine);
        throw;
    }
}

void ClientMovementProcessor::EmitPlayerFootstepOrActionEvent(int eventIndex) {
    if (!g_pServer_game_rules->settings->tactical) return;
    switch (eventIndex) {
    case 1: g_playerMoveLocals.AddPlayerMoveEvent(74, 0); break;
    case 2: g_playerMoveLocals.AddPlayerMoveEvent(75, 0); break;
    case 3: g_playerMoveLocals.AddPlayerMoveEvent(76, 0); break;
    case 4: g_playerMoveLocals.AddPlayerMoveEvent(77, 0); break;
    case 5: g_playerMoveLocals.AddPlayerMoveEvent(78, 0); break;
    case 6: g_playerMoveLocals.AddPlayerMoveEvent(79, 0); break;
    case 7: g_playerMoveLocals.AddPlayerMoveEvent(80, 0); break;
    case 8: g_playerMoveLocals.AddPlayerMoveEvent(81, 0); break;
    }
}
