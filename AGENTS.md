# FreeBot 0.5.0

FreeBot is a Windows x64 Tauri 2 app. The source root is the directory with package.json. Use Node.js 24, npm, rustup, Visual Studio 2022 Build Tools with Desktop development with C++, the Windows SDK and WebView2. The local rust-toolchain.toml selects MSVC without changing your default Rust target.

## Run from PowerShell

Quit any running copy from its tray menu first because FreeBot is single-instance. Closing the window now hides it.

```powershell
$env:Path = "$HOME\.cargo\bin;$env:Path"
rustup toolchain install stable-x86_64-pc-windows-msvc --profile minimal --component clippy,rustfmt --no-self-update
npm.cmd ci
npm.cmd run desktop
```

The development build has a state selector in the chat header. Use Live to follow run events. For an offline standalone avatar review run the following commands.

```powershell
node preview.mjs FreeBot-Avatar.html
Start-Process -FilePath (Resolve-Path FreeBot-Avatar.html).Path
```

## Check and release

```powershell
npm.cmd run typecheck
npm.cmd run lint
npm.cmd test
Push-Location src-tauri
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
Pop-Location
npm.cmd run installer
Start-Process -FilePath (Resolve-Path src-tauri\target\release\freebot.exe).Path
```

The optional ignored tests live_hello and local_hello send Hello to ChatGPT and an installed Gemma 3 respectively. Run these only when intentionally testing the respective provider. Ordinary tests use a temporary SQLite directory, an isolated synthetic Windows credential under FreeBot-QA, and a loopback HTTP server for streamed response fixtures. No live Gemini key is necessary. The standalone release embeds its UI. The normal Vite warning about the local bundle exceeding 500 KB is informational.

## Implementation boundaries

- The renderer calls the typed commands in src/features/threads/api.ts. Keep OS and external network access in Rust. Do not expose a generic path reader or shell. The native picker returns only user-selected UTF-8 text, up to 128 KiB. Attachments are saved with successful messages in SQLite.
- Validate all models against src/models.json and enforce provider eligibility in Rust. Private turns may use only a local Ollama model. Block handoffs, tools, cloud requests and cloud fallback. Keep paid requests behind explicit approval. An OpenCode catalog check does not guarantee free capacity.
- Credentials are entered only on the Providers, MCP setup and image Settings screens. They are stored with keyring on Windows and used as a sensitive request header. No raw HTTP error body or key goes back to chat. Never check keys into source or include them in diagnostics.
- The database is %APPDATA%\FreeBot\freebot.db with WAL and foreign keys. Only completed turns enter chat history. Drafts, queue entries and partial responses remain in memory. The Private switch excludes private messages from later public history. It cannot retract earlier messages sent while public. Local history is not encrypted by FreeBot.
- The initial agent is Nova. Avatar priority is resolved from run flags in src/avatar/state.ts. Tool runs drive the working and approval states. Tests use a temporary Node stdio fixture and its child to exercise cancellation. Keep fixture data out of the desktop build.
- Codex uses a local login and an environment allowlist. Keep native Codex tools disabled and isolate subprocesses. Do not import subscription tokens or use Claude subscription credentials.
- Automation runs through the typed command in src-tauri/src/automation. It uses a separate queue and direct loopback generation with the capped local Ollama route. Keep model output as plain report data. Never route background turns through interactive chat, shell, workspace or MCP actions. Schedule claims and next due dates must update atomically.
- Image generation makes one request to a user-selected provider. Keep paid confirmation in Rust. Private threads must be blocked before any cloud credential lookup or network request. ComfyUI is loopback-only with a fixed graph, and PNG re-encoding excludes provider image metadata. Keep exports allowlisted and redacted.
- The NSIS installer uninstall checkbox defaults to preserving the shared per-user FreeBot SQLite directory. The opt-in hook removes only the four exact SQLite file names, and skips passive, silent and update modes.
- GitHub Pages serves docs/ on main. Regenerate the browser preview with `node preview.mjs docs/avatar.html` after avatar changes. Screenshots use sample data only. Keep private files, builds, logs and credentials out of Git.

