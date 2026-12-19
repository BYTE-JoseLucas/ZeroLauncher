# ZeroLauncher — Release Notes

## v0.3.0 (2026-12-18) — RetroAchievements, Cores RetroArch Individuais, Novo Layout Lateral e Auditoria Completa

### Novidades
- **RetroAchievements + Troféus Locais Offline (PS3, PS4 e PS Vita)**:
  - Integração 100% opcional e à parte (não exige login para usar o ZeroLauncher), utilizando **Connect Token** sem jamais salvar sua senha em disco.
  - Auto-configuração nos **5 emuladores nativos** (**DuckStation**, **PCSX2**, **Dolphin**, **PPSSPP** e **Flycast**) preservando seções e comentários existentes dos arquivos INI/CFG.
  - Leitura offline de **troféus locais** de **RPCS3 (PS3)**, **shadPS4 (PS4)** e **Vita3K (PS Vita)** sem exigir conta nem internet.
  - Exibição de progresso de conquistas/troféus na lista, na grade e na Ficha Técnica, além de cache local de badges.
- **Cores RetroArch Individuais Sob Demanda**:
  - Os **6 consoles retrô** — **SNES (`Snes9x`)**, **GBA/GB (`mGBA`)**, **NES (`Mesen`)**, **NDS (`melonDS`)**, **N64 (`Mupen64Plus-Next`)** e **Mega Drive (`Genesis Plus GX`)** — agora são instalados e removidos individualmente na listagem de emuladores (com badge `RetroArch Core` e sem prefixo duplicado no nome).
  - A base compartilhada do RetroArch portátil em `.tools/retroarch/` é baixada automaticamente apenas uma única vez (protegida por lock contra concorrência), compartilhando `saves/` e `bios/` entre os cores.
- **Desinstalação Segura de Emuladores**:
  - Novo botão **Desinstalar** com confirmação inline no Gerenciador de Emuladores, removendo apenas os binários do emulador ou o core selecionado (e limpando a base RetroArch se nenhum outro core restar), preservando ROMs, saves, mods e BIOS.
- **Novo Layout da Tela Inicial e Preferências Portáteis**:
  - Barra lateral esquerda **recolhível (*collapse*)** e **redimensionável até ~30%** da janela, alternância **Lista / Grade** com carregamento progressivo na grade (`48` cards por lote + `IntersectionObserver`), agrupamento automático de múltiplas versões/revisões de ROMs e espelhamento portátil de preferências não-sensíveis de UI em `.metadata/ui-prefs.json`.

