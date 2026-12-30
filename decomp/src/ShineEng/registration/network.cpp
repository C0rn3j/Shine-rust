#include "eng_types.h"

CNet g_net;

struct ShineNetworkSocket;

struct DatagramDriver {
    virtual int Initialize();
    virtual void Listen(int);
    virtual void Discover(int);
    virtual int Connect(int);
    virtual int SendConnectRequest(char*);
    virtual int PollDiscovery();
    virtual int Receive(ShineNetworkSocket*);
    virtual int Send(ShineNetworkSocket*, int);
    virtual void Close(ShineNetworkSocket*);
    virtual void Shutdown();
    virtual int PollConnectReply();
    virtual void SendMasterStatus();
    virtual void SendMasterShutdown();
    virtual int RequestMasterList();
    virtual int PollMasterList();

    int fields04[3];
    int packetsSent, packetsResent, packetsReceived, droppedDatagrams;

    DatagramDriver() {
        packetsSent = 0;
        packetsResent = 0;
        packetsReceived = 0;
        droppedDatagrams = 0;
    }
};

DatagramDriver g_datagramDriver;
