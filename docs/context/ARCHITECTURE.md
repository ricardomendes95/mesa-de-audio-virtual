# Arquitetura Vigente

> Requisitos completos: `../requisitos/index.md`. Este documento descreve as decisões *de implementação* já fechadas.

## Como rodar em dev

```
pnpm install          # uma vez (ou quando dependências mudarem)
pnpm run dev           # na raiz do repo — sobe tudo junto
```

`pnpm run dev` builda o `audio-engine` (cargo), sobe o Next.js (`next dev`), compila o Electron em watch (`tsc --watch`) e abre a janela do app assim que o Next e o build do Electron estiverem prontos (via `concurrently` + `wait-on`, script raiz em `package.json`). Se o `better-sqlite3` parar de carregar no Electron após um `pnpm install` do zero (erro de `NODE_MODULE_VERSION`), rodar `pnpm run rebuild-native` dentro de `apps/desktop/electron` (ver `DECISIONS.md`).

**Importante no Windows**: Ctrl+C no `pnpm run dev` **não mata de forma confiável** os processos filhos (Electron costuma sobreviver, junto com processos `node` do Next.js). Depois de interromper, rode `pnpm run stop` (na raiz) para encerrar tudo antes de rodar `pnpm run dev` de novo — senão a porta do IPC (47812) ou do Next (3000) pode ficar presa em `TIME_WAIT`/em uso por um processo órfão. `pnpm run stop` só mata processos `node` cuja linha de comando referencia este projeto (não afeta outros apps Node do usuário).

## Visão geral

```text
Electron + Next.js/React (UI)
        │  IPC (comandos, config, telemetria — nunca áudio bruto)
        ▼
Audio Engine em Rust (processo separado)
        │  WASAPI via CPAL
        ▼
Dispositivos de áudio do Windows (entradas físicas, saída física,
dispositivo virtual externo tipo VB-CABLE)

Electron ──── SQLite local (persistência, fora do caminho crítico de áudio)
```

## Por que processo separado em Rust (não addon nativo Node)

- O processamento de áudio em tempo real não pode depender do event loop do Node/Electron.
- Isolamento de crashes: um pânico no motor de áudio não derruba a UI.
- Rust dá controle fino de memória/latência sem GC, essencial para o caminho crítico (captura → DSP → mixagem → saída) rodar sem xruns.
- CPAL abstrai WASAPI no Windows hoje, com espaço para ASIO no futuro.

## Regra inegociável do caminho crítico de áudio

O callback/thread de processamento de áudio **nunca**:
- acessa SQLite;
- faz chamadas IPC bloqueantes;
- faz I/O de arquivo síncrono;
- espera rede;
- aloca memória desnecessariamente.

Pipeline por canal (seção 30 do doc de requisitos):
`Input → Gain → HPF → Noise Gate → EQ 4 bandas → Compressor → FX Sends → Pan → Fader → Master Bus`
Depois: `Master Bus → Master EQ → Master Compressor → Limiter → {Monitor, Recorder, Virtual Mic}`.

## Camadas e responsabilidades

| Camada | Responsabilidade |
|---|---|
| Next.js/React | Interface da mesa (faders, EQ, gate, FX, telas de config) |
| Electron (main) | App desktop, ponte IPC entre renderer e Audio Engine, integração SQLite |
| Audio Engine (Rust) | Captura, DSP, mixagem, roteamento, RTA, gravação, saída |
| SQLite | Projects, Scenes, Snapshots, `application_state` (última sessão) |

Estado em memória (Zustand, no renderer) reflete mudanças imediatas da UI; o Audio Engine mantém seu próprio estado interno otimizado para processamento; o SQLite é atualizado via auto-save com debounce (nunca no caminho crítico).

## IPC Rust ↔ Electron

