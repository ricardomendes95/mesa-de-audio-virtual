# Documento de Requisitos — Mesa de Áudio Virtual para Windows

## 1. Visão Geral do Projeto

Desenvolver uma aplicação desktop para Windows que funcione como uma **mesa de som digital virtual**, inspirada na experiência visual e operacional da Soundcraft Ui16.

A aplicação deverá detectar automaticamente os dispositivos de entrada de áudio disponíveis no computador, como:

- Microfones USB;
- Microfones conectados à placa de áudio;
- Interfaces de áudio USB;
- Entradas de linha;
- Canais disponibilizados por dispositivos de áudio multicanal.

Cada entrada detectada deverá poder ser utilizada como um **canal independente da mesa virtual**.

O usuário poderá processar individualmente cada canal com recursos típicos de uma mesa digital profissional, incluindo:

- Controle de ganho;
- Equalização paramétrica;
- Gate;
- Compressor;
- Mute;
- Volume;
- Medidores de áudio;
- RTA;
- Envio para efeitos;
- Reverb;
- Delay;
- Chorus;
- Mixagem de todos os canais;
- Monitoramento da saída;
- Gravação da saída final.

Após o processamento, todos os canais deverão ser combinados em um **Master Output**, cuja saída poderá ser enviada para um **dispositivo de áudio virtual**, permitindo que outros programas do Windows enxerguem o áudio processado como se fosse um microfone.

Exemplo:

```text
Microfone USB 1 ─┐
Microfone USB 2 ─┼──> Mesa Virtual ──> Processamento ──> Master
Interface USB ───┤                                      │
Microfone 4 ─────┘                                      ├──> Alto-falantes/Fone
                                                       │
                                                       ├──> Gravação
                                                       │
                                                       └──> Microfone Virtual
                                                              ↓
                                                       Discord / OBS / Zoom /
                                                       Teams / Jogos / etc.
```

