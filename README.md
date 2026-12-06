# Escova 15

Escova is the card game of fifteen, played with the 40-card Neapolitan deck. Escova 15 is a
native desktop version written in Rust. It is set in a classic card room: green baize,
dark walnut, antique brass and ivory paper.

The main target is the Microsoft Store (MSIX, Windows 10/11 x64). The game also builds and
runs on Linux and macOS.

## The game

- **Journey**: an illustrated map that climbs through ten venues and the history of the game,
  from a corner café in 1880s Naples, through the emigrants' ports, the vineyards of southern
  Brazil, Rio, Buenos Aires and the great salons, up to the royal palace of Caserta. Each venue
  has four opponents along the path. Every match has three objectives (win, a number of
  escovas, a winning margin), and each objective is worth a star. Stars pay coin milestones in
  every venue, and finishing a venue opens the next one, with its own table.
- **Quick match**: play the computer at four levels (Easy, Medium, Hard, Master), 1 vs 1 or
  2 vs 2, to 11, 16, 21 or 31 points, with or without the point for most sevens.
- **Online**: Ranked 1 vs 1 with a rating and seven leagues named after the deck (Clubs,
  Cups, Swords, Coins, Knight, King, Settebello), laid out as a staircase with what each one
  pays and unlocks; 2 vs 2 with a partner; private rooms with a
  five-letter code, where the computer can fill empty seats. Players talk with quick-chat
  phrases only.
- **Tutorial**: a short guided first hand teaches the rules.

### Progression

There is one currency, coins. Nothing is random and nothing is sold for money.

- Coins come from matches, three daily challenges (one can be replaced each day), Journey
  star milestones, achievements and the first time you reach each league.
- The **collection** has card backs, tables, avatars (objects of the card room), avatar
  frames and escova effects,
  sold at fixed prices by rarity. One piece is featured each day at 25% off. Some pieces
  can't be bought; they are earned by level, by Journey venue or by league.
- Experience levels go up to 60. There are sixteen achievements with three tiers each, and
  a profile with statistics.
- The name chosen on the first launch is free; changing it later costs 500 coins.

The interface is in English, Brazilian Portuguese and Spanish.

## Workspace

| Crate | What it is |
|---|---|
| `crates/core` (`escova-core`) | Cards, rules, scoring, the authoritative match engine, the four-level AI, the online protocol and the rating system. |
| `crates/art` (`escova-art`) | All vector art as SVG generated in Rust: line icons, coin, logo, app icon, league medallions, venue emblems, the Journey's illustrated map, avatars, avatar frames, card backs, flags. |
| `crates/sound` (`escova-sound`) | Synthesized sound effects and music. |
| `crates/game` (`escova15`) | The game client (macroquad): rendering kit, UI kit, scenes, saves, online client. |
| `crates/server` (`escova-server`) | The online server (axum + WebSocket): accounts, matchmaking, rooms, ranking, Postgres or file persistence. |

`assets/` holds the card scans and the fonts. `packaging/windows/` has the MSIX manifest,
the Store images and the build script.

## Building and running

```bash
cargo run -p escova15 --release
```

On Linux the client needs the ALSA, X11 and OpenGL development packages (on Debian or
Ubuntu: `libasound2-dev libx11-dev libxi-dev libgl1-mesa-dev`).

The client connects to `wss://escova15.onrender.com/ws` unless another address is given:
`ESCOVA_SERVER_URL` at build time or `ESCOVA_SERVER` at run time. To play online against
a local server:

```bash
cargo run -p escova-server --release
```

```bash
ESCOVA_SERVER=ws://localhost:7515/ws cargo run -p escova15 --release
```

Run the tests:

```bash
cargo test --workspace
```

## Documentation

- [docs/MS_STORE.md](docs/MS_STORE.md): building the MSIX package and publishing on the
  Microsoft Store.
- [docs/SERVER.md](docs/SERVER.md): the online server, its deployment on Render's free plan,
  and the protocol.

## Credits

- Neapolitan playing cards by Trocche100, public domain (Wikimedia Commons). The game prints
  the corner indices on them, as on indexed decks (this can be turned off in the settings).
- Playfair Display and Source Sans 3, SIL Open Font License 1.1 (`assets/fonts`).
- Some interface icons are adapted from Lucide, ISC License (`crates/art/LICENSE-lucide.txt`).
- Everything else (code, art, music and sound) was made for this game.
