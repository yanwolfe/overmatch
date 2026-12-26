# Pick your tank before a Battle: the design to build (#489)

Subject: a game's start screen and networking. READ on `main` at `f54963b41`; nothing compiled.

Status: built. The code differs in two places: `Garage::kept` is handed the file's path, as `store.rs` asks of its callers, and a link that was refused may state another tank, since only an admitted one is final.

## The path of the choice

1. **At rest.** `garage.ron`, in the settings directory: `(tank: "<folder id>")`. An id, because `Kind::place` moves when a folder is added.
2. **In the client.** Resource `Garage { tank: Kind, file: Option<PathBuf> }`. `Garage::kept(&Lineup)` parses the file once; `step` moves through `Lineup::kinds()`, wraps and saves. A scripted client uses `Garage::stated`: the kind its harness script names by folder id, no file, so a run says what it drove and the second kind is still driven online.
3. **On the wire.** On every `Add<Connected>` the client sends `JoinBattle { tank: u8 }` (`Kind::place`) on `SpawnChannel`.
4. **On the server.** `Loadout::admit(JoinBattle, &Lineup) -> Result<Loadout, LoadoutRefusal>`, once. Accepted: the immutable component `Loadout { kind: Kind }` goes on the link and its `PendingJoin` is queued. Refused: `LoadoutRefusal` goes back on `SpawnChannel`.
5. **At spawn.** `spawn_pending_tanks` reads the link's `Loadout`. `respawn_player_tanks` already keeps the knocked-out tank's `Kind`.

A link with a `Loadout` plays; one without is only connected. It lasts until the link ends, so it carries into the next Battle on that link. A reconnect is a new link and states it again.

## Commits, files in order

**1. The server gives the tank the player states.**
- `src/battle_mode.rs`: `Lineup::at_place(u8) -> Option<&Kind>`; `deal` is now for bots and offline scenes.
- `src/net/tank_wire.rs`: `admit_kind` uses it.
- `src/net/admission/loadout.rs` (new): the three types, the client's sender, its refusal reader (before `RefusalHandling`).
- `src/net/protocol.rs`: register both messages; `SpawnChannel` becomes `Bidirectional`; re-pin.
- `src/net/admission.rs`: `JoinRefusal::Loadout`: "This server does not field the tank you picked. Pick another."
- `src/net/server.rs`: `receive_loadouts` replaces `handle_new_clients` and keeps the log text `client connected`, which scripts read. `cycle_battles` filters clients on `With<Loadout>`. `receive_spawn_points` runs after it and uses the link's own kind. Automatic spacing keeps the widest kind.
- `src/garage.rs` (new, `stated` only); `src/net/harness.rs` and the scripts that carry one: the tank's id beside the keys. `src/net/ram.rs`: the plan is still made for the lineup's first kind before any client is there; when the link's `Loadout` differs from the planned kind, the capture stops and names both. `src/net/client.rs`: insert it, mount the sender in `install_connection_lifecycle`; in `close_lost_match` an `Admission` cause always reads "Couldn't join".

**2. The start screen picks, and remembers.**
- `src/settings/store.rs`: `location` takes a file name, `save` any `Serialize`; both `pub(crate)`.
- `src/garage.rs`: `kept`, `step`. `client::run` uses `kept` for a player.
- `src/net/matchmaking/lobby_ui.rs`, `mod.rs`: a row `<`, `sheet().display_name` through `printable`, `>`. It stays live while a ticket waits: the pick is read at connect.
- Glossary (**Loadout**; **Lineup** reworded), `tank-kinds.md`, the comment in `battle.ron`.

## Deleted

Dealing players by lane (`SpawnLane` keeps only fixed spawn points); `handle_new_clients`; the widest-kind fallback in `receive_spawn_points` and its test; the search inside `admit_kind`.

## Failures

| Case | Outcome |
|---|---|
| No file | Game state: the lineup's first kind |
| File unreadable, malformed, or naming a tank not in the lineup | Outside input: typed error, warning in the log; first kind, and one line under the row says why ("Your saved tank is not in this version." or "Your saved tank could not be read."), gone at the first arrow; file untouched until then |
| Save fails | Warning; the pick holds for this run |
| Builds with other tanks | Refused at the handshake, as today |
| Place not in the lineup | Refused, logged, the player reads why |
| Second statement on a link | Logged, ignored |
| A spawn point asked for by a link with no `Loadout` | Refused and logged, like the other bad picks |
| Harness script names no tank, or one not in the lineup | Refused when the script is read |
| Ram capture whose client brought another kind | The capture stops and names both |
| No statement | No tank, starts no Battle; holds its seat, as an idle client can today |
| Player leaves before spawning | Join dropped, as today |
| Client composed without `Garage` | Bug: panic |

## Tests (mutant caught)

- Extend `ticketed_players_reach_the_match_over_real_udp`: two clients pick against lineup order, each owns its pick (dealt by turn; never sent).
- New, over UDP: a server whose `Lineup` lacks the pick; the client shows the cause, no tank spawns (server falls back; refusal unsent).
- Rework `every_life_is_a_tank_of_the_kind_its_owner_was_dealt` (respawn asks the lineup).
- `immediate_combat_places_every_player_once…`: same kind next Battle (pick lost at the boundary).
- `a_stall_past_the_give_up…`: the new link is told again (sent only once).
- Map pick checked with the brought kind's radius (radius from the lineup).
- A harness script's second kind is the one that spawns (id ignored).
- `Garage`: `step` visits each kind once and wraps; the next start reads it; bad files give the first (not saved; startup stops).
- `direct_refusals_close…` and `matchmade_refusals_reach…`: heading follows the cause.

## Protocol and backend

`PROTOCOL_REV` takes the next free number at landing: 115, or 116 if #486 took it. Backend, ticket and compatibility record: unchanged.

## Left for later

- **#490**: the room replaces the row and keeps `Garage`. It decides when a direct client (`OVERMATCH_SERVER`) connects; until then that client brings the remembered tank.
- **#491**: if links outlive a Battle, clear `Loadout` at results and state again; if they close, nothing.
- **#492**: the load is a second field in the file, `JoinBattle` and `Loadout`.

## Unknown

- How many test fixtures need a `Loadout` or `Garage`: about fifteen, by reading.
- Whether every tracked harness script should keep the kind it drives today; two-client prices hold only if they do.

## Lost

- **Connect token**: fixed per link and built before a direct player could pick; 22 spare bytes shared with content keys; a bad pick could not be answered without another fork change.
- **Handshake check alone**: a refused pick would load forever.
- **`video.ron`**: `store.rs` keeps it machine-local; a name ends `Settings: Copy`.
- **Matchmaking ticket**: the game server never sees it.
- **Map keyed by link**: needs cleaning.
