# Pasta de Contexto — Leia Isto Primeiro

Este diretório existe para que **qualquer sessão de IA** (ou qualquer novo desenvolvedor) recupere rapidamente o estado real do projeto sem precisar reler todo o histórico de conversas ou redescobrir decisões já tomadas.

## Ordem de leitura recomendada

1. **`ARCHITECTURE.md`** — a arquitetura vigente e por que ela foi escolhida (resumo vivo).
2. **`PROGRESS.md`** — o que já foi construído, o que está em andamento, o que falta, por etapa.
3. **`DECISIONS.md`** — log cronológico de decisões técnicas específicas (protocolos, bibliotecas, formatos).
4. **`GLOSSARY.md`** — vocabulário do domínio (mesa de áudio) usado no código e nos docs.

O documento de requisitos completo (fonte da verdade sobre *o que* o produto deve fazer) está em `../requisitos/index.md`. Esta pasta trata de *como* o projeto está sendo construído e em que ponto ele está — não duplica os requisitos, apenas referencia as seções relevantes.

## Regra de manutenção

Sempre que uma etapa do plano for concluída ou uma decisão técnica nova for tomada, **atualize `PROGRESS.md` e/ou `DECISIONS.md` antes de encerrar a sessão**. Um contexto desatualizado é pior do que nenhum contexto, porque induz a IA a decisões erradas.
