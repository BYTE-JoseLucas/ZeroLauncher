<div align="center">
  <img src="docs/images/banner.jpg" alt="ZeroLauncher — All your emulators. One clean hub." width="100%" />

  <br />
  <br />

  <p>
    Gerenciador e launcher unificado de emuladores para Windows — leve, moderno e 100% portátil — construído com <strong>Tauri v2</strong>, <strong>React + TypeScript + Tailwind CSS</strong> e <strong>Rust</strong>.
  </p>

  <p>
    <a href="https://github.com/BYTE-JoseLucas/ZeroLauncher/releases/latest">
      <img src="https://img.shields.io/github/v/release/BYTE-JoseLucas/ZeroLauncher?style=for-the-badge&color=6d5dfc&label=Download" alt="Latest Release" />
    </a>
    <img src="https://img.shields.io/badge/Platform-Windows%20x64-1a1d28?style=for-the-badge" alt="Windows x64" />
    <img src="https://img.shields.io/badge/Emuladores-20%20Integrados-1a1d28?style=for-the-badge" alt="20 Emulators" />
    <img src="https://img.shields.io/badge/Stack-Tauri%20v2%20%2B%20Rust%20%2B%20React-1a1d28?style=for-the-badge" alt="Tauri v2" />
  </p>
</div>

---

## Interface

<div align="center">
  <img src="docs/images/screenshot-library.png" alt="ZeroLauncher — Biblioteca Unificada em Lista" width="100%" />
</div>

---

## Destaques Visuais

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/images/feature-hub.jpg" alt="Hub 100% Portátil com 20 Emuladores" width="100%" />
      <br />
      <strong>Hub 100% Portátil (20 Emuladores)</strong>
      <br />
      <sub>Jogos, saves, mods, DLCs, updates, BIOS e capas em uma única pasta portátil.</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/images/feature-controllers.jpg" alt="Suporte Universal a Controles" width="100%" />
      <br />
      <strong>Controles Universais + Teste Interativo HD</strong>
      <br />
      <sub>PS5 DualSense, PS4 DualShock 4, Xbox, Switch Pro e Teclado/Mouse configurados automaticamente.</sub>
    </td>
  </tr>
</table>

---

## Download (Windows x64)

