# Android (Google Play)

O jogo vai para o Android como um app de verdade, feito **do mesmo código** das outras
versões: as regras, o motor da partida, os adversários do computador, a Jornada, o online, a
conta, as telas e as traduções são os mesmos do desktop (`crates/game`). O que é só do Android
é pouco e fica isolado:

| Arquivo | O que é |
|---|---|
| `crates/android/` | a biblioteca que o app carrega (`libescova15.so`): só dá ao Java os nomes que ele chama e inicia o jogo (`escova15::run`) |
| `crates/game/src/android.rs` | o que o jogo pede à activity (abrir um link, a página na Play, ir para o fundo, fechar, notificar, vibrar de leve) e o que ela conta ao jogo (o teclado na tela, o app em primeiro plano) |
| `crates/game/src/touch.rs` | a tela de toque: tamanhos em milímetros, o zoom dos diálogos, o teclado na tela |
| `android/java/io/github/allansomensi/escova15/` | a activity (Java): a superfície do jogo, o teclado (acentos, emoji e composição), a área segura do recorte da câmera, Voltar, tela sempre acesa, notificações |
| `android/AndroidManifest.xml`, `android/res/` | o manifesto, o tema, o nome e o ícone adaptativo |
| `vendor/miniquad/` | o backend Android do miniquad, com as correções que o jogo precisa (veja `vendor/README.md`) |
| `tools/android.py` | monta o app: o `.aab` para a Play e o `.apk` para instalar à mão, sem Gradle |
| `.github/workflows/android.yml` | confere o build a cada push na `main` e em cada pull request; numa versão, gera tudo assinado, anexa o `.apk` à release e (configurado) envia à Play |
| `packaging/android/` | o ícone (512×512) e a arte de destaque (1024×500) da página na Play |

## O que muda no celular

- **Toque.** O primeiro dedo é o mouse: toda tela funciona como no desktop, e nada fica
  destacado onde foi o último toque. Uma carta se escolhe com um toque, se joga arrastando
  para cima ou com dois toques, como já era.
- **Alvos do tamanho de um dedo** (`Ui::interact` em `crates/game/src/ui/mod.rs`). A
  activity passa ao jogo a densidade da tela (a mesma pela qual o Android dimensiona os
  próprios apps, que segue o "tamanho da exibição" escolhido pelo jogador), e todo botão,
  aba, seletor, campo e controle deslizante aceita o toque numa área de cerca de 7 mm ao
  redor dele (o Android pede 48 dp), sem mudar o desenho. Quando duas áreas se sobrepõem,
  vence o alvo mais perto do dedo: o toque só é entregue no quadro seguinte ao que o dedo
  encostou, depois que todos os botões viram onde ele está (16 ms, imperceptível).
- **Diálogos maiores** (`touch::dialog_zoom`, aplicado em `widgets::modal`). As telas
  principais (o menu, a mesa, a Jornada) já usam a tela toda e ficam como no desktop: as
  cartas ficam grandes. Os diálogos (configurações, conta, jogadores online, perfil, salas,
  o resumo da rodada…) são desenhados maiores no celular, até o texto ficar com cerca de
  2 mm, como nos apps do próprio celular, sem passar da tela. O texto é gerado no tamanho
  real da tela, então fica nítido. Num tablet eles ficam como estão. O botão do menu e o do
  chat da mesa ficam um quarto maiores.
- **Teclado na tela** ao tocar num campo de texto (o nome, a conta, o código da sala, o
  chat). Ele digita acentos e emoji e corrige o que compõe (o Java manda Backspace e Delete
  como caracteres, que `ui/mod.rs` transforma em teclas). Ele cobre a parte de baixo da
  tela, e a interface desliza para cima só o necessário para o campo em que se digita ficar
  à vista logo acima dele, voltando ao lugar quando ele some. Guardado pelo jogador
  (Voltar), o campo solta o foco; um toque nele traz o teclado de volta. No celular, nenhum
  campo pega o foco sozinho (o teclado não aparece sem o jogador pedir).
- **Voltar** faz o que o Esc faz: fecha diálogos, volta telas e, na mesa, abre o menu da
  partida. No menu principal, com nada aberto, leva o jogo para o fundo, como os outros apps
  fazem. O botão de sair do menu fecha o app (ele sai também da lista de apps recentes).
- **Só o que o celular tem**: sem "Tela cheia" nas configurações (é sempre), sem F11, e
  "Como jogar" descreve os toques em vez das teclas e do controle.