### Segurança & Robustez (Auditoria Completa — Ondas A, B e C)
- **Validação estrita de IPC (`SEC-01`)**: validação de `workspace_path` contra `ActiveWorkspace` em todos os comandos operacionais antes de acessar disco ou liberar escopo do `assetProtocol`.
- **Downloads & Extração Seguros (`SEC-02`, `SEC-04`, `SEC-06`)**: exigência estrita de HTTPS, limites máximos de download e extração contra *Zip/7z Bomb*, suporte opcional a verificação de integridade **SHA-256** no catálogo e nos downloads de emuladores/cores, e resolução de `tailscale.exe` via caminho absoluto.
- **Correção de Extração `.7z` no Google Drive for Desktop (`G:\`)**: higienização automática de caminhos `.7z` (`sanitize_7z_entry_path`) removendo espaços iniciais/finais, pontos finais, caracteres inválidos e prefixando nomes reservados do Windows (`CON`, `PRN`, `AUX`, `NUL`, `COM1..9`, `LPT1..9`), com tolerância segura para arquivos não-críticos incompatíveis (`Os { code: 87 }`).
- **Performance & Modularização (`ROB-01..04`, `PERF-01..02`, `FE-01..02`)**:
  - Offload de comandos bloqueantes de filesystem e hashing MD5 para `tokio::task::spawn_blocking`.
  - Varredura de ROMs paralelizada por console (`std::thread::scope`), reutilização de clientes `reqwest` via `OnceLock` e `User-Agent` dinâmico com `CARGO_PKG_VERSION`.
  - Correção de listeners no redimensionamento da `Sidebar`, eliminação de código legado duplicado no instalador RetroArch e modularização de `GameList.tsx` (`GameGridView.tsx`, `GameRowMenu.tsx`) e `md5.rs`.

### Portabilidade, i18n & CI/CD
- **Portabilidade Windows (`PORT-01`, `PORT-02`)**: criação sob demanda de `megadrive/bios/` (Sega CD), aviso explícito sobre armazenamento de tokens na nuvem em `.metadata/` e documentação do pré-requisito **WebView2 Runtime** para Windows 10 offline.
- **Internacionalização (`FE-03`)**: dicionário `i18n` (`pt-BR` / `en-US`) expandido para `EmulatorsDrawer` e `RetroAchievementsModal` com paridade garantida por teste automatizado.
- **Qualidade & CI (`CI-01`)**: auditoria de dependências Rust (`rustsec/audit-check`) no CI, suporte a `retroarch_core` no `update-catalog.yml`, **42 testes unitários Rust** (`cargo test`), **19 testes frontend** (`Vitest`), `ESLint` (`0` erros/avisos) e `cargo clippy --all-targets -- -D warnings` (`0` avisos).

---

## v0.2.1 (2026-12-13) — Streaming Sunshine, Tempo Jogado, Segurança, Performance e Qualidade

### Novidades
- **Streaming Remoto Integrado (Sunshine + Moonlight)**:
  - Gerenciamento portátil completo do servidor **Sunshine** em `.tools/sunshine/`, instalação automática, início/parada gerenciados, exibição de IP LAN / Tailscale, verificação e instalação do driver **ViGEmBus**, pareamento Moonlight por PIN (4 dígitos) e sincronização automática de `apps.json` (ZeroLauncher com logo, Desktop e jogos favoritos).
- **Tempo Jogado Portátil**:
  - Nova coluna ordenável **Tempo Jogado** na lista de jogos e card dedicado na Ficha Técnica, com persistência dupla em `.metadata/library-cache.json` e `.metadata/playtime.json` para manter o histórico ao abrir a biblioteca em outro PC ou após reescanear.
- **Sincronização Completa de Saves e Pastas para os 20 Emuladores**:
  - Auditoria e alinhamento de todos os 20 emuladores para respeitar `<console>/games/`, `<console>/saves/`, `bios/`, `keys/`, `firmware/` e `mods/` com sincronização bidirecional automática em drives de nuvem (como Google Drive `G:\`).
- **Detecção Automática da Biblioteca Portátil**:
  - Ao abrir em um novo PC ou quando a letra do pendrive/HD muda, o ZeroLauncher detecta automaticamente `zerolauncher-library.json` ao lado do `ZeroLauncher.exe` e reconecta a biblioteca sem configuração manual.
- **Suporte Inicial a Idiomas (i18n `pt-BR` / `en-US`)**:
  - Novo seletor de idioma em **Configurações → Idioma da Interface** com aplicação imediata e dicionário tipado.

### Segurança & Robustez
- **Endurecimento Tauri v2 e IPC**:
  - Escopo `assetProtocol` restrito dinamicamente apenas a `.metadata/covers/`, CSP `img-src` endurecida (removendo `http:`/`https:` amplos), remoção de plugins não utilizados (`fs`, `shell`) e validação estrita de `console_id`, caminhos dentro do workspace (`is_path_within_workspace`), URLs externas (`http`/`https`), catálogos HTTPS e proteção contra **Zip-Slip** em arquivos `.7z`.
  - Limite de 15 MiB + proteção anti-SSRF no download de capas, geração de credenciais locais com CSPRNG (`getrandom`) e resolução de binários do Windows via `%SystemRoot%`.
- **Persistência Atômica e Logger Portátil**:
  - Escrita atômica (`write_file_atomic`) para configs e caches com backup automático (`.corrupt.<timestamp>`) em caso de JSON corrompido.
  - Logger estruturado portátil gravando em `.metadata/zerolauncher.log` com rotação automática em 512 KiB (sem registrar credenciais/tokens) e erros tipados `AppError` (`thiserror`).
- **Backend não-bloqueante**:
  - Comandos pesados de I/O, scan e processos isolados em `tokio::task::spawn_blocking`, `Stdio::null()` nos processos filhos e adiamento de probes externas do Sunshine no boot.

### Performance & Tamanho
- **Conversão dos assets embarcados para WebP** (`logo.webp` e 4 fotos de controles `960×540` com transparência RGBA): redução de **2.175,6 kB → 145,5 kB (-93,3%)**.
- **Executável portátil `ZeroLauncher.exe`**: reduzido de **9,96 MiB → 7,55 MiB (-24,2%)**; **Instalador NSIS**: **5,07 MiB → 2,96 MiB (-41,6%)** com `downloadBootstrapper` WebView2 explícito.
- **Frontend otimizado**: lazy-loading dos modais pesados (chunk principal **502,8 kB → 366,6 kB**), pausa do loop `rAF` de gamepad quando ocioso (**0,000 s** de CPU ocioso), cache de capas granular por jogo, debounce na busca (120 ms), virtualização leve da `GameList` para bibliotecas grandes (`>100` jogos) e scraping paralelo de metadados (`buffer_unordered(4)`).

### Qualidade, Testes & CI/CD
- **Testes automatizados**: 24 testes unitários Rust (`cargo test`) + 11 testes frontend (`Vitest` + Testing Library) e `ESLint` (`0` erros/avisos) + `cargo clippy --all-targets -- -D warnings` (`0` avisos).
- **CI/CD e Governança**: workflows GitHub Actions ([ci.yml](.github/workflows/ci.yml) e [release.yml](.github/workflows/release.yml) com `SHA256SUMS.txt`), `dependabot.yml`, `LICENSE` (MIT), `CONTRIBUTING.md` e templates de Issue/PR.

---

## v0.2.0 (2026-12-11) — Nova Interface em Lista, 20 Emuladores (Tiers S/A/B), Mods/DLCs/Updates e Identidade Visual

### Novidades
- **Nova Identidade Visual**:
  - Nova logo oficial com recorte transparente aplicada em todo o aplicativo (barra superior, tela inicial, favicon, ícone de janela, barra de tarefas, executável `.exe` e instalador NSIS) e slogan **"All your emulators. One clean hub."**.
- **Listagem de Jogos em Formato de Tabela/Lista + Ficha Técnica Lateral**:
  - Interface reestilizada (`#0b0c10` / `#13151d` / `#6d5dfc`) com miniaturas reais das capas, colunas ordenáveis (**Jogo**, **Plataforma**, **Emulador** com indicador de prontidão, **Gênero**, **Jogado**, **Última Vez**, **Tamanho** e **Ações**), filtro **Somente Favoritos**, seletor de densidade **Confortável / Compacta**, personalização de colunas visíveis e atalhos de teclado (`↑`, `↓`, `Enter`, `/`, `Esc`).
  - Barra superior enxuta exibindo **"Todos"** e apenas os **emuladores instalados**, com todos os controles padronizados em `34px`.
  - Painel deslizante lateral **Ficha Técnica** com capa, estatísticas, caminho da ROM, edição de metadados, **Capa Local**, **Auto Capa**, status de save portátil e atalhos rápidos para todas as pastas do emulador.
- **Catálogo Expandido para 20 Emuladores (Tiers S, A e B) + Pesquisa e Filtros**:
  - **Tier S:** Dolphin (GameCube/Wii `9.9`), PCSX2 (PS2 `9.8`), DuckStation (PS1 `9.8`), PPSSPP (PSP `9.8`), mGBA (GB/GBA `9.7`), Mesen (NES/Multi-Retrô `9.7`).
  - **Tier A:** Snes9x (SNES `9.4`), Cemu (Wii U `9.4`), RPCS3 (PS3 `9.3`), melonDS (NDS `9.2`), Azahar (3DS `9.1`), Ryujinx/Ryubing (Switch `9.0`), Flycast (Dreamcast `9.0`), RMG (N64 `9.0`), Ares (Mega Drive/Multi `9.0`).
  - **Tier B:** Eden (Switch Alternativo `8.7`), Xenia Canary (Xbox 360 `8.4`), xemu (Xbox Clássico `8.2`), Vita3K (PS Vita `7.9`), shadPS4 (PS4 `7.8`).
  - Cada card no Gerenciador de Emuladores exibe **Tier**, **Nota (`/10`)**, resumo técnico e **pontos positivos (`+`) e negativos (`−`)**.
  - Pesquisa em tempo real (nome, console, extensão ou Tier), ordenação (**Maior nota**, **Nome**, **Console**) e filtros combináveis (**Tier S/A/B/Instalados**, **Nintendo / Sony / Sega / Xbox** e **Sem BIOS**).
- **Pasta Dedicada de Mods / DLCs / Updates + Visualizador por Jogo**:
  - Criação automática de `<console>/mods/` para consoles compatíveis (**Switch/Ryujinx**, **Switch/Eden**, **Wii U**, **3DS**, **GameCube**, **PSP** e **PS3**).
  - No **Switch (Ryujinx)**, injeção automática em `autoload_dirs` (`Config.json`) para carregamento automático de Updates e DLCs `.nsp`/`.xci`, além de sincronização de pastas de mods (`romfs`/`exefs`/`cheats`) para `portable/mods/contents/<TitleID>/` mesmo em drives de nuvem (`G:\`).
  - Nova opção **Mods, DLCs e Updates** no menu de ações (`•••`) de cada jogo (e na Ficha Técnica), exibindo **Title ID**, todos os **Updates**, **DLCs** e **Mods** ativos ou detectados, status, tamanho e atalho para abrir o local no Explorer.
- **Pastas Organizadas de BIOS, Keys e Firmware**:
  - Pastas dedicadas (`bios/`, `keys/`, `firmware/`) com `LEIA-ME.txt`, indicadores visuais de status (`prod.keys OK`, `Firmware instalado`, `BIOS OK`), sincronização automática de `prod.keys`, botão **Abrir Emulador** e acesso rápido tanto no Gerenciador de Emuladores quanto no menu de ações (`•••`) de cada jogo.
- **Visualizador Interativo de Controles em Alta Resolução**:
  - Fotos padronizadas em alta qualidade dos controles oficiais (**PS5 DualSense**, **PS4 DualShock 4**, **Xbox**, **Nintendo Switch Pro** e diagrama interativo de **Teclado e Mouse**) com resposta em tempo real a cada botão, gatilho (`L2`/`R2`) e analógico pressionado no controle físico via `poll_controller_state`.
- **Busca Automática de Gênero, Ano, Estúdio e Sinopse na Web**:
  - Enriquecimento automático via API pública da Wikipédia (sem chave de API), classificando gêneros em português (`Plataforma`, `RPG`, `Corrida`, `Tiro`, `Luta`, `Ação e Aventura`, `Simulação`, `Beat 'em up`, `Party`, etc.) com filtro anti-falsos positivos (ex.: separa filmes de jogos e valida numeração de sequências).

### Melhorias e Correções
- **Filtro de DLCs e Updates no Scanner do Switch**: arquivos standalone de DLC/Update e pastas `romfs`/`mods`/`traduções` não aparecem mais duplicados como jogos na biblioteca, mantendo ROMs combinadas (`Base + Update + DLCs`) com título limpo.
- **Remoção do OSD de comandos do Snes9x**: desativação automática de `DisplayInput` / `DisplayFrameCount` e desvinculação de hotkeys de exibição no `snes9x.conf`.
- **Resolução de releases GitHub**: consulta prioritária a `/releases/latest` antes da listagem paginada (garantindo a versão mais recente do RPCS3 e demais emuladores).

---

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
