# Escova 15

Jogo de cartas Escova (somar 15) em Rust, com baralho napolitano ou espanhol (selecionável).
Duas versões: gráfica (`escova15-gui`) e de terminal (`escova15`).

```bash
cargo run --release --bin escova15-gui   # interface gráfica
cargo run --release --bin escova15       # terminal
```

## Regras implementadas
- Baralho de 40 cartas: Ouros, Copas, Espadas e Paus.
  - Napolitano: Ás=1, 2–7, Fante=8, Cavalo=9, Rei=10.
  - Espanhol (sem 8 e 9): Sota (10)=8, Cavalo (11)=9, Rei (12)=10.
- 2 jogadores (1×1) ou 4 jogadores em duplas (1 e 3 contra 2 e 4).
- Com 4 jogadores: 3 cartas por mão (com reposição), 9 cartas (mão única) ou 10 cartas (todo o baralho, mesa começa vazia).
- Escova de mão: se as 4 cartas iniciais da mesa somam 15 (ou 30 em dois grupos), o distribuidor marca 1 (ou 2) escovas.
- Pontos por rodada: escovas, maioria de cartas, maioria de ouros, Sete Belo (7 de Ouros), maioria de setes (opcional) e primeira.
- Sobras da mesa vão para quem capturou por último. Vence quem atingir a meta; empate acima da meta joga mais uma rodada.

## Créditos
- Napolitano: baralho napolitano tradicional, domínio público (Wikimedia Commons, Category:Naples deck). Ver `assets/napoletane/CREDITOS.txt`.
- Espanhol: padrão catalão moderno de B. P. Grimaud (Paris, 1860), digitalizado pela Bibliothèque nationale de France (Gallica), domínio público. É o padrão que originou o baralho espanhol vendido no Brasil. Ver `assets/espanhol/CREDITOS.txt`.
- Fontes DejaVu (licença livre, ver `assets/LICENSE-DejaVu.txt`).
