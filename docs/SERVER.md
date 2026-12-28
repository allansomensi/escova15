# Escova 15 online server

`crates/server` (package `escova-server`, binary `escova-server`) runs online play for
Escova 15: accounts, Ranked 1v1 with trophies, Duo 2v2, private rooms with friends,
leaderboards, a small landing page and the privacy policy. The rules, the match engine,
the AI and the wire protocol live in `crates/core`; the server is the authority for every
online match.

## Architecture in one minute

* One process: tokio (2 worker threads) and axum. Everything is served on `$PORT`:
  `GET /healthz`, `GET /` (landing page), `GET /privacy`, `GET /delete-account` (how to
  delete an account, the address Google Play asks for), `GET /feedback` (the players'
  messages, behind a password), `GET /api/leaderboard` and the
  WebSocket at `GET /ws`.
* All game state is in memory, in one `State` behind a mutex: connections, accounts,
  queues, rooms and matches. Connection tasks parse client messages and call into it; a
  timer task runs every 100 ms (clocks, bots, matchmaking); nothing awaits while holding
  the lock.
* Each socket has a bounded outbound queue (256 messages). A client that lets it fill up
  is disconnected instead of slowing everybody down.
* Accounts are loaded from the store at startup. Changed accounts are written every 15 s
  and once more on SIGTERM/SIGINT. Matches in progress are not persisted: if the server
  stops mid-match, that match is simply gone (no trophies change).
* Storage is Postgres when `DATABASE_URL` is set (table `accounts`, created at startup),
  otherwise a JSON file written atomically (temp file + rename).
* The game carries this crate for its local network tables (`escova_server::lan`, with
  `default-features = false`, which leaves Postgres out): `Config::lan` listens on all
  addresses from port 7515 (the next free one up to 7525), keeps nothing on disk, has no
  cloud saves and lets `JoinRoom` with an empty code take the one room there is. The game
  answers the UDP query `ESCOVA15?` on port 7516 with what the table is, so the other games
  on the network can list it.

## Running locally

```bash
cargo run -p escova-server --release
# → listening on 0.0.0.0:7515; open http://localhost:7515/
```

The game client connects to `ws://localhost:7515/ws`. Without `DATABASE_URL` the accounts
go to `./escova-data.json`.

With a local Postgres:

```bash
createdb escova
DATABASE_URL="postgres://$USER@localhost/escova?sslmode=disable" cargo run -p escova-server --release
```

## Environment variables

| Variable | Default | Meaning |
|---|---|---|
| `PORT` | `7515` | HTTP/WebSocket port (Render sets it for you). |
| `DATABASE_URL` | – | Postgres URL. Without it, the JSON file store is used. |
| `DATA_FILE` | `./escova-data.json` | JSON store path (only without `DATABASE_URL`). |
| `STORE_URL` | – | Microsoft Store link shown on the landing page (`https://…` or `ms-windows-store://…`). |
| `CONTACT_EMAIL` | `privacy@example.com` | Address in the privacy policy for deletion requests. **TODO: set a real address before publishing the game** (Microsoft Store requires a working privacy contact). |
| `FEEDBACK_PASSWORD` | – | Password of `/feedback`, at least 12 characters (any user name). Without it the page answers 404; the messages are kept all the same. |
| `TRUSTED_PROXIES` | – | Extra reverse-proxy addresses/ranges (`203.0.113.4, 2001:db8::/32`) whose `X-Forwarded-For` entries are skipped when looking for the client IP. Not needed on Render (see *Capacity* below). |
| `RUST_LOG` | `info` | Log level, e.g. `info`, `debug`, `warn,escova_server=debug`. |

Timings (turn clock, flush interval, …) are fields of `escova_server::Config`; production
uses the protocol constants (`TURN_SECONDS` = 20) and the tests shorten them.
`Config.queue_bots` lets bots fill a queued match after a while; it is only for the tests
(production leaves it `None`: the queues only ever seat humans).

### Postgres and TLS

TLS uses rustls (ring) with the Mozilla root certificates compiled in, and the server
certificate and host name are verified. Rules:

