# ZeroLauncher — Release Notes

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
