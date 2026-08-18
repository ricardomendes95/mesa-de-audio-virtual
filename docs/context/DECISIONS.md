# Log de Decisões Técnicas

Formato: data, decisão, motivo. Mais recente no topo.

---

## 2026-08-17 — Monorepo com pnpm workspaces

**Decisão**: usar pnpm workspaces (sem Turborepo por enquanto).
**Motivo**: leve, rápido, bom suporte a monorepos; Turborepo pode ser adicionado depois se o build ficar lento — não introduzir complexidade prematura.

## 2026-08-17 — Audio Engine em processo Rust separado

**Decisão**: motor de áudio é um processo Rust independente (não addon nativo Node), usando CPAL sobre WASAPI, comunicando com Electron via IPC de comandos/telemetria (nunca áudio bruto).
**Motivo**: isolar o processamento em tempo real do event loop do Node/Electron; isolamento de crashes; controle fino de latência sem GC. Ver `ARCHITECTURE.md`.

## 2026-08-17 — Sem driver de áudio virtual próprio no MVP

**Decisão**: a saída Master do MVP vai para um dispositivo virtual já instalado no Windows (ex: VB-CABLE), não um driver próprio.
**Motivo**: desenvolver um driver de áudio virtual é um projeto separado e de alta complexidade; não é o gargalo do MVP. Ver seção 35 do doc de requisitos.

## 2026-08-17 — Ordem de execução: PoC do Audio Engine antes da UI

**Decisão**: a primeira entrega funcional é um PoC standalone em Rust (listar dispositivo, capturar, gain, mute, VU meter, saída física), sem IPC nem UI ainda.
**Motivo**: os maiores riscos técnicos do projeto (captura estável de múltiplos dispositivos, sincronização, baixa latência) estão no motor de áudio, não na interface. Validar isso primeiro evita retrabalho.

## 2026-08-17 — Referência visual obrigatória: demo navegável da Soundcraft Ui16

**Decisão**: a UI da mesa deve ser desenhada com base no layout observado na demo oficial navegável <https://www.soundcraft.com/ui-demo/mixer.html> (não apenas na descrição textual/RTA do doc de requisitos). Antes de implementar cada tela (canais, EQ, gate/compressor, FX, RTA, master), a IA deve navegar essa demo (browser automation) ou pedir prints ao usuário, e usar disposição de controles, agrupamento, cores e comportamento de faders/knobs como referência.
**Motivo**: pedido explícito do usuário — quer fidelidade visual/operacional à Ui16 real, não só a interpretação textual dos requisitos.
**Status**: demo navegada em 2026-08-17 via Claude in Chrome. Observações registradas abaixo.

---

## Observações da demo Ui16 (navegada em 2026-08-17)

Fonte: <https://www.soundcraft.com/ui-demo/mixer.html>, navegação interativa completa.

### Barra superior (global, sempre visível)
Faixa metálica horizontal com, da esquerda para a direita: logo/grid icon, abas de modo (`MIX/GAIN`, `EDIT`, `AUX SENDS`, `FX SENDS`), botão player/recorder (ícone play — abre a tela de Player/Recorder), ícone de engrenagem (Settings), indicador de status central ("* Init *"), e logo "Ui" à direita. Essa barra troca o **modo de visualização de toda a mesa**, não é por canal.

### Tela principal — MIX/GAIN (visão geral de todos os canais)
Grade de faixas de canal lado a lado, cada uma com, de cima para baixo:
1. Valor numérico de gain/trim (dB) no topo, editável.
2. Barra horizontal fininha (trim visual) logo abaixo do número.
3. Botões `MUTE` e `SOLO` lado a lado.
4. Medidor de nível vertical (VU) à esquerda da faixa, com faixas de cor (verde/amarelo/vermelho) e ponteiro de pico.
5. Fader vertical longo (a maior parte do espaço vertical do canal), com "cap" desenhado como um botão 3D.
6. Nome do canal e número (`CH 1`, `CH 2`...) na base, com a label do canal (ex: "LEAD VOCAL", "KICK") destacada em faixa colorida na parte inferior — a cor da label varia por canal (laranja, azul, rosa, etc.), útil para diferenciação visual rápida.
7. Grupo/scribble strip inferior mostra também o grupo Sub (`S1`, `S2`) ao qual o canal pertence.