Baixe a versão mais recente na aba **[Releases](https://github.com/BYTE-JoseLucas/ZeroLauncher/releases/latest)**:

- **Instalador (`ZeroLauncher_0.2.0_x64-setup.exe`)** — instalação rápida no Windows com atalho no Menu Iniciar.
- **Executável Portátil (`ZeroLauncher.exe`)** — basta baixar e executar sem instalação.

---

## Recursos Principais

- **Biblioteca 100% Portátil**: Jogos, saves, mods, BIOS/keys/firmware, emuladores, capas e metadados ficam concentrados em uma única pasta raiz (`zerolauncher-library.json`, `.emulators/`, `.metadata/`), pronta para pendrive, HD externo ou Google Drive.
- **Listagem Moderna em Tabela + Ficha Técnica**: Miniaturas das capas, ordenação por qualquer coluna, filtro **Somente Favoritos**, densidade **Confortável / Compacta**, personalização de colunas, atalhos de teclado (`↑`, `↓`, `Enter`, `/`, `Esc`) e painel lateral de **Ficha Técnica**.
- **20 Emuladores Integrados (Tiers S, A e B)**: Instalação em 1 clique com download assíncrono, progresso ao vivo, extração `.zip`/`.7z`, notas (`/10`), prós/contras, pesquisa e filtros por Tier, marca e **Sem BIOS**.
- **Modo Embutido de Jogos (Win32)**: Abre o jogo dentro da janela do ZeroLauncher com barra de controle (cronômetro, **Salvar**, **Carregar**, **Tela Cheia `F11`**, **Desacoplar** e confirmação para salvar antes de encerrar).
- **Controles Universais com Visualizador Interativo HD**: Suporte a **PS5 DualSense**, **PS4 DualShock 4**, **Xbox**, **Nintendo Switch Pro** e **Teclado/Mouse**, com visualização ao vivo dos botões/analógicos pressionados e navegação pela biblioteca usando o controle.
- **Mods, DLCs e Updates Organizados**: Pasta dedicada `<console>/mods/` conectada automaticamente ao emulador (incluindo `autoload_dirs` e `mods/contents/` no Ryujinx) + visualizador por jogo listando todos os **Updates**, **DLCs** e **Mods** instalados.
- **Capas e Metadados Automáticos em Cascata**: Busca automática em múltiplas fontes (**ScreenScraper.fr → RAWG.io → Libretro Boxart/Titles → Wikipedia API**, sem precisar de API Key) trazendo capas, **Gênero (PT-BR)**, ano, estúdio e sinopse.

---

## Catálogo de Emuladores Suportados (20)

| Tier | Emulador | Console(s) | Nota | BIOS / Keys / Firmware |
| :---: | :--- | :--- | :---: | :--- |
| **S** | **Dolphin** | GameCube & Wii | `9.9` | Não |
| **S** | **PCSX2** | PlayStation 2 | `9.8` | BIOS (`ps2/bios/`) |
| **S** | **DuckStation** | PlayStation 1 | `9.8` | BIOS (`ps1/bios/`) |
| **S** | **PPSSPP** | PSP | `9.8` | Não |
| **S** | **mGBA** | Game Boy / GBC / GBA | `9.7` | Não |
| **S** | **Mesen** | NES / Multi-Retrô | `9.7` | Não |
| **A** | **Snes9x** | Super Nintendo (SNES) | `9.4` | Não |
| **A** | **Cemu** | Nintendo Wii U | `9.4` | Não |
| **A** | **RPCS3** | PlayStation 3 | `9.3` | Firmware (`ps3/firmware/`) |
| **A** | **melonDS** | Nintendo DS | `9.2` | Opcional (`nds/bios/`) |
| **A** | **Azahar** | Nintendo 3DS | `9.1` | Não |
| **A** | **Ryujinx (Ryubing)** | Nintendo Switch | `9.0` | Keys + Firmware (`switch/keys/`, `switch/firmware/`) |
| **A** | **Flycast** | Sega Dreamcast | `9.0` | Não |
| **A** | **RMG** | Nintendo 64 | `9.0` | Não |
| **A** | **Ares** | Mega Drive / Multi-Sistema | `9.0` | Não |
| **B** | **Eden** | Nintendo Switch (Alt) | `8.7` | Keys + Firmware (`switch_eden/keys/`, `switch_eden/firmware/`) |
| **B** | **Xenia Canary** | Xbox 360 | `8.4` | Não |
| **B** | **xemu** | Xbox Clássico | `8.2` | BIOS (`xbox/bios/`) |
| **B** | **Vita3K** | PlayStation Vita | `7.9` | Firmware (`psvita/firmware/`) |
| **B** | **shadPS4** | PlayStation 4 | `7.8` | Não |

---

## Estrutura da Biblioteca Portátil

```text
MinhaBiblioteca/
├── zerolauncher-library.json      # Manifesto da biblioteca e emuladores instalados
├── .emulators/                    # Binários isolados dos emuladores
├── .metadata/
│   ├── library-cache.json         # Metadados, gêneros, favoritos e histórico
│   ├── controller-config.json     # Preferências de controles
│   └── covers/                    # Capas em cache local
└── <console>/                     # Criado sob demanda ao instalar o emulador
    ├── games/                     # ROMs / ISOs
    ├── saves/                     # Saves portáteis (incluindo pasta por jogo)
    ├── mods/                      # Mods, DLCs e Updates (autoload no Switch)
    ├── bios/                      # BIOS (PS1, PS2, NDS, Xbox)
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