- **Tela cheia de verdade**: as barras do sistema somem (um deslize as mostra por um
  instante), e o jogo fica fora do recorte da câmera. A tela não apaga durante a partida.
- **Toque com resposta**: botões, abas e chaves dão uma vibração leve, a mesma do teclado
  do sistema (só com a "resposta ao toque" do Android ligada).
- **Notificações**: com o jogo no fundo, "Partida encontrada!" (a busca do online achou
  adversários) e o pedido de revanche viram notificações do Android; um toque abre o jogo.
  A permissão (Android 13+) é pedida uma vez, quando o jogador procura a primeira partida
  online.
- **No fundo**: o som para, o jogo desenha poucos quadros (economiza bateria) e, depois de
  2 minutos (`ASLEEP_AFTER` em `crates/game/src/lib.rs`), sai do servidor, em vez de
  aparecer online enquanto o celular o mantém na lista de apps recentes. Uma partida
  online, uma busca ou uma sala o mantêm conectado. De volta à tela, ele reconecta sozinho
  quando precisa.
- **Progresso e conta**: o progresso fica na pasta do próprio app (apagada só ao
  desinstalar). Com uma conta (Configurações → Conta), ele vai junto para o computador e
  para outro celular.
- **Atualizações pela Play**: o jogo nunca procura versões no GitHub no Android. Quando o
  servidor recusa uma versão antiga, a tela do online diz isso e o botão **Atualizar** abre
  a página do jogo na Play.
- **Gráficos**: OpenGL ES 2 (os shaders do jogo já são GLSL ES 1.00), antisserrilhado 4×
  quando o aparelho tem, e o miniquad corrigido cai para menos (profundidade menor, sem
  antisserrilhado) em vez de falhar. A tela de 90 ou 120 Hz é pedida a 60 quadros.
- **Idioma**: o do celular (ou o escolhido para o app no Android 13+), até o jogador
  escolher outro nas configurações.

**Identidade na Play:** `app.escova15` (`APPLICATION_ID` em `tools/android.py` e
`packageName` em `.github/workflows/android.yml`). Depois do primeiro envio à Play ela
**nunca mais muda**. O código Java continua no pacote `io.github.allansomensi.escova15`
(`JAVA_PACKAGE`, o mesmo das funções JNI em `crates/android`): o `aapt2` troca só a
identidade do app, e nada mais precisa mudar. Android 8.0 (API 26) ou mais novo; o app mira
a API 36, o que a Play exige de apps novos. Três processadores: `arm64-v8a` (quase todos os celulares),
`armeabi-v7a` (celulares antigos e Android Go) e `x86_64` (Chromebooks e emuladores); a Play
entrega a cada aparelho só o seu. As bibliotecas de 64 bits saem alinhadas para páginas de
16 KB, que a Play exige.

## Montar o app

Precisa de:

- Rust com os alvos do Android:

  ```bash
  rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
  ```

- o Android SDK (`ANDROID_HOME`) com `platforms;android-36` e `build-tools;36.0.0`, e o NDK
  r27 ou mais novo (`ANDROID_NDK_HOME`, ou o mais novo em `$ANDROID_HOME/ndk`):

  ```bash
  sdkmanager "platforms;android-36" "build-tools;36.0.0" "ndk;28.2.13676358"
  ```

- um JDK 17 ou mais novo. O `bundletool` é baixado sozinho na primeira vez (e conferido pelo
  SHA-256).

Então:

```bash
python3 tools/android.py
```

gera em `target/android/` o `escova15-<versão>.aab` (para a Play) e o
`escova15-<versão>.apk` (os três processadores, para instalar à mão). Para testar mais
rápido, só o processador do seu celular:

```bash
python3 tools/android.py --abi arm64-v8a --apk
```

Sem a chave de upload, ele assina com uma chave de depuração (criada uma vez em
`target/android/debug.keystore`) e põe `-debug-key` no nome: serve para instalar à mão, a
Play recusa.

Para instalar num celular com a depuração USB ligada:

```bash
adb install -r target/android/escova15-0.2.0-debug-key.apk
```

e para ver o que o jogo escreve (e um erro, se fechar sozinho):

```bash
adb logcat -s Escova15 SAPP
```

**Ver a interface do celular sem um celular:** o build do desktop liga o modo toque com
`ESCOVA_TOUCH=1`; com `ESCOVA_WINDOW=2400x1080` ele fica do tamanho de um celular comum, e
`ESCOVA_DPI=420` dá a densidade de um. `ESCOVA_KEYBOARD_HEIGHT=480` faz de conta que um
teclado de 480 pixels cobre a tela enquanto um campo tem o foco, para ver a interface
deslizar:

```bash
ESCOVA_TOUCH=1 ESCOVA_DPI=420 ESCOVA_WINDOW=2400x1080 cargo run -p escova15 --release
```

Com `ESCOVA_SHOT`, `ESCOVA_GO` e `ESCOVA_OVERLAY` (veja `crates/game/src/debug.rs`) o mesmo
modo tira as capturas de cada tela.

**O ícone** é desenhado pela arte do jogo (`crates/art/src/appicon.rs`), em camadas: o feltro
até as bordas e o medalhão "15" dentro da zona segura, para que o formato de cada launcher
(círculo, squircle, quadrado arredondado) nunca corte o emblema; mais a silhueta para os
ícones temáticos do Android 13 e o ícone das notificações. Para refazer os arquivos de
`android/res/` e o ícone da Play:

```bash
cargo run -p escova-art --example android_icons --release
```

## Uma vez só: preparar a Play

### 1. A conta e o app

1. Crie a conta de desenvolvedor no [Play Console](https://play.google.com/console) (taxa
   única de US$ 25). Uma conta **pessoal** nova precisa de um **teste fechado com pelo
   menos 12 testadores por 14 dias seguidos** antes de publicar em produção (veja o passo
   5). Uma conta de **organização** (com CNPJ e número D-U-N-S) não precisa.
2. **Criar app**: nome "Escova 15", nome do pacote `app.escova15`, idioma padrão Português
   (Brasil), **Jogo**, **Gratuito**. Marque as declarações.

### 2. A chave de upload e o Play App Signing

A Play assina o app que chega aos jogadores com a chave dela (Play App Signing). Você assina
o que envia com a sua **chave de upload**. Crie-a uma vez e **guarde o arquivo e as senhas
num lugar seguro**:

```bash
keytool -genkeypair -v -keystore escova15-upload.jks -alias upload -keyalg RSA -keysize 4096 -validity 10000
```

No GitHub (**Settings → Secrets and variables → Actions → Secrets**), crie:

| Secret | Valor |
|---|---|
| `ANDROID_KEYSTORE_BASE64` | o arquivo em base64: `base64 -w0 escova15-upload.jks` |
| `ANDROID_KEYSTORE_PASSWORD` | a senha do keystore |
| `ANDROID_KEY_ALIAS` | `upload` |
| `ANDROID_KEY_PASSWORD` | a senha da chave (se for a mesma, repita) |

Para montar assinado no seu computador, as mesmas quatro como variáveis de ambiente
`ESCOVA_ANDROID_KEYSTORE` (o caminho do arquivo) ou `ESCOVA_ANDROID_KEYSTORE_BASE64`,
`ESCOVA_ANDROID_KEYSTORE_PASSWORD`, `ESCOVA_ANDROID_KEY_ALIAS` e
`ESCOVA_ANDROID_KEY_PASSWORD`.

### 3. O primeiro envio é à mão

A API da Play só aceita versões depois que o app recebeu um `.aab` pelo Console. Rode o
workflow **Android** à mão (Actions → Android → Run workflow, na tag da versão, com
**release** marcado), baixe o artefato e, no Play Console, **Testar e lançar → Teste interno
→ Criar versão**: envie o `.aab`. Aceite o Play App Signing quando ele perguntar.

### 4. O conteúdo do app (Play Console → Política → Conteúdo do app)

- **Política de privacidade**: `https://escova15.onrender.com/privacy` (a do servidor; antes,
  defina `CONTACT_EMAIL` nele, veja `docs/SERVER.md`).
- **Exclusão da conta** (dentro de Segurança dos dados): a conta pode ser excluída no jogo, em
  Configurações → Conta, e o endereço que a Play pede é
  `https://escova15.onrender.com/delete-account`.
- **Anúncios**: não tem.
- **Acesso ao app**: tudo funciona sem conta (a Jornada, contra o computador); o online e a
  conta são criados no próprio jogo, sem e-mail.
- **Classificação de conteúdo** (questionário IARC): jogo de cartas, sem violência, **sem
  apostas** (as moedas são ganhas jogando, não valem dinheiro e não saem do jogo);
  interação entre usuários: só frases prontas e mensagens filtradas, com silenciar; compras
  no app: **não**.