Canais são organizados em blocos lógicos da esquerda para a direita: **canais de entrada física** (mic/instrumento) → **line inputs** → **players** (player L/R) → **retornos de FX** (FXR 1-4, coloridos igual aos sends) → **sub groups** → **master** (mais à direita, visualmente destacado/maior).

### Barra lateral direita (fixa, todas as telas MIX/GAIN)
Botões empilhados verticalmente: `INPUTS`, `FX RETURNS`, `SUB GROUPS`, `AUX MASTERS`, `VIEW GROUPS`, `MUTE GROUPS` (com grade 2x3 de botões numerados 1-6 quando ativo), `TAP TEMPO`, `MUTE ALL`, `MUTE FX`, `MORE ME`. Isso funciona como um **seletor de "banco" de canais** exibido na grade principal — clicar em `SUB GROUPS` troca a grade inteira para mostrar os subgrupos (ex: Vocals/Drums/Bass/Gtrs) em vez dos canais de entrada; `AUX MASTERS` mostra os masters de Aux 1-N.

### Tela EDIT — channel strip detalhado (canal único selecionado)
Ao clicar num canal, a view muda para edição focada naquele canal, com:
- **Faixa de abas do canal selecionado no rodapé**: todos os nomes de canal em uma barra horizontal, o selecionado destacado — permite trocar de canal sem voltar à visão geral.
- **Coluna à esquerda**: mini channel-strip fixo do canal atual (mute/solo, fader, VU meter) sempre visível independente da sub-aba.
- **Sub-abas internas**: `[emulação de preamp, ex: "DigiTech"]`, `EQ`, `DYN`, `FX SENDS`, `AUX SENDS`.
  - **Preamp/Gate/Comp (aba com nome da marca, ex. DigiTech)**: atalhos visuais (botões redondos) para módulos do canal: FX1 Reverb, FX2 Delay, FX3 Chorus, FX4 Room, HPF, Notch F., Compressor, Gate — cada um com indicador de ativo (ponto colorido). Um fader vertical central mostra o send atualmente focado (ex: "REVERB SEND -26dB"). Painel à direita simula um pedal/preamp físico (marca fictícia) com controles de Gain/Level/Bass/Mid/Treble e toggle HI-Z/ON-OFF — **isso é estético/imersivo da Ui16 real; não precisamos replicar a “pele” de hardware, mas o conceito de atalhos rápidos para os módulos do canal é valioso**.
  - **EQ**: gráfico de curva paramétrica interativo (grade log de frequência 20Hz–22kHz no eixo X, dB -20/+20 no eixo Y), pontos arrastáveis coloridos representando `HPF`, bandas numeradas (1, 2, 3...) e um ponto especial `DS` (de-esser, com curva sino própria). Painel direito com faders de `FREQ`, `Q`, `GAIN` do ponto selecionado. Rodapé: botões `EASY EQ`, `RTA` (overlay do analisador em tempo real sobre o próprio gráfico de EQ), `DE-ESSER`, `RESET`, `BYPASS`.
  - **DYN (Gate + Compressor)**: gráfico de transferência (eixo X entrada dB, eixo Y saída dB) com curva interativa e dois pontos arrastáveis (`T` threshold do compressor, `R` do gate/expander). Painel direito com faders verticais: `GATE`, `RATIO`, `ATTACK`, `RELEASE`, `GAIN`. Rodapé: `THRESHOLD` numérico, toggle `SOFT KNEE`/`HARD KNEE`, `RESET`, `BYPASS`.
  - **FX SENDS** (por canal): até 4 faders de send (Reverb/Delay/Chorus/Room no exemplo, cores combinando com os retornos FXR), cada um com mute e valor em dB. Painel à direita mostra os **parâmetros globais do processador de FX selecionado** (ex: Lexicon Reverb: Time, HF Damping, Bass Gain, Lowpass/Highpass Filter) — ou seja, os sends são por canal, mas os parâmetros do efeito em si são globais/compartilhados (bus), confirmando o modelo de bus de efeito do nosso doc de requisitos.
  - **AUX SENDS** (por canal): até 6 faders de aux send (`AUX 1`...`AUX 6`), cada um com valor dB, mute, e toggle `PRE`/`POST` (fonte pré ou pós-fader) — útil para monitor mixes independentes do master.

