#ifndef SHINE_DATAGRAM_H
#define SHINE_DATAGRAM_H

#include "network_schedule.h"

struct DatagramDriver : NetworkDriverView {
    virtual int Initialize();
    virtual void Listen(int);
    virtual void Discover(int);
    virtual int Connect(SocketAddress*);
    virtual int SendConnectRequest(char*);
    virtual ShineNetworkSocket* PollDiscovery();
    virtual int Receive(ShineNetworkSocket*);
    virtual int Send(ShineNetworkSocket*, ShineSizeBuffer*);
    virtual void Close(ShineNetworkSocket*);
    virtual void Shutdown();
    virtual int PollConnectReply();
    virtual int SendMasterStatus();
    virtual int SendMasterShutdown();
    virtual int RequestMasterList();
    virtual int PollMasterList();

    int packetsSent, packetsResent, packetsReceived, droppedDatagrams, driverIndex;

    DatagramDriver() {
        packetsSent = 0;
        packetsResent = 0;
        packetsReceived = 0;
        droppedDatagrams = 0;
    }

    ShineNetworkSocket* DatagramPollDiscoveryAndConnect();
    void DatagramPollLanDiscovery(int);
    int DatagramSendConnectRequest(SocketAddress*);
};

extern DatagramDriver g_datagramDriver;

#endif