A inspiração funcional será a [Soundcraft Ui16](https://www.soundcraft.com/pt/products/ui16?utm_source=chatgpt.com), que possui EQ paramétrico de 4 bandas, gate, compressor, RTA e processadores dedicados de Reverb, Delay e Chorus.

---

# 2. Objetivo Principal

Criar uma **mesa de som digital baseada em software**, permitindo transformar qualquer computador Windows em um mixer de áudio.

O sistema deverá permitir:

1. Detectar automaticamente os dispositivos de entrada;
2. Transformar cada dispositivo ou canal físico em um canal da mesa;
3. Processar individualmente cada entrada;
4. Misturar todos os canais;
5. Aplicar processamento global à saída;
6. Ouvir a saída em um dispositivo físico;
7. Disponibilizar o resultado como um microfone virtual;
8. Gravar o áudio final;
9. Mutar, ajustar e controlar os canais em tempo real.

---

# 3. Arquitetura Recomendada

## 3.1 Decisão arquitetural

O projeto **não deverá depender exclusivamente do Next.js executando no navegador**.

Embora APIs web como `getUserMedia` possam enumerar e acessar dispositivos de áudio, uma aplicação web isolada não é a arquitetura ideal para:

- Baixa latência;
- Processamento contínuo profissional;
- Integração profunda com Windows;
- Controle de drivers;
- Dispositivo de saída virtual;
- Gerenciamento robusto de múltiplos dispositivos;
- Funcionamento independente do navegador.

A arquitetura recomendada será:

```text
┌─────────────────────────────────────────────┐
│                 ELECTRON                    │
│                                              │
│   ┌──────────────────────────────────────┐  │
│   │           NEXT.JS / REACT            │  │
│   │                                      │  │
│   │  Interface da Mesa                   │  │
│   │  - Canais                            │  │
│   │  - Faders                            │  │
│   │  - EQ                                │  │
│   │  - RTA                               │  │
│   │  - FX                                │  │
│   │  - Configurações                     │  │
│   └──────────────────────────────────────┘  │
│                     │                        │
│                     ▼                        │
│   ┌──────────────────────────────────────┐  │
│   │            AUDIO ENGINE              │  │
│   │                                      │  │
│   │  Captura                             │  │
│   │  DSP                                 │  │
│   │  Mixagem                             │  │
│   │  Monitoramento                       │  │
│   │  Gravação                            │  │
│   └──────────────────────────────────────┘  │
│                     │                        │
└─────────────────────┼────────────────────────┘
                      │
          ┌───────────┴────────────┐
          ▼                        ▼
   Saída Física            Dispositivo Virtual
   Fone / Caixa             "Virtual Microphone"
```

O Electron será responsável por encapsular a aplicação como software Windows e fornecer a camada desktop. O Electron também possui APIs de captura e integração de mídia, embora o motor principal de processamento de múltiplos canais deva ser projetado especificamente para áudio em tempo real.

---

# 4. Tecnologias

## Referência visual obrigatória da interface

A interface da mesa **deve ser construída tomando como referência de layout a demo oficial navegável da Soundcraft Ui16**:

<https://www.soundcraft.com/ui-demo/mixer.html>

Antes de implementar cada tela (mesa de canais, EQ, gate, compressor, FX, RTA, master), a IA responsável deve navegar essa demo (via browser automation, quando disponível) ou receber prints do usuário, e usar o que for observado — disposição dos controles, hierarquia visual, agrupamento de canais, cores, comportamento dos faders e knobs — como base do layout, adaptando ao necessário para os recursos deste projeto. Ver `docs/context/DECISIONS.md` para o registro de decisões visuais já observadas nessa demo.

## Interface

- Next.js;
- React;
- TypeScript;
- Electron;
- Tailwind CSS ou Styled Components;
- Zustand ou outra solução leve de gerenciamento de estado.

## Motor de áudio

A arquitetura deverá permitir uma camada de áudio desacoplada da interface.

Sugestão:

```text
UI
 ↓
Audio Store / Commands
 ↓
IPC
 ↓
Audio Engine
 ↓
Audio Devices / DSP / Mixer
```

O motor deverá ser responsável por:

- Abrir dispositivos;
- Ler buffers de áudio;
- Processar DSP;
- Aplicar efeitos;
- Misturar canais;
- Enviar para dispositivos de saída;
- Gravar.

### Importante

A interface React **não deverá ser responsável pelo processamento de áudio pesado**.

O processamento deverá ocorrer em uma camada dedicada.

---

# 5. Requisito Funcional — Detecção de Dispositivos

## RF-01 — Detectar dispositivos automaticamente

Ao iniciar o programa, o sistema deverá detectar todos os dispositivos de entrada disponíveis.

Exemplo:

```text
🎙 Microfone USB HyperX
🎙 Microfone Logitech
🎙 Microfone Realtek
🎛 Focusrite Scarlett Input 1
🎛 Focusrite Scarlett Input 2
🎙 Microfone Bluetooth
```

Cada dispositivo deverá possuir:

```ts
interface AudioInputDevice {
  id: string;
  name: string;
  type: "microphone" | "line" | "interface";
  channels: number;
  sampleRate?: number;
  isConnected: boolean;
}
```

---

## RF-02 — Atualização dinâmica

O sistema deverá detectar quando:

- Um microfone for conectado;
- Um microfone for removido;
- Uma interface USB for conectada;
- Um dispositivo mudar de configuração.

A interface deverá atualizar sem exigir reinicialização completa do programa.

---

# 6. Sistema de Canais

Cada entrada deverá gerar um canal virtual.

Exemplo:

```text
┌──────────────┐
│ MIC 1        │
│ HyperX       │
│              │
│ GAIN         │
│ EQ           │
│ GATE         │
│ COMP         │
│ FX SEND      │
│              │
│ MUTE         │
│ SOLO         │
│              │
│ VOLUME       │
└──────────────┘
```

Cada canal deverá possuir:

- Nome editável;
- Cor ou identificação visual;
- Dispositivo associado;
- Gain;
- Pan;
- Volume;
- Mute;
- Solo;
- Medidor de volume;
- Equalizador;
- Gate;
- Compressor;
- Sends para efeitos.

---

# 7. Controle de Gain

## RF-03 — Ganho individual

Cada canal deverá permitir ajuste de ganho.

Faixa inicial sugerida:

```text
-∞ dB até +24 dB
```

A interface deverá mostrar:

- Valor numérico;
- Controle deslizante;
- Indicador visual;
- Estado de clipping.

Exemplo:

```text
GAIN

-10 dB ───────●──────── +24 dB
```

Caso seja possível controlar ganho físico do dispositivo, isso poderá ser implementado como recurso avançado.

Caso contrário, o ganho será aplicado digitalmente no motor DSP.

---

# 8. Equalizador Paramétrico de 4 Bandas

## RF-04 — EQ por canal

Cada canal deverá possuir um equalizador paramétrico de 4 bandas.

Modelo:

```text
LOW
LOW MID
HIGH MID
HIGH
```

Cada banda deverá permitir:

- Frequência;
- Ganho;
- Q / largura de banda;
- Ativar/desativar.

Exemplo:

```text
LOW

Frequency: 120 Hz
Gain: +3 dB
Q: 1.2


LOW MID

Frequency: 500 Hz
Gain: -4 dB
Q: 2.0


HIGH MID

Frequency: 2.5 kHz
Gain: +2 dB
Q: 1.5


HIGH

Frequency: 10 kHz
Gain: +4 dB
Q: 1.0
```

A Soundcraft Ui16 utiliza EQ paramétrico de 4 bandas nos canais de entrada, servindo como referência funcional para este projeto.

---

# 9. Filtro Passa-Alta

## RF-05 — High Pass Filter

Cada canal deverá possuir filtro passa-alta.

Exemplo:

```text
HPF

OFF

20 Hz ─────────────── 300 Hz
```

O objetivo será reduzir:

- Ruídos graves;
- Vibrações;
- Sons de mesa;
- Batidas;
- Ruídos de ventiladores;
- Frequências indesejadas.

---

# 10. RTA — Real Time Analyzer

## RF-06 — Analisador em tempo real

Cada canal deverá possuir visualização opcional do espectro de frequências.

O sistema deverá analisar o áudio em tempo real utilizando FFT.

Exemplo visual:

```text
│
│      ██
│   ███████
│ ███████████
│██████████████
└────────────────────────────
 20  100  1k  5k  10k  20k Hz
```

O RTA deverá estar disponível para:

- Canal individual;
- Master;
- Saída de monitoramento.

A Ui16 também utiliza RTA nas entradas e saídas, e a documentação descreve o recurso como uma visualização espectral em tempo real do sinal recebido.

---

# 11. Noise Gate

## RF-07 — Gate por canal

Cada canal deverá possuir um Noise Gate.

Parâmetros:

```text
THRESHOLD
ATTACK
HOLD
RELEASE
RANGE
```

Exemplo:

```text
Threshold: -45 dB
Attack: 5 ms
Hold: 100 ms
Release: 250 ms
Range: -80 dB
```

Funcionamento:

```text
Som abaixo do Threshold
        ↓
Gate fechado
        ↓
Ruído reduzido

Som acima do Threshold
        ↓
Gate abre
        ↓
Voz passa normalmente
```

O gate será útil principalmente para:

- Reduzir ruído ambiente;
- Reduzir teclado;
- Reduzir ventiladores;
- Isolar microfones;
- Melhorar transmissões.

---

# 12. Compressor

## RF-08 — Compressor por canal

Cada canal deverá possuir compressor opcional.

Parâmetros:

- Threshold;
- Ratio;
- Attack;
- Release;
- Makeup Gain.

Exemplo:

```text
Threshold: -18 dB
Ratio: 3:1
Attack: 10 ms
Release: 150 ms
Makeup: +3 dB
```

---

# 13. Sistema de Efeitos

## RF-09 — Processadores de efeitos

A aplicação deverá possuir inicialmente três máquinas de efeitos:

### FX 1 — Reverb

Parâmetros:

- Room Size;
- Pre Delay;
- Decay;
- Damping;
- Wet/Dry.

### FX 2 — Delay

Parâmetros:

- Time;
- Feedback;
- Mix;
- Low Cut;
- High Cut.

### FX 3 — Chorus

Parâmetros:

- Rate;
- Depth;
- Mix.

Cada canal poderá enviar uma quantidade independente para cada efeito.

Exemplo:

```text
MIC 1

REVERB SEND: 35%
DELAY SEND: 0%
CHORUS SEND: 10%
```

Os efeitos serão processados em buses compartilhados, semelhante ao conceito de processadores dedicados utilizado na Ui16.

---

# 14. Mute

## RF-10 — Mutar canais

Cada canal deverá possuir botão:

```text
[MUTE]
```

Quando ativado:

- O áudio do canal não deverá chegar ao Master;
- O processamento poderá continuar internamente ou ser suspenso conforme otimização;
- O canal deverá ficar visualmente identificado como mutado.

Também deverá existir:

```text
MUTE ALL
```

E futuramente:

```text
MUTE GROUPS
```

Exemplo:

```text
Grupo Vozes

MIC 1
MIC 2
MIC 3

[MUTAR GRUPO]
```

---

# 15. Solo

## RF-11 — Solo

Cada canal deverá possuir função SOLO.

Quando ativado:

```text
Todos os outros canais
        ↓
Silenciados no monitor

Canal em SOLO
        ↓
Enviado para audição
```

O SOLO deverá afetar apenas a monitoração local e não necessariamente a saída virtual final.

---

# 16. Fader de Volume

## RF-12 — Volume individual

Cada canal deverá possuir um fader vertical.

Exemplo:

```text
      +10
       │
       │
       ●
       │
───────0 dB───────
       │
       │
      -∞
```

O fader deverá trabalhar em escala de dB.

---

# 17. Medidor de Volume

## RF-13 — VU Meter

Cada canal deverá possuir medidor de volume em tempo real.

Faixas:

```text
GREEN
YELLOW
RED
```

Quando o áudio atingir clipping:

```text
CLIP
```

O Master também deverá possuir medidores independentes:

```text
MASTER L
MASTER R
```

---

# 18. Master Output

## RF-14 — Canal Master

Todos os canais deverão ser enviados para um Master Bus.

Fluxo:

```text
MIC 1 ──┐
MIC 2 ──┤
MIC 3 ──┼──> MASTER BUS
MIC 4 ──┤
FX 1 ───┤
FX 2 ───┤
FX 3 ───┘
```

O Master deverá possuir:

- Volume;
- Mute;
- EQ opcional;
- Compressor/Limiter;
- Medidor;
- RTA.

---

# 19. Botão "Ouvir Saída"

## RF-15 — Monitoramento

Deverá existir um botão:

```text
🎧 OUVIR SAÍDA
```

Quando ativado, o usuário poderá selecionar um dispositivo físico.

Exemplo:

```text
Dispositivo de Monitoramento:

○ Alto-falantes Realtek
○ Headset HyperX
○ Fone Bluetooth
○ Interface Focusrite
```

Fluxo:

```text
MASTER
   ↓
Monitor Output
   ↓
FONE / CAIXA DE SOM
```

O usuário deverá poder ligar e desligar rapidamente o monitoramento.

### Proteção contra feedback

O sistema deverá identificar situações potencialmente perigosas, como:

```text
Microfone
    ↓
Mesa Virtual
    ↓
Alto-falante
    ↓
Microfone novamente
```

Nesses casos, deverá ser exibido alerta de possível feedback.

---

# 20. Microfone Virtual

## RF-16 — Saída como dispositivo de microfone

Este é um dos principais requisitos do sistema.

A saída processada deverá aparecer para outros programas como:

```text
Virtual Mixer Microphone
```

Exemplo no Discord:

```text
Input Device:

🎙 Virtual Mixer Microphone
```

Fluxo:

```text
MIC 1
MIC 2
MIC 3
   ↓
PROCESSAMENTO
   ↓
MASTER MIX
   ↓
VIRTUAL MICROPHONE
   ↓
Discord
OBS
Zoom
Teams
Google Meet
Jogos
```

## Implementação

O projeto deverá suportar inicialmente duas estratégias.

### Estratégia A — Driver virtual externo

Permitir que o usuário selecione um dispositivo virtual já instalado no Windows.

Um exemplo é o [VB-CABLE da VB-Audio](https://vb-audio.com/Cable/index.htm?utm_source=chatgpt.com), que cria um dispositivo virtual de áudio e encaminha o áudio entre aplicações. A documentação informa compatibilidade com interfaces de áudio do Windows, incluindo WASAPI, entre outras.

Fluxo:

```text
Aplicação
    ↓
CABLE Input
    ↓
VB-CABLE
    ↓
CABLE Output
    ↓
Discord / OBS
```

### Estratégia B — Driver próprio

Como evolução futura, desenvolver:

```text
Virtual Mixer Audio Driver
```

O driver criaria nativamente:

```text
Virtual Mixer Microphone
```

No Windows.

Essa funcionalidade é significativamente mais complexa e deverá ser tratada como módulo separado do MVP.

---

# 21. Gravação

## RF-17 — Gravador Master

O usuário deverá poder gravar a saída final.

Botões:

```text
● REC
■ STOP
Ⅱ PAUSE
```

Configurações:

```text
Formato:
○ WAV
○ MP3
○ FLAC

Sample Rate:
○ 44.1 kHz
○ 48 kHz

Bit Depth:
○ 16-bit
○ 24-bit
```

Durante a gravação:

```text
🔴 REC 00:14:35
```

Arquivos deverão ser organizados:

```text
Recordings/

2026-08-17_14-35-20.wav
2026-08-17_15-42-10.wav
```

---

# 22. Interface Principal

A interface deverá seguir o conceito visual de uma mesa digital.

Estrutura:

```text
┌──────────────────────────────────────────────────────────────┐
│ MENU   DEVICES   EFFECTS   RECORDINGS   SETTINGS             │
├──────────────────────────────────────────────────────────────┤
│                                                              │
│ MIC 1    MIC 2    MIC 3    MIC 4    FX 1      MASTER         │
│                                                              │
│ [GAIN]   [GAIN]   [GAIN]   [GAIN]   REVERB     [EQ]          │
│                                                              │
│ [EQ]     [EQ]     [EQ]     [EQ]     DELAY      [COMP]        │
│                                                              │
│ [GATE]   [GATE]   [GATE]   [GATE]   CHORUS     [LIMITER]     │
│                                                              │
│ ████     ████     ████     ████                █████         │
│ ████     ████     ████     ████                █████         │
│                                                              │
│ [MUTE]   [MUTE]   [MUTE]   [MUTE]              [MUTE]        │
│                                                              │
│   │        │        │        │                  │            │
│   ●        ●        ●        ●                  ●            │
│   │        │        │        │                  │            │
├──────────────────────────────────────────────────────────────┤
│ 🎧 OUVIR SAÍDA     🔴 GRAVAR     RTA     CPU: 12%            │
└──────────────────────────────────────────────────────────────┘
```

---

# 23. Tela de Configuração de Dispositivos

O sistema deverá possuir uma tela específica:

```text
AUDIO DEVICES
```

Exemplo:

```text
INPUTS

☑ HyperX QuadCast
☑ Logitech Mic
☑ Focusrite Input 1
☐ Microfone Bluetooth


MONITOR OUTPUT

HyperX Headphones ▼


VIRTUAL OUTPUT

VB-CABLE Input ▼
```

---

# 24. Presets e Scenes

## RF-18 — Salvar configurações

O usuário deverá poder salvar configurações completas da mesa.

Exemplo:

```text
🎤 Podcast.json
🎮 Gaming.json
🎙 Igreja.json
🎵 Música.json
🎧 Discord.json
```

Cada Scene deverá salvar:

- Dispositivos;
- Ganhos;
- Equalizações;
- Gates;
- Compressores;
- Volumes;
- Pan;
- Mutes;
- Efeitos;
- Master.

---

# 25. Snapshot

O sistema deverá permitir salvar estados rápidos.

Exemplo:

```text
SNAPSHOT 1 — Podcast
SNAPSHOT 2 — Música
SNAPSHOT 3 — Reunião
SNAPSHOT 4 — Streaming
```

O usuário poderá alternar rapidamente entre configurações.

---

# 26. Requisitos de Baixa Latência

A aplicação deverá priorizar baixa latência.

Metas iniciais:

```text
Ideal:
< 20 ms

Aceitável:
20–40 ms

Problemático:
> 60 ms
```

O sistema deverá permitir configuração de buffer:

```text
Buffer Size

64
128
256
512
1024 samples
```

Com indicação:

```text
⚡ LOW LATENCY
```

ou:

```text
⚠ HIGH LATENCY
```

---

# 27. Tratamento de Erros

O sistema deverá detectar:

### Microfone removido

```text
⚠ Dispositivo desconectado

HyperX QuadCast não está mais disponível.

[Reconectar]
[Selecionar outro dispositivo]
```

### Erro de acesso

```text
⚠ Não foi possível acessar o dispositivo.

O dispositivo pode estar sendo utilizado
por outro programa.
```

### Sample Rate incompatível

O sistema deverá tentar:

1. Converter automaticamente;
2. Informar o usuário;
3. Oferecer alteração de configuração.

---

# 28. Persistência

Configurações deverão ser salvas localmente.

Estrutura sugerida:

```text
app-data/

settings.json

scenes/
    podcast.json
    gaming.json

recordings/

logs/
```

Não será necessário banco de dados no MVP.

---

# 29. Estrutura Inicial do Projeto

```text
virtual-audio-mixer/

├── apps/
│
│   └── desktop/
│       ├── electron/
│       │   ├── main.ts
│       │   ├── preload.ts
│       │   └── audio/
│       │
│       └── renderer/
│           └── Next.js
│
├── packages/
│
│   ├── audio-engine/
│   │   ├── devices/
│   │   ├── dsp/
│   │   ├── mixer/
│   │   ├── effects/
│   │   ├── recording/
│   │   └── analyzer/
│   │
│   ├── shared-types/
│   │
│   └── ui/
│
└── package.json
```

---

# 30. Pipeline de Áudio

A ordem de processamento recomendada por canal será:

```text
INPUT
  ↓
GAIN
  ↓
HIGH PASS FILTER
  ↓
NOISE GATE
  ↓
EQ 4 BAND
  ↓
COMPRESSOR
  ↓
FX SENDS
  ↓
PAN
  ↓
FADER
  ↓
MASTER BUS
```

Após a soma:

```text
MASTER BUS
   ↓
MASTER EQ
   ↓
MASTER COMPRESSOR
   ↓
LIMITER
   ↓
┌───────────────┬─────────────────┬──────────────────┐
│               │                 │                  │
▼               ▼                 ▼                  │
MONITOR      RECORDER      VIRTUAL MICROPHONE        │
```

---

# 31. MVP — Primeira Versão

A primeira versão deverá focar em funcionamento antes de recursos avançados.

## MVP Fase 1

- [ ] Aplicação Electron;
- [ ] Interface React/Next.js;
- [ ] Detecção de dispositivos;
- [ ] Criação automática de canais;
- [ ] Gain digital;
- [ ] Volume;
- [ ] Mute;
- [ ] Medidores;
- [ ] Master;
- [ ] Saída física;
- [ ] Botão "Ouvir Saída".

## MVP Fase 2

- [ ] EQ paramétrico de 4 bandas;
- [ ] High Pass Filter;
- [ ] Noise Gate;
- [ ] Compressor;
- [ ] RTA.

## MVP Fase 3

- [ ] Reverb;
- [ ] Delay;
- [ ] Chorus;
- [ ] FX Sends.

## MVP Fase 4

- [ ] Gravação;
- [ ] Seleção de dispositivo virtual;
- [ ] Integração com VB-CABLE ou outro dispositivo compatível;
- [ ] Configuração automática da rota de saída.

## MVP Fase 5

- [ ] Scenes;
- [ ] Snapshots;
- [ ] Grupos de Mute;
- [ ] Solo;
- [ ] Melhorias visuais;
- [ ] Otimização de latência.

---

# 32. Decisão Importante: Limite do Next.js

O Next.js deverá ser utilizado principalmente para a camada de interface.

A arquitetura não deverá ser:

```text
Next.js
   ↓
Faz tudo
```

Mas sim:

```text
NEXT.JS / REACT
        │
        │ Interface e Controle
        ▼
ELECTRON IPC
        │
        ▼
AUDIO ENGINE
        │
        ├── Captura
        ├── DSP
        ├── Mixer
        ├── FX
        ├── RTA
        ├── Recorder
        └── Output
```

Essa separação permitirá, no futuro:

- Substituir o motor de áudio;
- Criar versão Mac;
- Criar versão Linux;
- Criar plugins;
- Adicionar suporte ASIO;
- Adicionar dispositivos multicanal;
- Criar um driver virtual próprio.

---

# 33. Nome Conceitual do Produto

Nome temporário:

**Virtual Mixer**

Outras possibilidades:

- **AudioMix**
- **MicForge**
- **MixDesk**
- **SoundBridge**
- **MicStation**
- **Digital Console**
- **LiveMix**
- **VoiceRack**

---

# 34. Critério de Sucesso

O projeto será considerado funcional quando o seguinte cenário funcionar:

```text
1. Conectar 3 microfones no computador.

2. Abrir o Virtual Mixer.

3. O sistema detecta:

   MIC 1
   MIC 2
   MIC 3

4. Ajustar:

   Gain
   EQ
   Gate
   Compressor

5. Adicionar Reverb apenas no MIC 1.

6. Mutar o MIC 3.

7. Ajustar volumes.

8. Ouvir a mixagem no headset.

9. Selecionar:

   "Virtual Mixer Microphone"

   como dispositivo de entrada no Discord ou OBS.

10. O outro programa recebe:

    A mixagem completa e processada.

11. Pressionar:

    🔴 REC

12. A aplicação grava o Master Mix.
```

---

# 35. Observação Técnica Estratégica

A parte mais complexa do projeto **não será criar a interface semelhante à Soundcraft Ui16**.

A interface pode ser construída relativamente bem com React/Next.js.

Os maiores desafios técnicos serão:

1. **Capturar vários dispositivos simultaneamente com estabilidade**;
2. **Manter todos sincronizados**;
3. **Processar DSP em tempo real sem travamentos**;
4. **Manter baixa latência**;
5. **Enviar o resultado para outro software como microfone virtual**.

Para o MVP, a melhor estratégia é **não tentar desenvolver um driver de áudio virtual próprio imediatamente**. A primeira versão deve permitir que o usuário selecione um dispositivo virtual compatível já instalado, como o VB-CABLE, enquanto o motor da mesa processa e envia o Master para esse dispositivo. O VB-CABLE funciona justamente como um dispositivo virtual que encaminha áudio entre aplicações no Windows.

Depois que o mixer estiver estável, podemos evoluir para uma versão mais ambiciosa com um **Virtual Mixer Driver próprio**, eliminando a dependência externa.

## Recomendação final de stack

```text
Electron
   +
Next.js / React
   +
TypeScript
   +
Audio Engine dedicado
   +
DSP / processamento em tempo real
   +
IPC
   +
WASAPI inicialmente
   +
VB-CABLE como saída virtual no MVP
```

A referência funcional escolhida faz sentido: a própria Ui16 reúne exatamente vários dos recursos que você quer reproduzir — EQ paramétrico de 4 bandas, HPF, compressor, gate, RTA, efeitos dedicados de Reverb/Delay/Chorus e gravação de áudio.

**Minha recomendação para o próximo passo seria transformar este documento em um segundo documento técnico, mais profundo, definindo exatamente o `Audio Engine`: bibliotecas possíveis, WASAPI vs ASIO, fluxo de buffers, sincronização de múltiplos microfones e como fazer o IPC entre Electron e o motor de áudio. Isso é a parte que vai decidir se esse projeto será apenas uma interface bonita ou uma mesa virtual realmente utilizável.**

# 36. Persistência de Estado da Mesa

## RF-19 — Salvamento completo do estado da mesa

A aplicação deverá possuir um sistema de persistência capaz de salvar o **estado completo da mesa de áudio**.

O objetivo é permitir que o usuário feche a aplicação e, ao abri-la novamente, encontre a mesa exatamente como estava anteriormente.

Exemplo:

```text
MIC 1
Gain: +12 dB
Volume: -4 dB
Mute: false
Gate: ativo
Compressor: ativo
EQ: configurado
Reverb Send: 35%

MIC 2
Gain: +8 dB
Volume: -10 dB
Mute: true
Gate: ativo

MASTER
Volume: -2 dB
Limiter: ativo

Monitor Output:
Headset HyperX

Virtual Output:
VB-CABLE Input
```

Ao reiniciar a aplicação:

```text
Aplicação inicia
        ↓
SQLite é carregado
        ↓
Último estado da mesa é recuperado
        ↓
Dispositivos disponíveis são detectados
        ↓
Canais são reconstruídos
        ↓
Configurações são reaplicadas
        ↓
Mesa restaurada
```

---

# 37. Tecnologia de Persistência

## Banco recomendado: SQLite

A aplicação deverá utilizar **SQLite local** como banco principal de persistência.

A escolha se deve às seguintes características:

- Banco embarcado;
- Não necessita servidor;
- Funciona offline;
- Arquivo único;
- Baixo consumo de recursos;
- Ideal para aplicações Electron;
- Permite consultas estruturadas;
- Facilita evolução futura;
- Permite salvar múltiplos perfis, cenas e snapshots.

A estrutura poderá ser:

```text
VirtualMixer/

data/

    virtual-mixer.db

recordings/

logs/
```

O banco será criado automaticamente na primeira execução da aplicação.

---

# 38. Separação entre Estado em Tempo Real e Banco de Dados

O SQLite **não deverá ser utilizado diretamente no processamento do áudio em tempo real**.

A arquitetura deverá separar três responsabilidades.

```text
┌─────────────────────────────────────┐
│              INTERFACE              │
│                                     │
│ Faders                              │
│ Botões                              │
│ EQ                                  │
│ Gate                                │
└──────────────────┬──────────────────┘
                   │
                   ▼
┌─────────────────────────────────────┐
│         ESTADO EM MEMÓRIA           │
│                                     │
│ Zustand / Store                     │
│                                     │
│ Atualização imediata                │
└──────────────────┬──────────────────┘
                   │
                   ├───────────────► AUDIO ENGINE
                   │                    │
                   │                    ▼
                   │               Processamento
                   │               em tempo real
                   │
                   ▼
┌─────────────────────────────────────┐
│               SQLITE                │
│                                     │
│ Persistência                        │
│ Scenes                              │
│ Snapshots                           │
│ Último estado                       │
└─────────────────────────────────────┘
```

Exemplo:

O usuário move o fader:

```text
Fader: -10 dB
       ↓
Estado em memória atualizado
       ↓
Audio Engine recebe novo valor
       ↓
Volume muda imediatamente
```

Depois disso:

```text
Debounce de alguns milissegundos/segundos
       ↓
Estado salvo no SQLite
```

Dessa forma, o banco não introduz latência no áudio.

---

# 39. Salvamento Automático

## RF-20 — Auto Save

Todas as alterações importantes deverão ser salvas automaticamente.

Exemplo:

```text
Usuário altera EQ
       ↓
Estado muda
       ↓
Audio Engine aplica imediatamente
       ↓
Sistema agenda persistência
       ↓
SQLite atualizado
```

O sistema deverá evitar gravar no banco a cada milissegundo enquanto o usuário arrasta um fader.

Exemplo inadequado:

```text
Usuário move fader continuamente

-10.01
-10.02
-10.03
-10.04

Cada alteração → SQLite
```

Exemplo recomendado:

```text
Usuário move o fader
        ↓
Estado atualizado continuamente
        ↓
Áudio responde em tempo real
        ↓
Usuário para de movimentar
        ↓
Após pequeno debounce
        ↓
Estado final salvo
```

Também deverá existir salvamento imediato quando:

- Aplicação estiver sendo fechada;
- Usuário trocar de Scene;
- Usuário criar Snapshot;
- Usuário salvar manualmente.

---

# 40. Último Estado da Mesa

## RF-21 — Restaurar sessão anterior

A aplicação deverá possuir uma entidade especial:

```text
CURRENT_SESSION
```

Ela representará o último estado ativo da mesa.

Ao fechar:

```text
Mesa atual
    ↓
Serialização
    ↓
SQLite
```

Ao abrir:

```text
SQLite
    ↓
CURRENT_SESSION
    ↓
Reconstrução da mesa
```

O sistema deverá restaurar:

- Canais;
- Ordem dos canais;
- Nome dos canais;
- Dispositivos associados;
- Gain;
- Volume;
- Pan;
- Mute;
- Solo;
- EQ;
- HPF;
- Gate;
- Compressor;
- FX Sends;
- Configuração dos efeitos;
- Master;
- Monitoramento;
- Saída virtual;
- Configurações de buffer.

---

# 41. Tratamento de Dispositivos Desconectados

Um problema importante é que o usuário pode salvar uma configuração contendo:

```text
MIC 1 → HyperX QuadCast
MIC 2 → Logitech Blue Yeti
MIC 3 → Focusrite Scarlett Input 1
```

E posteriormente abrir o programa sem o HyperX conectado.

A mesa não deverá perder a configuração.

Exemplo:

```text
MIC 1

⚠ Dispositivo não encontrado

Último dispositivo:
HyperX QuadCast

[Reconectar automaticamente]
[Selecionar dispositivo]
[Manter canal offline]
```

O canal continuará existindo no estado da mesa, mas ficará:

```text
OFFLINE
```

Quando o dispositivo for reconectado, o sistema deverá tentar reassociá-lo automaticamente.

---

# 42. Identificação Persistente dos Dispositivos

Cada dispositivo deverá possuir identificação persistente sempre que possível.

Exemplo:

```ts
interface AudioDeviceReference {
  deviceId: string;
  deviceName: string;
  manufacturer?: string;
  lastKnownChannelCount?: number;
}
```

A associação não deverá depender exclusivamente da posição do dispositivo.

Incorreto:

```text
Microfone conectado na posição 1
```

Correto:

```text
Canal Voz Principal
↓
Associado ao dispositivo:
HyperX QuadCast
ID: device_xxxxx
```

Isso evita que os canais sejam reorganizados incorretamente quando dispositivos são desconectados.

---

# 43. Scenes

## RF-22 — Salvar múltiplos estados completos

O usuário deverá poder salvar diferentes configurações da mesa.

Exemplo:

```text
SCENES

🎙 Podcast
🎮 Gaming
⛪ Igreja
🎵 Banda
🎧 Discord
📹 Streaming
```

Cada Scene será um estado completo da mesa.

Estrutura:

```text
Scene
├── Canais
│   ├── Configuração
│   ├── EQ
│   ├── Gate
│   ├── Compressor
│   └── Volume
│
├── FX
│
├── Master
│
├── Monitor
│
└── Output
```

O usuário poderá:

```text
[+ Nova Scene]

[Salvar]

[Duplicar]

[Renomear]

[Excluir]

[Carregar]
```

---

# 44. Snapshots

## RF-23 — Estados rápidos

Além das Scenes completas, o sistema deverá possuir Snapshots.

Um Snapshot será um ponto de restauração rápida.

Exemplo:

```text
SNAPSHOTS

01 — Abertura
02 — Pregação
03 — Música
04 — Encerramento
```

Fluxo:

```text
Mesa configurada
        ↓
Salvar Snapshot
        ↓
Snapshot 01
```

Posteriormente:

```text
Clique em:

[SNAPSHOT 01]
        ↓
Estado da mesa restaurado
```

A troca deverá ocorrer de forma segura para evitar estalos ou mudanças abruptas no áudio.

---

# 45. Estrutura do Banco de Dados

## Tabela: projects

Representará projetos ou configurações independentes.

```sql
CREATE TABLE projects (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    created_at DATETIME NOT NULL,
    updated_at DATETIME NOT NULL
);
```

Exemplo:

```text
ID: 001
Nome: Mesa da Igreja
```

---

## Tabela: scenes

```sql
CREATE TABLE scenes (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    name TEXT NOT NULL,
    data TEXT NOT NULL,
    created_at DATETIME NOT NULL,
    updated_at DATETIME NOT NULL
);
```

A coluna `data` poderá armazenar a configuração serializada.

Exemplo conceitual:

```json
{
  "channels": [],
  "effects": [],
  "master": {},
  "monitor": {},
  "outputs": {}
}
```

---

## Tabela: snapshots

```sql
CREATE TABLE snapshots (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    name TEXT NOT NULL,
    data TEXT NOT NULL,
    created_at DATETIME NOT NULL
);
```

---

## Tabela: application_state

Essa tabela armazenará o último estado da aplicação.

```sql
CREATE TABLE application_state (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at DATETIME NOT NULL
);
```

Exemplo:

```text
key:

current_session
```

---

# 46. Modelo Recomendado para o Estado

O estado principal poderá seguir uma estrutura semelhante a:

```ts
interface MixerState {
  version: number;

  channels: MixerChannel[];

  master: MasterChannel;

  effects: {
    reverb: ReverbSettings;
    delay: DelaySettings;
    chorus: ChorusSettings;
  };

  monitor: {
    enabled: boolean;
    outputDeviceId?: string;
    volume: number;
  };

  virtualOutput: {
    enabled: boolean;
    deviceId?: string;
  };

  audio: {
    sampleRate: number;
    bufferSize: number;
  };
}
```

Cada canal:

```ts
interface MixerChannel {
  id: string;

  name: string;

  device: {
    deviceId?: string;
    deviceName: string;
    connected: boolean;
  };

  enabled: boolean;

  gain: number;
  volume: number;
  pan: number;

  mute: boolean;
  solo: boolean;

  hpf: {
    enabled: boolean;
    frequency: number;
  };

  eq: {
    bands: [EqBand, EqBand, EqBand, EqBand];
  };

  gate: GateSettings;

  compressor: CompressorSettings;

  sends: {
    reverb: number;
    delay: number;
    chorus: number;
  };
}
```

---

# 47. Versionamento das Configurações

Como o programa poderá evoluir, o estado salvo deverá possuir versão.

Exemplo:

```json
{
  "version": 1,
  "channels": []
}
```

No futuro:

```json
{
  "version": 2,
  "channels": [],
  "newFeature": {}
}
```

O sistema deverá possuir mecanismo de migração:

```text
Estado versão 1
        ↓
Migration
        ↓
Estado versão 2
```

Isso evitará que uma atualização do programa destrua as configurações existentes.

---

# 48. Backup Automático

A aplicação deverá criar backups das configurações importantes.

Estrutura:

```text
data/

virtual-mixer.db

backups/

virtual-mixer_2026-08-17.db
virtual-mixer_2026-08-16.db
```

O sistema deverá manter quantidade configurável de backups.

Exemplo:

```text
Manter últimos:

[ 10 ] backups
```

---

# 49. Botão Salvar Manualmente

Apesar do Auto Save, deverá existir:

```text
💾 SALVAR MESA
```

Esse botão deverá:

1. Persistir imediatamente o estado;
2. Criar ou atualizar a Scene atual;
3. Exibir confirmação visual.

```text
✓ Mesa salva com sucesso
```

Também deverá existir:

```text
↩ DESFAZER
↪ REFAZER
```

Opcionalmente, o sistema poderá manter um histórico limitado das alterações.

---

# 50. Fluxo Completo de Inicialização

```text
ABRIR APLICAÇÃO
        ↓
INICIALIZAR SQLITE
        ↓
CARREGAR CURRENT_SESSION
        ↓
DETECTAR DISPOSITIVOS DE ÁUDIO
        ↓
COMPARAR DISPOSITIVOS SALVOS
        ↓
        ├── Encontrado
        │       ↓
        │   Conectar ao canal
        │
        └── Não encontrado
                ↓
            Canal Offline
        ↓
INICIALIZAR AUDIO ENGINE
        ↓
APLICAR CONFIGURAÇÕES
        ↓
INICIAR PROCESSAMENTO
        ↓
RENDERIZAR INTERFACE
```

---

# 51. Decisão Final de Persistência

A arquitetura recomendada será:

```text
                    ELECTRON
                       │
        ┌──────────────┼──────────────┐
        │              │              │
        ▼              ▼              ▼
      NEXT.JS       AUDIO ENGINE    SQLITE
        │              │              │
        │              │              │
        ▼              ▼              ▼
   Interface      Áudio Real-time   Persistência
```

### SQLite será responsável por:

- Último estado da mesa;
- Projects;
- Scenes;
- Snapshots;
- Preferências;
- Configuração de dispositivos;
- Histórico;
- Metadados das gravações;
- Backups e migrações.

### Estado em memória será responsável por:

- Alterações imediatas da interface;
- Atualização de faders;
- Mute;
- Solo;
- Parâmetros em tempo real.

### Audio Engine será responsável por:

- Captura;
- Processamento DSP;
- EQ;
- Gate;
- Compressor;
- Efeitos;
- Mixagem;
- Monitoramento;
- Saída virtual;
- Gravação.

---

# 52. Arquitetura Consolidada do Projeto

```text
                    ┌───────────────────┐
                    │     NEXT.JS       │
                    │     / REACT       │
                    │                   │
                    │ Interface da Mesa │
                    └─────────┬─────────┘
                              │
                              ▼
                    ┌───────────────────┐
                    │   MIXER STORE     │
                    │                   │
                    │ Estado em memória │
                    └───────┬─────┬─────┘
                            │     │
                            │     │
                IPC         │     │ Auto Save
                            │     │
                            ▼     ▼
                    ┌──────────┐ ┌──────────┐
                    │  AUDIO   │ │  SQLITE  │
                    │  ENGINE  │ │          │
                    └────┬─────┘ └──────────┘
                         │
          ┌──────────────┼───────────────┐
          │              │               │
          ▼              ▼               ▼
      MONITOR         RECORDER      VIRTUAL OUT
          │              │               │
          ▼              ▼               ▼
       Headset        WAV/MP3          Discord
       Speakers       FLAC             OBS
                                      Teams
```

## Decisão arquitetural

**SQLite local é a escolha correta para este projeto.**

Não vejo necessidade de Supabase, Firebase ou qualquer banco realtime para o funcionamento normal da aplicação, porque ela será uma aplicação desktop local e não depende de sincronização entre usuários.

Se futuramente você quiser criar uma versão em que uma pessoa controla a mesa pelo celular, tablet ou navegador em outro computador, aí sim podemos adicionar uma camada de comunicação em tempo real:

```text
Desktop Audio Engine
        │
        ├── SQLite
        │
        └── WebSocket / Socket.IO
                  │
          ┌───────┴────────┐
          ▼                ▼
       Celular          Tablet
       Controle         Controle
```

Assim, inclusive, você poderia chegar a algo ainda mais próximo da filosofia da Ui16: **o computador processa o áudio, enquanto celular, tablet ou navegador viram apenas superfícies remotas de controle da mesa**.