### Tela do Master (canal Master no modo EDIT)
Mesmas sub-abas (`EQ`, `DYN`, `FX SENDS`, `AUX SENDS`, sem a aba de preamp/gate por canal). Novidade: ícone de **link estéreo L/R** no topo da coluna do master (para linkar processamento dos dois lados). DYN do master mostra compressor/limiter geral da mesa.

### Tela SHOWS (Scenes) e SNAPSHOTS
Duas colunas lado a lado: `SHOWS` (lista com Load/New/Rename/Import/Export/Delete, + botão `CHANNEL SAFES` para proteger canais de serem sobrescritos ao carregar um show, + `MIXER RESET`) e `SNAPSHOTS` (lista com Load/Save/Rename/Delete). Confirma exatamente o modelo Scene vs Snapshot do nosso doc (seções 43-44): Show = configuração completa nomeada; Snapshot = estado rápido de restauração dentro do show atual.

### Tela SETTINGS
Abas internas: `NETWORK`, `ACCESS`, `SHOWS`, `SETTINGS`, `ABOUT`. Conteúdo de `SETTINGS`: toggles agrupados em seções (`GLOBAL`: headphones out, solo routing/mode/type, record bit depth, aux send point pre/post-processing; `GUI PERFORMANCE`: frame rate, disable rescaling/LED meters, sync entre sessões; `LOCAL`: master lock, meter quantisation, fader glow, disable VU input/peak) e uma matriz de atribuição de botões físicos F1/F2 a funções (new snapshot, update snapshot, play, record).

### Tela Player/Recorder (ícone ▶ na barra superior)
Transporte de mídia (prev/play/stop/next/record) com timer, duas colunas (`PLAYLISTS` e `FILES` dessa playlist), toggle `MANUAL`/`AUTO` de avanço de faixa, botão `CUE`, e à esquerda um mini channel-strip duplo para `PLAYER L`/`PLAYER R` (os players têm fader e VU meter próprios, como um canal normal). Mapeia diretamente para o nosso RF-17 (Gravador) — vale reaproveitar esse layout de transporte + lista de arquivos para a tela de gravações.

### Implicações de design para o nosso projeto
- Adotar o padrão de **duas visões**: uma grade "overview" (MIX/GAIN, equivalente à seção 22 do doc) com todos os canais lado a lado mostrando só fader/mute/solo/VU/nome, e uma **visão de canal focado** (EDIT) com sub-abas para EQ/DYN(Gate+Comp)/FX Sends/Aux Sends — evita sobrecarregar a grade principal com todos os controles ao mesmo tempo (o doc de requisitos, seção 22, mostrava tudo empilhado na mesma coluna; a demo real usa abas).
- Gráficos interativos de EQ (curva) e DYN (transferência) com pontos arrastáveis são o padrão visual esperado, não apenas sliders numéricos.
- Cores consistentes por canal/bus (ex: send de reverb e retorno FXR Reverb com a mesma cor) ajudam a rastrear roteamento visualmente — adotar paleta por tipo de bus (FX, Sub group, Aux) no nosso design.
- A barra lateral de "bancos" (Inputs/FX Returns/Sub Groups/Aux Masters) é essencialmente um seletor de contexto da grade principal — equivalente no nosso app a abas/filtros acima da mesa.
- Scenes = "Shows" (configuração completa) e Snapshots (estado rápido) devem ter telas de gerenciamento separadas mas próximas, com Load/Save/Rename/Delete/Import/Export — nosso RF-18/22/23 pode reaproveisar esse layout de duas listas lado a lado.

## 2026-08-17 — Protocolo IPC Rust ↔ Electron fechado: WebSocket local + JSON

