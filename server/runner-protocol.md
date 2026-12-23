# Delegating a Boots chat task

Boots stores delegated work in its database. Run the included outbound supervisor separately under a trusted account. A server with no runners configured offers no delegation tool. No permanent VM is needed per bot.

## How to use it

Configure the server and the matching runner first. In a private chat, ask “Delegate a README review to Codex in the remote sandbox.” For a paired computer, start the message with `/run local `, for example `/run local Ask Claude to review the README`. Ask for the latest run's status in that chat or cancel a specific run by UUID. The prefix permits a local tool call for one turn. The model still requests the tool. A job ID in the activity row confirms that Boots accepted the request. Closing the chat does not cancel accepted work.

The chat model selected in the picker can use the same Boots tool from the OpenRouter API or desktop WebSocket. The existing desktop generation process keeps its restrictions on native tools. A worker runs a **separate CLI subprocess** with its own credentials and permissions. The model API only requests work and receives the status or result. A worker never receives the chat history, device JWT, model key or runner token as a job field. The model writes the task, so review sensitive content before allowing local work. Task and result text are stored in SQLite. A status query sends output back to the current chat provider.

`agent_run` accepts one action alone at the start of a turn. Shared bots, automated routines and bot-to-bot consultations cannot use it. A later model turn can request status. Boots does not append unsolicited replies or replay interrupted work.

```json
{"action":"spawn","target":"remote","agent":"codex","task":"Check README"}
```
```json
{"action":"status"}
```
```json
{"action":"cancel","id":"<run UUID>"}
```

Status also accepts an explicit ID. All IDs are scoped to the current private session. A result includes `id`, `target`, `agent`, `status`, `deadline` in UTC Unix seconds and nullable `result`. Targets are `local` and `remote`. Agents are `codex`, `claude` and `antigravity`. No paths, executable names, shell flags, resource overrides or API credentials are accepted.

## Server configuration

Set `BOOTS_RUNNERS` in the protected server environment to a one-line JSON array. Use the account UUID from `boots-server accounts` and a different high-entropy secret of at least 32 printable ASCII bytes for each owner and target. The placeholders below are intentionally invalid. Restart after changing the mapping. Only provision the targets you use.

```json
[{"owner":"<UUID>","target":"remote","token":"<remote secret>"},{"owner":"<UUID>","target":"local","token":"<local secret>"}]
```

Use one logical supervisor per mapping. Configure its fixed Boots HTTPS origin and only its own secret, outside the guest. Keep TLS verification on, refuse redirects, redact Authorization headers and keep runner credentials out of CLI environments. Rotate a credential by replacing it on both ends. Drain VMs before removing a mapping. Unacknowledged VMs still consume capacity.

## Starting a supervisor

Use Python 3.11+ on Linux or macOS and a trusted absolute PATH. Inject the matching secret as `BOOTS_RUNNER_TOKEN` through the service environment. Use an HTTPS origin. HTTP is accepted only on numeric loopback for tests. Run one of these commands from the repository.

```sh
python3 -I scripts/boots-runner.py --server https://boots.example.org --target local
python3 -I scripts/boots-runner.py --server https://boots.example.org --target remote --backend /opt/boots/guest-adapter --slots 2
```

Local execution needs a terminal. Approve the displayed agent and exact task by typing `yes` for each job. The supervisor resolves `codex`, `claude` or `agy` before changing into a private workspace below `~/.boots-work` (configurable with `--root`). Use a dedicated OS account with preconfigured CLI credentials and review its CLI permissions. A local CLI can access account data and use subscriptions. A working directory alone provides no isolation. Only the final answer or a short failure reason is returned. stdout is limited to 8 MiB and stderr to 1 MiB. Cancellation terminates the process group. Do not use agents that daemonize.

Remote CLI work requires a trusted operator adapter at the specified absolute path. The supervisor calls the executable directly with one fixed action argument. Each invocation reads one JSON object from stdin and writes one JSON object to stdout. Exit nonzero on failure. Keep durable generation state across calls and check ownership, resource limits, deadlines and cancellation before acting.

| Action | Input | Successful output |
|---|---|---|
| probe | `{}` | Validated host flags described below |
| prepare | Full run claim | `{"ready":true}` after wake or reuse and quota checks |
| run | Full run claim | `{"result":"final answer"}` from the isolated CLI |
| stop | generation, runtime, workspace and bot_id | `{"stopped":true}` once the generation cannot run again |

