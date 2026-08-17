# Glossário do Domínio

- **Canal (Channel)**: representação de uma entrada de áudio (microfone, interface, linha) dentro da mesa, com sua própria cadeia de processamento (gain, EQ, gate, compressor, sends, fader).
- **Master Bus**: soma de todos os canais após seus processamentos individuais; recebe EQ/compressor/limiter próprios antes de ir para monitor, gravador e saída virtual.
- **Bus**: caminho de áudio compartilhado (ex: bus de retorno de um efeito) que recebe sinal de múltiplos canais.
- **Send**: quantidade de sinal que um canal envia para um bus de efeito (ex: Reverb Send 35%).
- **HPF (High Pass Filter)**: filtro passa-alta por canal, corta frequências graves indesejadas.
- **Gate (Noise Gate)**: silencia o canal quando o sinal fica abaixo de um threshold.
- **RTA (Real Time Analyzer)**: visualização espectral do sinal via FFT.
- **Scene**: configuração completa e nomeada da mesa (todos os canais, FX, master, monitor, saída), salva e recarregável.
- **Snapshot**: estado rápido de restauração (subconjunto de uma Scene, para trocas rápidas ao vivo).
- **CURRENT_SESSION**: entidade especial no banco que representa o último estado ativo da mesa, restaurado automaticamente ao abrir o app.
- **Virtual Output / Virtual Microphone**: saída processada da mesa disponibilizada como dispositivo de entrada para outros programas (Discord, OBS, etc.), via dispositivo virtual externo (ex: VB-CABLE) no MVP.
- **Audio Engine**: processo Rust separado responsável por captura, DSP, mixagem, roteamento, gravação e saída de áudio.
- **IPC (neste projeto)**: canal de comandos/configuração/telemetria entre Electron e Audio Engine — nunca carrega áudio bruto.
- **xrun**: falha de buffer de áudio (underrun/overrun) que causa cortes ou estalos audíveis; métrica de saúde do motor em tempo real.