**Decisão**: IPC implementado em `audio-engine/src/ipc.rs` como servidor WebSocket em `ws://127.0.0.1:47812` (crate `tokio-tungstenite`). Mensagens JSON com campo discriminador `"type"` (camelCase), tanto para comandos do cliente quanto eventos do servidor. Não é estritamente request/response: eventos de telemetria (`meters`, emitido a cada 100ms enquanto houver clientes conectados) podem chegar intercalados entre o envio de um comando e sua resposta — o cliente deve correlacionar por `type`, nunca assumir ordem estrita.
Comandos suportados: `listInputDevices`, `listOutputDevices`, `listChannels`, `getStatus`, `createChannel{deviceId,name?}`, `removeChannel{channelId}`, `setGain{channelId,db}`, `setMute{channelId,muted}`, `setOutputDevice{deviceId}`, `setHpf{channelId,enabled?,freqHz?}`, `setEqBand{channelId,band(0-3),enabled?,freqHz?,gainDb?,q?}`, `setGate{channelId,enabled?,thresholdDb?,attackMs?,holdMs?,releaseMs?,rangeDb?}`, `setCompressor{channelId,enabled?,thresholdDb?,ratio?,attackMs?,releaseMs?,makeupDb?}` (todos os campos com `?` são opcionais — só o que for enviado é alterado).
Eventos: `inputDevices`, `outputDevices`, `channels` (cada `ChannelSummary` agora inclui `dsp: {hpf, eq[4], gate, compressor}`), `channelCreated`, `channelRemoved`, `meters{channels,masterPeak}`, `outputDeviceChanged`, `status{outputDeviceName}`, `error{message}`.
**Motivo**: simples de implementar em ambos os lados, human-readable para debug, latência de ~ms irrelevante já que só carrega comandos/telemetria (nunca áudio).
**Correção 2026-08-17 (tarde)**: o bind da porta usa `TcpSocket::set_reuseaddr(true)` (`bind_with_reuseaddr` em `ipc.rs`) em vez de `TcpListener::bind` direto — sem isso, reiniciar o engine logo após fechá-lo (comum em dev, ex. `pnpm run dev` chamado várias vezes seguidas) falhava com `os error 10048` porque a porta ficava presa em `TIME_WAIT` pelo Windows por ~1-2 minutos.

## 2026-08-17 — Arquitetura de threads do Audio Engine: thread dedicada não-async para os streams

**Decisão**: `cpal::Stream` **não é `Send`** no Windows (contém `NotSendSyncAcrossAllPlatforms`, streams WASAPI são afins a thread/COM). Isso impede guardar `Stream`s em qualquer struct compartilhada via `Arc` com o runtime `tokio` (o compilador rejeita `tokio::spawn` de qualquer future que capture esse `Arc`). Solução adotada em `audio-engine/src/engine.rs`:
- `Mixer`: struct só com `Mutex`/`AtomicU32`/`AtomicBool`/`HeapCons<f32>` (tudo `Send+Sync`, sem `Stream`). É a única coisa que cruza para o mundo async (IPC); usada diretamente (sem round-trip) para `set_gain`, `set_mute`, `list_channels`, `drain_meters`.
- Uma **thread dedicada não-async** (`audio_thread_main`, `std::thread`) é a única dona de todo `cpal::Device`/`cpal::Stream`. Ela processa um loop bloqueante sobre um `std::sync::mpsc::Receiver<AudioCommand>` e é a única a chamar `build_input_stream`/`build_output_stream`.
- `EngineHandle` (Send+Sync) é o que o resto do programa (IPC assíncrono) segura: contém `Arc<Mixer>` + `std::sync::mpsc::Sender<AudioCommand>`. Operações que exigem abrir/fechar stream (`create_channel`, `remove_channel`, `set_output_device`) viram `async fn` que mandam o comando pela `mpsc` e aguardam a resposta via `tokio::sync::oneshot`.
**Motivo**: única forma de conciliar streams thread-afins do Windows/COM com um servidor IPC assíncrono em tokio, sem lock-free shenanigans prematuros. Documentado aqui porque não é óbvio a partir do código sozinho — quem tentar "simplificar" guardando o `Stream` dentro do `Mixer` vai esbarrar no mesmo erro de compilação (`*mut () cannot be sent between threads safely`).

## 2026-08-17 — Arquitetura de parâmetros de DSP: atomics compartilhados + estado do filtro só na closure do callback

