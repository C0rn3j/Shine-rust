# ShineNative multiplayer networking design

Status: **proposed design, not implemented or validated**. This describes a
new native-to-native protocol, not the original game's wire protocol. It
does not imply that ShineNative currently supports multiplayer, a master
service, NAT traversal, or a relay.

## Goals and decisions

* One authoritative server per match, either a dedicated process or a
  player's listen server. Clients send inputs, not authoritative positions,
  damage, inventory, or scores. All traffic for a session is multiplexed
  over one UDP socket per endpoint, not one socket or port per player.
* A joining player needs **no inbound port forwarding**. A public dedicated
  server normally exposes one configurable UDP port (proposed default
  `27960`); the operating system firewall must also permit it. This default
  is a native proposal, not the original game's port.
* A residential host can use a manually forwarded single UDP port for direct
  access, or connect outward to a relay for hosting without forwarding.
  NAT traversal is opportunistic; relay is the fallback, not an assurance
  that every network permits UDP.
* Use a mature, maintained QUIC implementation with TLS 1.3, QUIC DATAGRAM
  support, and reliable streams. Do not invent encryption, reliability, or
  congestion control. Evaluate Rust implementations, platform support, MTU
  and migration APIs before committing to a dependency. QUIC runs over UDP;
  UDP-blocked networks require an explicitly implemented and tested fallback
  or a clear error, not a promise that the relay solves them.
* Native protocol versioning is independent of original engine version.
  Original clients and servers cannot join native sessions merely because
  they appear in the same list. Legacy interoperability is a separate,
  optional future gateway or protocol implementation.

## Evidence and boundaries

`NETWORK-RE.md` documents the selected original DLL and paired captures: a
request from a client local port reached the host with a rewritten public
port, and the host replied from a different local port; the client capture
did not show acceptance. The captures do not establish which intermediate
device dropped it. Static analysis finds a scan of 29200–29455 for a
client socket, stopping on first successful bind, and an original game
handshake that allocates a separate server socket. This is not proof that
all 256 ports must always be forwarded. The original listener is commonly
29199 and its master uses 29660; neither dictates the native protocol.

`MASTER-PROTOCOL.md` and `MASTER-SERVER.md` cover discovery, not a complete
game protocol. The existing Python master is experimental, unauthenticated,
has no relay, and is not suitable for public exposure without additional
controls. `src/network.rs` contains legacy-oriented helpers and test
candidates, not a native multiplayer transport. `STATUS-SECURITY-RE.md`
describes original receive-path risks; the native implementation must not
reproduce those parser or source-update behaviors. `TODO_AI.md` lists
multiplayer and authoritative gameplay as unfinished.

## Topology and ports

| Case | Socket and access | External dependency |
|---|---|---|
| LAN or public dedicated host | Host binds one configured UDP port; clients bind ephemeral ports and initiate connections. LAN discovery uses the same host port. | No master or relay for direct address/LAN. Public direct access needs a reachable host address and firewall/NAT rule. |
| Internet listen host, direct | Host binds one UDP port; forwarding that port to the host or a public IPv6 address may permit direct joins. | Public listing requires a discovery service; manual address does not. |
| Internet listen host, no forwarding | Host and clients each initiate outbound UDP to a relay; relay forwards encrypted session packets. Optional direct traversal can upgrade the path. | A deployed discovery/rendezvous service and reachable relay; capacity and operational costs apply. |

These are logical endpoints: IPv4 and IPv6 may need separate OS sockets on
some platforms, but do not require per-player ports. Bind behavior and
dual-stack support must be tested on Linux and Windows. IPv6 can avoid NAT,
but its inbound firewall still applies. Do not silently use UPnP/NAT-PMP/PCP;
automatic mapping, if added, must be opt-in and explain its security impact.
Direct IP entry and offline LAN play must not require an account or master.

## Discovery, rendezvous, and relay

1. A native host selects private/direct-only or public listing. For an
   Internet listing it connects to the configured native service over HTTPS,
   authenticates its registration with a scoped, expiring credential, and
   refreshes a lease. The service lists protocol version, server name, map,
   mode, occupancy, supported route types and a server identity fingerprint;
   never treat listing as proof of reachability or gameplay compatibility.
   The host removes the listing on shutdown; expiry handles crashes.