Fechado na Etapa 2: WebSocket local em `ws://127.0.0.1:47812`, mensagens JSON tageadas por `type` (camelCase). Não é request/response estrito — eventos de telemetria (`meters`, a cada 100ms) podem chegar intercalados; o cliente correlaciona por `type`. Lista completa de comandos/eventos em `DECISIONS.md` (entrada 2026-08-17 "Protocolo IPC fechado"). Escopo: comandos e telemetria — nunca o stream de áudio em si.

No lado Rust, como `cpal::Stream` não é `Send` no Windows, o motor usa duas camadas: um `Mixer` (Send+Sync, sem Streams) acessível direto pelo IPC assíncrono, e uma thread dedicada não-async dona de todos os `cpal::Device`/`Stream`, comandada via `std::sync::mpsc` + `tokio::sync::oneshot`. Detalhes e o motivo em `DECISIONS.md` (entrada "Arquitetura de threads do Audio Engine").

No lado Electron, `main.ts` sobe o `audio-engine.exe` como child process, conecta nele via `ws` (biblioteca npm), e faz a ponte para o renderer com `ipcMain.handle`/`contextBridge` (preload) — o renderer nunca acessa Node ou o WebSocket diretamente (`contextIsolation: true`, `nodeIntegration: false`).

## Referência visual da UI

O layout da interface (visão geral de canais, tela de canal focado com abas EQ/DYN/FX Sends/Aux Sends, tela de Scenes/Snapshots, Settings, Player/Recorder) segue o observado na demo navegável da Soundcraft Ui16 (<https://www.soundcraft.com/ui-demo/mixer.html>), não apenas o layout textual do doc de requisitos. Observações completas em `DECISIONS.md` (entrada 2026-08-17 "Referência visual obrigatória"). Consultar antes de implementar qualquer tela da Etapa 3 em diante.

## Estrutura de pastas

```text
mesa-audio-virtual/
├── docs/{requisitos,context}/
├── apps/desktop/
│   ├── electron/        pacote pnpm "@mesa/electron" — main.ts, preload.ts (compilados via tsc)
│   └── renderer/        pacote pnpm "@mesa/renderer" — Next.js (app router) + Zustand
├── audio-engine/         crate Rust — processo separado (não é pacote pnpm)
│   └── src/{device.rs, engine.rs, ipc.rs, main.rs}
├── packages/{shared-types,ui}/     ainda não criados (reservados para quando houver tipos/UI a compartilhar entre apps)
├── pnpm-workspace.yaml
└── package.json
```

Nota: a estrutura de `audio-engine/src/` planejada na seção 29 do doc de requisitos (submódulos `device/`, `engine/`, `mixer/`, `dsp/`, `effects/`, `analyzer/`, `recording/`, `ipc/`) foi simplificada para arquivos únicos (`device.rs`, `engine.rs`, `ipc.rs`) enquanto o escopo de cada um é pequeno; a divisão em submódulos com pastas deve voltar a partir da Etapa 4 (quando `engine.rs` ganhar DSP/mixer/effects/analyzer) para não virar um arquivo gigante.

## Stack

- **UI**: Electron, Next.js, React, TypeScript, Zustand, Tailwind (a confirmar na Etapa 3).
- **Audio Engine**: Rust, CPAL (WASAPI), DSP próprio, FFT para RTA (biblioteca a definir na Etapa 5).
- **Persistência**: SQLite local (via crate/lib a definir na Etapa 6 — candidata: `better-sqlite3` no lado Electron, já que o SQLite fica fora do processo de áudio).
- **Monorepo**: pnpm workspaces.
- **MVP de saída virtual**: dispositivo externo já instalado (ex: VB-CABLE), não driver próprio.

## O que NÃO fazer (decisões explícitas do usuário)

- Não simular/mockar o motor de áudio — a validação é sempre com captura e saída reais no Windows.
- Não implementar driver de áudio virtual próprio no MVP.
- Não colocar SQLite ou qualquer I/O bloqueante no caminho crítico de áudio.