**Decisão**: cada canal ganhou um `Arc<ChannelParams>` (`params.rs`) com um `AtomicBool`/`AtomicU32` por parâmetro (enabled/freq/gain/Q/threshold/attack/etc. de HPF, EQ x4, Gate, Compressor). Esse `Arc` é clonado tanto para dentro da closure `build_input_stream` (leitura a cada bloco) quanto para o `ChannelDsp` guardado no `Mixer` (escrita via métodos `set_hpf`/`set_eq_band`/`set_gate`/`set_compressor`, chamados direto pelo IPC assíncrono sem passar pela thread de áudio). Já o **estado interno de cada filtro** (coeficientes do biquad, memória `z1`/`z2`, envelope do gate/compressor) vive em variáveis locais `let mut` capturadas por `move` dentro da própria closure do callback — nunca em `Arc`/`Mutex`, nunca acessado por outra thread. A closure recalcula os coeficientes do biquad só quando detecta que os atomics mudaram de valor desde o último bloco processado (compara com uma tupla `(freq, gain, q)` cacheada), evitando `cos`/`sin`/`pow` a cada amostra.
**Motivo**: os parâmetros precisam ser escritos por uma thread (IPC) e lidos por outra (callback de áudio) — atomics resolvem isso sem lock nem alocação no caminho crítico. Já o estado do filtro (coeficientes, memória) é inerentemente sequencial e só faz sentido existir dentro do único callback que o processa; colocá-lo em `Arc<Mutex<..>>` seria lock desnecessário no callback de áudio, violando a regra da seção "Regra inegociável" do `ARCHITECTURE.md`.
**Limitação conhecida**: o `Limiter` do Master (`dsp::Limiter`) não tem lookahead — um envelope follower rápido (attack ~1ms) que pode deixar picos muito curtos (poucas amostras) passarem sem atenuação total. Aceitável para o MVP; revisar se aparecerem clips audíveis em teste real com múltiplos canais altos simultâneos.

## 2026-08-17 — FX buses globais somados no Master (sem canais FX Return dedicados) + FFT via rustfft

**Decisão**: Reverb/Delay/Chorus (`effects.rs`) são processadores globais únicos (uma instância de cada, não por canal), com sends por canal (0-100%, `params::SendsParams`) somados no callback de saída do Master: `wet = reverb.process(reverb_send_sum, ...) + delay.process(delay_send_sum, ...) + chorus.process(chorus_send_sum, ...)`, adicionado ao `dry_sum` dos canais antes do Limiter. Cada `process()` devolve **só o sinal molhado** (sem blend dry/wet interno) porque o "dry" já está no mix via cada canal — evita duplicar o sinal original e dispensa um parâmetro de mix por bus.
RTA usa a crate `rustfft` (não FFTW/outras): pura Rust, sem dependência de toolchain C externo, rápida o suficiente para 1024 pontos a cada 150ms rodando numa task tokio (fora do callback de áudio).
**Motivo**: a demo Ui16 (ver observações acima) mostra sends por canal com os parâmetros do processador sendo globais — bate com o pedido do doc de requisitos (seção 13: "efeitos serão processados em buses compartilhados"). Canais de retorno de FX dedicados (com fader/mute próprios, como os "FXR 1-4" observados na demo) ficam para uma iteração futura quando fizer sentido controlar o nível de retorno de cada efeito independentemente — hoje o retorno vai direto pro Master sem controle de nível próprio (além do que os sends já implicam).

## 2026-08-17 — SQLite via `better-sqlite3` + rebuild manual contra headers do Electron

