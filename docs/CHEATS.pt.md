# Cheats (F8)

Todos os cheats estão no menu **F8**, dentro do jogo, com o teclado do PC.

## Teclas

| Tecla | O que faz |
|---|---|
| **F8** | Abre o menu de cheats (F8 outra vez ou **Esc** fecha). Enquanto está aberto, o jogo não recebe o teclado. |
| **Cima / Baixo** | Escolhe uma linha. O menu desliza quando tem mais linhas do que cabem. |
| **Enter** | Faz a linha: liga ou desliga, ou corre-a. |
| **Esquerda / Direita** | Liga ou desliga uma linha; em VELOCIDADE A CORRER, NÍVEL DE PROCURADO e CRIAR CARRO muda o valor. |
| **0-9** (fila de cima), **.** e **-** | Escreve um número (um nível de procurado, um valor a procurar). Os números do teclado numérico marcam problemas. |

## O trainer (no topo do menu)

Estes cheats chamam as funções do próprio jogo. O que ligares fica guardado em `trainer.txt`, na pasta `mods` ao
lado do victory.exe, e volta ligado no jogo seguinte (apaga o ficheiro para começar com tudo desligado).

| Linha | Teclas | O que faz |
|---|---|---|
| INVINCIBLE (invencível) | Enter | Nenhum dano. Também te levanta quando cais e volta a encher a vida. Continua ligado depois de morrer ou de trocar de personagem. |
| INFINITE AMMO (munição infinita) | Enter | Os tiros não gastam munição: sem recarregar, a reserva nunca acaba. |
| INFINITE STAMINA (stamina infinita) | Enter | Correr, nadar e trepar nunca cansam. |
| NEVER WANTED (nunca procurado) | Enter | Limpa o nível de procurado e a polícia ignora os teus crimes. Se uma missão o mudar, volta em meio segundo. |
| RUN SPEED (velocidade a correr) | Esquerda / Direita | 1.0x, 1.25x, 1.5x ou 2.0x. |
| HEAL NOW (curar agora) | Enter | Vida cheia de imediato (e levanta-te se estiveres caído). |
| WANTED LEVEL (nível de procurado) | Esquerda / Direita, ou escreve 0-6 + Enter | Esquerda tira uma estrela, Direita põe uma; um número escrito define o nível, Enter sem nada escrito limpa-o. |
| ALLOW WEAPONS (permitir armas) | Enter | Liga o interruptor de armas do jogo onde um script o desligou. |
| HEALTH+ARMOUR+CAR (o do jogo) | Enter | O cheat de vida do próprio jogo: vida, colete, o teu carro reparado, fogo apagado. Conta como cheat usado no perfil, como no jogo. |
| NEXT WEATHER (clima seguinte) | Enter | O cheat de clima do jogo: o clima seguinte. |
| SPAWN CAR (criar carro, cheat do jogo) | Esquerda / Direita escolhe 1-8, Enter | Um dos 8 carros dos cheats do jogo aparece ao teu lado um instante depois. |
| REPAIR MY CAR (reparar o meu carro) | Enter | O teu carro (aquele em que estás, ou o último) reparado. |

**Limites vistos até agora:** na vizinhança do Jason o próprio jogo não deixa pegar em armas ("You can't equip a
weapon while in your neighborhood") e mantém o procurado em 0; o menu avisa. O trainer foi testado em casa, com um
save; fora de casa, com a Lucia e em missões mais à frente ainda falta ver. `VICTORY_TRAINER=0` desliga o trainer e
deixa o código do jogo como está.

## Abaixo do trainer

- **CHEATS.TXT**: valores com nome do `cheats.txt` da pasta `mods` (Enter põe o número escrito, Esquerda/Direita
  congela-o). O `mods/cheats.txt` deste repositório tem a vida do Jason.
- **A procura na memória**: escreve o valor que o jogo mostra (dinheiro, vida), Enter, muda-o no jogo, procura
  outra vez, e guarda o lugar que sobrar; depois Enter define-o e Esquerda/Direita congela-o. **W** mostra que
  instruções escrevem um valor guardado. Vê o [MODS.md](MODS.md).
- **MODS**: linhas que os mods (DLLs na pasta `mods`) juntam.

O dinheiro ainda não é um cheat: o jogo guarda-o codificado, e os 7 sítios que o mostram são só cópias.

## De onde vêm os cheats

O mapa das funções do jogo é o do VIper, o trainer do Whiplash (github.com/Ancient-Souzou/Whiplash-Contribution,
LGPL); só foram copiados os endereços, e cada função é comparada com os bytes com que deve começar antes de ser
chamada. Os cheats do próprio jogo (vida, clima, carros, estrelas) foram encontrados na função dos códigos de
cheat do jogo: vê o [MODS.md](MODS.md).
