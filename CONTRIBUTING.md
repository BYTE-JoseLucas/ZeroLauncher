# Contribuindo com o ZeroLauncher

Obrigado pelo interesse em contribuir com o **ZeroLauncher** (*All your emulators. One clean hub.*).

## Pré-requisitos (Windows)

- **Node.js** 22+ (`npm`)
- **Rust** toolchain estável (`rustup`, `cargo`, `clippy`, `rustfmt`)
- **Microsoft Edge WebView2 Runtime** (pré-instalado no Windows 10/11)
- **Visual Studio Build Tools** (C++ Desktop / MSVC)

> **Dica para repositórios em nuvem (Google Drive / OneDrive):**
> Use o script `build-local.ps1` para espelhar e compilar em um disco NTFS local, evitando locks de arquivo e lentidão durante o build do Cargo/Vite.

## Comandos de Desenvolvimento e Verificação

```powershell
# Instalar dependências do frontend
npm ci

# Modo desenvolvimento (Tauri + Vite)
npm run tauri dev

# Verificação completa de qualidade (o mesmo pipeline do CI)
npm run lint
npm test
npm run build
npm audit --audit-level=high

Push-Location src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
Pop-Location
```

## Build de Release (Portátil + Instalador NSIS)

```powershell
npm run tauri build
# Saídas em:
# - src-tauri/target/release/zerolauncher.exe (portátil)
# - src-tauri/target/release/bundle/nsis/ZeroLauncher_*_x64-setup.exe
```

## Padrões de Código e Commits

- **Commits**: siga [Conventional Commits](https://www.conventionalcommits.org/) (`feat:`, `fix:`, `perf:`, `security:`, `refactor:`, `test:`, `docs:`, `ci:`, `chore:`).
- **Segurança & Portabilidade**:
  - Nunca adicione permissões amplas em `src-tauri/capabilities/default.json` sem justificativa (princípio do menor privilégio).
  - Valide caminhos recebidos via IPC com `workspace::is_path_within_workspace` e IDs com `workspace::validate_console_id`.
  - Use `workspace::write_file_atomic` para persistir JSONs/configs na biblioteca portátil.
  - Nunca inclua ROMs, arquivos de BIOS, chaves (`prod.keys`) ou firmwares no repositório.
- **Pull Requests**: mantenha PRs pequenos, focados e com testes cobrindo a lógica alterada.
