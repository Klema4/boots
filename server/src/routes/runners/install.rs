//! One short-lived, admin-owned setup session. No shell, paths or host URLs in the protocol.
use super::*;
use crate::auth::AuthPrincipal;
use rand::{RngCore, rngs::OsRng};
use ring::digest::{SHA256, digest};
use runtime::{Probe, Runtime};

const DENIED: Status = Status::FORBIDDEN;
const CONFLICT: Status = Status::CONFLICT;

fn secret() -> String {
    let mut bytes = [0u8; 24];
    OsRng.fill_bytes(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
pub(super) fn valid_host(s: &str) -> bool {
    (1..=128).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b))
}
fn sha(data: &str) -> String {
    digest(&SHA256, data.as_bytes())
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
// admin.py hashes Python JSON with sorted keys and spaces after separators.
// This plan contains only printable ASCII strings, arrays and objects.
fn canonical(v: &Value) -> String {
    match v {
        Value::Object(obj) => {
            let mut items: Vec<_> = obj
                .iter()
                .map(|(k, v)| format!("{}: {}", json!(k), canonical(v)))
                .collect();
            items.sort();
            format!("{{{}}}", items.join(", "))
        }
        Value::Array(a) => format!(
            "[{}]",
            a.iter().map(canonical).collect::<Vec<_>>().join(", ")
        ),
        _ => v.to_string(),
    }
}
fn valid_plan(runtime: Runtime, plan: &Value) -> bool {
    let mut v = plan.clone();
    let Some(doc) = v.as_object_mut() else {
        return false;
    };
    let Some(Value::String(hash)) = doc.remove("approval") else {
        return false;
    };
    let kvm = runtime == Runtime::Kvm;
    let mut files = vec!["Dockerfile", "guest.py", "bench.py"];
    if plan["files"].get("vault.py").is_some() {
        files.push("vault.py");
    }
    if plan["files"].get("desktop.py").is_some() {
        if plan["files"].get("appearance.py").is_some() {
            files.push("appearance.py");
        }
        files.extend(["desktop.py", "boots.svg", "InstrumentSans.ttf", "OFL.txt"]);
    }
    let mut packages = vec!["python3", "curl", "docker.io"];
    if kvm {
        files.extend(["Dockerfile.kvm", "vm_guest.py", "vm_init.sh"]);
        packages.extend(["qemu-system-x86", "systemd"]);
    }
    let is_hash = |s: &str| {
        s.len() == 64
            && s.bytes()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    };
    doc.len() == 7 + usize::from(kvm)
        && v["backend"] == json!(runtime)
        && v["action"] == "build and tag boots-worker:local"
        && (!kvm || v["extra"] == "create new vm-assets with Linux, initrd and ext4")
        && v["arch"].as_str().is_some_and(valid_host)
        && v["base"]
            .as_str()
            .and_then(|s| s.strip_prefix("debian@sha256:"))
            .is_some_and(is_hash)
        && v["installer_sha256"].as_str().is_some_and(is_hash)
        && v["host_packages_manual"] == json!(packages)
        && v["files"].as_object().is_some_and(|o| {
            o.len() == files.len()
                && files
                    .iter()
                    .all(|f| o.get(*f).and_then(Value::as_str).is_some_and(is_hash))
        })
        && hash == sha(&canonical(&v))
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Control {
    Begin { runtime: Runtime },
    Connect { id: Uuid },
    Retry { id: Uuid },
    Approve { id: Uuid, approval: String },
    Close { id: Uuid },
}
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "snake_case")]
pub(super) enum Stage {
    Validating,
    Building,
    Layers,
    Exporting,
    Verifying,
    Rechecking,
}
#[derive(Deserialize)]
#[serde(tag = "event", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Event {
    Pair {
        hostname: String,
    },
    Poll {},
    Computer {
        update: computer::Update,
    },
    Plan {
        id: Uuid,
        probe: Probe,
        plan: Value,
        assets_present: bool,
    },
    Progress {
        id: Uuid,
        stage: Stage,
    },
    Finished {
        id: Uuid,
        probe: Probe,
        success: bool,
    },
    Failed {
        id: Uuid,
    },
}
pub(crate) struct Install {
    admin: String,
    pub(super) key: String,
    pub(super) computer: Option<String>,
    pub(super) modes: std::collections::HashMap<Uuid, policy::DisplayMode>,
    pub(super) terminal: bool,
    pub(super) vault_env: bool,
    pub(super) interactive: bool,
    pub(super) browser_sandbox: Option<bool>,
    pub(super) jobs: std::collections::HashMap<Uuid, terminal::Job>,
    pub(super) screens: std::collections::HashMap<Uuid, desktop::Screen>,
    pub(super) id: Uuid,
    pub(super) runtime: Runtime,
    pub(super) phase: &'static str,
    host: Option<String>,
    pub(super) expires: i64,
    plan: Value,
    probe: Option<Probe>,
    pub(super) last: i64,
    events: Vec<Stage>,
    pub(super) review_until: i64,
}
impl Install {
    pub(super) fn alive(&self) -> bool {
        self.expires > now_unix()
    }
    pub(super) fn online(&self) -> bool {
        self.host.is_some() && self.alive() && self.last + 45 > now_unix()
    }
    fn busy(&self) -> bool {
        self.alive() && matches!(self.phase, "approved" | "applying")
    }
    fn view(&self) -> Value {
        let phase = if !self.alive() || (self.phase == "review" && now_unix() >= self.review_until)
        {
            "expired"
        } else {
            self.phase
        };
        json!({"id":self.id,"runtime":self.runtime,"phase":phase,"hostname":self.host,"online":self.online(),
            "interactive":self.interactive, "browser_sandbox":self.browser_sandbox, "vault_env":self.vault_env,
            "terminal":self.terminal && self.online() && phase=="connected",
            "probe":self.probe,"plan":self.plan,"events":self.events,
            "expires":if phase=="review"{self.review_until}else{self.expires}})
    }
}
pub(super) async fn building(s: &AppState) -> bool {
    s.install.lock().await.as_ref().is_some_and(Install::busy)
}
pub(super) async fn read(
    State(s): State<AppState>,
    a: AuthPrincipal,
) -> Result<Json<Value>, Status> {
    super::super::members::admin(&s.pool, &a).await?;
    let lock = s.install.lock().await;
    Ok(Json(
        lock.as_ref()
            .filter(|x| x.admin == a.principal_id)
            .map(Install::view)
            .unwrap_or(Value::Null),
    ))
}
pub(super) async fn control(
    State(s): State<AppState>,
    a: AuthPrincipal,
    Json(action): Json<Control>,
) -> Result<Json<Value>, Status> {
    super::super::members::admin(&s.pool, &a).await?;
    // Same lock order as claim. Keep new jobs out between checking the pool and granting approval.
    let mut tx = s.pool.begin_with("BEGIN IMMEDIATE").await.map_err(db)?;
    let occupied = sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM runner_vms)")
        .fetch_one(&mut *tx)
        .await
        .map_err(db)?;
    let runtime = policy::Policy::load(&mut tx).await?.runtime;
    let mut lock = s.install.lock().await;
    let now = now_unix();
    if let Control::Begin { runtime } = action {
        if lock.as_ref().is_some_and(|x| {
            x.busy()
                || (x.phase == "connected" && x.online())
                || (x.alive() && x.admin != a.principal_id)
        }) {
            return Err(CONFLICT);
        }
        let code = secret();
        let session = Install {
            admin: a.principal_id,
            key: sha(&code),
            computer: None,
            modes: Default::default(),
            terminal: false,
            vault_env: false,
            interactive: false,
            browser_sandbox: None,
            jobs: Default::default(),
            screens: Default::default(),
            id: new_entity_id(),
            runtime,
            phase: "pairing",
            host: None,
            expires: now + 300,
            plan: Value::Null,
            probe: None,
            last: 0,
            events: vec![],
            review_until: 0,
        };
        let mut view = session.view();
        view["code"] = json!(code);
        *lock = Some(session);
        return Ok(Json(view));
    }
    let x = lock
        .as_mut()
        .filter(|x| x.admin == a.principal_id)
        .ok_or(DENIED)?;
    match action {
        Control::Connect { id }
            if id == x.id && x.phase == "ready" && x.online() && x.runtime == runtime =>
        {
            x.phase = "connecting";
            x.expires = now + 120;
        }
        Control::Close { id }
            if id == x.id && !x.busy() && !(x.phase == "connected" && x.online() && occupied) =>
        {
            *lock = None;
            return Ok(Json(Value::Null));
        }
        Control::Retry { id }
            if id == x.id
                && x.online()
                && !x.busy()
                && !matches!(x.phase, "connected" | "connecting" | "inspecting") =>
        {
            x.id = new_entity_id();
            x.phase = "inspecting";
            x.plan = Value::Null;
            x.probe = None;
            x.events.clear();
        }
        Control::Approve { id, approval }
            if id == x.id
                && x.phase == "review"
                && x.online()
                && x.review_until > now
                && x.plan["approval"] == approval
                && !occupied =>
        {
            tracing::info!(admin=%x.admin,host=?x.host,%id,%approval,"approved worker build");
            x.phase = "approved";
            x.expires = now + 30;
        }
        _ => return Err(CONFLICT),
    }
    Ok(Json(x.view()))
}
pub(super) async fn host(
    State(s): State<AppState>,
    headers: HeaderMap,
    Json(event): Json<Event>,
) -> Result<Json<Value>, Status> {
    let token = headers
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .ok_or(Status::UNAUTHORIZED)?;
    let key = sha(token);
    let admin = {
        let lock = s.install.lock().await;
        let x = lock
            .as_ref()
            .filter(|x| x.key == key && x.alive())
            .ok_or(DENIED)?;
        x.admin.clone()
    };
    super::super::members::admin(
        &s.pool,
        &AuthPrincipal {
            principal_id: admin,
        },
    )
    .await?;
    if let Event::Computer { update } = event {
        return computer::exchange(&s, key, update).await;
    }
    let mut lock = s.install.lock().await;
    let x = lock
        .as_mut()
        .filter(|x| x.key == key && x.alive())
        .ok_or(DENIED)?;
    let now = now_unix();
    if let Event::Pair { hostname } = event {
        if x.phase != "pairing" || !valid_host(&hostname) {
            return Err(DENIED);
        }
        let token = secret();
        x.key = sha(&token);
        x.host = Some(hostname);
        x.phase = "inspecting";
        x.last = now;
        x.expires = now + 1200;
        return Ok(Json(json!({"token":token,"runtime":x.runtime})));
    }
    if x.phase == "pairing" {
        return Err(DENIED);
    }
    x.last = now;
    let mut reply = json!({"id":x.id,"action":"wait"});
    match event {
        Event::Poll {} => {
            if x.phase == "connecting" {
                reply["action"] = json!("connect")
            }

            if x.phase == "inspecting" {
                reply["action"] = json!("inspect")
            }
            if x.phase == "approved" {
                if x.review_until <= now {
                    return Err(CONFLICT);
                }
                x.phase = "applying";
                x.expires = now + 2100;
                reply["action"] = json!("apply");
                reply["approval"] = x.plan["approval"].clone();
            }
        }
        Event::Plan {
            id,
            probe,
            plan,
            assets_present,
        } if id == x.id && x.phase == "inspecting" && valid_plan(x.runtime, &plan) => {
            let missing = probe.missing(x.runtime);
            let kvm = x.runtime == Runtime::Kvm;
            x.phase = if missing.is_empty() {
                "ready"
            } else if missing == [if kvm { "assets_verified" } else { "image" }]
                && probe.buildable()
                && (!kvm || (!assets_present && plan["arch"] == "x86_64"))
            {
                "review"
            } else {
                "blocked"
            };
            x.review_until = (now + 300).min(x.expires);
            x.probe = Some(probe);
            x.plan = plan;
        }
        Event::Progress { id, stage } if id == x.id && x.phase == "applying" => {
            if x.events.last() != Some(&stage) && x.events.len() < 32 {
                x.events.push(stage)
            }
        }
        Event::Finished { id, probe, success } if id == x.id && x.phase == "applying" => {
            x.phase = if success && probe.missing(x.runtime).is_empty() {
                "ready"
            } else {
                "failed"
            };
            x.expires = now + 1200;
            x.probe = Some(probe);
            tracing::info!(%id,admin=%x.admin,host=?x.host,result=x.phase,"worker build finished");
        }
        Event::Failed { id }
            if id == x.id && matches!(x.phase, "inspecting" | "applying" | "connecting") =>
        {
            x.phase = "failed";
            x.expires = now + 1200;
        }
        _ => return Err(CONFLICT),
    }
    Ok(Json(reply))
}

#[cfg(unix)]
#[test]
fn accepts_only_worker_plans_bound_to_the_requested_backend() {
    for (mode, runtime) in [("docker", Runtime::Docker), ("kvm", Runtime::Kvm)] {
        let output = std::process::Command::new("python3")
            .args(["-I", "../vm-runner/worker/admin.py", "plan", mode])
            .output()
            .unwrap();
        assert!(output.status.success());
        let mut plan: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert!(valid_plan(runtime, &plan));
        assert!(!valid_plan(
            if mode == "docker" {
                Runtime::Kvm
            } else {
                Runtime::Docker
            },
            &plan
        ));
        plan["files"]["Dockerfile"] = json!("0".repeat(64));
        assert!(!valid_plan(runtime, &plan));
    }
}
