<div align="center">
  <img src="docs/images/banner.webp" alt="ZeroLauncher — All your emulators. One clean hub." width="100%" />

  <br />
  <br />

  <p>
    Gerenciador e launcher unificado de emuladores para Windows — leve, moderno e 100% portátil — construído com <strong>Tauri v2</strong>, <strong>React + TypeScript + Tailwind CSS</strong> e <strong>Rust</strong>.
  </p>

  <p>
    <a href="https://github.com/BYTE-JoseLucas/ZeroLauncher/releases/latest">
      <img src="https://img.shields.io/github/v/release/BYTE-JoseLucas/ZeroLauncher?style=for-the-badge&color=6d5dfc&label=Download" alt="Latest Release" />
    </a>
    <a href="https://github.com/BYTE-JoseLucas/ZeroLauncher/actions/workflows/ci.yml">
      <img src="https://img.shields.io/github/actions/workflow/status/BYTE-JoseLucas/ZeroLauncher/ci.yml?branch=main&style=for-the-badge&label=CI" alt="CI Status" />
    </a>
    <img src="https://img.shields.io/badge/Platform-Windows%20x64-1a1d28?style=for-the-badge" alt="Windows x64" />
    <img src="https://img.shields.io/badge/Emuladores-20%20Integrados-1a1d28?style=for-the-badge" alt="20 Emulators" />
    <img src="https://img.shields.io/badge/Stack-Tauri%20v2%20%2B%20Rust%20%2B%20React-1a1d28?style=for-the-badge" alt="Tauri v2" />
  </p>

  <p>
    <a href="#download-windows-x64">Download</a> •
    <a href="#interface-unificada">Interface</a> •
    <a href="#hub-100-portátil--20-emuladores">Emuladores</a> •
    <a href="#controles-universais--modo-embutido">Controles</a> •
    <a href="#estrutura-da-biblioteca-portátil">Estrutura Portátil</a> •
    <a href="RELEASE_NOTES.md">Release Notes</a>
  </p>
</div>

---

## Download (Windows x64)

