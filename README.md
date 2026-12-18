# FreeBot for Windows

[Website](https://abudahoom.github.io/FreeBot/) · [Download v0.2.1](https://github.com/abudahoom/FreeBot/releases/tag/v0.2.1) · [Try Nova’s seven animations](https://abudahoom.github.io/FreeBot/avatar.html) · [Build from source](AGENTS.md)

FreeBot is a Windows x64 chat app built with Tauri, Rust, React and SQLite. Pick a model per thread, keep a local history of completed conversations, and choose which providers can take over if one reaches its limit.

![Model picker in FreeBot with sample threads and provider status](docs/models.png)

## Start chatting

1. Close any older copy after saving unsent drafts. Open **FreeBot-0.2.1.exe** on a Windows x64 computer with WebView2. This preview is unsigned. Compare its SHA-256 with SHA256SUMS.txt in the release or build from source.
2. Review **Providers** before sending. New installations start with DeepSeek V4.1 Flash 1214 via OpenCode Zen. Upgrading a database with messages leaves OpenCode off until you enable it.
3. Click the model name beside Nova in **Threads** to choose a model or **Automatic**. A specific selection goes first. Other enabled providers remain eligible for fallback. Disable any provider you do not want to receive the conversation.
4. Send a short, nonconfidential message. If a provider runs out of quota, check **Usage** and your fallback order. A catalog check verifies listings only. Availability and free quotas can change.

### Providers and costs

| Connection | Setup |
| --- | --- |
| [OpenCode Zen](https://opencode.ai/docs/console/models/) | Ten free model IDs. No CLI required. Try keyless access or add your own Zen key. Anonymous requests can return HTTP 429 even when the model is listed. |
| Gemini 3.5 Flash-Lite | Add a Google AI Studio key for a project with billing disabled. You must verify billing yourself. |
| ChatGPT via Codex | Install the official Windows Codex CLI, sign in with `codex login`, then enable and test it. Uses your existing allowance. Check any additional credit spending settings in your account. |
| [Ollama](https://ollama.com/) | Optional local fallback. Requires the standard Windows per-user install and a locally installed model. Choose Gemma 3, Gemma 4, Qwen 3 4B or Llama 3 in Providers, then enable it. FreeBot never downloads models. |
| Claude Sonnet 5.5 | Optional paid Anthropic API key. Each generation requires approval. FreeBot does not use Claude subscription credentials. See [Anthropic’s policy](https://code.claude.com/docs/en/legal-and-compliance). |

OpenCode options include Big Pickle, DeepSeek V4.1 Flash 1214, Hy4 flash, Nemotron 3.5 Lightning, Nemotron 3.5 Super VL, MiMo-V2.6-Flash, SubQ Savant 1.4, Flint 1.1, Muse Ember 1.1 and Iceman. See [model IDs](src/models.json). The picker shows the tier next to each name.

### If your very first message hits a limit

OpenCode can limit anonymous access before a successful reply. FreeBot shows the retry window, preserves the draft and skips a limited provider when a backup is available. The ten OpenCode choices share a connection. A different model name does not guarantee a new allowance. In Providers, add your own Zen key, enable another connection or select an installed Ollama model. When the wait ends, press Enter to retry the draft.

Codex uses a model from the signed-in account’s visible catalog. Ollama runs on a temporary loopback port with cloud features disabled for the child process. The first reply can take a minute while the model loads. The test button checks for local installation.

### Privacy and usage

- Sending can share recent history and text attachments with the selected service and any enabled fallback. Providers may retain or train on data. Keep personal and confidential information out of cloud chats.
- **Private** pauses outbound turns. It cannot recall earlier messages. To chat offline, explicitly select a local Ollama model in a normal thread. A local selection cannot fall back to cloud services. Switching back to a cloud model can send earlier local messages, so use a separate thread for cloud chats. Local history is unencrypted in `%APPDATA%\FreeBot\freebot.db`. API keys go in Windows Credential Manager via **Providers**. Never paste a key into chat.
- Drag providers or use the arrows to reorder them. FreeBot can retry temporary failures and skip exhausted providers. A switch appears in chat. Usage shows local attempts, reported tokens and available Codex limits. Provider dashboards are authoritative for billing.
- Use **+** to start a thread. Right-click for Pin, Rename or Delete. **Ctrl + K** searches. **Enter** sends or queues a message, **Shift + Enter** inserts a line and the square button stops generation. Drafts, queues and unfinished responses stay in memory.
- The paperclip accepts UTF-8 text up to 128 KiB. Use **Ctrl + Shift + 1–8** if another app reserves **Ctrl + 1–8**.

## Release scope

Threads, Providers and Usage are functional. Additional navigation entries are previews. Tool execution, MCP workflows, scheduling and image generation are outside this release. The website runs the avatar demo in the browser and shows the desktop interface with sample data. Chat runs in the Windows app.

[MIT license](LICENSE) for FreeBot. [Inter license](INTER-LICENSE.txt) and [avatar preview dependencies](docs/NOTICES.txt) are included.
