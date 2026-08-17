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

---

## Pendências a decidir (ainda em aberto)

- Protocolo exato de IPC Rust ↔ Electron (candidato: WebSocket local em loopback, JSON). Decidir na Etapa 2.
- Biblioteca de FFT para RTA. Decidir na Etapa 5.
- Biblioteca de acesso a SQLite no lado Electron (candidata: `better-sqlite3`). Decidir na Etapa 6.
- Formato/encoder de gravação além de WAV (MP3/FLAC). Decidir na Etapa 7.
