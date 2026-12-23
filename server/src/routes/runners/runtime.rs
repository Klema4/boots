//! Capabilities belong to the remote host. Never infer them from the API host.
use super::*;
use crate::auth::AuthPrincipal;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Runtime {
    #[default]
    Docker,
    Kvm,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Probe {
    linux: bool,
    python: bool,
    docker: bool,
    cgroups: bool,
    image: bool,
    kvm: bool,
    qemu: bool,
    assets_verified: bool,
    systemd_user: bool,
    cgroup_v2: bool,
    unprivileged: bool,
    curl: bool,
    hostname: Option<String>,
}

impl Runner {
    fn missing(&self, runtime: Runtime) -> Vec<&'static str> {
        let Ok(value) = self.probe.lock() else {
            return vec!["probe"];
        };
        let Some((at, p)) = value.as_ref() else {
            return vec!["probe"];
        };
        if at.elapsed() >= Duration::from_secs(60) {
            return vec!["probe"];
        }
        p.missing(runtime)
    }
    pub(super) fn ready(&self, runtime: Runtime) -> bool {
        self.missing(runtime).is_empty()
    }
}

pub(super) async fn probe(
    State(s): State<AppState>,
    headers: HeaderMap,
    Json(probe): Json<Probe>,
) -> Result<Status, Status> {
    let runner = authenticate(&s, &headers)?;
    if runner.target != Target::Remote {
        return Err(Status::FORBIDDEN);
    }
    if probe
        .hostname
        .as_deref()
        .is_some_and(|v| !install::valid_host(v))
    {
        return Err(Status::BAD_REQUEST);
    }
    *runner
        .probe
        .lock()
        .map_err(|_| Status::INTERNAL_SERVER_ERROR)? = Some((Instant::now(), probe));
    Ok(Status::NO_CONTENT)
}

pub(super) async fn setup(
    State(s): State<AppState>,
    a: AuthPrincipal,
) -> Result<Json<Value>, Status> {
    super::super::members::admin(&s.pool, &a).await?;
    let mut tx = s.pool.begin_with("BEGIN IMMEDIATE").await.map_err(db)?;
    queue::expire(&mut tx, now_unix()).await?;
    let (active, idle, stopping) = sqlx::query_as::<_, (i64, i64, i64)>(
        "SELECT count(*) FILTER (WHERE idle_since IS NULL AND NOT stopping),
                count(*) FILTER (WHERE idle_since IS NOT NULL AND NOT stopping),
                count(*) FILTER (WHERE stopping) FROM runner_vms",
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(db)?;
    let queued: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM agent_runs WHERE target='remote' AND status='queued'",
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(db)?;
    tx.commit().await.map_err(db)?;
    let hosts: Vec<_> = s
        .runners
        .iter()
        .filter(|r| r.target == Target::Remote)
        .map(|r| {
            let name = r.probe.lock().ok().and_then(|p| {
                p.as_ref().and_then(|(at, p)| {
                    (at.elapsed() < Duration::from_secs(60))
                        .then(|| p.hostname.clone())
                        .flatten()
                })
            });
            json!({"owner":r.owner,"hostname":name,"missing":{
            "docker":r.missing(Runtime::Docker),"kvm":r.missing(Runtime::Kvm)}})
        })
        .collect();
    // Display-only steps. There is deliberately no command execution endpoint.
    Ok(Json(
        json!({"active":active,"idle":idle,"stopping":stopping,"queued":queued,"hosts":hosts,"valid_seconds":60,"manual_only":false,
        "steps":{
            "probe":"No recent supervisor report. Choose Set up to connect a host.",
            "linux":"Select a Linux runner host.",
            "python":"Install Python 3.11 or newer.",
            "curl":"Check the signed curl package in your host package manager.",
            "unprivileged":"Use a dedicated, non-root service account.",
            "docker":"Check Docker Engine 24+ on the local socket under the runner account.",
            "cgroups":"Verify Docker has delegated cgroups v2 CPU, memory and PID limits.",
            "image":"Verify SOURCES.sha256 and review python3 admin.py plan docker in the worker directory.",
            "kvm":"Use x86_64 with hardware virtualization enabled and access to /dev/kvm API 12.",
            "qemu":"Verify qemu-system-x86 7.2 or newer with seccomp.",
            "systemd_user":"Check systemctl --user status and systemd-run under the service account.",
            "cgroup_v2":"Delegate cgroups v2 CPU, RAM and PID controllers including memory.swap.max.",
            "assets_verified":"Check vm-assets/SHA256SUMS or review python3 admin.py plan kvm in a fresh worker directory."
        }}),
    ))
}

impl Probe {
    pub(super) fn missing(&self, runtime: Runtime) -> Vec<&'static str> {
        let p = self;
        let checks: &[(&str, bool)] = match runtime {
            Runtime::Docker => &[
                ("linux", p.linux),
                ("python", p.python),
                ("unprivileged", p.unprivileged),
                ("curl", p.curl),
                ("docker", p.docker),
                ("cgroups", p.cgroups),
                ("image", p.image),
            ],
            Runtime::Kvm => &[
                ("linux", p.linux),
                ("python", p.python),
                ("unprivileged", p.unprivileged),
                ("curl", p.curl),
                ("kvm", p.kvm),
                ("qemu", p.qemu),
                ("assets_verified", p.assets_verified),
                ("systemd_user", p.systemd_user),
                ("cgroup_v2", p.cgroup_v2),
            ],
        };
        checks
            .iter()
            .copied()
            .filter_map(|(name, ok)| (!ok).then_some(name))
            .collect()
    }
}
impl Probe {
    pub(super) fn buildable(&self) -> bool {
        self.docker && self.cgroups
    }
}
