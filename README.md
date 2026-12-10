# ZeroLauncher

Gerenciador e launcher unificado de emuladores para Windows — leve, minimalista e 100% portátil — construído com **Tauri v2**, **React + TypeScript + Tailwind CSS** e **Rust**.

## Recursos Principais

- **Biblioteca 100% Portátil**: Jogos, saves, emuladores, capas e metadados ficam concentrados em uma única pasta raiz (`zerolauncher-library.json`, `.emulators/`, `.metadata/`).
- **Criação Sob Demanda**: As pastas `<console>/games/` e `<console>/saves/` são criadas apenas quando você instala o emulador correspondente, de forma idempotente (nunca sobrescreve saves existentes).
- **Redirecionamento Automático de Saves**: Combina modo portátil (`portable.txt` / `portable.ini` / `portable/`), injeção de configuração (`.ini` / `.conf` / `Config.json`) e **Windows Directory Junctions** sem exigir privilégios de Administrador.
- **Emuladores em 1 Clique**: Download assíncrono com progresso em tempo real e extração nativa `.zip` e `.7z` para:
  - **SNES** — Snes9x
  - **PS1** — DuckStation
  - **PS2** — PCSX2
  - **GameCube** — Dolphin
  - **Switch** — Ryujinx (Ryubing)
- **Scanner de ROMs + Metadados Automáticos**: Limpeza de nomes via Regex, cache offline em `.metadata/library-cache.json`, capas locais em `.metadata/covers/`, suporte a **ScreenScraper.fr**, **RAWG.io**, **Libretro Boxart CDN** (sem API key) e edição manual completa.

## Estrutura da Biblioteca Portátil

```text
MinhaBiblioteca/
├── zerolauncher-library.json
├── .emulators/
├── .metadata/
│   ├── library-cache.json
│   └── covers/
└── <console>/              # Criado sob demanda ao instalar o emulador
    ├── games/
    └── saves/
```

## Desenvolvimento e Compilação

### Pré-requisitos (Windows)
- Node.js LTS
- Rust (`rustup` / `cargo`)
- Visual Studio 2022 C++ Build Tools (Workload *Desenvolvimento para desktop com C++*)
- Microsoft Edge WebView2 Runtime (já presente no Windows 10/11)

> **Dica para pastas em nuvem (Google Drive / OneDrive):**
> Drives virtuais como `G:\Meu Drive` não suportam a extração concorrente de `node_modules/` nem NTFS Directory Junctions. Para compilar, utilize uma cópia em disco local NTFS (ex.: `C:\dev\ZeroLauncher`) ou o script auxiliar `build-local.ps1`.

### Comandos

```powershell
npm install
npm run tauri dev      # Desenvolvimento com hot-reload
npm run tauri build    # Gera executável e instalador NSIS
```

## Aviso Legal

O ZeroLauncher baixa exclusivamente emuladores oficiais de código aberto. ROMs, ISOs e arquivos de BIOS/keys devem ser fornecidos pelo usuário.