2. The browser queries the service over HTTPS with bounded pagination.
   Direct address entry bypasses it. LAN discovery sends a small,
   versioned request to the configured game port via IPv4 broadcast and,
   where supported, IPv6 link-local multicast. Limit response size and rate;
   discovery never creates a player session. Multiple hosts on the same
   machine need distinct configured ports and explicit discovery targets.
3. For an unforwarded host, host and client create outbound authenticated
   relay allocations on a deployed relay UDP endpoint. Rendezvous provides
   short-lived, session-scoped, single-use join credentials and candidate
   endpoints, bound to the intended host and client. The host approves joins,
   including password or invite checks where configured. The relay verifies
   allocation ownership, applies quotas and idle expiry, and forwards only
   between paired allocations. It is not a game authority.
4. Attempt direct connectivity in parallel only after both parties consent:
   exchange candidates through authenticated rendezvous, send bounded,
   authenticated checks from the same socket, and select a confirmed
   bidirectional path. Prefer a standard ICE/STUN implementation rather than
   custom hole punching. Endpoint-dependent NAT, CGNAT, restrictive firewalls
   and asymmetric routes can defeat traversal. If checks time out, continue
   on the relay; if no relay is available, show an actionable failure.
5. Switching paths requires authenticated path validation and QUIC migration
   support. Never switch on an unauthenticated source address alone. If the
   selected QUIC library cannot support the chosen relay-to-direct path,
   stay on relay or explicitly reconnect with a fresh session; do not claim
   seamless migration. Test rebinding, replay and failure during transition.

The relay path encapsulates end-to-end QUIC datagrams in a small,
allocation-authenticated relay envelope. The host's and client's QUIC peers
authenticate each other inside that envelope: the relay can see metadata,
timing and sizes but not gameplay plaintext or alter it undetected. The
relay transport, encapsulation format and QUIC adapter need a concrete
interoperability specification and security review before implementation.
Do not assume an off-the-shelf QUIC API supports arbitrary relay addresses.
The host can alternatively run a publicly reachable dedicated server without
any relay or rendezvous.

### Identity and trust

Each host has a persistent server key/certificate, generated locally and
stored as private data; the displayed fingerprint identifies it. A public
listing delivers that fingerprint over authenticated HTTPS; a direct join
requires an out-of-band fingerprint or an explicit trust-on-first-use prompt
and warns on later key changes. LAN discovery is unauthenticated and cannot
establish identity by itself. A compromised discovery service can substitute
a fingerprint on a first join, so an out-of-band pin is needed for stronger
authentication. Never disable certificate verification without replacing it
with explicit fingerprint verification.

Player identity is distinct from transport encryption: an authenticated
connection does not prove a player's real identity or prevent cheating.
Initial guest joins can use ephemeral credentials; host passwords/invites and
admin credentials must be protected by the encrypted connection and never
sent to the relay as plaintext. Bind join tickets to the intended host key,
short expiry, and a client-generated key or nonce; reject reuse, cap pending
joins, and use cryptographically secure randomness. Define who operates the
service and issues credentials before claiming a deployable public service.

## Session protocol

QUIC handles loss recovery for streams, encryption, replay protection,
congestion control and path validation. Application messages have explicit
version and bounded lengths; byte order and every field will be specified
in a separate implementable wire specification before code is interoperable.
Reject incompatible major versions and unsupported required features
explicitly. Disable 0-RTT for state-changing join and game actions.

* **Control stream:** reliable ordered login, version/capability negotiation,
  map and rules identification, join/leave, match state and errors.
* **Independent reliable streams:** bounded chat, configuration and game
  events where ordering is required; separate streams avoid unrelated
  head-of-line blocking. Apply per-stream and total queue limits and
  backpressure; disconnect a persistently slow or abusive peer.
* **Datagrams:** time-sensitive inputs and snapshots, each with a session
  epoch, tick/sequence and bounded payload. Inputs carry a small bounded
  history so later packets can replace losses; server deduplicates and
  discards stale/future inputs. Snapshots carry server tick and baseline ID;
  only delta against an acknowledged baseline. Missing/expired baselines
  trigger a rate-limited keyframe request, not blind delta application.
  Old snapshots are superseded, never retransmitted as a reliable backlog.
* **Assets:** initially require installed, matching map/rules assets and
  report mismatches using content hashes. Do not automatically download or
  execute arbitrary scripts. Safe distribution is a separate design.

