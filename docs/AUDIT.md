# Audits

The latest pass over the whole project covered security, performance, bugs, polish and
immersion.
For each area this page lists what was checked, what was found and fixed (with the commit
subject), and what was knowingly left as it is, with the reason. Run the checks again
before each release.

## How to run the checks

| Check | Command |
|---|---|
| Dependencies | `cargo audit` (RustSec advisories, yanked crates) |
| Tests, Postgres included | `TEST_DATABASE_URL=postgres://… cargo test --workspace` |
| Lints | `cargo clippy --workspace --all-targets` |
| Windows build | `cargo check -p escova15 --target x86_64-pc-windows-gnu` |
| Memory | run a screen with `ESCOVA_GO`/`ESCOVA_PAGE` and read the peak RSS |
| Frame time | `ESCOVA_PERF=1` prints average and worst frame times |
| Text that does not fit | `ESCOVA_FIT_LOG=1` (debug builds) prints every label that had to shrink below 80% or was cut, per language (`ESCOVA_LANG`) and text size (`ESCOVA_TEXT`) |

## Security

**Fixed**

- `serde_json` had three advisories (stack overflow on deep input, unvalidated
  `RawValue`, a non-UTF-8 error message): updated to 1.0.157. `serde` was moved off a
  yanked release.
- Link codes, room codes and match deals were predictable. All three came from one
  xorshift generator, whose state leaks through its outputs: a few link codes requested
  in a row were enough to predict other players' link codes (and take their accounts)
  and the deck order of one's own matches. Codes and the seed of every match and every
  round now come from the OS CSPRNG.
- Per-IP limits counted each IPv6 address on its own, so one /64 gave endless "IPs".
  They now count the /64.
- Wrong room codes are limited to 30 per IP per hour, so open private rooms cannot be
  found by guessing.
- Trophies and Arena points could be farmed by queueing two accounts together and
  forfeiting at once. A 1v1 forfeit before the first round is over now pays the winner
  nothing. Arena wins against bots are worth half, as in Ranked.
- The Arena standings were rebuilt from every account on each request, under the global
  lock. They are now cached between changes.
- Clients could show any level, frame or avatar id to others. The server now keeps the
  look in range (`Look::clean`).
- Client: a server that sends a seat out of range no longer crashes the game. The token
  is never sent over `ws://` outside the local network.
- CI: every action is pinned to a commit SHA, and checkouts no longer keep the token in
  `.git/config`. Builds run with read-only tokens. A separate job that builds nothing
  attaches the files to the release with a signed build provenance
  (`gh attestation verify <file> --repo <owner>/<repo>`).

**Checked and sound**

- Account tokens are 128-bit from the OS and verified by lookup.
- SQL is parameterized. Account flushes run in one transaction, and cloud saves
  compare-and-set on their revision.
- Frames are capped at 4 KiB (16 KiB for cloud saves). Messages are rate-limited,
  outbound queues are bounded, and abusive connections are closed.
- Moves are validated against the turn, the hand, the table and the sum.
- Chat and names are sanitized. The landing page escapes its output and sends a strict
  CSP.
- `X-Forwarded-For` is read from the right, through known proxies only.
- The update check only opens an https page and downloads nothing.

**Left as is**

- A token cannot be revoked ("sign out other devices"). The fixes above remove the ways
  one could be stolen remotely; revocation needs a new message and a token change in both
  stores, and is planned with accounts on mobile.
- Which cosmetics a player owns is decided by the client, by design (progress is
  offline-first). The server only keeps the values in range.
- `rustybuzz`, `ttf-parser` (unmaintained) and `macroquad` (soundness notes on APIs the
  game does not use) have no fixed upgrade. They come with the engine and stay until it
  moves on.

## Bugs

