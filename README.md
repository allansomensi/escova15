# Escova 15

Jogo de cartas **Escova** (somar 15) em Rust, com baralho napolitano ou espanhol, interface gráfica, modos offline com bots e modo online com servidor próprio.

## Executáveis

| Binário | Descrição |
|---|---|
| `escova15-gui` | O jogo, com interface gráfica (macroquad) |
| `escova15-server` | Servidor online: salão, chat, mesas, ranking |
| `escova15` | Versão em modo texto |

```bash
cargo run --release --bin escova15-gui
cargo run --release --bin escova15-server -- 0.0.0.0:7515 dados.json
cargo run --release --bin escova15
```

Build para Windows (a partir do Linux, com `gcc-mingw-w64-x86-64` instalado):

```bash
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

No Linux, a interface gráfica precisa de `libasound2-dev` para compilar.

## Regras

- Baralho de 40 cartas (Ouros, Copas, Espadas, Paus).
  - Napolitano: Ás=1, 2–7, Fante=8, Cavalo=9, Rei=10.
  - Espanhol (sem 8 e 9): Sota (10)=8, Cavalo (11)=9, Rei (12)=10.
- 2 jogadores ou 4 em duplas. Com 4: 3 cartas por mão (com reposição), 9 (mão única) ou 10 (todo o baralho, mesa vazia).
- Escova de mão: se as 4 cartas iniciais da mesa somam 15 (ou 30 em dois grupos), o distribuidor marca 1 (ou 2) escovas.
- A carta jogada mais as cartas escolhidas da mesa precisam somar exatamente 15. O jogo não sugere jogadas.
- A carta que fez a escova fica virada, atravessada sob o monte, com metade aparecendo.
- Pontos por rodada: escovas, maioria de cartas, maioria de ouros, Sete Belo, maioria de setes (opcional) e primeira.

## Recursos

- Arrastar ou clicar para jogar; atalhos de teclado.
- Bots em 4 níveis (Fácil, Médio, Difícil, Mestre).
- Partida rápida, torneios (8 jogadores), arenas com chefes.
- Online: salão, chat, mesas, 20 s por jogada, reações, ranking Elo mundial / por país / entre países, mural e mensagens.
- Perfil, 36 avatares, loja, conquistas, missões diárias, caixa de entrada.
- Idiomas: português, espanhol, inglês. Qualidade gráfica baixa/média/alta/ultra, tela cheia.
- Efeitos sonoros e música sintetizados pelo próprio jogo.

## Estrutura

- `src/` — biblioteca: cartas, regras, IA, motor de partida (`engine.rs`), protocolo e servidor online, síntese de áudio.
- `src/bin/escova15-gui/` — interface gráfica.
- `src/main.rs`, `src/game.rs`, `src/ui.rs` — versão de terminal.
- `assets/` — imagens das cartas e fontes.

```bash
cargo test --release
```

## Créditos

- Baralho napolitano: domínio público (Wikimedia Commons, Category:Naples deck). Ver `assets/napoletane/CREDITOS.txt`.
- Baralho espanhol: padrão catalão moderno de B. P. Grimaud (Paris, 1860), digitalizado pela Bibliothèque nationale de France (Gallica), domínio público. Ver `assets/espanhol/CREDITOS.txt`.
- Fontes DejaVu (licença livre, ver `assets/LICENSE-DejaVu.txt`).