* `sslmode=disable` → plain TCP.
* No `sslmode` and a local/internal host (`localhost`, a loopback IP, a Unix socket, or a
  host name without dots such as Render's internal `dpg-…-a`) → plain TCP.
* Anything else → TLS. `sslmode=require`, `prefer`, `verify-ca` and `verify-full` are all
  accepted; `channel_binding=require` (Neon) works too.

Schema (created automatically):

```sql
CREATE TABLE IF NOT EXISTS accounts (
    token TEXT PRIMARY KEY,
    name_key TEXT UNIQUE NOT NULL,   -- lower-case nickname
    data JSONB NOT NULL,             -- profile and statistics
    trophies INT NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
```

## Deploying on Render (free)

1. Create a free Postgres database somewhere durable (see below) and copy its connection
   string.
2. In Render: **New → Blueprint**, pick this repository. `render.yaml` creates one free
   Docker web service with the health check on `/healthz`. Fill in `DATABASE_URL`,
   `STORE_URL` and `CONTACT_EMAIL` when asked (they are secrets/values kept in Render, not
   in git).
   Without a Blueprint: **New → Web Service**, runtime *Docker*, plan *Free*, health check
   path `/healthz`, and the same environment variables.
3. The game connects to `wss://escova15.onrender.com/ws` (Render terminates TLS): the
   Blueprint names the service `escova15` for that. If Render gives the service another
   address, build the game with `ESCOVA_SERVER_URL=wss://<address>/ws`.

The Dockerfile builds only `escova-server` (so none of the game's audio/graphics system
libraries are needed) and runs it as a non-root user on `debian:stable-slim`. It uses
`cargo build --locked`, so commit an up-to-date `Cargo.lock`.

### Where to get a free, durable Postgres

The container's disk is wiped on every restart and deploy, so production needs
`DATABASE_URL`. Free options (check their current terms, they change):

* **Neon** (recommended): free tier with a small always-free database. The compute sleeps
  when idle and wakes on the next connection in about a second; the server reconnects by
  itself. Use the connection string as given (`…?sslmode=require&channel_binding=require`).
  Pick the region closest to your Render region (e.g. AWS us-east for Render Virginia).
* **Supabase**: free Postgres; use the direct or session-pooler connection string. Free
  projects are paused after a period without activity and must be resumed from the
  dashboard.
* **Render Postgres**: works with the internal URL (no TLS needed inside Render), but free
  Render databases expire after a limited time, so it is not durable.

The database is tiny: one row per player (a few hundred bytes).

### The free instance sleeps — and that is fine

Render stops a free web service after about 15 minutes without traffic and starts it again
on the next request, which takes about a minute. This server is built for that:

* it starts in milliseconds once the container runs (accounts are loaded in one query);
* on SIGTERM it closes the sockets (close code 1012, "server restarting") and saves every
  pending change before exiting;
* nothing is lost while it sleeps, because the accounts live in Postgres.

The first player after a quiet period therefore waits about a minute; the game client shows
a "waking the server" state while it retries. **Do not add keep-alive tricks** (self-pings,
cron pings, uptime monitors): they break the free-tier rules and are not needed.

## Operations

* **Randomness**: account tokens, device link codes, room codes and the seed of every
  match and of every round come from the operating system's CSPRNG (`getrandom`); the
  engine's fast xorshift generator only ever deals from a secret seed, so the cards seen in
  one round say nothing about the next, and one code says nothing about another.
* **Passwords** are stored as Argon2id hashes with a salt each (`auth.rs`), in the account's
  JSON next to its user name; the password itself is never stored or logged. Hashes are
  computed off the state lock, two at a time (about 19 MB each). Wrong passwords are limited
  to 10 an hour per IP and 30 an hour per user name, and password messages to one every two
  seconds per connection. A player who lost every device has no way back in;
  `UPDATE accounts SET data = data - 'login' - 'pass' WHERE name_key = lower('Nickname');`
  and a restart free the user name.
* **Logs**: Render's log tab. Logins, matches and errors are logged at `info`; account
  tokens and IP addresses are never logged.
* **Feedback**: what players write in Settings > Feedback is kept in the table `feedback`
  (`feedback.json` beside the JSON file without Postgres), the newest 5000, five an hour per
  IP address. Read it at `/feedback` with `FEEDBACK_PASSWORD`.
* **Deleting an account**: a player signed in does it in the game (Settings > Account). For
  one who asks by e-mail:
  `DELETE FROM accounts WHERE name_key = lower('Nickname');` then restart the service
  (*Manual Deploy → Restart*): the running server keeps its in-memory copy until restart.
* **Backup**: `pg_dump "$DATABASE_URL" -t accounts > backup.sql`.
* **Capacity**: 2000 connections in total, 8 per client IP, 30 new accounts per IP per
  hour. An IPv6 client counts by its /64 network (one subscriber usually holds a whole
  /64), so rotating addresses does not get around any per-IP limit; an IPv6 /48 (a whole
  site) may create four times as many accounts, and all addresses together 3000 an hour
  (`new_accounts_per_hour`), since accounts are never deleted. Memory use is small (tens of
  MB for thousands of accounts), well inside the 512 MB of the free plan.
* **Connections** (`listener.rs`): TCP has no Nagle delay, so a move leaves at once. Every
  connection must send its request within 20 s (a page, or the switch to a WebSocket), and
  one on which the server has written nothing for the idle timeout (plus 30 s) is closed, so
  sockets opened and left silent cannot hold the connection slots. Pings count against the
  message rate limit like any other message. The `Players` list is built at most once a
  second, however many ask for it.
* **Local network tables** (`lan`): only peers on a private network, or in the host's own
  /24 or /64, may connect; anyone else who reaches an open port is turned away.
  `X-Forwarded-For` is ignored there (there is no proxy in front).
* **Client IP** (for the per-IP limits): proxies *append* to `X-Forwarded-For`, so its
  left entries are whatever the client sent and cannot be trusted. The server starts from
  the TCP peer and walks the header from the right while the current hop is one of our
  proxies: internal addresses (loopback, private, link-local, `100.64.0.0/10`), one hop of
  Cloudflare's published ranges, and `TRUSTED_PROXIES`. The first other address is the
  client; without a usable header the peer address is used. On Render a request crosses
  Cloudflare and then Render's load balancer, so the header reads
  `<forged…>, <client>, <Cloudflare edge>` and the peer is an internal address: the
  right-most entry itself is a Cloudflare edge shared by many players, which is why that
  one hop is skipped. A client connecting straight to a public port cannot use the header
  at all. If Cloudflare ever adds ranges (<https://www.cloudflare.com/ips/>), list them in
  `TRUSTED_PROXIES` until the built-in list is updated (`crates/server/src/proxy.rs`).

## Protocol behaviour (for client authors)

The messages are defined in `crates/core/src/protocol.rs`. Where the types leave room
for interpretation, the server behaves as follows.

**Session**
* The first message must be `Hello` within 10 s. Before it, everything except `Ping`
  gets `Error{NotLogged}`. A wrong `version` gets `Error{Version}` and the socket closes.
  A second `Hello` on the same socket is ignored.
* A missing, malformed or unknown `token` creates a new account; store the token from
  `Welcome`. The `name` in `Hello` is only used for new accounts (sanitized; if taken,
  digits are appended; if invalid, `Player1234`). `country` and `look` are updated on every
  `Hello` (an empty country clears it); the look is kept in range (`Look::clean`: level at
  most 60, avatar 0–63 or a portrait 1000–1063, frame and card back 0–63). Names change only through `SetProfile`
  (`Me`, or `Error{BadName}`/`Error{NameTaken}`; changing the case of your own name is
  allowed).
* An account may take a user name and a password (`SetLogin` → `LoginSet`, or
  `Error{LoginTaken}` / `Error{BadLogin}`): 3 to 20 letters, digits, dots, dashes or
  underscores, unique and kept in lower case, and a password of 8 to 64 characters. Another
  device then signs in with `Login` → `Linked{token}` and says `Hello` again with that token
  (the same answer as a device link code, `LinkCode` / `Redeem`). `Welcome.login` tells an
  account its user name. Any device signed in to the account can set a new name or
  password: there is no e-mail, so that is how a forgotten password is replaced. A wrong
  name and a wrong password get the same `Error{BadLogin}`, after the same work.
* One live socket per account: a new `Hello` with the same token sends `Error{Replaced}`
  to the old socket and closes it. After `Welcome`, the new socket also receives the
  current situation: `Resume` when in a match, `Room` when in a room lobby, `Queued` when
  queued.
* Rate limit: 10 messages/s, burst 30. Excess messages are dropped with
  `Error{RateLimited}` (at most one per second). Frames over `MAX_FRAME` bytes, invalid
  JSON and binary frames are ignored; more than 50 bad frames in a minute closes the
  socket. The server sends a WebSocket ping every 25 s and drops sockets silent for 70 s
  (standard WebSocket clients answer pings automatically).
* Cloud saves (`CloudGet`, `CloudPut{base, data}`) are opaque to the server, which keeps
  one per account with its revision. Since protocol 6 the game signs every upload for its
  account and marks its `data` with `CLOUD_SIGNED` (`s1.`): the server cannot check the
  signature, but it stores no upload without the mark (the frame counts as a bad one). A
  stored save without the mark was therefore uploaded by a version from before signatures,
  which the game still takes; one with the mark is taken only with a good signature.
  Deploy a server with a new protocol number together with the release that speaks it:
  older clients get `Error{Version}` and stop uploading.
* `Online{count}` is broadcast every 30 s, only when the number changed.
* `Players` → `Players{players, total}`: who is connected right now (name, country, look,
  trophies and `presence`: `Menu`, `Searching`, `Room` or `Playing`), the highest rated
  first, at most `PLAYERS_MAX` (100) of them, and how many there are in all.

**Queues**
* `Queue{mode}` → `Queued{mode}` (again `Queued` if already in that queue; `Error{Busy}`
  when in another queue, a room or a match). `CancelQueue` always answers `QueueLeft`.
* Ranked pairs two players whose trophy difference is at most 100 + 25 × seconds waited
  (the longer wait of the two), so anyone is paired in the end. The queues never seat a
  bot: a player waits as long as it takes for another human. Duo starts with 4 humans and
  Trio with 3; seats (and so teams 0+2 / 1+3) are random. Bots (private rooms, a forfeited
  seat) always have `SeatInfo.bot = true`.
* Ranked and Duo use the default rules: 15 points, 3 cards per hand.

**Arena events**
* An event opens every 3 hours from 00:00 UTC and stays open for 90 minutes
  (`protocol::arena_event(now)` gives the current or next `(start, end)`). Arena matches
  are 1v1, paired like Ranked (same trophy window, humans only).
* `Arena` → `Arena{info}`: the event window, whether it is open, the top 10 and the
  requester's own row (with its place) when they have played in this event.
* `Queue{Arena}` outside an event → `Error{ArenaClosed}`. When an event closes, everyone
  still in the Arena queue gets `QueueLeft` followed by `Error{ArenaClosed}`; a match that
  already started is played to the end and still counts.
* A win is worth 2 points, 3 from the third win in a row; a loss is worth nothing and
  resets the streak. `MatchResult.arena` carries the gain, the new total and the streak
  (omitted outside the Arena). A win against a bot is worth half (rounded up: 1, or 2 on a
  streak). Forfeits and abandonment work as in Ranked; there is no rematch.
* Standings are ordered by points, then wins, then fewest matches played, then who got
  there first. The podium is awarded once the event is closed and no Arena match of it is
  still running (at most 20 minutes after the close). Each of the top 3 gets
  `ArenaPodium{place, points, start}` and `Me` if online; the profile (`arena_podiums`,
  `arena_best`) is updated either way, so an offline player sees it in the next `Me`.

**Matches**
* `MatchStart` first, then the engine events as `Game{ev}` (own cards only in `Deal`).
* `Clock{player, ms}` is sent whenever a human's turn begins (also for a disconnected
  player), after the events of that batch, with `ms` = 20000. The server's deadline is
  that plus an animation grace computed from the batch, so start the countdown once the
  batch is animated. On expiry the server plays for the player (`Play.auto = true`). Bots
  move after the grace plus 0.9–1.8 s and have no clock.
* A wrong or illegal `Play` (or `Collect`) gets `Error{BadMove}` and changes nothing; the
  match as it stands follows at once (`Resume`, as after a reconnection), so a client whose
  table had drifted (a move sent just as the clock ran out) recovers without waiting.
  `Play`, `Chat` and `Forfeit` outside a match get `Error{NotInMatch}`.
* The sopro: when the previous player laid a card that made 15 with table cards
  (`Snapshot.forgotten` after a reconnection; otherwise the last `Play` had an empty `taken`
  although a capture existed), the player in turn may send `Collect{take}` before `Play`:
  the laid card plus table cards adding up to 15 with it. It answers `Game{Collect}`, the
  turn and its clock go on, and a wrong `Collect` gets `Error{BadMove}`. The chance ends
  when a card is played. Bots collect too.
* After `RoundEnd`, send `Ready`; the next round starts when every connected human is
  ready or after 12 s. **Do not send `Ready` after the final round** (the `RoundEnd` that
  is followed by `GameEnd` in the same batch): in a room lobby `Ready` is a rematch vote.
* `GameEnd` is followed at once by `MatchOver{result}` and `Me` (and, after a friendly
  match, `Room`). These do not wait for the client's animations; queue them behind the
  pending `Game` events. `trophy_delta` is the real change after the league floor, so a
  loss at the floor reports 0.
* Statistics (wins, losses, streaks, escovas) count in every kind of match; trophies only
  in Ranked. Matches against a bot are worth half the trophies.
* **Early forfeits pay nothing**: when a 1v1 match (Ranked, Arena) ends by forfeit or
  abandonment before its first round is over, the winner gets the win but no trophies and
  no Arena points (`trophy_delta` 0, `arena` omitted); the forfeiter loses as usual. Two
  accounts cannot farm each other by queueing together and quitting at once.
* `Chat{id}`: a quick-chat phrase (index into the client's phrase list), ids 0–15, at most
  one per 1.5 s (extra ones are dropped silently), relayed as `Chat{seat, id}` to the other
  humans only (no echo).
* Disconnecting keeps the seat: the others get `Seats` with `connected = false`, the
  player's clock keeps running and expiries are auto-played. Reconnecting (`Hello` with
  the token) yields `Welcome` + `Resume{snap, clock}` and the others get `Seats` again.
* Abandonment (60 s away): in **Ranked**, a human who stays disconnected for 60 s while the
  opponent is connected, or in a match against a bot, loses by forfeit exactly as with
  `Forfeit` (trophies, loss, streak reset); the opponent gets `MatchOver{forfeit: true}`
  at once. If *both* humans of a ranked match are gone for 60 s, and in Duo/Friendly when
  every human is gone for 60 s, the match ends with no result at all.
* A match that ends while a player is disconnected (an abandonment forfeit, or a match
  finished by auto-plays) is reported at that player's next login, right after `Welcome`:
  `MatchOver{result}` then `Me`. Only the latest such result is kept, in memory, for 24 h
  (the statistics themselves are saved at once).
* `Forfeit`: in Ranked the forfeiter loses at once and both players get
  `MatchOver{forfeit: true}`. In Duo/Friendly a bot (Hard) takes the seat (others get
  `Seats` with that seat's `bot = true`, same name); the forfeiter gets
  `MatchOver{forfeit: true}` with the scores so far and a loss, then `Me` (and `RoomLeft`
  for a friendly match). The match goes on and the others later get a normal `MatchOver`.

**Private rooms**
* `CreateRoom{cfg}`: the config is sanitized (2 or 4 players, hand size 3 or 9/10 with 4
  players); every match is played to 15 points, so the room takes the server's target whatever
  `cfg.target` says. The creator is host in seat 0. Every change is broadcast as
  `Room{room}` with `you` set per recipient.
* `JoinRoom{code}`: the code is upper-cased and trimmed. Takes the first empty seat, else
  replaces a bot; `RoomFull` only when every seat is human. Errors: `RoomNotFound`
  (also for malformed codes), `RoomPlaying`, `Busy`. An IP may try 30 codes that name no
  room per hour; past that `JoinRoom` answers `RateLimited`, so open rooms cannot be found
  by guessing.
* `RoomAddBot` / `RoomStart` are host-only (`NotHost`); outside a room they answer
  `RoomNotFound`, during the room's match `RoomPlaying`, and `RoomAddBot` on a full room
  `RoomFull`. `RoomStart` fills empty seats with Hard bots.
* `LeaveRoom` → `RoomLeft` (also when not in a room). During the room's match it is a
  forfeit. The host passes to the next human; a room without humans is deleted.
* After a friendly match the room returns to the lobby (same seats, bots kept, players who
  left or are disconnected removed) and everybody gets `Room`. In the lobby, `Ready` is a
  rematch vote: when every human has sent it, the match starts as with `RoomStart`. Votes
  reset whenever someone joins or leaves.

**Invitations**
* `Invite{name, ranked}` asks the player called `name` for a match of two: `ranked` plays it
  as a Ranked match (trophies move), otherwise it is `Friendly` and changes none. The inviter
  gets `Inviting{name, ranked, secs}` and the invited player `Invited{from, ranked, secs}`;
  the invitation waits `secs` (30) seconds. A player has one invitation out and holds one at
  a time: a new `Invite` takes the place of the inviter's earlier one.
* `InviteAnswer{accept}` is the invited player's answer. Yes starts the match (`MatchStart`
  to both, seats drawn at random); no sends the inviter `InviteOff{name, why: Declined}`,
  and that inviter cannot invite that player again for two minutes (`Busy`).
* `InviteCancel` takes the invitation back (`InviteOff{Cancelled}` to the invited player).
* `InviteOff{name, why}` ends an invitation without a match: `Declined`, `Expired` (to
  both), `Cancelled` (the inviter took it back, left, or went on to a queue, a room or a
  match), `Busy` (the other player is playing, searching, in a room, in a rematch offer or
  in another invitation), `Gone` (nobody online has that name) and `Limit`.
* Inviting while in a queue, a room or a match answers `Error{Busy}`; an account may send
  20 invitations in ten minutes (`RateLimited`). The same two players may play 5 ranked
  matches by agreement a day (`Limit`), so friends cannot farm the rating between
  themselves: a rematch of a ranked match counts as one of them; friendly ones are not
  limited.
* A friendly match by invitation has no room: leaving it is a forfeit at once, as in
  Ranked, and when it ends the usual rematch offer follows.
* Invitations added messages without a new protocol number: a client that does not know
  `Invited` never answers, and the invitation runs out. A table on the local network
  refuses them (`Busy`).

**Friends** (protocol 6)
* An account keeps a list of friends, one way like favourites: nobody is asked, and nobody
  is told. `AddFriend{name}` puts the player called `name` on it (case, spaces and symbols
  evened out as for `GetProfile`) and `RemoveFriend{name}` takes them off; both answer
  `Friends` (adding someone already there, or removing a name not there, changes nothing).
  `AddFriend` answers `FriendRefused{name, why}` instead for a name nobody has (`Unknown`),
  one of the server's bots (`Bot`: a bot name, perhaps with digits, that no account has), the
  player's own (`Yourself`) and when the list already holds `FRIENDS_MAX` (100) players
  (`Full`). An account may make 60 changes in ten minutes (`Error{RateLimited}`).
* `Friends` → `Friends{friends, recent}`, to the asking connection only. Each row is the
  player as they are now: name, country, look, trophies, `online` (their presence, or
  `null` while offline; nothing else of when they were last seen) and `friend` (on the
  asker's list). Friends come in the menus first, then the others online, then those
  offline, each by name.
* `recent` lists the humans the player met in online matches lately (ranked, friendly by
  room or invitation, Duo, Trio, Arena), the latest first and each once, at most
  `RECENT_MAX` (20): when the match ended (`at`, unix seconds), its `kind`, whether the
  asker's side `won`, and whether they were a `partner` (on the asker's side). Bots are not
  remembered; a player who forfeited and left a bot in their seat is, and remembers the
  others, with a loss.
* Both lists are kept on the account by token, so they follow a change of name, a restart
  and the account to every device; a player is only ever sent by name. Accounts deleted
  from the store drop off the lists at the next start. Friends came with protocol 6; there
  is no push: a client asks again while its list is on screen.

**Leaderboard and profiles**
* `Leaderboard{scope}` lists players with at least one ranked match, by trophies, then
  wins, then name. `rows` is the top 100; `me` is the requester's row with its real
  position whenever they are ranked in that scope (also when inside the top 100), `None`
  otherwise; `total` counts the ranked players in the scope. Country codes are normalized
  (`"br"` → `"BR"`) and echoed back in `scope`.
* `GetProfile{name}` is case-insensitive. Unknown names answer `Error{BadName}` (the
  protocol has no "not found" code). Bots are not accounts, so their names are unknown.
* `GET /api/leaderboard[?country=BR]` returns `{"country", "total", "rows"}` (top 100).

**Bot looks** (so the client can render them): `avatar` 0–39, `frame` 0–3 (mostly 0),
`card_back` 0–13, `level` within ±3 of the human's level.

## Tests

```bash
cargo test -p escova-server
# also against a real Postgres (use a disposable database; the tests work in their own
# schemas and drop them):
TEST_DATABASE_URL="postgres://postgres@localhost:5432/escova_test?sslmode=disable" cargo test -p escova-server
```

The integration tests start real servers on `127.0.0.1:0` with short timings and play
complete matches over WebSockets: ranked between two humans (trophies and persistence
across a restart), ranked against a bot, Duo with three bots, private rooms (lobby,
host transfer, rematch, forfeit), disconnect and resume, abandoned matches (ranked
rage-quit against a human and against a bot, both humans gone), forfeits and quick chat,
leaderboards and profiles, invitations (declined, taken back, run out, friendly and
ranked matches, the daily limit of a pair), abusive input and the per-IP cap behind forged
`X-Forwarded-For` headers.