The operator adapter must implement guest CLI launch, credential separation, workspace persistence, host quota enforcement and a watchdog. On SIGTERM or lost authorization, stop outstanding work. The [Worker v2 package](../vm-runner/worker/README.md) supports individual sandbox operations over JSONL and provides no authenticated guest CLI or provider networking. Its bridge below is a separate transport. Do not pass it as `--backend` or translate a task directly into a shell command. Without an adapter, leave remote CLI claims disabled.

## In-app setup

An admin opens **Settings → Account → Sandbox limits**, selects the runtime and chooses **Set up Docker** or **Set up QEMU/KVM**. Compare the registered CLI supervisor names with the intended host. From a trusted checkout on that host run `python3 -I scripts/boots-setup.py` as its dedicated unprivileged service account. Verify the HTTPS origin independently before entering the five-minute code at the hidden prompt. Keep the helper running. Pairing authorizes a specific setup session, never an agent job. Each server process has one setup slot, lost on restart.

Boots shows the paired host, checks, build effects and plan SHA-256. Review **Copy full plan** to see each input digest. Drain all machines before **Approve & build**. A new review is required after five minutes or a retry. Only the paired helper can consume the approval, once within 30 seconds. It recalculates the local plan before invoking the fixed worker build. No root shell, package installation, user-supplied command arguments or passwords are supported. System dependencies require separate host approval. The helper publishes only recognized build stages and probes again. Check the local host after any disconnect during a build. Do not assume failure or repeat an uncertain operation. The build can replace the local worker image and create VM assets.

## Computer card

After a successful probe, save the matching runtime and choose **Enable computers** to authorize the paired helper for private bots on this server. Leave the terminal open. This service works independently of the optional remote CLI adapter. It uses the existing Worker pool, its local policy template and a fixed guest inventory operation. The server authorizes each owner's bot, bounds admission and rejects concurrent CLI and Computer reservations for the same bot. A worker template above the admitted CPU, RAM or workspace limit fails closed. Changes to the local template require a helper restart. Use a supervised account with storage quotas and a trusted checkout.

**Computer → Bot’s computer** opens the selected bot's status. Only **Wake** starts a guest. **Refresh** and authenticated GET requests never extend the idle timer. **Stop** targets the displayed generation. The server releases capacity only after the host confirms shutdown. Guests on a disconnected host stay reserved until that same host reconnects and cleans its namespace. Re-pair after restarting either process. Retain the protected `~/.local/state/boots-computer` directory and enter the same origin. Stop machines before disconnecting or changing runtime.

The detail shows the last lifecycle event, OS and workspace entries at wake, and an optional existing `/work/preview.png` up to 36 KiB and 1024 × 768. Inventory and image are restricted to the owner and discarded on shutdown. No live desktop or control port is exposed. A separate CLI guest can report lifecycle status through the existing runner lease. It does not share the helper's files or credentials.

## Hardware checks and manual setup

Docker is the default. QEMU/KVM requires x86_64 Linux, KVM API 12, QEMU 7.2+ with seccomp, systemd user scopes with delegated cgroups v2 CPU, RAM, swap and PID controls and verified guest assets. Check enforcement again before each launch. Never fall back to emulation, Docker or the host. A local PC is independent of this setting.

1. Under a dedicated non-root account in a trusted copy of `vm-runner/worker`, check `sha256sum -c SOURCES.sha256` and run `python3 admin.py probe`. Review `python3 admin.py plan docker` or `python3 admin.py plan kvm` and the signed host package candidates per SETUP.md. Builds require Docker Engine 24+ with BuildKit. Already built KVM guests can run without Docker.
2. Only after explicit manual approval of that plan, run `python3 admin.py apply docker --approve '<approved SHA-256>'` or the corresponding `kvm` command locally. Never pipe the generated approval into apply. Verify the protected vm-assets manifest independently. Probe again. The manual alternative does not require pairing.
3. For the adapter's probe action use `python3 admin.py probe | python3 -I /path/to/boots/scripts/runner-probe.py`. Check both exit codes. Clear flags for any backend the adapter cannot support. The supervisor posts the flags to `POST /v1/runner/capabilities` every 30 seconds. Reports expire after 60 seconds or a server restart. Missing checks block new claims. Stop commands remain available.
4. Inspect `GET /v1/settings/runners/setup` with the admin device token. Each host lists missing checks by runtime. The steps map contains display-only instructions. Drain all reserved machines before changing runtime. A switch to `docker` or `kvm` requires recent matching capabilities from every configured remote host. The API returns 409 on conflict. Use separate state directories for the two backends. Never restore guest files across trust boundaries.

