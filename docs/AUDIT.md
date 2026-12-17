# Audits

The latest passes over the whole project covered security, performance, bugs, polish,
immersion and, in the third, keeping one account's progress safe across devices.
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

### Third pass: the whole game, and one account on several devices

`cargo test --workspace` and clippy are clean, and the Windows and Android builds check
(Android with clang and the arm64 C headers standing in for the NDK, enough for `ring`).
The engine was fuzzed again over 20 000 games (2, 3 and 4 players; hands of 3, 9 and 10;
sopros and the computer's moves at random): every card accounted for, captures adding to
15, every event and snapshot fitting every viewer, one winner at or above the target, and
the match surviving a save and a load. Whole matches ran on autoplay in every offline mode
(Journey stages from each era, trio, teams with 3, 9 and 10 cards, Cup, Arena, the day's
visitor), each also paused and resumed to its end.

**Fixed**

- Coins and progress:
  - A match played for coins lost its stake if the app was closed or killed in its first
    seconds. The stake is taken as the match begins, but the match was kept for resuming
    only once the deal had been shown. It is now kept as soon as the cards are dealt.
  - A finished match reached the disk up to 1.5 s after its paused copy was removed, so
    a crash in that moment lost the match and what it paid. The result is written at once.
  - Daily challenges went back to an earlier day after a sync with a device whose clock
    runs ahead, and paid their rewards and the first-win bonus a second time
    (`daily_challenges_never_go_back_a_day`).
  - A damaged paused match that still parses is checked (a hand per player, turn, dealer,
    no more than forty cards) before it is offered (`a_damaged_match_does_not_load`).
  - A damaged saved Cup whose bracket names a player past its list crashed the game when
    played. It is put away (`a_damaged_cup_is_put_away`).
- Buttons that cost something:
  - A double click got past "New Cup", "New Arena" and the Arena's "Give up", each
    replaced in place by a button that spends: the second click entered the Masters Cup
    for 120 coins, paid the Arena's fee without choosing its level, or gave up without the
    confirmation. A button that has just taken another's place now ignores clicks for half
    a second.
  - Leaving a match played for coins now says that the stake is lost.
- The Arena panel's lines ran out of their box on phones.
- The people walking on the Journey map held their arms up. Arms now hang from the
  shoulder and swing against the stride, the far arm behind the body, with hands, shoes,
  hair seen from behind and a bob at each step.
- Server and online (see SERVER.md): a connection must send its request within 20 s and
  is closed when idle; moves leave without the Nagle delay; pings count against the
  message limit; the players list is built at most once a second; new accounts are capped
  per IPv6 /48 and over all addresses (`new_accounts_per_hour`); a ranked rematch counts
  toward the daily limit of ranked matches between two players; a refused move is followed
  by the match as it stands, so a drifted table recovers at once; local network tables
  turn away peers outside the private network.
- One account on several devices (`cloud.rs`, `merge.rs`, `backup.rs`):
  - The "keep this device or the other?" question is gone: a wrong answer threw away a
    device's progress. Progress is now merged on its own, against the last progress the
    device agreed on with the account. Counters add both sides' play (matches, coins,
    experience, which is turned back into level), sets are joined (items, secrets, secret
    masters), bests take the higher, choices take the side that changed them last, and a
    reward claimed on both sides (a daily challenge, an achievement tier, a milestone, a
    first clear, the day's visitor, a Cup round) is paid once. Without a common base every
    number takes the larger side, so nothing can be lost.
  - Every upload carries an id and its lineage. An upload whose answer was lost is
    recognised when it turns up in the account and becomes the merge's base, so its
    matches are not counted twice; an ambiguous or older answer is checked with the server
    before anything is taken from it. Requests without an answer are sent again, failures
    back off from 20 s to 10 minutes, a merge waits for the match in play to end, and
    pending progress is sent when the app goes to the background and when it closes.
  - Before progress is replaced or merged, a backup is kept on the device (ten at most),
    and Settings, Account, Backups brings any one back (keeping a backup of the current
    progress first). Signing in with progress on the device asks before combining it;
    signing out keeps a backup and says so, and warns when a paused match would be lost.
    The buttons that sign out, replace a paused match or restore are on the left, in wine,
    and wait 1.2 s before they can be pressed.
  - Tests: every field of the save is covered by the merge (a test fails when a new one
    is not), a random-play property over 60 seeds, and two devices syncing through a fake
    server that drops 5% of the requests, loses 10% of the answers and reorders a third of
    them. Both devices and the server end with the same progress, every match, coin and
    purchase counted once.

**Left as is**

- Without a common base (a device that synced before merges kept a base, or a server
  rollback to an upload from an older version), coins take the larger balance, so what the
  poorer side spent can come back. Losing nothing was preferred to being exact. (Fixed in
  the fourth pass for the common case, a device that played on its own signing in.)
- Two devices that together spend more than the account holds stop at 0 coins. (Fixed in
  the fourth pass: it was a way to buy twice with the same coins.)
- The secret masters keep to the device's clock, which the player can change.

**Performance** (fill: screens of pixels shaded per frame at 1920×1080, lowest quality;
the shapes skip their rounded-corner work where a plain rectangle does, and empty pile
outlines are no longer drawn)

| | Before this work | After |
|---|---|---|
| Home | 6.29 | 3.52 |
| Match | 6.92 | 4.14 |
| Journey map | 7.98 | 7.41 |

### Fourth pass: farming with two devices, and saves changed by hand

Combining the progress of several devices without asking raised one question: can it be
used to farm coins or experience? Five ways could, and one more came from the save file.

**Fixed**

- The same Cup or Arena run played on two devices paid twice, and a lost run on one could
  be won on the other. Every finished run is now kept (`tour.ended`, the last six of each
  kind), and when two devices played the same run the merge keeps the worse one (fewer
  wins plus rounds left, then more matches played, then the worse score) and takes back
  what the other paid: its coins, the champion's experience and the cup won, the Arena's
  medal.
- The same coins spent on two devices bought two things. The balance is now the sum of
  both sides' changes since the common base, and may go below zero: a debt that the next
  winnings pay back. The counter shows it in red, and a message says why.
- A device that played on its own before signing in counted the new player's first coins
  and the tutorial's reward twice. Such a merge now uses the new player's save as its base.
- Restoring a backup put old coins back after they were spent. Recovering now brings back
  only what the progress is missing (items, stars, chests), never coins, levels or stats,
  and only from a backup of the same account.
- Turning the clock back dealt the same day's challenges again. The days already dealt are
  kept (`daily.dealt`).
- The save was plain JSON: changing the coins in a text editor gave coins, which then went
  up to the account. The save, its backup copy, the paused match and the backups are now
  sealed (ChaCha20-Poly1305 under a key derived from the build's secret, with the purpose
  as associated data so that one file never opens as another). A file that does not open
  is set aside and gives nothing but the settings and the sign-in; a signed-in player gets
  the progress back from the account.
- The account's progress is signed for the account (HMAC-SHA256 over the progress, the
  account's token and the purpose). One signed for another account, by another build, or
  with anything changed is not taken, and the device's own progress goes up in its place.
  Protocol 6 marks signed uploads (`s1.`) and the server stores no other, so an unmarked
  one can only come from a version before signatures: it is still taken, once, so that
  nobody loses the progress they had.
- The key comes with the official builds only (`ESCOVA_SEAL_KEY`, a secret of the release
  workflows, which refuse to build a release without it). It is kept masked in the program,
  never as one of its texts. A build made from the sources has a key anyone can read, keeps
  its own folder (`escova15-dev`) and never takes or replaces an official build's progress.
- The QA hooks worked in the released game: `ESCOVA_DEMO` gave a rich profile,
  `ESCOVA_OVERLAY=result` won any match at once. The official builds now keep only the
  hooks that change how the game is shown, and talk only to the server they were built for
  (a server of one's own could serve progress from "before signatures").

- A run of wins could be kept by leaving a match about to be lost (or pausing it and
  starting another): the streak pays up to half again on every win. Leaving a match once
  cards were played in it now ends the runs of wins, as a loss would, and the question
  before leaving says so.
- A "too many requests" answer about something else (an invitation, a room code) made the
  game forget an upload the server may have stored, and the progress then counted twice.
  The upload is now kept and sent again.
- A new install signing in was asked to combine progress it did not have (the throwaway
  account its first connection made had synced). It is no longer asked.
- The rematch offer ran out while the last moves and the results were still being shown.
  Its 30 seconds now start when the results are on screen.

**Polish**

- Phone layouts: the Play button of an offline match no longer covers its note, the
  secret master and visitor dialogs lay out upwards from their button at any text size, the
  encounter pills on the map close up instead of covering the venue card, the Ranked button
  clears the leagues strip, and the daily challenges and results read larger.
- Locks on locked choices sit beside the number instead of over it. Pieces won from a stage
  or a secret master get the Journey button that venue pieces had.
- Wording in all five languages: achievement names and descriptions made consistent,
  plurals fixed, venue names no longer repeated, French in "vous" throughout.

**Performance** (fill: screens of pixels shaded per frame; draws: GL draw calls; LOW,
1920×1080)

| | Fill before | after | Draws before | after |
|---|---|---|---|---|
| Home | 3.45 | 2.65 | 126 | 53 |
| Journey map | 3.82 | 3.04 | 184 | 69 |
| Match 1 vs 1 | 4.11 | 3.16 | 130 | 22 |
| Results | 5.93 | 4.74 | 160 | 31 |
| Settings | 6.51 | 4.67 | 251 | 81 |
| Achievements | 7.01 | 5.11 | 562 | 165 |

- Shapes, outlines, glows and text share one shader and one premultiplied-alpha pipeline,
  and a card draws its own shadows, so they batch: 2 to 6 times fewer draw calls (each one
  costs CPU on weak Android drivers).
- An open dialog no longer shades what its panel hides; the table's backdrop is shaded only
  around the table.
- The Journey map caches its road samples: 95% less memory allocated per frame.
- A desktop window that is minimized or in the background is held to 30 frames a second
  (10 on a calm screen).
- On LOW, lamp and window lights on the map hold steady (their halos blinked on and off).
- Left: icons in one atlas (they are most of the remaining draw calls) and card faces sized
  to the screen (about 67 MB of textures at any size).

**Left as is**

- A save written by a version before seals (0.2.8 and older) cannot be told from one
  written by hand. It is taken once, on a device where the game never wrote a sealed save
  (neither `save.json` nor its backup is sealed), until 1 July 2027 (`save/legacy.rs`), and
  within bounds: what came after 0.2.8 is dropped (secret masters, belo escovado, visitors),
  what the server keeps comes back from it (best rating, online podiums), the level stops at
  25, the coins at 15,000, the shop pieces at 20,000 coins' worth (the cheapest first), and
  the achievements and star milestones it would unlock are paid at once, within the same
  bound on the coins. Nobody played 0.2.x for more than a few weeks before seals, so an
  honest save is far below the bounds. Whoever deletes both sealed files and writes one by
  hand starts again from those bounds at most, and only until that date.
- Someone who takes the official program apart can find its key, as with any game that
  keeps its progress on the player's machine. The ranking, which other players see, is the
  server's own.
- Copying the whole save folder back (to undo a purchase) works offline. Once the device
  syncs, the account's progress undoes it.
- The clock can still be moved forward for the daily challenges and the secret masters.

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
