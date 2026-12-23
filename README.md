# FreeBot for Windows

[Website](https://abudahoom.github.io/FreeBot/) · [Download for Windows](https://github.com/abudahoom/FreeBot/releases/latest) · [Try Nova’s seven animations](https://abudahoom.github.io/FreeBot/avatar.html) · [Build from source](AGENTS.md)

FreeBot is a Windows x64 chat app built with Tauri, Rust, React and SQLite. Pick a model per thread, keep a local history of completed conversations, and choose which providers can take over if one reaches its limit.

![Model picker in FreeBot with sample threads and provider status](docs/models.png)

## Development preview

The latest public Windows download remains 0.4.0. This branch contains the upcoming 0.5.0 installer and account preview. Guest chats stay local. Email and SMS delivery are pending. See [account hosting and privacy](ACCOUNTS.md) for details.

## Start chatting

1. Save any drafts and quit older copies from the tray. On Windows x64, run **FreeBot-0.5.0-Setup.exe** or use the portable **FreeBot-0.5.0.exe**. Both are unsigned and Windows SmartScreen may warn. Compare the file against **SHA256SUMS.txt** on the release page. The app uses WebView2. Uninstall keeps your chats unless you select the **Delete app data** checkbox.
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

## Agents and tools

Open **Agents** under Search. Start with Nova, Iris (editing) or Pip (review), or create your own. Edit the instructions, color and starting model. **New chat** opens a thread for that agent. **Usage** separates attempts by agent and model.

In a regular chat, select **Tools**, choose one action, then send your message.

- **Ask a teammate** sends the request and eligible conversation history to the other agent. A handoff lasts one turn. The reply identifies its author. Check model choices and fallback settings before sharing data.
- **Read and discuss** uses a relative path in the folder you chose for the agent. Review the destination before sending the file to a model. To attach a different file, use the native paperclip picker.
- **Write a document** shows the full path and text before creating or replacing a .txt or .md file. **More → Activity** offers Undo until the saved file or workspace changes. Undo data and action records are local and disappear when you delete the thread. No folder access is granted by default.
- **MCP servers** connects a trusted local Windows executable over stdio or a Streamable HTTP endpoint over HTTPS. The optional bearer token goes into Windows Credential Manager. Keep credentials out of URLs and arguments. The Blender preset requires a separate compatible server and Blender add-on. Connecting starts the chosen program with your Windows permissions. Local servers are unsandboxed and can access files outside the workspace. Only connect software you trust.
- Expand a tool to inspect its schema, choose the agent, and grant access. Enter JSON arguments or let the model suggest them. Review the server, tool and exact arguments before approving. Changed definitions require a refresh and fresh grants. The result is saved as chat text and can be sent with subsequent messages. A third-party tool may charge you or change external data.
- **Stop** cancels the turn and releases owned local processes. A remote server may already have acted. If the outcome is unknown, inspect the destination, then open **Activity** to mark done, allow a manual retry, or abort. FreeBot does not repeat an uncertain call automatically.

![The Agents page with three sample profiles](docs/agents.png)

### Privacy and usage

The public website hosts static files. The desktop app connects directly to the services configured on the PC running it. Each person supplies their own login or keys. No shared model account or FreeBot chat relay is provided. Anyone with access to your signed-in Windows session may be able to use your configured providers.

- Sending can share recent history and text attachments with the selected service and any enabled fallback. Providers may retain or train on data. Keep personal and confidential information out of cloud chats.
- **Private** allows only an enabled, installed local Ollama model and blocks handoffs and tools. Without Ollama it pauses. Messages sent in Private stay out of later cloud history even after you turn Private off. Earlier cloud messages cannot be recalled. To chat offline, explicitly select a local Ollama model in a normal thread. A local selection cannot fall back to cloud services. Switching back to a cloud model can send earlier local messages, so use a separate thread for cloud chats. Local history is unencrypted in `%APPDATA%\FreeBot\freebot.db`. API keys go in Windows Credential Manager via **Providers**. Never paste a key into chat.
- Drag providers or use the arrows to reorder them. FreeBot can retry temporary failures and skip exhausted providers. A switch appears in chat. Usage shows local attempts, reported tokens and available Codex limits. Provider dashboards are authoritative for billing.
- Use **+** to start a thread. Right-click for Pin, Rename or Delete. **Ctrl + K** searches. **Enter** sends or queues a message, **Shift + Enter** inserts a line and the square button stops generation. Drafts, queues and unfinished responses stay in memory.
- The paperclip accepts UTF-8 text up to 128 KiB. Use **Ctrl + Shift + 1–8** if another app reserves **Ctrl + 1–8**.

## Automation

1. Enable an installed local model under **Providers → Ollama**. Automation runs locally and uses no cloud credentials or credits.
2. Open **Schedules → New** to choose an agent or saved workflow. Set a date, daily or weekly time, or five-field cron expression, then preview the next runs. Calendar dates use the PC’s time zone. Recurring schedules use the selected IANA time zone, which defaults to Asia/Riyadh.
3. Use **Workflows** to connect a Trigger to Agent, Condition, Approval and Output steps. Conditions check whether the previous text contains a phrase. Output saves a local report in the run history. Start from one of the two templates.
4. Close the window to keep FreeBot in the Windows tray. Select **Open FreeBot** to return or **Quit FreeBot** to stop background schedules. The PC must be awake. After a missed run, FreeBot can skip it or queue a single catch-up. The scheduler prevents overlapping runs from the same schedule.
5. Open **Dashboard** to see reports, approvals, failures, and Stop controls. A scheduled run blocks at an Approval step. Manual workflow approvals require an explicit choice. Reports can’t call MCP servers, modify project files, run shell commands, post messages, or change permissions.

## Images, Library, and export

- Open the image button next to the chat composer. Choose **Cloudflare Workers AI** or **Local ComfyUI**, enter a prompt, and select **Generate**. The image appears in the thread and in **Library**. OpenAI Images and Gemini Nano Banana are marked **Paid** and prompt for consent each time.
- Add your Cloudflare account ID and a Workers AI token under **More → Settings**. FreeBot stores the token in Windows Credential Manager. Only mark **Workers Free** if you verified the plan in Cloudflare. If the account is paid or unverified, each request requires approval. FreeBot makes one request with no auto retries or provider switching. The free allocation is 10,000 Neurons per day. [Cloudflare pricing](https://developers.cloudflare.com/workers-ai/platform/pricing/)
- ComfyUI must run on this PC at **127.0.0.1:8188** with an installed, trusted Stable Diffusion checkpoint. Select **Find checkpoints** in Settings and save your choice. Private threads offer only local ComfyUI. FreeBot uses a fixed graph with standard nodes. Use a trusted ComfyUI installation and checkpoints.
- Search the Library by title, prompt or source. Filter by images, documents or reports. Open the source chat, preview the content, or save and reveal a local copy. Removing a Library item clears its stored copy. Deleting a thread removes its Library entries and leaves any file already saved to disk.
- **Skills** and **Memory** are editable text entries scoped to an agent and to public or private chat. **Logs** shows statuses and timestamps. **Export** writes an unencrypted JSON copy with private content optional. It excludes credential stores, logs and external tool configuration, and redacts stored keys and common credential formats from text. **Theme** changes the desktop appearance.

![FreeBot Library with sample images, a document and a report](docs/library.png)

## Release scope

Phase 4 adds a local report runner, schedules, and visual workflows. Workflow cycles are rejected and the runner enforces step, duration, and output token limits. Phase 5 adds images, the Library, more settings and a Windows installer. Scheduled tool allowlists, start at login, interactive MCP OAuth, and general shell access remain outside the release. The website runs the avatar demo in the browser and shows the desktop interface with sample data. Chat runs in the Windows app.

[MIT license](LICENSE) for FreeBot. [Inter license](INTER-LICENSE.txt) and [avatar preview dependencies](docs/NOTICES.txt) are included.