## Admin limits

The admin's device JWT authorizes `GET` and `PUT /v1/settings/runners`. PUT replaces the policy. Omitted keys take their defaults. GET returns the effective policy. The defaults below are examples for sizing, not a measurement of available hardware. Set host totals at or below real capacity. Leave room for supervisor and hypervisor overhead in the reserves.

```json
{
  "runtime": "docker",
  "vm": {"vcpu": 1, "ram_mib": 2048, "disk_mib": 8192},
  "overrides": {},
  "max_vms": 2,
  "idle_seconds": 120,
  "cpu_budget": 4,
  "ram_budget_mib": 8192,
  "reserve_cpu": 1,
  "reserve_ram_mib": 2048
}
```

Each override maps a bot UUID to a complete VM size. Valid sizes have 1–256 vCPU, 256–1,048,576 MiB of RAM and 256–16,777,216 MiB of disk quota. Choose 1–1,024 concurrent VMs and 1–86,400 idle seconds. Each size must fit both budgets after subtracting the host reserves. KVM reservations include an additional 256 MiB per machine for QEMU. A successful PUT returns 204. Invalid values return 422 and non-admins receive 403. Reductions below current reservations return 409. A size change takes effect after the existing VM stops, before the next task. The local computer uses no server VM capacity.

One SQLite write transaction checks global CPU, RAM and VM count and reserves capacity before handing out a wake command. Starting, running, idle and stopping machines all count. Jobs wait up to 300 seconds, with at most 32 queued per owner. The oldest eligible job wins within a runner. A warm workspace can run while a cold one waits for capacity. Each target serializes work per bot. There is no busy wait or automatic retry of a job.

### Companion settings

Open **Settings → Account → Sandbox limits → Check hosts** as an admin. Select Docker or QEMU/KVM to view setup requirements and edit the default size, host limits, reserves and idle timeout. **Refresh status** reads the latest reported checks and active, idle, stopping and queued counts. **Save limits** validates the policy on the server. Edit per-bot overrides via the API. The panel preserves loaded overrides when saving. Reopen settings after concurrent policy edits.

## Runner protocol

All calls use JSON and `Authorization: Bearer <runner secret>`. The server binds the owner and target from the credential. Use outbound requests only. Keep polling while guests are idle so Boots can request shutdown.

1. `POST /v1/runner/claim` with no body. A JSON `null` means no action. Use `?stop_only=true` while execution slots are full to continue retiring idle guests. Pause between empty polls. No VM is created by a null poll. A run response is shown below. The local variant omits `runtime`, `generation`, `limits` and `wake`.
2. Before starting any work, confirm `{"status":"starting"}` with `POST /v1/runner/{id}`. Continue sending starting heartbeats during boot. Check the returned status before each transition. For remote work use a persistent volume keyed by the authenticated owner and `bot_id`. With `wake:true` create the specified generation and mount that volume. With `wake:false` reuse only the matching generation. Fail closed if the VM is missing or any CPU, RAM or storage quota cannot be enforced. Never fall back to the host. A disk quota must cover downloads and the persistent workspace.
3. When ready, report `{"status":"running"}` and await confirmation before launching the CLI. Use a fixed executable mapping (`codex`, `claude`, `agy`), a controlled workspace, a restricted environment and structured stdin. Never interpret task text as a command. A local runner should show the exact task for user approval before launching. The remote supervisor must enforce isolation outside the guest. Keep runner credentials and the control socket inaccessible to worker processes.
4. Repeat the current status at least every 5 seconds. Responses contain `status`. On `cancelling`, stop the job tree and any pending wake, then report `{"status":"cancelled"}`. Use `{"status":"done","result":"..."}` or `{"status":"failed","result":"..."}` for actual outcomes. Redact secrets and cap results at 10,000 characters and the JSON request at 64 KiB. Cancellation cannot undo completed actions. Successful work becomes idle. Failed and cancelled remote work triggers cleanup.
5. On `{"action":"stop","generation":"...","bot_id":"..."}`, stop only that generation, preserve its persistent volume and report `{"status":"stopped"}` to `POST /v1/runner/{generation}` after verifying it is gone. Stop commands can repeat after 15 seconds. Make stop idempotent and prevent delayed starts of a retired generation. The next accepted wake has a fresh generation and the same workspace key.