**Decisão**: persistência usa `better-sqlite3` (API síncrona, mais simples que alternativas assíncronas para o nosso caso — todo acesso já roda fora do caminho crítico, no processo Electron). Schema e módulos em `apps/desktop/electron/src/{db,session}.ts`.
**Problema real encontrado**: `better-sqlite3` é um addon nativo. `pnpm install` compila/baixa o binário contra o **Node.js do sistema** (aqui, NODE_MODULE_VERSION 127), mas o **Electron embute sua própria build do V8/Node** (NODE_MODULE_VERSION 130) — o binário do Node puro não carrega dentro do Electron (`was compiled against a different Node.js version`). A solução padrão da comunidade, `@electron/rebuild`, **não pôde ser instalada**: sua dependência `@electron/node-gyp` é resolvida via git, e o pnpm bloqueia subdependências assim por política (`ERR_PNPM_EXOTIC_SUBDEP`/`blockExoticSubdeps`).
**Solução**: chamar `node-gyp` diretamente com os headers do Electron: `npx node-gyp rebuild --target=<versao-do-electron> --arch=x64 --dist-url=https://electronjs.org/headers`, rodado dentro de `node_modules/better-sqlite3`. Automatizado em `apps/desktop/electron/scripts/rebuild-native.js` (lê a versão do Electron instalada automaticamente), exposto como `pnpm run rebuild-native` dentro de `apps/desktop/electron`.
**Quando rodar de novo**: sempre que `pnpm install` reinstalar o `better-sqlite3` do zero (ex: `node_modules` apagado, lockfile mudou a versão do pacote) ou a versão do Electron for atualizada no `package.json`. Sintoma de esquecer: o app crasha na inicialização com `UnhandledPromiseRejectionWarning: ... NODE_MODULE_VERSION ...` assim que `openDatabase()` é chamado.
**Motivo de não automatizar via `postinstall`**: rodar `node-gyp rebuild` sempre que qualquer `pnpm install` acontece adicionaria minutos a instalações que nem tocaram nesse pacote, e exige toolchain de build (Python + MSVC) presente — mais seguro deixar explícito e documentado do que surpreender uma instalação normal com uma recompilação C++.

## 2026-08-17 — Gravação em thread dedicada (padrão igual ao RTA) + WAV puro, sem roteamento duplo de saída

**Decisão**: `recording.rs` segue exatamente o mesmo padrão do RTA (`analyzer.rs`): um ring buffer sempre alimentado pelo callback de saída do Master (pós-limiter), drenado por uma thread dedicada não-async que só escreve em disco quando `active` está true. Formato: WAV mono 16-bit via `hound` (não MP3/FLAC — resolve a pendência que estava em aberto desde a Etapa 5: WAV já é sem perdas, sem dependência de codec C externo, e suficiente pro MVP; codecs com perda ficam para quando houver pedido real).
**Superado em 2026-08-18** — ver entrada "Saída virtual simultânea (Mic Virtual)" abaixo: o roteamento duplo (Monitor físico + Saída virtual ao mesmo tempo) foi implementado sem precisar resolver o problema de sincronização multi-`cpal`-device descrito abaixo, contornando-o via ring buffer (ver nova entrada).

## 2026-08-18 — Saída virtual simultânea (Mic Virtual): ring buffer em vez de segunda mixagem independente

**Decisão**: adicionado um segundo slot de saída (`__virtual_output__` em `engine.rs`), habilitável/desabilitável via `setVirtualOutputEnabled`/`setVirtualOutputDevice` (IPC) e um botão ON/OFF na UI (`SidePanel.tsx`), rodando **simultaneamente** ao monitor físico. Em vez de abrir um segundo `cpal::Stream` que recalcula a mixagem Master de forma independente (o que reintroduziria o problema de sincronizar dois callbacks de dispositivos com clocks distintos, adiado na entrada anterior), o stream de saída virtual apenas **drena um ring buffer** (`Mixer::virtual_output_producer`, `HeapRb` de 8192 amostras) alimentado pelo próprio callback do stream de monitor logo após o `sum` pós-limiter — o mesmo padrão já usado para RTA e gravação (`rta_producer`/`rec_producer`). O produtor é recriado a cada `SetVirtualOutputEnabled(true)`/troca de dispositivo (par novo de ring buffer) e descartado (`streams.remove("__virtual_output__")` + `virtual_output_producer = None`) ao desabilitar, então religar depois é sempre possível sem precisar reconstruir o stream de monitor.
**Motivo**: como o motor já não faz resample (limitação conhecida — assume mesma sample rate em todos os dispositivos), replicar amostras já calculadas por um ring buffer é suficiente e evita duplicar a leitura dos `consumer`s de entrada por canal (que são single-consumer/SPSC — dois streams não poderiam popar do mesmo ring de canal sem corromper o áudio). Efeito colateral aceito: a saída virtual herda a mesma limitação de sample rate fixa do resto do motor.
**Persistência**: `virtualOutputDeviceId`/`virtualOutputEnabled` entram no mesmo `PersistedSession` do `outputDeviceId` (Scenes/Snapshots/CURRENT_SESSION reaproveitam a estrutura sem mudança de schema).

