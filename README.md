<p align="center">
  <img src="docs/images/banner.jpg" alt="Escova 15" width="100%">
</p>

<p align="center">
  <b>The card game of fifteen, in a classic card room.</b><br>
  Journey · Quick match · Online ranked · English · Português · Español · Italiano · Français
</p>

<p align="center">
  <img src="docs/images/home.jpg" alt="The home screen: a green baize table with the game's modes laid out as cards" width="100%">
</p>

Escova is the card game where you capture the cards that add up to **15**, played with the
40-card Neapolitan deck. It came to southern Brazil and the River Plate with the Italian
immigrants, and it is still widely played there.

**Escova 15** is a native desktop version, written in Rust from scratch: the engine, the
computer opponents, the online server, every illustration (generated in code as vector art)
and every sound (synthesized). It is set in a classic card room: green baize, dark walnut,
antique brass and ivory paper.

Version **0.4.0**. The main target is the Microsoft Store (Windows 10/11, x64); the game also
builds and runs on Linux, macOS and Android.

## Download

Every [release](https://github.com/allansomensi/escova15/releases) has the game for each
platform, each a single file with everything inside:

| Platform | File |
|---|---|
| Windows 10/11 (x64) | `…-windows-x64.msi` (installer) or `…-windows-x64-portable.exe` (nothing to install) |
| macOS 11 or newer (Apple silicon and Intel) | `…-macos-universal.dmg` or `.zip` |
| Linux (x86_64) | `…-linux-x86_64.tar.gz` |
| Android 8.0 or newer | `…apk` (to install by hand; Google Play is coming, see [docs/ANDROID.md](docs/ANDROID.md)) |

A `.sha256` file next to each one holds its checksum. The macOS app is not notarized: open it
the first time with right-click > *Open*. Versions downloaded here tell you when a newer one is
out; the Microsoft Store updates its own.

## Features

### Journey

An illustrated map that climbs through the history of the game, in ten venues: from a corner
café in 1880s Naples, through the harbour of Genoa, the vineyards of the Serra Gaúcha, Rio's
carnival and Buenos Aires in the twenties, to the Riviera, a snowy mountain lodge, a night
train, the opera in Milan and, at the summit, the royal palace of Caserta. The path is paved
in the material of each place and era, and the light goes from morning at the foot to night
at the top. The map is alive: trees sway in the wind, flags and awnings stir, boats rock and
sail across the bays, chimneys smoke, lamps and braziers flicker, people stroll along the
path, swinging their arms as they walk, and the night express runs on its line.

<table>
  <tr>
    <td><img src="docs/images/journey.jpg" alt="The Journey in the snowy mountain lodge of Gramado, 1946"></td>
    <td><img src="docs/images/summit.jpg" alt="The Journey's summit: the royal palace of Caserta at night"></td>
  </tr>
</table>

- Four opponents per venue, the last one a boss. Each match has three objectives (win, a
  number of escovas, a winning margin) and each one is worth a star.
- Stars pay coin milestones in every venue; finishing a venue opens the next one, with its
  own table and its own sound: chatter and cups in the café, waves and gulls at the
  harbour, crickets in the vineyard, the fire and the wind in the lodge, the rails under
  the night express.
- When you win, your portrait walks up the path to the next opponent. Every venue has a short
  story of the game in its place and time.
- Every opponent you beat joins a character album with their story, and they talk at the
  table. Each venue also hides three chests or purses of coins somewhere in its scenery, for
  those who look closely.
- People talk with the flavour of their place, now and then and never in every line: a
  Neapolitan turn of phrase in the café, a "bah" or a "capaz!" among the vineyards of the
  Serra Gaúcha and in the lodge, a word of lunfardo in Buenos Aires, carioca slang at the
  carnival.
- **Visitor of the day**: every day one of the characters you have already beaten comes
  back and waits beside your stop on the map with a short match (to 6 points) and a
  challenge, such as winning with an escova, taking the settebello or not letting them make
  one. Meeting it pays coins and experience once a day; the visitor is chosen by the date,
  like the daily challenges.
- **Secret masters**: three characters who are not on the road and come only when
  something rare is true. One appears at the mountain lodge when your own clock strikes
  midnight, one comes ashore at the harbour once you have found every treasure hidden there,
  and one takes the corner table at the café on the seventh of July only. The album keeps a
  riddle for each until you meet them; the first win over each pays coins and an escova
  effect that is never sold.

### Play offline

- **Match**: play the computer at four levels (Easy, Medium, Hard, Master), 1 vs 1, three
  players or 2 vs 2, always to 15 points; 2 vs 2 may deal 3, 9 or 10 cards to each player.
- **Cup**: a sixteen-player knockout bracket (round of 16, quarterfinal, semifinal, final)
  against the computer and faces from the Journey. Four cups, from Bronze to Masters, each
  opened by winning the one below; every round won pays coins and the title pays more.
- **Arena**: eight players who all meet each other once, seven matches each, with a
  standings table. A win is worth 3 points and the points difference breaks ties; the top
  three take gold, silver and bronze. A paused Cup or Arena match waits for you; leaving it
  counts as a loss.
- **Local network**: play with whoever is on the same Wi-Fi, with no internet and no
  account. One player opens a table from the game itself (the game carries its own server),
  the others see it listed on their own or type the address the host's room shows, on PC
  and Android alike. 1 vs 1, three players or 2 vs 2 (with 3, 9 or 10 cards), and the
  computer can fill the empty seats; it does not count for the ranking.
- Cups, medals and Arena podiums fill a trophy cabinet on the profile.

<p align="center">
  <img src="docs/images/table.jpg" alt="A match against the computer on the red table" width="100%">
</p>

### Online

- **Ranked 1 vs 1** with a rating and seven leagues named after the deck: Clubs, Cups,
  Swords, Coins, Knight, King and Settebello. Leagues pay coins the first time you reach
  them, some unlock their own pieces, and once you reach one you never drop below it (up to
  the King).
- **Online Arena**: 90-minute events every three hours (UTC). 1 vs 1 matches count
  points for every win, more on a streak, with live standings; when an event ends, its top
  three get a podium on their profile.
- **2 vs 2** with a partner, and **private rooms** with a five-letter code, where the
  computer can fill the empty seats.
- **Invitations**: the list of who is online has an Invite button beside every player in
  the menus, for a match of two that is friendly or counts for the rating like a ranked one.
  The invited player has 30 seconds to accept or decline.
- **Friends**: add a player by name, or with the star on any row, and see which of your
  friends are online and invite them from there. A **Recent** list keeps the last 20 people
  you played online, with how it went, so a good opponent is easy to find again. The list is
  yours alone: nobody is asked or told when you add them.
- Reactions at the table: emoji that pop over your portrait and quick phrases in a speech
  bubble (no typed chat; every player can be muted), and an instant rematch with the same
  players when a match ends.
- **Account**: create one with a user name and a password (Settings, Account) and your
  progress is kept on the server; sign in on another computer or phone and it follows you.
  Play on several devices, even offline, and their progress is combined: matches, coins
  and experience add up, nothing owned or won is lost, and a reward claimed on two devices
  is paid once. Two devices are no way to farm: the same Cup or Arena played on both keeps
  its worse run (a match lost on one is never a second chance on the other), the same coins
  spent on both leave a debt that the next winnings pay back, and a new player's first
  coins count once when a device that played on its own signs in. Before anything replaces
  or combines progress, a backup stays on the device (Settings, Account, Backups), and
  recovering from one brings back whatever the progress is missing, never coins spent or a
  match lost. Signing out asks first, and its button waits a moment before it can be
  pressed.
  There is no e-mail: a device still signed in can always set a new password.
- **Sealed progress**: the save, the paused match and the backups are encrypted and signed
  by the game, and the progress the account keeps on the server is signed for that account.
  A save changed by hand (or by a script) gives nothing: the game sets it aside and keeps
  only the settings and the sign-in, and a signed-in player gets their progress back from the
  account. The key comes with the official builds only (a secret of the release workflows,
  `ESCOVA_SEAL_KEY`). A build made from the sources has a key anyone can read: it keeps its
  progress in a folder of its own (`escova15-dev`), never takes an account's progress made by
  the official builds, and leaves it as it is.
- **Updating from 0.2.8 or older**: those versions kept the save in the clear. The first
  start of a version with seals takes that progress once (Journey, coins, pieces, level), on
  a device with no sealed save yet, until 1 July 2027. Since a file in the clear could also
  be written by hand, what it gives is bounded by the most anyone could have played before
  seals (15,000 coins, level 25, 20,000 coins' worth of shop pieces), and the original file
  is kept beside the new one.

<p align="center">
  <img src="docs/images/leagues.jpg" alt="The league staircase, from Clubs to Settebello" width="100%">
</p>

### Collection and progression

There is one currency, coins. Nothing is random and nothing is sold for money.

- Coins come slowly, on purpose: from matches (more against harder opponents, more on a
  winning streak, and a bonus for the day's first win), three daily challenges, Journey star
  milestones, achievements and the leagues. A good piece takes days of play to earn.
- Coins also buy chances: a quick match can be played for a stake (25 to 500 coins, each
  stake opened by level, paid back with better odds against harder opponents), the higher
  Cups and Arenas have an entry fee, a daily challenge can be replaced (the first time each
  day is free) and the player's name can be changed.
- After each match the results show the next piece within reach and how many coins it
  still takes.
- The collection has decks (the Neapolitan deck, the same deck aged, the French-suited
  French deck, a modern deck of numerals, a black and gold one, five Spanish decks, of 1860,
  of 1878, of Burgos, of Cádiz and of Igualada, and two Italian ones, of 1827 and of Bologna;
  every card can be seen before buying), card backs, tables, avatars, avatar frames and
  escova effects, sold at fixed prices by rarity; every deck costs the same, since they
  differ in look and not in worth. One piece is featured each day at 25% off. Some can't be
  bought: they are earned by level, by Journey venue or by league.
- Each deck numbers its page, knight and king as the player likes: 8, 9 and 10, what they
  are worth, or 10, 11 and 12, as Spanish decks do (the French courts keep their letters).
- Levels up to 60, thirty-four achievements with three tiers each (some take a long road:
  Master beaten without conceding a point, ten Master wins in a row, the Masters Cup), and
  a profile with statistics.

<p align="center">
  <img src="docs/images/collection.jpg" alt="The collection of card backs" width="100%">
</p>

## How to play

- **The deck.** 40 cards in four suits: Coins, Cups, Swords and Clubs. Ace to 7 are worth
  their number; Jack 8, Knight 9, King 10.
- **Your turn.** Play one card from your hand. If it adds up to 15 with one or more table
  cards, you capture them all. Otherwise it stays on the table.
- **Sopro.** Capturing is never forced. If a player lays a card that made 15 with table
  cards, the next player may collect that 15 for free before playing: pick the laid card and
  the table cards that add up to 15 with it, and press *Collect*. Only on that turn.
- **Escova.** Capturing every card on the table is an *escova*, worth 1 point. If the four
  opening table cards add up to 15 (or 30), the dealer scores them as escovas.
- **Belo escovado.** An escova that takes the 7 of Coins is the best play of the game: the
  table stops for it with its own fanfare, and it has its own achievement.
- **Dealing.** Everyone gets 3 cards, and 3 more whenever hands run out, until the deck is
  empty. The cards left on the table go to the last player who captured.
- **Round points.** 1 point each for most cards, most coins, the 7 of Coins (*settebello*),
  and the *primiera*. Ties score nothing.
- **Primiera.** Take your best card of each suit: 7 = 21, 6 = 18, Ace = 16, 5 = 15, 4 = 14,
  3 = 13, 2 = 12, face cards = 10. The higher total wins the point; you need all four suits to
  compete.
- **2 vs 2.** Partners sit opposite each other and share captures and points.

The first launch starts with a short guided hand that teaches all of this.

## Controls and accessibility

- **Mouse or touch**: tap a card, then the table cards to take, and press *Capture*; or drag
  the card up. Keys 1–0 pick a hand card and Enter plays it.
- **Phones and tablets** (Android): every button takes a fingertip's touch, dialogs are drawn
  larger on a phone, the interface slides above the on-screen keyboard, and Back closes
  dialogs and steps back.
- **Keyboard or gamepad** (Xbox, PlayStation and most others): the arrows or d-pad move a
  cursor over the hand and the table, Enter / A picks and plays, Esc / B goes back, Start
  opens the menu. In menus the arrows and Tab move a focus ring between buttons.
- **Settings**: three text sizes, a high-contrast mode (large bold card numbers and brighter
  secondary text), card corner indices, reduced motion and five languages. On a phone set to
  large text or no animations, a new game starts that way.
- **TalkBack** (Android): every screen, the cards and each play are read aloud, in the game's
  language, and a double tap presses or plays.

## Building from source

You need a recent stable Rust (1.88 or newer).

```bash
cargo run -p escova15 --release
```

On Linux the client also needs the ALSA, X11, OpenGL and udev (gamepads) development packages. On Debian or
Ubuntu:

```bash
sudo apt install libasound2-dev libx11-dev libxi-dev libgl1-mesa-dev libudev-dev
```

The game connects to `wss://escova15.onrender.com/ws`. To play online against a server of your
own, run it:

```bash
cargo run -p escova-server --release
```

and point a build of the game to it, at run time with `ESCOVA_SERVER` or at build time with
`ESCOVA_SERVER_URL` (the official builds talk only to the server they were built for):

```bash
ESCOVA_SERVER=ws://localhost:7515/ws cargo run -p escova15 --release
```

Run the tests:

```bash
cargo test --workspace
```

For screenshots and QA, a build made from the sources reads a few `ESCOVA_*` environment
variables that open a screen, a page or a dialog directly, or set up a progressed profile.
They are listed at the top of [`crates/game/src/debug.rs`](crates/game/src/debug.rs). The
official builds keep only the ones that change how the game is shown (window size, text
size, contrast, touch layout).

## Project layout

| Crate | What it is |
|---|---|
| [`crates/core`](crates/core) (`escova-core`) | Cards, rules, scoring, the authoritative match engine, the four-level AI, the online protocol and the rating system. |
| [`crates/art`](crates/art) (`escova-art`) | All the art, as SVG generated in Rust: icons, logo, app icon, league medallions, venue emblems, the Journey's illustrated map, avatars, frames, card backs, the drawn decks, flags. |
| [`crates/sound`](crates/sound) (`escova-sound`) | Synthesized sound effects and music. |
| [`crates/game`](crates/game) (`escova15`) | The game client (macroquad): rendering and UI kits, scenes, saves, online client. A library, which the desktop executable and the Android app start. |
| [`crates/android`](crates/android) (`escova15-android`) | The Android app's native library (`libescova15.so`); the activity is in `android/`. |
| [`crates/server`](crates/server) (`escova-server`) | The online server (axum + WebSocket): accounts, matchmaking, rooms, ranking, Postgres or file persistence. |

`assets/` holds the card scans and the fonts. `packaging/windows/` has the MSIX manifest, the
Store images and the package build script.

## Documentation

- [docs/SERVER.md](docs/SERVER.md): the online server, the protocol, and deploying it on
  Render's free plan with a free Postgres.
- [docs/MS_STORE.md](docs/MS_STORE.md): building the MSIX package and publishing on the
  Microsoft Store.
- [docs/ANDROID.md](docs/ANDROID.md) (Portuguese): the Android app, what changes on a phone,
  building the `.apk` / `.aab` and publishing on Google Play.
- [docs/AUDIT.md](docs/AUDIT.md): the security, performance, bug and polish audits: what
  was checked, fixed and measured, and how to run the checks again.
- [`.github/workflows/release.yml`](.github/workflows/release.yml): releasing a version (raise
  `version` in `Cargo.toml` and merge to `main`); it starts
  [`builds.yml`](.github/workflows/builds.yml) and
  [`android.yml`](.github/workflows/android.yml), which build and attach the downloads above.

## Credits

- Neapolitan playing cards by Trocche100, public domain (Wikimedia Commons). The game prints
  them the classic way: inside a fine frame whose breaks tell the suit, as on Spanish decks,
  with the value in the corners (the numbers can be turned off in the settings).
- Spanish playing cards printed in 1860, in 1878, in Burgos between 1868 and 1888, in Cádiz
  in 1901 and in Igualada in the 19th century, and Italian ones printed in Naples in 1827 and
  in Bologna in the 19th century, public domain: scans of packs kept by the Bibliothèque
  nationale de France and by the Fournier Museum of Playing Cards, from Wikimedia Commons,
  restored by [`tools/decks`](tools/decks) ([`assets/decks`](assets/decks) says what was
  done to them).
- Playfair Display and Source Sans 3, SIL Open Font License 1.1 ([`assets/fonts`](assets/fonts)).
- Some interface icons are adapted from Lucide, ISC License
  ([`crates/art/LICENSE-lucide.txt`](crates/art/LICENSE-lucide.txt)).
- Chat emoji are Twemoji by Twitter, Inc. and other contributors, CC-BY 4.0
  ([`assets/emoji`](assets/emoji)).
- Everything else (code, art, music and sound) was made for this game.

## License

Escova 15 is proprietary: all rights reserved, except for the third-party assets above, which
keep their own licenses.