```json
{
  "action": "run", "id": "<run UUID>", "bot_id": "<bot UUID>",
  "workspace": "<48 lowercase hex digits derived from owner and bot>",
  "target": "remote", "runtime": "docker", "agent": "codex", "task": "Check README",
  "deadline": 1893456000, "lease_seconds": 45,
  "generation": "<VM UUID>", "wake": true,
  "limits": {"vcpu": 1, "ram_mib": 2048, "disk_mib": 8192}
}
```

A job has 900 seconds from claim and a renewable 45-second lease. On loss of contact stop before lease expiry, including during boot. Reject stale replies or new starts after the deadline. A 401, 404 or 409 on a job update revokes authority to continue. Never replay a task after losing a completion response. On supervisor restart reconcile old guests before serving new work. Use an independent host watchdog to shut down orphaned guests if the supervisor disappears. Boots evaluates expiry on claims, reports and chat actions. Only a stop acknowledgement releases remote capacity. Idle timing depends on the polling interval. The server alone cannot shut down an unreachable host.

## Worker v2 JSONL bridge

The optional Rust example keeps one Python supervisor alive and relays JSON Lines for a **trusted** local controller. Run it beside a reviewed copy of the [worker package](../vm-runner/worker/SETUP.md) on a host with the selected runtime and working cgroups v2. The example uses the normal enforcement mode. No model or chat endpoint opens this privileged pipe.

```sh
cargo run --locked -p boots-server --example worker_bridge -- /path/worker.py /path/policy.json /private/state docker
cargo run --locked -p boots-server --example worker_bridge -- /path/worker.py /path/policy.kvm.json /private/state kvm
```

For each operation generate a fresh UUID and copy the server-supplied `workspace` from the authenticated claim or stop response. The example below uses test values.

```json
{"id":"019bb1e3-e000-7000-8000-000000000001","workspace":"0123456789abcdef0123456789abcdef0123456789abcdef","operation":{"op":"status"}}
```

The bridge translates `workspace` to the worker's `agent` namespace, flattens the operation and checks reply IDs, including out-of-order results. Boots derives the stable workspace from the owner and bot UUIDs. The separate `agent` field in a Boots job identifies a CLI. Never treat a free-text task as a shell command. Only the trusted supervisor may select a reviewed operation and bind a workspace. Verify the current generation before forwarding a stop. The Python process does not know generations.

| Operation | Arguments | Controller action |
|---|---|---|
| status | none | Inspect running state and saved bytes without waking |
| shell | cmd | Check exit and output |
| browse, download | url, name | Apply the host allowlist and check the returned file |
| export | name | Verify path inside the private outbox, bytes and SHA-256, then deliver only to the owner. Never include a host path in chat. |
| stop | none | Confirm running is false before acknowledging a generation |

Work operations wake the selected sandbox on demand. Only the last saved /work snapshot survives. Treat `busy` and `capacity` as temporary refusal. Back off within the lease and job deadline. Do not retry an uncertain operation. The prototype cannot interrupt one in-flight shell call. Keep cancellation pending until the controller verifies stop. Use worker timeouts and supervision. Stop polling the job if authorization is lost.

The prototype uses one fixed template per supervisor. Check `cpu_milli <= vcpu * 1000` and `ram_mib` against each admission. Keep `max_running`, `budget_milli`, `budget_mib` and `reserve_mib` at least as restrictive as the server policy. Its `work_mib` caps tmpfs and individual archives. This does not guarantee a total persistent disk quota across exports and snapshots. Provision that separately or refuse the job. The bridge illustrates the pipe only. It does not poll HTTP, launch a CLI, implement a file delivery service or provide VM-level isolation.

## Verification

```sh
cargo test --locked --all-targets -p boots-server -p boots-client -p boots-stream -p boots-gpui
cargo build --locked -p boots-server --example worker_bridge
python3 -I server/tests/runner_contract.py target/debug/examples/worker_bridge
```

Tests exercise the desktop WebSocket, injected OpenRouter SSE, authenticated HTTP runner calls, SQLite migrations, contention, budgets, cancellation, sharing changes, timeout, reuse and renewed wake. On Unix the tests use fake local executables, a pseudo-terminal and a simulated guest adapter. The bridge contract test uses synthetic Worker v2 probe data and reversed replies. These tests consume no provider credits and start no real guest.
