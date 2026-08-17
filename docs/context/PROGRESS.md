# Progresso do Projeto

Status por etapa (ver plano completo no histórico de conversa / `ARCHITECTURE.md` para detalhes de cada uma). Atualizar sempre que uma etapa avançar.

- [x] **Etapa 0 — Fundação do repositório e pasta de contexto**: git inicializado, estrutura de pastas criada, monorepo pnpm configurado, pasta `docs/context/` criada.
- [x] **Etapa 1 — PoC do Audio Engine (Rust)**: crate `audio-engine` criado com CPAL. Lista dispositivos de entrada, captura do microfone padrão, aplica gain (dB) e mute em tempo real via comandos de stdin, calcula peak e mostra VU meter, envia para a saída física padrão. Testado nesta máquina: detectou 7 dispositivos de entrada reais e o VU meter reagiu a som ambiente sem erros. Limitações conhecidas (aceitas para o PoC, a resolver nas próximas etapas): só suporta amostras F32; não faz resample se entrada/saída tiverem sample rates diferentes; downmix/upmix de canais é uma média/duplicação simples; buffer de ~200ms (ainda não otimizado para baixa latência); sem IPC ainda (controle via stdin).
- [x] **Etapa 2 — IPC Rust ↔ Electron**: protocolo fechado (ver `DECISIONS.md`) — WebSocket local em `ws://127.0.0.1:47812`, mensagens JSON tageadas por `type`, campos em camelCase. Motor Rust reescrito com arquitetura de duas camadas por causa de `cpal::Stream` não ser `Send` no Windows: `Mixer` (Mutex/atomics, Send+Sync, acessado direto pelo IPC assíncrono para gain/mute/list/meters) + thread de áudio dedicada não-async (única a criar/derrubar `cpal::Stream`s, dona de tudo relacionado a COM/WASAPI) que recebe `AudioCommand`s (createChannel/removeChannel/setOutputDevice) via `std::sync::mpsc` e responde por `oneshot`. Electron `main.ts` sobe o `audio-engine.exe` como child process, conecta via `ws`, e faz ponte para o renderer com `ipcMain`/`contextBridge` (nunca `nodeIntegration`). Testado ponta a ponta: listInputDevices, createChannel, setGain, meters em tempo real — tudo confirmado via cliente WebSocket bruto antes de integrar a UI.
- [x] **Etapa 3 — Mixer básico (Rust) + Interface mínima**: parcialmente completa. Rust: múltiplos canais dinâmicos (create/remove via IPC), cada um com gain+mute próprios, Master Bus somando todos os canais com clamp simples (sem limiter ainda). Interface (Next.js/React + Zustand, `apps/desktop/renderer`): sidebar com lista de dispositivos de entrada reais + botão para criar canal, seletor de saída ("Ouvir Saída", aplica na hora), grid de channel-strips (fader vertical, VU meter, MUTE, nome, remover) e strip de Master com VU meter — testado visualmente rodando Electron+Next dev+Audio Engine juntos nesta máquina (screenshot confirmando: 7 microfones reais listados, saída "LG HDR WFHD..." selecionada, engine conectado). **Pendente dentro da Etapa 3** (não bloqueia as próximas etapas, mas falta): Pan (só existe gain/fader combinado, sem pan separado), Solo (não implementado no backend), nomes de canal editáveis, cores/identificação visual por canal (a demo Ui16 usa cores distintas por canal — ver `DECISIONS.md`), sub grupos/view groups/mute groups da barra lateral observados na demo.
- [ ] **Etapa 4 — DSP por canal (HPF, EQ, Gate, Compressor, Limiter)**: não iniciada.
- [ ] **Etapa 5 — Efeitos (Reverb/Delay/Chorus) e RTA**: não iniciada.
- [ ] **Etapa 6 — Persistência (SQLite)**: não iniciada.
- [ ] **Etapa 7 — Gravação e saída virtual**: não iniciada.
- [ ] **Etapa 8 — Scenes, Snapshots e polimento**: não iniciada.

## Notas de ambiente (desta máquina)

- Rust instalado via `winget install Rustlang.Rustup` em 2026-08-17 (cargo 1.97.1).
- pnpm habilitado via `corepack enable` + `corepack prepare pnpm@latest --activate` (11.22.0).
- Node.js já estava disponível (v22.22.3).