Use an initial application datagram budget no greater than 1200 bytes,
**including** native framing and relay envelope where applicable; calculate
the usable QUIC DATAGRAM payload from the library's negotiated limit and
actual encapsulation overhead. 1200 is an initial conservative target, not
a guarantee across every path. Avoid IP fragmentation; handle smaller path
MTUs and unavailable QUIC DATAGRAM support explicitly. Do not allocate based
on untrusted lengths. Large initial state uses bounded reliable streams,
with defined maximum size, timeout and cleanup.

## Simulation and runtime integration

The server advances a fixed simulation tick independent of render rate,
validates inputs and owns gameplay state; the local player of a listen server
uses the same logical input and snapshot interfaces as remote players.
Clients predict local movement from unacknowledged inputs, reconcile against
authoritative acknowledged state, and interpolate remote entities using a
bounded snapshot buffer. Ticks, input windows, interpolation delay, snapshot
rate and bandwidth budgets are configurable with conservative defaults to be
measured, not assumed to match the original. Lag compensation is deferred
until authoritative history and a bounded fairness policy are specified.

Keep network polling nonblocking and separate transport, session, gameplay
replication and frontend concerns. A bounded message boundary hands validated
events to the simulation; rendering never mutates authoritative state.
Implement a headless dedicated server and listen server over the same
simulation. Cleanly close sockets, streams, relay allocations and listing
leases on shutdown; timeouts cover crashes. Pause, reconnect, map change,
spectator, and save/demo semantics require explicit later decisions.

## Abuse resistance and privacy

Use QUIC address validation/anti-amplification and stateless retry before
expensive work, plus small rate-limited discovery responses. Bound connection
attempts, players, streams, queued data, parsed strings, state sizes, ticks
and CPU work per peer; reject malformed messages before allocation or state
mutation. Relay credentials, quotas and bandwidth/packet rate limits prevent
open-relay use; registration ownership and lease tokens prevent arbitrary
removal of another host's listing. Rate-limit service queries and publication,
and protect HTTPS and secrets in transit and at rest.

Relay operators observe IP addresses and traffic metadata. Direct traversal
reveals client/host addresses to peers; offer relay-only mode, avoid exposing
private candidates unnecessarily, and disclose the tradeoff. Logs should
avoid credentials, message contents and unnecessary IP retention. Encryption
does not prevent a malicious authenticated player from sending valid but
abusive gameplay actions; validate all game rules and administrative access.

## Delivery and acceptance

1. **Foundation:** separate native protocol module and mock transport;
   define versioned schemas, bounds and deterministic codec tests. Complete
   enough server-side gameplay and a headless tick loop to own a match.
2. **Direct play:** one UDP listener, ephemeral clients, QUIC identity and
   control, inputs/snapshots and disconnects. Verify multiple clients on one
   port, local and cross-machine Linux/Windows, firewall behavior and direct
   IPv4/IPv6. A player must not need a forwarded port to join.
3. **LAN and service:** add LAN discovery and a distinct authenticated native
   HTTPS listing service with lease expiry, pagination and resource limits.
   Verify direct join still works when the service is offline.
4. **Relay first:** implement and deploy scoped relay allocations, encrypted
   end-to-end sessions, quotas and observability. Test host and client behind
   separate NATs without forwarding, relay restart, expiry, full capacity and
   service outage. Measure bandwidth, latency and operating cost.
5. **Optional traversal:** add standard candidate gathering and checks, then
   migration only if supported and validated; test endpoint-independent and
   endpoint-dependent mapping/filtering, CGNAT, IPv6, rebinding, packet loss,
   duplication, reordering and idle expiry. Verify relay fallback and
   relay-only privacy mode with paired captures on controlled networks.
6. **Hardening:** fuzz all decoders and state transitions; test oversized,
   truncated, replayed and spoofed inputs, resource exhaustion, slow readers,
   credential theft/reuse and malformed relay envelopes. Test loss and
   congestion, latency, baseline recovery, reconnection and cleanup across
   platforms. Publish precise supported network conditions and limitations.

Before any public release, security-review the protocol and deployment, test
real routers and firewall configurations, and document who operates the relay,
its limits and privacy policy. Do not advertise NAT traversal or compatibility
as working based only on localhost, synthetic tests or legacy captures.

## Open decisions

QUIC library and relay adapter feasibility; native service operator and
credential issuance; relay deployment and funding; wire schemas and exact
limits; tick/rate defaults; server key lifecycle and recovery; host moderation;
fallback for UDP-blocked networks; legacy gateway scope. A legacy gateway
would need its own fully researched protocol, strict isolation and security
review; discovery compatibility alone is not playable interoperability.
