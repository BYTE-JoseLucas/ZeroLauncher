# ZeroLauncher — Release Notes

## v0.1.2 (2026-12-11) — Controles Universais, Saves Portáteis e Cascata de Capas

### Novidades
- **Gerenciador Unificado de Controles (PS5, PS4, Xbox, Switch, Teclado e Mouse)**:
  - Nova tela **Controles** acessível pelo ícone de gamepad na barra superior, com detecção em tempo real via Windows HID/WinMM (identificação por VID/PID de **PlayStation 5 DualSense**, **PlayStation 4 DualShock 4**, **Xbox 360/One/Series**, **Nintendo Switch Pro / Joy-Con** e controles genéricos) e **teste ao vivo de botões e analógicos**.
  - Auto-configuração automática antes de abrir cada jogo para os 5 emuladores:
    - **SNES (Snes9x)**: ativa `Input:Background = ON`, `PauseWhenInactive = FALSE`, remove conflito do `F11` e grava o mapeamento exato do controle conectado (com escolha entre **D-Pad** ou **Analógico Esquerdo**, além de fallback automático para teclado).
    - **PS1 (DuckStation)**, **PS2 (PCSX2)**, **GameCube (Dolphin)** e **Switch (Ryujinx)**: habilita SDL2 nativo (`SDLControllerEnhancedMode = true`), `BackgroundInput = True` no Dolphin e mapeamento padrão de controle, teclado e mouse.
  - **Navegação da biblioteca pelo controle**: navegue pela grade de jogos com D-Pad/Analógico, abra ou inicie com `X`/`A`, volte com `O`/`B` e troque de console com `L1`/`R1`.
- **Save e Load Rápido + Pergunta ao Encerrar (Saves Portáteis por Jogo)**:
  - Novos botões **Salvar** e **Carregar** na barra superior durante o jogo (com disparo automático de Save/Load State via Win32 `SendInput` e feedback visual imediato).
  - Ao clicar em **Encerrar Jogo**, a barra exibe a confirmação **"Deseja salvar o progresso antes de encerrar?"** com **Salvar e Sair**, **Sair sem Salvar** e **Cancelar**.
  - Cada jogo agora mantém uma pasta portátil dedicada em `<biblioteca>/<console>/saves/<nome-do-jogo>/` (incluindo Save State, save de bateria `.srm` e `save-info.json`), sincronizada automaticamente ao abrir o jogo no mesmo PC ou em outro computador (via Google Drive ou pendrive).
  - Novo indicador **"Save portátil disponível"** nos detalhes do jogo com atalho direto para abrir a pasta de saves.
- **Busca de Capas em Cascata (Múltiplas Fontes)**:
  - Se um jogo não tiver capa encontrada (ou falhar no download) na primeira fonte, o ZeroLauncher percorre automaticamente: **ScreenScraper.fr → RAWG.io → Libretro `Named_Boxarts` (com symlinks Git) → Libretro Satellaview / `Named_Titles` → Wikipedia / Wikimedia API** (sem necessidade de API Key).
  - Busca automática de capas pendentes ao abrir a biblioteca e faixa rápida **"Buscar capas em outras fontes"** quando restarem jogos sem capa.

### Correções
- **Vídeo no Modo Embutido (tela preta com áudio)**: substituído `SetParent` entre processos por janela proprietária sem bordas (`GWLP_HWNDPARENT` + `WS_POPUP` + `WS_EX_TOOLWINDOW`) sincronizada ao viewport do ZeroLauncher (incluindo eventos de movimento, redimensionamento, minimização e `SetForegroundWindow`), mantendo aceleração Direct3D/Vulkan/OpenGL acima do WebView2.
- **Preservação do `snes9x.conf`**: substituição da reescrita via `rust-ini` por atualizador linha a linha que preserva comentários e seções originais do Snes9x com `Dir:Lock = TRUE`.

---

## v0.1.1 (2026-12-10) — Modo Embutido e Melhorias de Capas

