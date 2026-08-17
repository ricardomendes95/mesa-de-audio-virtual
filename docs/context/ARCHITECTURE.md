# Arquitetura Vigente

> Requisitos completos: `../requisitos/index.md`. Este documento descreve as decisões *de implementação* já fechadas.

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

Status: **a definir na Etapa 2** (protocolo candidato: WebSocket local em loopback, mensagens JSON). Ver `DECISIONS.md` quando fechado. Escopo do IPC: comandos (listDevices, setGain, setMute, setEq, ...) e telemetria (meters, RTA, status de dispositivo) — nunca o stream de áudio em si.

## Referência visual da UI

O layout da interface (visão geral de canais, tela de canal focado com abas EQ/DYN/FX Sends/Aux Sends, tela de Scenes/Snapshots, Settings, Player/Recorder) segue o observado na demo navegável da Soundcraft Ui16 (<https://www.soundcraft.com/ui-demo/mixer.html>), não apenas o layout textual do doc de requisitos. Observações completas em `DECISIONS.md` (entrada 2026-08-17 "Referência visual obrigatória"). Consultar antes de implementar qualquer tela da Etapa 3 em diante.

## Estrutura de pastas

```text
mesa-audio-virtual/
├── docs/{requisitos,context}/
├── apps/desktop/{electron,renderer}/
├── audio-engine/                 crate Rust — processo separado (não é pacote pnpm)
│   └── src/{device,engine,mixer,dsp,effects,analyzer,recording,ipc}/
├── packages/{shared-types,ui}/
├── pnpm-workspace.yaml
└── package.json
```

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