The rules engine was fuzzed over 400 seeded matches for each table size (2, 3, and 4
with hands of 3, 9 and 10). Every invariant held: captures add up to 15, escovas
(including the dealer's opening 15/30), leftovers going to the last capture, all 40 cards
accounted for, scoring and ties, teams, and turn and dealer rotation.

**Fixed**

- Server shutdown could lose the last seconds of results. A save cut off half-way dropped
  the accounts it had taken. Shutdown now waits for a running save, and a cancelled or
  failed save puts its accounts back (regression test
  `shutdown_saves_changes_caught_in_a_running_flush`).
- An Arena match that ended long after its event closed could award the event's podium a
  second time.
- An unreadable save file (from a newer version, or damaged) was replaced by a fresh
  profile, and two writes later the backup was gone too. Now the file is set aside, the
  backup is used if it reads, and otherwise every field that still reads is kept, the
  online account included.
- Background writes of the save and of a paused match could land out of order. They now
  carry a sequence number.

### Second pass: accounts, the match screen and Android

`cargo audit` lists only the three crates already left as is above. Clippy is clean but for
two naming lints in the art. The Windows and Android builds check.

**Fixed**

- The match:
  - Escape, Android's Back and the right button never opened the pause menu. The
    menu read the same key as "close" in the frame it opened.
  - Online, Enter on a card picked with the keyboard also opened the chat.
  - A Ranked forfeit whose answer never came unlocked the table again after 8 s. It now
    ends as a loss.
  - After a reconnect, card selections could point at cards that were dealt again.
- On a phone in the background:
  - Offline matches went on without the player: bots played, the round summary moved on
    and the turn timer played for them. The match now waits in its pause menu.
  - The game's loop stopped when the window went away, while the render thread spun a
    whole core. With no window the GL context now runs on a 1×1 pbuffer (or on no
    surface), so the game sleeps, drops the connection after two minutes and posts its
    notifications as intended (`vendor/miniquad`).
  - The save is written the moment the app leaves the screen.
  - "On screen" follows `onStart`/`onStop`, so a permission dialog or split screen no
    longer mutes and slows a visible game. The "match found" notification is cleared on
    return.
- Accounts and the cloud save:
  - Connecting took the server's trophies and record into the save, which made an
    unchanged device look changed. That could ask "which progress to keep?" for nothing
    and overwrite another device's progress.
  - Screens that say "retrying" (Arena, Ranking, a room) now really retry, also after the
    phone wakes.
  - A list left open in the background no longer reconnects every 5 s.
  - A sign-in that had failed could go through on a later connection.
  - "Keep this device" chosen while offline was lost. It is now kept until the upload is
    stored.
  - An upload whose answer never came is sent again.
  - "Account created" and "Signed in" were never shown.
  - The rematch notification also fired for the offer opening and for the player's own
    "yes".
  - Messages sent while connecting reached the server before the greeting. A forfeit
    made with no connection is sent once signed in, and the match is not resumed.
- Server:
  - Sign-ins waiting for their password hash were not counted against the hourly limit,
    so a flood could try more than 10 per hour. Every attempt now counts at once, and a
    right password takes it back.
  - A mistyped room code, or a queue that was turned down, cancelled everyone's rematch
    offer.
  - Bots could show a level above the maximum.
- Text input on Android:
  - Correcting a composed word past a field's limit erased characters that were really
    there.
  - Keyboards that delete by code points did nothing.
  - A finger held on a button while the keyboard went away slid off it, and the tap was
    lost.
  - Pasting text with an emoji made the game panic (modified UTF-8). It is read as UTF-16.
- Daily challenges: "Earn N Journey stars" is no longer given to a player without that
  many stars left to win.
- The Journey stage dialog showed coins that differed from what a win pays.
- Text:
  - "Win at the {venue}" described an unlock that comes on arrival, with wrong articles in
    three languages.
  - The day unit of durations is now translated ("j", "g").
- Leaving an online match of any mode (not only Ranked) now counts as a loss, shown as a
  result like any other, and pays the one who left nothing.
- Build:
  - The Play upload action is pinned to a commit.
  - `tools/android.py` masks key passwords in what it prints.
  - `crates/android` is out of the default members (on Windows its library shared the
    game's symbol file name).

**Left as is**

- An early Ranked forfeit still counts as a win, without trophies, for the one who stayed:
  whoever gives up loses, and the other wins.
- A failed art raster is not retried. Retrying it every frame would cost more than the
  missing flag it stands for.

### Third pass: the progress on several devices

- A version that did not know a piece yet (a deck added later) dropped it when it took the
  account's progress, put the deck in play back to the first one, and uploaded that: the
  piece was gone from every device, and the coins paid for it too. The game now keeps the
  account's save it last saw and carries what it does not know into every upload, and the
  server no longer takes uploads from the versions that dropped it once a newer one wrote
  the save (`CLOUD_FORMAT`).
- When two devices both had progress, the player had to keep one and lose the other. They
  are now merged against the revision both started from (`crates/game/src/cloud/merge.rs`):
  counters add up, collections keep everything, records keep the best, levels add their XP
  and pay each level once. A device without that common past (it had progress of its own
  before signing in) still asks, and keeps the pieces owned on both either way.
- Changes waited up to a minute to be uploaded, and the game could close first. They now go
  two seconds after they are made, at once when the game closes (it waits up to 3 s) or a
  phone puts it away, and a device left aside does not connect by itself to take the
  account from the one in use.
- Another device's progress only came at the next start. It now comes whenever the player
  returns to the game (from another app, or after 45 s away), also on a device the other
  one had taken the account from.
- An upload whose answer was lost (the connection dropped, the game closed) could count
  twice once merged. Every upload carries a per-device number, so the game tells its own
  upload in the account's save.
- After the progress came from the account, the cards kept the deck of the old progress
  until the next start.

## Performance

Measured at 1920×1080 under a software GL (xvfb, where texture memory counts as RSS), so
compare the numbers with each other, not with a real GPU. The game's own CPU work per
frame is 0.2–0.35 ms on every main screen.

| | Before | After |
|---|---|---|
| Peak memory, match | 760 MB | 605 MB |
| Peak memory, Journey | 854 MB | 711 MB |
| Launch to home | 3.6 s | 3.05 s |
| Rules dialog, re-wrapping its text | 0.45 ms every frame | once (cached) |

- Card faces are kept at 448×700 instead of 640×1000. They stay sharp up to 4K, and the
  indexed print is twice as fast.
- Batch buffers are sized for quads (4 000 vertices per slot instead of 10 000).
- Journey regions are uploaded without mipmaps. They are drawn at about their own size,
  and this drops the main-thread spike when a region arrives.
- The match music renders in parallel and the loading screen no longer waits for it.
- Word wraps are cached by text and layout.
- Server: cloud saves run as their own task, so a slow database no longer delays the
  player's moves. Postgres flushes no longer write every account twice.

**Next, by expected gain**

1. Render each Journey region in horizontal tiles across the workers (about 3× faster to
   sharp), and reuse the parsed SVG between the preview and the full render.
2. Use an alpha-only texture for the font atlas (saves 12 MB per page).
3. Server, past ~50 000 accounts: hold accounts as `Arc` so a file-store snapshot is a
   reference count, and keep the leaderboard sorted incrementally. Today both take under
   2 ms at 10 000 accounts.
4. Fewer draw calls (110–150 a frame): glows in their own pass, one shader for shapes and
   strokes, the card faces in an atlas. This matters on WebGL and mobile.

## Polish (text)

Every screen and dialog was captured in all five languages and at the largest text size.
The fit log was used to find labels that shrink or overflow.

- Long status lines on the home cards and the daily challenges now wrap to two lines
  instead of shrinking to an unreadable size. Text that still does not fit ends in "…".
  It never spills out of its box.
- Labels with letter spacing (segmented controls, caps captions) are now measured with it,
  which is why "Plus grande" spilled out of its cell.
- The language names in Settings share one size.
- The Journey stage dialog fits its objectives, prize and hint lines.
- The online card's subtitle is shorter in every language ("Ranked, teams and friends").
- The daily challenge slips grow with the window, and their right column is only as wide as
  what it holds, so long French and Italian challenges are no longer cut.
- Long names in the character album take two lines instead of shrinking.
- "First to 1 point" is singular in every language, and the Portuguese goal reads
  "Partida de N pontos", which fits the score panel.

## Immersion

- Every Journey venue now has its own ambience under the music: chatter and cups in the
  café, waves, gulls and a few voices at the harbour, crickets on the vineyard terrace, a
  crowded carnival hall, a hushed hotel lobby with its clock, a calm sea on the Riviera, a
  fire and the wind in the mountain lodge, the rumble and the rail joints of the night
  express, the opera audience waiting, and a quiet hall of masters by the fire. A venue's
  table brings its sound with it wherever it is used.
- Each ambience is synthesized like the music (no sample files): a 20-second seamless loop,
  levelled to the same loudness for every venue, with its energy kept above what small
  speakers can play. It renders in about 0.2 s, the first time it is needed, and only two
  are kept in memory. The test `ambiences_are_clean_level_and_seamless` checks the level,
  the peaks and the seam.

## Look and feel

A frame comparison of the home screen showed only the logo and the coin counter moving.
The Journey venues were already animated, so the home screen came next.

- A warm lamp hangs over the felt. Its light breathes slowly and dust turns in it.
- The menu cards sway, each on its own beat, and the scene leans with the pointer: the
  cards move more than the logo, and the dust moves most.
- Every few seconds a gleam crosses the Journey card.
- All of it stops when Reduce motion is on.

### The Journey map

- The map plays the sound of the venue in view, once the view has rested on it for a
  moment. Venues not yet open are silent.
- Each venue has its own air: shafts of sun and dust in Naples, gulls over Genoa, leaves and
  butterflies in the vineyard, confetti in Rio, jacaranda petals in Buenos Aires, lanterns
  over Sanremo, frost in Gramado, mist by the night train, searchlights and camera flashes
  at the opera, fireworks over the palace. A second layer drifts out of focus in front of
  the map and passes faster than it.
- Windows light up and go dark, fountains play, fish rise in the water.
- Light runs up the walked trail and a spark rides it into the player's stop, which carries
  a beacon. Stars and crowns glint, the pin stands on rings of light, and a venue shows its
  title as it comes into view.
- No two venues climb alike: each has a road with its own bends, and the seams between
  venues fall at different places.
- The ground is calmer: Rio's wave paving is worn paler on the plaza, the joint grids of the
  town grounds are fainter, and rows of houses front on a lane that runs on to the road.
- Every venue was redrawn as a place rather than a pattern. Naples, Genoa, Rio, Buenos Aires
  and Milan are towns of streets and blocks with their houses wall to wall; the vineyard and
  the coffee hills are planted along the contours; Sanremo has its terraces of flowers and
  its old town on the hill; Gramado a village, a Christmas market and a lake swept for
  skating under the Serra; the night express crosses a valley between granite domes and a
  colonial village; Caserta has a composed garden of parterres, bosquets, a canal and an
  oval of cypresses. Milan's Galleria, which fell inside a seam and was never drawn, is back.
- The hidden chests and purses are harder to find: two thirds of their old size, a brief
  glint once in thirteen to twenty-two seconds, and each tucked beside something in the new
  scenery. The click target keeps a fingertip's width.
- Reduce motion keeps the art and the light and stops everything that moves.
- Cost, measured with software rendering at 1600×900 (the worst case): 3 to 5 ms more per
  frame than the map before this work.