Baixe a versão mais recente na aba **[Releases](https://github.com/BYTE-JoseLucas/ZeroLauncher/releases/latest)**:

- **Instalador Windows (`ZeroLauncher_0.3.0_x64-setup.exe`)** — instalação rápida (~3,1 MiB) com atalho no Menu Iniciar e bootstrapper WebView2 (`downloadBootstrapper`).
- **Executável Portátil (`ZeroLauncher.exe`)** — basta baixar e executar (~8,0 MiB) sem instalação; detecta automaticamente `zerolauncher-library.json` ao lado do executável.
- **Verificação de integridade (`SHA256SUMS.txt`)** — checksums SHA-256 oficiais de todos os binários publicados.

> **Pré-requisito WebView2 (Windows 10 / uso offline):** O Windows 11 já traz o Microsoft Edge WebView2 Runtime nativamente. Em instalações mais antigas do Windows 10, o instalador usa `downloadBootstrapper` (requer conexão à internet na primeira execução caso o runtime não esteja instalado). Para uso 100% offline em pendrives, instale previamente o *WebView2 Evergreen Standalone Installer* no PC de destino.

---

## Interface Unificada

<div align="center">
  <img src="docs/images/screenshot-library.jpg" alt="ZeroLauncher — Interface da Biblioteca Unificada com Barra Lateral, Continuar Jogando e Conquistas" width="100%" />
</div>

<br />

- **Novo Layout com Barra Lateral Recolhível e Visão Lista / Grade**: Barra lateral esquerda recolhível e redimensionável (até ~30% da janela), alternância entre **Lista** (tabela ordenável por **Jogo**, **Plataforma**, **Emulador**, **Gênero**, **Conquistas**, **Tempo Jogado**, **Jogado**, **Última Vez** e **Tamanho**) e **Grade** (cards 16:9 com carregamento progressivo), agrupamento automático de versões/revisões de ROMs, filtro **Somente Favoritos**, seletor de densidade **Confortável / Compacta**, personalização de colunas, busca com debounce, virtualização automática e atalhos de teclado (`↑`, `↓`, `Enter`, `/`, `Esc`).
- **RetroAchievements & Troféus Locais Offline**: Integração opcional e à parte com **RetroAchievements** (Connect Token sem salvar senha em disco) para os 5 emuladores nativos (**DuckStation**, **PCSX2**, **Dolphin**, **PPSSPP** e **Flycast**) + os 6 cores retrô via RetroArch portátil, além de leitura **100% offline** dos troféus locais de **PS3 (RPCS3)**, **PS4 (shadPS4)** e **PS Vita (Vita3K)**.
- **Topo Limpo e Bilíngue**: Suporte a idioma **Português (BR)** / **English (US)** em Configurações com preferências de interface espelhadas de forma portátil em `.metadata/ui-prefs.json`.
- **Ficha Técnica & Menu de Ações (`•••`)**: Acesso em 1 clique à **Ficha Técnica** lateral (edição de metadados, **Capa Local**, **Auto Capa**, **Tempo Jogado**, caminho da ROM e status de save portátil), às pastas dedicadas (**Games**, **Saves**, **Mods / DLCs**, **BIOS**, **Keys** e **Firmware**) e ao visualizador por jogo de **Mods, DLCs e Updates**.
- **Capas e Gêneros Automáticos na Web**: Busca paralela em cascata (**ScreenScraper.fr → RAWG.io → Libretro Boxart/Titles → Wikipedia API**, sem exigir API Key) trazendo capas, **Gênero em PT-BR**, ano, estúdio e sinopse.
- **Streaming Remoto Integrado (Sunshine + Moonlight)**: Gerenciamento portátil de **Sunshine** em `.tools/sunshine/`, pareamento Moonlight por PIN, driver **ViGEmBus** e exportação automática da biblioteca/favoritos para jogar no celular, TV ou tablet.

---

## Hub 100% Portátil & 20 Emuladores

<div align="center">
  <img src="docs/images/feature-hub.jpg" alt="ZeroLauncher — Hub 100% Portátil com 20 Emuladores, Mods, DLCs e Saves" width="88%" />
</div>

<br />

Tudo fica concentrado na pasta da sua biblioteca (pronta para HD externo, pendrive ou Google Drive). O **Gerenciador de Emuladores** permite instalar e atualizar em 1 clique com pesquisa em tempo real, notas (`/10`), pontos positivos/negativos e filtros por **Tier (S/A/B)**, **Marca** e **Sem BIOS**.

| Tier | Emulador | Console(s) | Nota | BIOS / Keys / Firmware | Mods / DLCs |
| :---: | :--- | :--- | :---: | :--- | :---: |
| **S** | **Dolphin** | GameCube & Wii | `9.9` | Não | `mods/` |
| **S** | **PCSX2** | PlayStation 2 | `9.8` | BIOS (`ps2/bios/`) | — |
| **S** | **DuckStation** | PlayStation 1 | `9.8` | BIOS (`ps1/bios/`) | — |
| **S** | **PPSSPP** | PSP | `9.8` | Não | `mods/` |
| **S** | **mGBA** *(RetroArch Core)* | Game Boy / GBC / GBA | `9.8` | Não | — |
| **S** | **Mesen** *(RetroArch Core)* | NES / Multi-Retrô | `9.7` | Não | — |
| **S** | **Snes9x** *(RetroArch Core)* | Super Nintendo (SNES) | `9.6` | Não | — |
| **A** | **Cemu** | Nintendo Wii U | `9.4` | Não | `mods/` |
| **A** | **RPCS3** | PlayStation 3 | `9.3` | Firmware (`ps3/firmware/`) | `mods/` |
| **A** | **melonDS** *(RetroArch Core)* | Nintendo DS | `9.3` | Opcional (`nds/bios/`) | — |
| **A** | **Genesis Plus GX** *(RetroArch Core)* | Mega Drive / Sega CD | `9.3` | Opcional (`megadrive/bios/`) | — |
| **A** | **Mupen64Plus-Next** *(RetroArch Core)* | Nintendo 64 | `9.2` | Não | — |
| **A** | **Azahar** | Nintendo 3DS | `9.1` | Não | `mods/` |
| **A** | **Ryujinx (Ryubing)** | Nintendo Switch | `9.0` | Keys + Firmware (`switch/keys/`, `switch/firmware/`) | `mods/` *(autoload)* |
| **A** | **Flycast** | Sega Dreamcast | `9.0` | Não | — |
| **B** | **Eden** | Nintendo Switch (Alt) | `8.7` | Keys + Firmware (`switch_eden/keys/`, `switch_eden/firmware/`) | `mods/` |
| **B** | **Xenia Canary** | Xbox 360 | `8.4` | Não | — |
| **B** | **xemu** | Xbox Clássico | `8.2` | BIOS (`xbox/bios/`) | — |
| **B** | **Vita3K** | PlayStation Vita | `7.9` | Firmware (`psvita/firmware/`) | — |
| **B** | **shadPS4** | PlayStation 4 | `7.8` | Não | — |

---

## Controles Universais & Modo Embutido

<div align="center">
  <img src="docs/images/feature-controllers.jpg" alt="ZeroLauncher — Suporte Universal a PS5 DualSense, PS4, Xbox, Switch Pro e Teclado" width="88%" />
</div>

<br />

- **Plug & Play para Qualquer Controle**: Detecção automática de **PS5 DualSense** (Bluetooth/USB), **PS4 DualShock 4**, **Xbox**, **Nintendo Switch Pro** e **Teclado/Mouse**, com **visualizador interativo em alta resolução** que responde em tempo real a cada botão, gatilho (`L2`/`R2`) e analógico pressionado.
- **Navegação Completa pelo Controle**: Navegue pela lista de jogos com o D-Pad/Analógico, troque de console com `L1`/`R1` e abra o jogo com `X`/`A`.
- **Modo Embutido de Jogos (Win32)**: Os jogos abrem integrados dentro da janela do ZeroLauncher com barra de controle (cronômetro, **Salvar**, **Carregar**, **Tela Cheia `F11`**, **Desacoplar** e confirmação para salvar antes de encerrar).
- **Saves Portáteis por Jogo**: Save States e saves de bateria ficam organizados em `<console>/saves/<nome-do-jogo>/` e são sincronizados automaticamente ao abrir o jogo em outro PC.

---

## Estrutura da Biblioteca Portátil

```text
MinhaBiblioteca/
├── zerolauncher-library.json      # Manifesto da biblioteca e emuladores instalados
├── .emulators/                    # Binários isolados dos emuladores
├── .tools/
│   ├── retroarch/                 # Base compartilhada RetroArch portátil (cores sob demanda)
│   └── sunshine/                  # Servidor Sunshine portátil (streaming Moonlight)
├── .metadata/
│   ├── library-cache.json         # Metadados, gêneros, favoritos e histórico
│   ├── playtime.json              # Tempo jogado portátil (preservado entre PCs)
│   ├── ui-prefs.json              # Preferências de layout e interface (portáteis)
│   ├── retroachievements.json     # Sessão opcional e preferências do RetroAchievements
│   ├── controller-config.json     # Preferências de controles
│   ├── zerolauncher.log           # Log estruturado com rotação automática (512 KiB)
│   └── covers/                    # Capas em cache local
└── <console>/                     # Criado sob demanda ao instalar o emulador
    ├── games/                     # ROMs / ISOs
    ├── saves/                     # Saves portáteis (incluindo pasta por jogo)
    ├── mods/                      # Mods, DLCs e Updates (autoload no Switch)
    ├── bios/                      # BIOS (PS1, PS2, NDS, Xbox; opcional Mega Drive / Sega CD)
    ├── keys/                      # prod.keys / title.keys (Switch)
    └── firmware/                  # Firmware oficial (Switch, PS3, PS Vita)
```

---

## Desenvolvimento e Compilação

### Pré-requisitos (Windows)
- Node.js LTS
- Rust (`rustup` / `cargo`)
- Visual Studio 2022 C++ Build Tools (*Desenvolvimento para desktop com C++*)
- Microsoft Edge WebView2 Runtime (já incluso no Windows 10/11)

> **Dica para pastas em nuvem (Google Drive / OneDrive):**
> Utilize o script `build-local.ps1`, que sincroniza o código para um diretório NTFS temporário local (`%LOCALAPPDATA%\ZeroLauncher-build`), executa os testes/compilação e copia os binários finais para `release-output/`.

### Comandos

```powershell
# Validar frontend (TypeScript + Vite) e rodar testes unitários Rust
.\build-local.ps1 -Mode check

# Compilar versão de release (executável portátil + instalador NSIS)
.\build-local.ps1 -Mode build

# Modo desenvolvimento com hot-reload
.\build-local.ps1 -Mode dev
```

---

## Histórico de Versões

Consulte o changelog completo em **[RELEASE_NOTES.md](RELEASE_NOTES.md)**.

## Aviso Legal

O ZeroLauncher baixa exclusivamente emuladores oficiais de código aberto. ROMs, ISOs, DLCs, Updates e arquivos de BIOS/keys/firmware devem ser fornecidos pelo usuário.
