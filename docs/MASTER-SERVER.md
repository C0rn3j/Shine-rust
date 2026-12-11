# Experimental HTT master server

Run with Python 3 (standard library only):

```sh
python3 master_server.py --bind 0.0.0.0 --port 29660
python3 -m unittest discover -s tests
```

Query the master and probe its listed servers without a game client:

```sh
python3 query_master.py
python3 query_master.py 127.0.0.1 --port 29660 --raw
```

`--no-probe` only requests the list; `--source-port 29200` selects the game's
usual first client port if it is free. Probe time is measured locally and is
not the game's exact displayed timing calculation. Names and maps are shown as
raw Python byte strings because their encoding is unknown. List field labels,
pagination and completion remain inferred; a responsive empty list and a query
timeout are reported distinctly.

Advertise a fake test listing to the master, for checking the real game's
browser:

```sh
python3 register_test_game.py --name "Python test server" --map blade
```

The script sends status immediately and refreshes it every 20 seconds. Press
Ctrl-C to send a shutdown packet. `--game-port`, `--players`, `--max-players`,
`--interval`, and a positional master hostname can be adjusted; use `--help`
for all options. It does **not** host a playable server or answer game probes,
so connection and ping will fail. UDP delivery is not acknowledged, and forced
termination or network failure can leave the entry until the master's expiry.
The experimental master lists the source IP, not `--advertised-ip`; run the
script from the intended machine if testing NAT or reachability.

Allow inbound UDP 29660 and point the client at this host; this project’s
launcher uses `htt.rys.rs`. This service is a **master list**, not a game
server. It must be deployed separately; this code does not configure DNS.

The service accepts status `0x5c`, updates an in-memory registration, accepts
shutdown candidate `0x5d`, expires stale registrations after 300 seconds
(`--timeout`), and replies to list requests `0x5e` with `0x5f` pages.
Registration identity is the UDP source IPv4 plus the advertised game port;
the payload IP and UDP source port are not used for listing. This is a NAT
policy choice, not a confirmed behavior of the original master. Registrations
are lost on restart. At most 1023 entries are retained by default; configure a
lower bound with `--max-entries`.

**Compatibility is experimental.** Response field order follows the original
client parser, but no original master response was captured. Mapping the five
status bytes into response fields, treating the cursor as a sorted-list offset,
page termination, expiry period, and source-IP policy are assumptions. Changes
to the list between requests can shift offsets and lead to missing or duplicate
entries. No probe verification, authentication, rate limiting, persistence, or
spoofing protection is implemented; UDP spoofing and amplification are possible.
Do not expose this service publicly without appropriate network controls.
Replies are capped at 1200 bytes and 127 records, and strings at 63 bytes to
reduce exposure to known client parser hazards. See `MASTER-PROTOCOL.md` for
evidence and remaining questions. Validate with controlled real-client packet
captures before relying on it.
