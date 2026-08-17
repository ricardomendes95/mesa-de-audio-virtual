# Progresso do Projeto

Status por etapa (ver plano completo no histórico de conversa / `ARCHITECTURE.md` para detalhes de cada uma). Atualizar sempre que uma etapa avançar.

- [x] **Etapa 0 — Fundação do repositório e pasta de contexto**: git inicializado, estrutura de pastas criada, monorepo pnpm configurado, pasta `docs/context/` criada.
- [x] **Etapa 1 — PoC do Audio Engine (Rust)**: crate `audio-engine` criado com CPAL. Lista dispositivos de entrada, captura do microfone padrão, aplica gain (dB) e mute em tempo real via comandos de stdin, calcula peak e mostra VU meter, envia para a saída física padrão. Testado nesta máquina: detectou 7 dispositivos de entrada reais e o VU meter reagiu a som ambiente sem erros. Limitações conhecidas (aceitas para o PoC, a resolver nas próximas etapas): só suporta amostras F32; não faz resample se entrada/saída tiverem sample rates diferentes; downmix/upmix de canais é uma média/duplicação simples; buffer de ~200ms (ainda não otimizado para baixa latência); sem IPC ainda (controle via stdin).
- [ ] **Etapa 2 — IPC Rust ↔ Electron**: não iniciada.
- [ ] **Etapa 3 — Mixer básico (Rust) + Interface mínima**: não iniciada.
- [ ] **Etapa 4 — DSP por canal (HPF, EQ, Gate, Compressor, Limiter)**: não iniciada.
- [ ] **Etapa 5 — Efeitos (Reverb/Delay/Chorus) e RTA**: não iniciada.
- [ ] **Etapa 6 — Persistência (SQLite)**: não iniciada.
- [ ] **Etapa 7 — Gravação e saída virtual**: não iniciada.
- [ ] **Etapa 8 — Scenes, Snapshots e polimento**: não iniciada.

## Notas de ambiente (desta máquina)

- Rust instalado via `winget install Rustlang.Rustup` em 2026-08-17 (cargo 1.97.1).
- pnpm habilitado via `corepack enable` + `corepack prepare pnpm@latest --activate` (11.22.0).
- Node.js já estava disponível (v22.22.3).