- **Público-alvo**: 13 anos ou mais é o mais simples.
- **Segurança dos dados**: preencha conforme a política de privacidade. Em resumo, o que o
  servidor guarda: o nome no jogo, o país, o nome de usuário da conta (sem e-mail), as
  partidas, a classificação, o progresso salvo na conta, as opiniões que o jogador escreve em
  Configurações → Opinião (opcional) e o endereço IP (segurança e limites de
  uso); tudo **criptografado em trânsito** (wss), nada vendido nem compartilhado. O app não
  coleta localização, contatos, fotos nem identificadores de publicidade.

### 5. O teste fechado (conta pessoal)

**Testar e lançar → Teste fechado → Criar faixa**, adicione os testadores (uma lista de
e-mails ou um Grupo do Google) e publique uma versão nela. Os 12 testadores precisam
**aceitar o convite e manter o app instalado por 14 dias seguidos**. Depois, **Painel →
Solicitar acesso à produção**.

### 6. Envios automáticos (opcional, depois do primeiro)

1. No Google Cloud, crie uma **conta de serviço** e uma chave JSON para ela; no Play Console,
   **Usuários e permissões → Convidar usuário**: o e-mail da conta de serviço, com permissão
   para lançar versões do app.
2. No GitHub, o secret `GOOGLE_PLAY_SERVICE_ACCOUNT_JSON` com o conteúdo do JSON, e a
   variável `GOOGLE_PLAY_TRACK` com a faixa: `internal`, `alpha` (teste fechado), `beta`
   (teste aberto) ou `production`.

A partir daí, cada versão gera o `.aab` assinado e o envia a essa faixa.

## Lançar uma versão

Nada muda no processo de sempre: quando o `release.yml` cria a tag, ele também inicia o
workflow **Android** nela, que anexa o `.apk` à release do GitHub. Enquanto a chave de upload
não estiver nos secrets (passo 2), a tag ainda gera os arquivos, assinados com uma chave de
depuração (para instalar à mão; a Play os recusa), com um aviso na execução. O número da
versão na Play (`versionCode`) vem da versão do `Cargo.toml`: `0.1.5` é `10599`, `1.2.0` é
`1020099`, `0.2.0-beta.2` é `20002` (uma pré-versão vem antes da sua versão). Ele sempre
cresce, como a Play exige.

**Símbolos de depuração**: o `.aab` já leva a tabela de símbolos de `libescova15.so` de cada
processador (em `BUNDLE-METADATA/com.android.tools.build.debugsymbols/`), e a Play a lê
sozinha: as falhas e os ANRs no Play Console mostram as funções do jogo em vez de endereços.
A biblioteca dentro do app continua sem símbolos. O aviso **"Não há um arquivo de
desofuscação"** pode ser ignorado: ele é para código Java ofuscado, e a activity não é.

## A página na Play

- **Ícone**: `packaging/android/play-icon-512.png` (512×512, a Play arredonda os cantos).
- **Arte de destaque** (1024×500): `packaging/android/feature-graphic.png`.
- **Capturas de tela**: `docs/store/play/<língua>/`, oito de celular (`phone-…`, 1920×1080) e
  oito de tablet (`tablet-…`, 2560×1440, para 7 e 10 polegadas), na ordem dos números. São
  telas do próprio jogo; `tools/play_shots.py` refaz todas depois de uma mudança visual.
- **Leitor de tela**: o jogo inteiro responde ao TalkBack (`GameReader.java` e
  `crates/game/src/a11y.rs`). No computador, `ESCOVA_A11Y=1` mostra no terminal o que ele
  encontraria e diria.
- **Textos**: o título é "Escova 15"; a **descrição completa** é a mesma da Microsoft Store
  (`docs/STORE_LISTING.md`, bloco "Descrição" de cada língua, abaixo dos 4000 caracteres da
  Play). A **descrição curta** (até 80 caracteres) não pode falar de preço:

  | Língua | Descrição curta |
  |---|---|
  | pt-BR | O clássico jogo de cartas da soma 15: Jornada, online ranqueado e 2 contra 2. |
  | en-US | The classic card game of fifteen: a Journey, ranked online play and 2 vs 2. |
  | es-ES | El clásico juego de cartas del 15: Travesía, en línea por ranking y 2 contra 2. |
  | it-IT | Il classico gioco di carte del 15: Viaggio, online a classifica e 2 contro 2. |
  | fr-FR | Le jeu de cartes classique du 15 : Voyage, en ligne classé et 2 contre 2. |

- **Categoria**: Jogos → Cartas. **Tags**: cartas, escova, scopa.

## Próximos passos

- **iOS**: o miniquad também roda no iPhone; o mesmo caminho (uma biblioteca, um projeto
  Xcode pequeno) com um Mac e a conta da Apple.