## 2026-08-17 — Scenes/Snapshots reaproveitam o formato e a lógica do CURRENT_SESSION

**Decisão**: Scene e Snapshot (`apps/desktop/electron/src/scenes.ts`) usam o **mesmo formato de dados** do `CURRENT_SESSION` da Etapa 6 (`{channels[], outputDeviceId, fx}` serializado em `data` como JSON). Isso permitiu extrair `mixerStore.restoreSession()`'s lógica de "recriar canais + reaplicar dsp + aguardar `channelCreated` correlacionado por `deviceName`" para um método genérico `applySessionData(data, {removeExisting?})`, usado por `restoreSession` (na abertura do app, `removeExisting` false pois não há canais ainda), `loadScene` e `loadSnapshot` (com `removeExisting: true`, derrubando os canais atuais antes).
Projeto único: como não existe UI de gerenciamento de múltiplos projetos, `scenes.ts` cria/usa um projeto `"default"` sob demanda (`ensureDefaultProject()`) — a tabela `projects` já existia desde a Etapa 6, só não tinha uso ainda.
**Motivo**: evita duplicar a lógica de "reconstruir a mesa a partir de um JSON salvo" em três lugares (sessão, scene, snapshot) — a diferença entre os três é só *de onde* o JSON vem (SQLite `application_state` vs `scenes` vs `snapshots`) e se os canais atuais devem ser derrubados antes.

---

## 2026-08-18 — Ganho de Master, cancelamento de ruido por IA (RNNoise) e engine sem console proprio

**Ganho de Master**: `Mixer::master_gain_db` (atomic, -96..+12dB), aplicado em `master_mix_thread_main` sobre `dry_sum + wet` antes do limiter -- assim o limiter continua protegendo contra clipping mesmo com o Master "no vermelho". Novo comando IPC `setMasterGain`, evento `masterGainChanged`, campo `masterGainDb` no `Status`. UI: fader vertical no `MasterStrip`, igual ao das channel-strips.

**Cancelamento de ruido por IA**: usa `nnnoiseless` (porte 100% Rust do RNNoise da Xiph, sem dependencia C, MIT/BSD-3, modelo pre-treinado embutido no crate -- nao precisa baixar/empacotar nenhum arquivo de modelo). Rejeitado DeepFilterNet por exigir runtime de inferencia externo (ONNX/tract) e ter mais latencia por lookahead; RNNoise processa em frames fixos de `DenoiseState::FRAME_SIZE` (960 amostras a 48kHz) sem lookahead alem disso. Roda no inicio do pipeline por canal (`engine.rs::create_channel`), antes de gain/HPF/gate/EQ/compressor, sobre o sinal cru pos-downmix-mono. Como o processamento e por frame fixo e o callback de captura entrega blocos de tamanho variavel, o canal acumula amostras cruas ate ter um frame completo antes de liberar para o resto do pipeline -- isso adiciona ate ~20ms de latencia extra, mas so quando habilitado (o resto do pipeline continua amostra-a-amostra quando desabilitado). Herda a mesma limitacao ja documentada de "sem resample" (assume captura a 48kHz). Novo campo `denoise` em `ChannelParams`/`ChannelDspSnapshot`, comando IPC `setDenoise`. UI: botao "NR" no `ChannelStrip`, ao lado de MUTE/SOLO.

**Engine sem janela de console propria**: `audio-engine.exe` e um binario de subsistema console do Windows; quando o Electron nao tem console proprio para herdar (app empacotado, aberto por duplo-clique), o Windows abria uma janela de terminal soo para ele. Corrigido em `main.ts::startEngineProcess` com `windowsHide: true` no `spawn`, trocando `stdio: "inherit"` por pipes (`stdout`/`stderr` encanados de volta pro `console.log` do Electron, prefixados `[audio-engine]`) -- preserva os logs em dev sem depender de um console herdado.