### Novidades
- **Modo Embutido de Jogos (Win32)**: os jogos agora abrem diretamente **dentro da janela do ZeroLauncher** via encaixe nativo Win32 (`SetParent`), removendo bordas, barra de título e menus Win32 do emulador (como a barra superior do Snes9x).
  - **Barra de controle em jogo (48px)**: exibe badge do console, título do jogo, nome do emulador e cronômetro da sessão em tempo real.
  - **Tela Cheia sem bordas (`F11`)**: alterna modo tela cheia com o atalho `F11` mesmo enquanto o emulador está com o foco de teclado.
  - **Desacoplar em 1 clique**: solta o emulador de volta para uma janela externa restaurando suas bordas e menus originais sem fechar o jogo.
  - **Encerramento seguro para saves**: envia `WM_CLOSE` ao emulador (inclusive ao fechar o ZeroLauncher) para garantir a gravação de saves antes do encerramento.
  - **Configuração dedicada**: novo interruptor em **Configurações → Abrir jogos dentro do ZeroLauncher (Modo Embutido)** (ativado por padrão).

### Melhorias e Correções
- **Correção no download automático de capas**:
  - Substituído `thumbnails.libretro.com` (que retornava `404`) pelo espelho oficial no GitHub (`raw.githubusercontent.com/libretro-thumbnails/.../Named_Boxarts/`).
  - Adicionado índice local em cache por console (`.metadata/libretro-index-<console>.json`, válido por 7 dias) com correspondência inteligente de nomes de ROM (tags de região/revisão, `, The`, algarismos romanos e variações de grafia).
  - Adicionada resolução automática de **symlinks do Git** no repositório do Libretro, corrigindo capas de ROMs `(Rev 1)` / `(Rev 2)`.
  - Adicionado fallback automático para **Libretro Boxart** quando `ScreenScraper` ou `RAWG` estiverem selecionados sem credenciais preenchidas (com aviso visível nas Configurações).
  - Capas agora atualizam **ao vivo** na grade conforme são baixadas, com salvamento progressivo em `.metadata/library-cache.json`.
  - **Escanear Jogos**, carregamento de biblioteca e abertura inicial sem capas agora disparam automaticamente a busca de capas faltantes.
- **Enquadramento de capas sem cortes**:
  - Grade de jogos e modal de detalhes agora adaptam a proporção dos cards ao console (`4:3` no SNES, `1:1` no PS1 e grade mista, `2:3` em PS2/GameCube/Switch).
  - Imagens renderizadas com `object-contain` sobre fundo desfocado suave da própria capa, exibindo 100% da arte tanto em capas horizontais (SNES EUA/EUR) quanto verticais (SNES JP, PS2, GameCube, Switch).
- **Permissão de leitura de capas locais**: liberação explícita da pasta `.metadata/covers/` no `asset_protocol_scope` do Tauri (corrigindo carregamento em drives montados como `G:\Meu Drive`) e fallback `onError` nas imagens.

---

## v0.1.0 (2026-12-10) — Lançamento Inicial

### Recursos Principais
- **Biblioteca 100% Portátil**: manifesto `zerolauncher-library.json`, emuladores em `.emulators/`, metadados e capas em `.metadata/` e criação sob demanda de `<console>/games/` e `<console>/saves/`.
- **Gerenciador de Emuladores em 1 Clique**: download assíncrono com progresso em tempo real e extração `.zip` / `.7z` para **Snes9x (SNES)**, **DuckStation (PS1)**, **PCSX2 (PS2)**, **Dolphin (GameCube)** e **Ryujinx/Ryubing (Switch)**.
- **Redirecionamento Automático de Saves**: modo portátil, injeção de configuração e Windows Directory Junctions sem necessidade de privilégios de Administrador.
- **Scanner de ROMs e Metadados**: limpeza de nomes via Regex, cache offline, suporte a ScreenScraper.fr, RAWG.io, Libretro Boxart e edição manual completa.
