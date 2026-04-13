# machina-watch

A lightweight background agent for Ubuntu Linux that regularly scans the local machine and gives operational insights through a simple local web chat UI.

This is a local-first, privacy-preserving agent by default. External AI (Ollama or OpenAI) is strictly opt-in.

## Architecture & How It Works

`machina-watch` relies on an efficient, tick-based architecture designed specifically to remain firmly under **1% CPU usage**. 
It maintains an active memory buffer of observations and serves a lightweight Axum-based web UI containing a terminal-style chat interface.

**Modules**:
- `daemon.rs`: The core loop. Intermittently ticks based on the configured intervals.
- `scanner.rs`: Collects metrics cleanly via Unix APIs (via `sysinfo`) and short processes (such as `journalctl`).
- `state.rs`: Holds an `RwLock` context sharing snapshot histories between the background loop and the web UI.
- `insights.rs`: A deterministic rule engine that analyzes machine state, acting as a fallback or a pre-processor for LLM context.
- `ai.rs`: Providers abstraction wrapping external and local LLMs (Ollama, OpenAI, Local rules). Only sends structured metric summaries—not raw unbounded logs.
- `chat_api.rs` and `web_ui.rs`: Provide the REST endpoints and the UI HTML directly embedded to minimize dependency footprint.

## Tradeoffs for Low CPU Usage (<1%)

- **Batched Incremental Retrieval**: It doesn’t aggressively read files in tight loops. It instead periodically samples (`sysinfo`) CPU, memory, and disks. 
- **Lightweight System Log Access**: Instead of consuming raw journal streams, it performs a very quiet CLI execution `journalctl -p err..emerg -n 10 -q` which is an extremely fast pointer read for newly updated error events.
- **Aggregator State Loop**: `state.rs` trims historical logs immediately. History is intentionally capped.
- **On-Demand LLM Generation**: LLM inferences are NOT run continuously. AI work is only triggered upon explicit chat interface queries. Background scanning does purely deterministic rule checks.

## Installation & Setup

1. **Install Rust**: If not already installed: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`
2. **Build Release**: 
   ```bash
   cargo build --release
   ```
3. **Move Binary**:
   ```bash
   mkdir -p ~/.cargo/bin
   cp target/release/machina-watch ~/.cargo/bin/
   ```

### Running

To run directly in the foreground (useful for testing):
```bash
~/.cargo/bin/machina-watch
```
The first boot creates a default config file and directories at `~/.machina-watch/`.

Once running, visit **http://127.0.0.1:8765** in your browser.

## Configuration

Located at `~/.machina-watch/config.toml`. It is hot-reloaded automatically.

### Example Configuration

```toml
port = 8765
scan_interval_seconds = 15
config_reload_interval_seconds = 10
state_retention_minutes = 60
max_log_events_kept = 500
enable_kernel_logs = true
enable_system_logs = true
top_n_processes = 10
disk_warning_threshold_percent = 85.0
memory_warning_threshold_percent = 85.0
swap_warning_threshold_percent = 60.0
log_level = "info"

[ai]
enabled = true
active_provider = "ollama"
fallback_provider = "local_rules"
request_timeout_seconds = 20
max_context_events = 30
max_context_chars = 12000
cache_ttl_seconds = 60
allow_external_calls = false

[ai.ollama]
base_url = "http://127.0.0.1:11434"
model = "phi3:latest" # Ensure you have this downloaded via `ollama pull phi3:latest` (or use gemma4:e2b)

# [ai.openai]
# api_key = "env:OPENAI_API_KEY" # Reads from system environment variables
# model = "gpt-4o-mini"
```

## Systemd daemon (User Service)

To run permanently in the background under your user:

1. Create a `systemd` directory: `mkdir -p ~/.config/systemd/user/`
2. Copy the unit file: `cp machina-watch.service ~/.config/systemd/user/`
3. Reload systemd: `systemctl --user daemon-reload`
4. Enable and start:
   ```bash
   systemctl --user enable machina-watch.service
   systemctl --user start machina-watch.service
   ```
5. Check status and logs:
   ```bash
   systemctl --user status machina-watch.service
   journalctl --user -fu machina-watch.service
   ```

---

## Telegram Interface

machina-watch can optionally act as a **Telegram bot**, giving you a secure mobile chat interface to your machine — alongside the existing local web UI.

Both channels share the same AI pipeline and system data.

### Security — private by default

Telegram access uses an **explicit allowlist**. The bot answers **no one** unless their Telegram user ID or chat ID is listed in your config. Unknown senders receive a denial message with zero system details. Unauthorized attempts are logged.

The bot token must **never** be committed to source control. Use an environment variable reference.

### Step 1 — Create a bot with BotFather

1. Open Telegram and search for **@BotFather**
2. Send `/newbot` and follow the prompts (choose a name and username)
3. Copy the bot token — it looks like `123456789:ABCdef...`

### Step 2 — Store the token securely

```bash
# Add to your shell profile (~/.bashrc or ~/.profile)
export TELEGRAM_BOT_TOKEN="123456789:ABCdefGHI..."

# Reload your shell
source ~/.bashrc
```

Or if running under systemd, add to the service environment:
```bash
systemctl --user edit machina-watch.service
# Add:
# [Service]
# Environment="TELEGRAM_BOT_TOKEN=123456789:ABCdef..."
```

### Step 3 — Find your Telegram user ID

Send any message to **@userinfobot** on Telegram. It will reply with your numeric user ID (e.g. `123456789`).

### Step 4 — Configure machina-watch

Add this section to `~/.machina-watch/config.toml`:

```toml
[telegram]
enabled                 = true
bot_token               = "env:TELEGRAM_BOT_TOKEN"
mode                    = "polling"
poll_interval_seconds   = 25
allowed_user_ids        = [123456789]   # ← your Telegram user ID
allowed_chat_ids        = []
max_message_chars       = 4000
request_timeout_seconds = 20
```

Config is **hot-reloaded** — no restart needed after editing.

### Step 5 — Send your first message

Start machina-watch and open a chat with your bot. Try:

| Command | Response |
|---------|----------|
| `/start` | Welcome message and command list |
| `/status` | Overall machine health |
| `/cpu` | CPU usage and top consumers |
| `/memory` | RAM and swap pressure |
| `/disk` | All storage volumes with free space |
| `/logs` | Recent critical journal errors |
| `/changes` | Recent metric deltas across scans |
| `/optimize` | Top actionable recommendations |
| `/provider` | Active AI provider chain |
| _Any question_ | Routed to local rules or AI |

**Example:**
> "Why is my machine slow?"
> "Is anything crash-looping?"
> "What's using all the memory?"

### How polling works

machina-watch uses **long-polling** (no public HTTPS endpoint required). It calls Telegram's `getUpdates` API, waits up to `poll_interval_seconds` for new messages, processes them, then loops. This is efficient and works behind any firewall or NAT.

### Disabling Telegram

Set `enabled = false` in the `[telegram]` section, or remove the section entirely. The local web UI is completely unaffected.

### Architecture note

Both the web UI and Telegram share the same answer engine (`chat_router::handle_question`). No logic is duplicated — Telegram is a second transport, not a second brain.

---

## Future Improvements

- **Sparkline trends**: Include lightweight array tracks for load average and memory to render SVG sparklines in the UI.
- **cgroup integrations**: Read `/sys/fs/cgroup` natively for docker container health checks if present.
- **Persistent Cursor Tracking**: Use a robust checkpoint for `journalctl` to not double-read error events if heavy log storms occur.
- **Telegram webhook mode**: Optional HTTPS webhook support for low-latency deployments behind a reverse proxy.