## 2026-08-18 — Latência do monitor: chunk da thread de mixagem reduzido de ~10ms para ~1.3ms

**Decisão**: `master_mix_thread_main` (`engine.rs`) reduziu `CHUNK` de 480 amostras (~10ms a 48kHz) para 64 (~1.3ms). Esse valor tinha sido escolhido meio arbitrariamente quando a thread foi criada (entrada "Saída virtual simultânea" acima) e o usuário sentiu esse delay extra no monitor (percebido como ~80ms ou mais entre falar e ouvir no retorno). Como o clock agora é de software (`Instant`/`sleep`+spin) em vez do callback de hardware, um `CHUNK` menor exige `sleep()` de duração sub-milissegundo, que o Windows só cumpre com precisão se a resolução do timer do processo for elevada — por isso a thread agora chama `timeBeginPeriod(1)` (FFI direto pra `winmm.dll`, sem nova dependência) uma vez no início, nunca revertida (o processo do engine é dedicado e vive até o app fechar).

**Medido nesta máquina** (via `Get-Process audio-engine | TotalProcessorTime`, janela de 10s): o uso de CPU da thread de mixagem é ~20-23% de um núcleo, e **esse número não muda** entre `CHUNK` 64, 128 ou o valor original 480 — ou seja, reduzir o chunk melhorou a latência sem custo de CPU adicional. O custo real é dominado pelo processamento de Reverb/Delay/Chorus rodando incondicionalmente a cada amostra (mesmo com todos os sends em 0%) — **achado à parte, não corrigido agora**: dá pra pular o processamento desses 3 buses quando nenhum canal está enviando sinal pra eles (soma dos sends = 0), economizando boa parte desses ~20% de CPU; fica registrado aqui pra uma sessão futura, não pedido explicitamente ainda.

**Atualização — buffer de hardware menor implementado** (mesmo dia, usuário ainda sentiu delay após a redução do `CHUNK` acima): `low_latency_config()` (`engine.rs`) deriva o `StreamConfig` a partir do config padrão do dispositivo, mas troca `BufferSize::Default` por `BufferSize::Fixed(256)` (~5.3ms a 48kHz) **clampado ao range que o próprio dispositivo anuncia suportar** (`SupportedBufferSize::Range`); se o dispositivo não informar range (`Unknown`), cai no Default sem forçar nada — não há tentativa de reabrir o stream com fallback em runtime (mantém o código simples; se `Fixed` falhar mesmo dentro do range anunciado, o erro já propaga pelo caminho normal de `CreateChannel`/`SetOutputDevice`). Aplicado tanto em `create_channel` (captura) quanto em `open_relay_stream` (monitor e saída virtual). Log de diagnóstico (`println!` com o buffer efetivamente escolhido por dispositivo) adicionado pra facilitar depuração futura.

**Testado nesta máquina**: todos os dispositivos presentes (fone de saída, 2 microfones diferentes, e até o CABLE In do VB-CABLE) aceitaram `Fixed(256)` sem erro — nenhum caiu no fallback `Unknown`/Default. Combinado com o `CHUNK` de 64 amostras e o `timeBeginPeriod(1)` da entrada anterior, a latência total estimada de arquitetura+hardware cai de ~30-50ms pra faixa de ~12-15ms (5.3ms entrada + 1.3ms mixagem + 5.3ms saída) — estimativa, não medição direta com instrumentação de loopback.

**Ainda não implementado** (documentado pra não redescobrir do zero, caso 256 amostras não seja suficiente): modo exclusivo do WASAPI, que corta a latência de hardware pra poucos ms mas bloqueia o dispositivo pra qualquer outro programa enquanto em uso — trade-off grande demais pra ligar sem uma opção explícita na interface avisando o usuário.

## Pendências a decidir (ainda em aberto)

- Nenhuma pendência tecnica em aberto no momento — todas as levantadas ate a Etapa 7 foram decididas (ver entradas acima). Novas pendencias surgem conforme a Etapa 8 avança.
