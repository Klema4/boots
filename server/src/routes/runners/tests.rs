use super::*;
use crate::{
    auth::issue_device_token,
    connectors::tools::{ChatScope, build_tool_set},
};
use boots_client::{BootsClient, CreateBotRequest, StreamItem};
use futures::TryStreamExt;
use reqwest::Client;

const REMOTE: &str = "test-remote-runner-000000000000000000";
const LOCAL: &str = "test-local-runner-0000000000000000000";

struct Test {
    state: AppState,
    base: String,
    owner: Uuid,
    other: String,
    admin: String,
    http: Client,
    api: BootsClient,
    server: tokio::task::JoinHandle<()>,
}
impl Drop for Test {
    fn drop(&mut self) {
        self.server.abort();
        let _ = std::fs::remove_dir_all(&self.state.config.data_dir);
    }
}
impl Test {
    async fn start() -> anyhow::Result<Self> {
        let mut cfg = crate::config::Config::from_env()?;
        cfg.openrouter_api_key = None;
        cfg.jwt_secret = "test-000000000000000000000000000000".into();
        cfg.data_dir = std::env::temp_dir().join(format!("boots-test-{}", new_entity_id()));
        let pool = crate::db::init_pool(&cfg).await?;
        crate::db::run_migrations(&pool).await?;
        let owner = new_entity_id();
        let other = new_entity_id();
        for user in [owner, other] {
            sqlx::query("INSERT INTO principals(id,created_at,is_admin) VALUES(?,1,?)")
                .bind(user)
                .bind(user == owner)
                .execute(&pool)
                .await?;
        }
        let mut state = AppState::new(
            pool,
            cfg,
            crate::models::ModelRegistry::load(None)?,
            Default::default(),
        );
        state.runners = configure(
            &json!([
                {"owner":owner,"target":"local","token":LOCAL},
                {"owner":owner,"target":"remote","token":REMOTE}
            ])
            .to_string(),
            &state.config.jwt_secret,
        )?
        .into();
        let admin = issue_device_token(&state, &owner.to_string())?;
        let other = issue_device_token(&state, &other.to_string())?;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let base = format!("http://{}", listener.local_addr()?);
        let app = crate::routes::api_v1().with_state(state.clone());
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let test = Self {
            api: BootsClient::new(&base).with_token(admin.clone()),
            http: Client::new(),
            state,
            base,
            owner,
            other,
            admin,
            server,
        };
        test.worker(REMOTE, "capabilities", docker_probe(), 204)
            .await;
        Ok(test)
    }

    async fn chat(&self, name: &str) -> anyhow::Result<(Uuid, Uuid)> {
        let bot = self
            .api
            .create_bot(&CreateBotRequest {
                name: name.into(),
                instructions: Some("Private instructions".into()),
                ..Default::default()
            })
            .await?;
        let chat = self.api.create_session(&bot.id).await?;
        Ok((bot.id.parse()?, chat.session_id.parse()?))
    }

    async fn call(&self, (bot, sid): (Uuid, Uuid), args: Value) -> Result<Value, &'static str> {
        let mut tools = build_tool_set(&[]);
        tools.chat = Some(ChatScope {
            owner: self.owner.as_bytes().to_vec(),
            bot: bot.as_bytes().to_vec(),
            private_session: Some(sid),
        });
        attach(&self.state, &mut tools, "Delegate this task");
        Ok(invoke(&self.state, &tools, &args.to_string()).await?.1)
    }

    async fn worker(&self, token: &str, path: &str, data: Value, code: u16) -> Value {
        let response = self
            .http
            .post(format!("{}/v1/runner/{path}", self.base))
            .bearer_auth(token)
            .json(&data)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status().as_u16(), code);
        if code == 200 {
            response.json().await.unwrap()
        } else {
            Value::Null
        }
    }
    async fn claim(&self) -> Value {
        self.worker(REMOTE, "claim", Value::Null, 200).await
    }
    async fn policy(&self, token: &str, data: Value, code: u16) {
        let response = self
            .http
            .put(format!("{}/v1/settings/runners", self.base))
            .bearer_auth(token)
            .json(&data)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status().as_u16(), code);
    }
}

fn spawn() -> Value {
    json!({"action":"spawn","target":"remote","agent":"codex","task":"Check README"})
}

#[tokio::test]
async fn desktop_turn_to_worker_and_back() -> anyhow::Result<()> {
    let t = Test::start().await?;
    let (_, sid) = t.chat("Anna").await?;
    let sid = sid.to_string();
    let mut args = spawn();
    for expected in ["queued", "fixture reply"] {
        let token = t.api.list_messages(&sid, 100).await?.continuation_token;
        let mut request = Some(args);
        let stream = t
            .api
            .post_desktop_message(
                &sid,
                &token,
                "Check delegated work",
                vec![],
                move |prompt| {
                    let request = request.take();
                    async move {
                        assert!(!prompt.contains(REMOTE));
                        if let Some(args) = request {
                            assert!(prompt.contains(TOOL));
                            let marker = prompt
                                .split_once(r#""boots_call":""#)
                                .unwrap()
                                .1
                                .split('"')
                                .next()
                                .unwrap();
                            return Ok(json!({"boots_call":marker,"name":TOOL,"arguments":args})
                                .to_string());
                        }
                        assert!(prompt.contains(expected));
                        assert!(!prompt.contains("Available functions"));
                        Ok("Summary".into())
                    }
                },
            )
            .await?;
        let events: Vec<_> =
            tokio::time::timeout(std::time::Duration::from_secs(8), stream.try_collect()).await??;
        assert!(
            events
                .iter()
                .any(|e| matches!(e,StreamItem::ToolCompleted{tool,ok:true,..} if tool==TOOL))
        );
        let history = t.api.list_messages(&sid, 100).await?;
        let activity = &history.messages.last().unwrap().tool_results[0];
        assert_eq!(activity.tool, TOOL);
        if expected == "queued" {
            let job = t.claim().await;
            let id = job["id"].as_str().unwrap();
            assert!(activity.summary.contains(id));
            assert_eq!(job["task"], "Check README");
            assert!(!job.to_string().contains("Private instructions"));
            t.worker(REMOTE, id, json!({"status":"running"}), 200).await;
            t.worker(
                REMOTE,
                id,
                json!({"status":"done","result":"fixture reply"}),
                200,
            )
            .await;
            t.worker(REMOTE, id, json!({"status":"failed","result":"late"}), 409)
                .await;
        }
        args = json!({"action":"status"});
    }
    Ok(())
}

#[tokio::test]
async fn concurrent_claims_wait_for_capacity_and_reuse_workspace() -> anyhow::Result<()> {
    let t = Test::start().await?;
    let a = t.chat("One").await?;
    let b = t.chat("Two").await?;
    t.policy(&t.other, json!({"max_vms":5}), 403).await;
    for invalid in [
        json!({"max_vms":0}),
        json!({"idle_seconds":0}),
        json!({"reserve_cpu":4}),
        json!({"ram_budget_mib":1024}),
        json!({"vm":{"vcpu":1,"ram_mib":1024,"disk_mib":0}}),
    ] {
        t.policy(&t.admin, invalid, 422).await;
    }
    t.policy(
        &t.admin,
        json!({"max_vms":1,"idle_seconds":10,
        "overrides":{(a.0.to_string()):{"vcpu":2,"ram_mib":3072,"disk_mib":4096}}}),
        204,
    )
    .await;
    let saved: Value = t
        .http
        .get(format!("{}/v1/settings/runners", t.base))
        .bearer_auth(&t.admin)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(saved["idle_seconds"], 10);
    assert_eq!(saved["overrides"][a.0.to_string()]["disk_mib"], 4096);
    assert!(t.claim().await.is_null());
    let first = t.call(a, spawn()).await.unwrap();
    let waiting = t.call(b, spawn()).await.unwrap();
    let reuse = t.call(a, spawn()).await.unwrap();
    assert!(
        t.worker(REMOTE, "claim?stop_only=true", Value::Null, 200)
            .await
            .is_null()
    );
    let (x, y) = tokio::join!(t.claim(), t.claim());
    assert_ne!(x.is_null(), y.is_null());
    let job = if x.is_null() { y } else { x };
    assert_eq!(job["id"], first["id"]);
    assert_eq!(job["wake"], true);
    assert_eq!(job["limits"]["vcpu"], 2);
    let id = job["id"].as_str().unwrap();
    let generation = job["generation"].as_str().unwrap();
    t.worker(REMOTE, generation, json!({"status":"stopped"}), 409)
        .await;
    t.worker(REMOTE, id, json!({"status":"running"}), 200).await;
    assert!(t.claim().await.is_null());
    t.worker(REMOTE, id, json!({"status":"done","result":"saved"}), 200)
        .await;
    let warm = t.claim().await;
    assert_eq!(warm["wake"], false);
    assert_eq!(warm["id"], reuse["id"]);
    assert_eq!(warm["generation"], generation);
    let id = warm["id"].as_str().unwrap();
    t.worker(REMOTE, id, json!({"status":"running"}), 200).await;
    t.worker(REMOTE, id, json!({"status":"done","result":"ok"}), 200)
        .await;
    assert!(t.claim().await.is_null());
    sqlx::query("UPDATE runner_vms SET idle_since=idle_since-11")
        .execute(&t.state.pool)
        .await?;
    let stop = t
        .worker(REMOTE, "claim?stop_only=true", Value::Null, 200)
        .await;
    assert_eq!(stop["generation"], generation);
    assert_eq!(stop["workspace"], job["workspace"]);
    assert_eq!(stop["action"], "stop");
    assert!(t.claim().await.is_null());
    sqlx::query("UPDATE runner_vms SET retry_at=0")
        .execute(&t.state.pool)
        .await?;
    assert_eq!(t.claim().await, stop);
    t.worker(REMOTE, generation, json!({"status":"stopped"}), 200)
        .await;
    let job = t.claim().await;
    assert_eq!(job["id"], waiting["id"]);
    assert_eq!(job["wake"], true);
    t.call(a, spawn()).await.unwrap();
    sqlx::query("UPDATE agent_runs SET lease_until=0 WHERE status='starting'")
        .execute(&t.state.pool)
        .await?;
    let stop = t.claim().await;
    assert_eq!(stop["action"], "stop");
    t.worker(
        REMOTE,
        stop["generation"].as_str().unwrap(),
        json!({"status":"stopped"}),
        200,
    )
    .await;
    let awake = t.claim().await;
    assert_eq!(awake["bot_id"], a.0.to_string());
    assert_eq!(awake["wake"], true);
    assert_ne!(awake["generation"], generation);
    assert_eq!(awake["workspace"], warm["workspace"]);
    assert_ne!(awake["workspace"], job["workspace"]);
    Ok(())
}

#[tokio::test]
async fn local_requires_explicit_consent_and_runner_credentials() -> anyhow::Result<()> {
    let t = Test::start().await?;
    let a = t.chat("Local").await?;
    let b = t.chat("Other").await?;
    let mut args = spawn();
    args["target"] = json!("local");
    assert!(t.call(a, args.clone()).await.is_err());
    let mut tools = build_tool_set(&[]);
    tools.chat = Some(ChatScope {
        owner: t.owner.as_bytes().to_vec(),
        bot: a.0.as_bytes().to_vec(),
        private_session: Some(a.1),
    });
    attach(&t.state, &mut tools, "/run local check this");
    assert!(
        invoke(&t.state, &tools, &spawn().to_string())
            .await
            .is_err()
    );
    let (_, created) = invoke(&t.state, &tools, &args.to_string()).await.unwrap();
    let id = created["id"].as_str().unwrap();
    t.worker(&t.admin, "claim", Value::Null, 401).await;
    assert!(t.claim().await.is_null());
    let work = t.worker(LOCAL, "claim", Value::Null, 200).await;
    assert_eq!(work["id"], id);
    assert!(work.get("generation").is_none());
    t.worker(REMOTE, id, json!({"status":"running"}), 404).await;
    let cancel = json!({"action":"cancel","id":id});
    assert!(t.call(b, cancel.clone()).await.is_err());
    assert_eq!(t.call(a, cancel).await.unwrap()["status"], "cancelling");
    assert_eq!(
        t.worker(LOCAL, id, json!({"status":"starting"}), 200).await["status"],
        "cancelling"
    );
    t.worker(LOCAL, id, json!({"status":"cancelled"}), 200)
        .await;
    assert_eq!(
        t.call(a, json!({"action":"status"})).await.unwrap()["status"],
        "cancelled"
    );
    assert!(t.claim().await.is_null());
    Ok(())
}

#[tokio::test]
async fn budgets_bound_admission_and_expiry_is_final() -> anyhow::Result<()> {
    let t = Test::start().await?;
    let a = t.chat("Alpha").await?;
    let b = t.chat("Beta").await?;
    let mut invalid = spawn();
    invalid["limits"] = json!({"vcpu":99});
    assert!(t.call(a, invalid).await.is_err());
    let first = t.call(a, spawn()).await.unwrap();
    let cancelled = t.call(b, spawn()).await.unwrap();
    let cancel = json!({"action":"cancel","id":cancelled["id"]});
    assert_eq!(t.call(b, cancel).await.unwrap()["status"], "cancelled");
    t.call(b, spawn()).await.unwrap();
    t.policy(
        &t.admin,
        json!({"max_vms":3,"cpu_budget":2,"reserve_cpu":1}),
        204,
    )
    .await;
    let work = t.claim().await;
    assert_eq!(work["id"], first["id"]);
    let id = work["id"].as_str().unwrap();
    assert!(t.claim().await.is_null());
    t.policy(
        &t.admin,
        json!({"max_vms":3,"ram_budget_mib":4096,"reserve_ram_mib":2048}),
        204,
    )
    .await;
    assert!(t.claim().await.is_null());
    sqlx::query("UPDATE agent_runs SET deadline=1 WHERE status='queued'")
        .execute(&t.state.pool)
        .await?;
    assert_eq!(
        t.call(b, json!({"action":"status"})).await.unwrap()["status"],
        "expired"
    );
    t.policy(&t.admin, json!({}), 204).await;
    assert!(t.claim().await.is_null());
    t.worker(REMOTE, id, json!({"status":"running"}), 200).await;
    let cancel = json!({"action":"cancel","id":id});
    t.call(a, cancel).await.unwrap();
    assert_eq!(
        t.worker(REMOTE, id, json!({"status":"running"}), 200).await["status"],
        "cancelling"
    );
    t.worker(REMOTE, id, json!({"status":"cancelled"}), 200)
        .await;
    assert_eq!(t.claim().await["action"], "stop");
    Ok(())
}

#[tokio::test]
async fn revoked_access_fences_pending_work_and_rejects_late_reports() -> anyhow::Result<()> {
    let t = Test::start().await?;
    let a = t.chat("Shared").await?;
    t.call(a, spawn()).await.unwrap();
    let job = t.claim().await;
    sqlx::query("UPDATE bots SET is_global=1 WHERE id=?")
        .bind(a.0)
        .execute(&t.state.pool)
        .await?;
    assert!(t.call(a, spawn()).await.is_err());
    t.worker(
        REMOTE,
        job["id"].as_str().unwrap(),
        json!({"status":"running"}),
        409,
    )
    .await;
    assert_eq!(t.claim().await["action"], "stop");
    Ok(())
}

fn docker_probe() -> Value {
    json!({"linux":true,"python":true,"curl":true,"unprivileged":true,"docker":true,"cgroups":true,"image":true})
}

#[tokio::test]
async fn runtime_switch_requires_admin_fresh_host_and_empty_pool() -> anyhow::Result<()> {
    let t = Test::start().await?;
    let vm = json!({"runtime":"kvm"});
    let setup = format!("{}/v1/settings/runners/setup", t.base);
    assert_eq!(
        t.http
            .get(&setup)
            .bearer_auth(&t.other)
            .send()
            .await?
            .status(),
        403
    );
    let status: Value = t
        .http
        .get(&setup)
        .bearer_auth(&t.admin)
        .send()
        .await?
        .json()
        .await?;
    assert_eq!(status["manual_only"], false);
    assert_eq!(status["hosts"][0]["missing"]["docker"], json!([]));
    let mut probe = json!({"linux":true,"python":true,"curl":true,"unprivileged":true,"kvm":false,"qemu":true,"assets_verified":true,"cgroup_v2":true,"systemd_user":true});
    t.worker(REMOTE, "capabilities", probe.clone(), 204).await;
    t.policy(&t.admin, vm.clone(), 409).await;
    probe["kvm"] = json!(true);
    t.worker(LOCAL, "capabilities", probe.clone(), 403).await;
    t.worker(REMOTE, "capabilities", probe.clone(), 204).await;
    t.policy(&t.other, vm.clone(), 403).await;
    t.policy(
        &t.admin,
        json!({"runtime":"kvm","ram_budget_mib":4096}),
        422,
    )
    .await;
    t.policy(&t.admin, vm, 204).await;
    let a = t.chat("Micro").await?;
    t.call(a, spawn()).await.unwrap();
    t.worker(REMOTE, "capabilities", docker_probe(), 204).await;
    assert!(t.claim().await.is_null());
    t.worker(REMOTE, "capabilities", probe.clone(), 204).await;
    let r = t
        .state
        .runners
        .iter()
        .find(|r| r.target == Target::Remote)
        .unwrap();
    r.probe.lock().unwrap().as_mut().unwrap().0 -= std::time::Duration::from_secs(61);
    assert!(t.claim().await.is_null());
    t.worker(REMOTE, "capabilities", probe, 204).await;
    let job = t.claim().await;
    assert_eq!(job["runtime"], "kvm");
    t.worker(REMOTE, "capabilities", docker_probe(), 204).await;
    t.policy(&t.admin, json!({"runtime":"docker"}), 409).await;
    t.worker(
        REMOTE,
        job["id"].as_str().unwrap(),
        json!({"status":"failed","result":"test shutdown"}),
        200,
    )
    .await;
    let stop = t.claim().await;
    assert_eq!(stop["runtime"], "kvm");
    t.worker(
        REMOTE,
        stop["generation"].as_str().unwrap(),
        json!({"status":"stopped"}),
        200,
    )
    .await;
    t.policy(&t.admin, json!({"runtime":"docker"}), 204).await;
    Ok(())
}

#[cfg(unix)]
impl Test {
    fn supervisor(&self, target: &str, answer: &str) -> tokio::process::Child {
        tokio::process::Command::new("python3")
            .args(["-I", "tests/runner_fixture.py", &self.base])
            .arg(&self.state.config.data_dir)
            .args([target, answer])
            .env(
                "BOOTS_RUNNER_TOKEN",
                if target == "local" { LOCAL } else { REMOTE },
            )
            .kill_on_drop(true)
            .spawn()
            .unwrap()
    }
}

#[cfg(unix)]
#[tokio::test]
async fn local_supervisor_drains_stderr_parses_stdout_and_terminates_cli() -> anyhow::Result<()> {
    use std::time::Duration;
    let t = Test::start().await?;
    let chat = t.chat("CLI").await?;
    let mut tools = build_tool_set(&[]);
    tools.chat = Some(ChatScope {
        owner: t.owner.as_bytes().to_vec(),
        bot: chat.0.as_bytes().to_vec(),
        private_session: Some(chat.1),
    });
    attach(&t.state, &mut tools, "/run local check README");
    for (agent, task, consent, expected) in [
        ("codex", "README", "yes", "codex ok"),
        ("claude", "README", "yes", "claude ok"),
        ("antigravity", "README", "yes", "antigravity ok"),
        (
            "codex",
            "README fail",
            "yes",
            "Process exited 17 (140000 stderr bytes)",
        ),
        (
            "codex",
            "README overflow",
            "yes",
            "CLI output limit exceeded",
        ),
        ("codex", "README", "no", "Local run declined"),
        ("codex", "README wait", "yes", "cancelled"),
    ] {
        let request = json!({"action":"spawn","target":"local","agent":agent,"task":task});
        let (_, created) = invoke(&t.state, &tools, &request.to_string())
            .await
            .unwrap();
        let mut worker = t.supervisor("local", consent);
        if expected == "cancelled" {
            tokio::time::timeout(Duration::from_secs(6), async {
                while !t.state.config.data_dir.join("started").exists() {
                    tokio::time::sleep(Duration::from_millis(40)).await;
                }
            })
            .await?;
            assert_eq!(
                t.call(chat, json!({"action":"status"})).await.unwrap()["status"],
                "running"
            );
            t.call(chat, json!({"action":"cancel","id":created["id"]}))
                .await
                .unwrap();
        }
        assert!(worker.wait().await?.success());
        let status = t.call(chat, json!({"action":"status"})).await.unwrap();
        if expected == "cancelled" {
            assert_eq!(status["status"], "cancelled");
            assert!(t.state.config.data_dir.join("terminated").exists());
        } else {
            assert_eq!(status["result"], expected);
            assert_eq!(
                status["status"],
                if expected.ends_with(" ok") {
                    "done"
                } else {
                    "failed"
                }
            );
        }
    }
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn remote_supervisor_reports_idle_and_acknowledges_stop() -> anyhow::Result<()> {
    let t = Test::start().await?;
    let a = t.chat("Remote").await?;
    t.call(a, spawn()).await.unwrap();
    let mut policy = t.api.runner_policy().await?;
    policy["idle_seconds"] = json!(10);
    t.api.save_runner_policy(&policy).await?;
    assert_eq!(t.api.runner_setup().await?.queued, 1);
    assert!(t.supervisor("remote", "").wait().await?.success());
    let status = t.call(a, json!({"action":"status"})).await.unwrap();
    assert_eq!(status["result"], "guest only");
    let setup = t.api.runner_setup().await?;
    assert_eq!(
        (setup.active, setup.idle, setup.stopping, setup.queued),
        (0, 1, 0, 0)
    );
    sqlx::query("UPDATE runner_vms SET idle_since=1")
        .execute(&t.state.pool)
        .await?;
    assert!(t.supervisor("remote", "").wait().await?.success());
    let setup = t.api.runner_setup().await?;
    assert_eq!((setup.active, setup.idle, setup.stopping), (0, 0, 0));
    Ok(())
}

#[cfg(unix)]
impl Test {
    async fn wait_computer(
        &self,
        name: &str,
        state: &str,
    ) -> anyhow::Result<boots_client::runners::Computer> {
        use std::time::Duration;
        tokio::time::timeout(Duration::from_secs(12), async {
            loop {
                let view = self
                    .api
                    .computer(name, boots_client::runners::ComputerAction::Inspect)
                    .await?;
                if view.state == state {
                    return Ok(view);
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        })
        .await?
    }
    async fn wait_phase(&self, phase: &str) -> anyhow::Result<boots_client::runners::Install> {
        use std::time::Duration;
        tokio::time::timeout(Duration::from_secs(14), async {
            loop {
                if let Some(status) = self.api.installer(None).await?
                    && status.phase == phase
                {
                    return Ok(status);
                }
                tokio::time::sleep(Duration::from_millis(150)).await;
            }
        })
        .await?
    }
}
#[tokio::test]
async fn display_mode_is_admin_only_and_preserves_resource_policy() -> anyhow::Result<()> {
    let t = Test::start().await?;
    let other = BootsClient::new(&t.base).with_token(t.other.clone());
    let mut policy = t.api.runner_policy().await?;
    assert_eq!(policy["display_mode"], "on_demand");
    assert_eq!(policy["web"], false);
    assert_eq!(policy["vault_env"], false);
    assert!(
        other
            .patch_computers(&json!({"vault_env":true}))
            .await
            .is_err()
    );
    t.api.patch_computers(&json!({"vault_env":true})).await?;
    policy["vault_env"] = json!(true);
    assert!(other.patch_computers(&json!({"web":true})).await.is_err());
    assert!(
        t.api
            .patch_computers(&json!({"web":true,"display_mode":"desktop"}))
            .await
            .is_err()
    );
    t.api.patch_computers(&json!({"web":true})).await?;
    policy["web"] = json!(true);
    assert_eq!(t.api.runner_policy().await?, policy);
    assert!(other.save_display_mode("desktop").await.is_err());
    assert!(t.api.save_display_mode("unknown").await.is_err());
    for name in ["desktop", "headless", "on_demand"] {
        t.api.save_display_mode(name).await?;
        policy["display_mode"] = json!(name);
        assert_eq!(t.api.runner_policy().await?, policy);
    }
    policy.as_object_mut().unwrap().remove("display_mode");
    t.api.save_runner_policy(&policy).await?;
    assert_eq!(t.api.runner_policy().await?["display_mode"], "on_demand");
    Ok(())
}

#[cfg(unix)]
async fn chat_terminal(t: &Test, sid: Uuid) -> anyhow::Result<()> {
    let sid = sid.to_string();
    let token = t.api.list_messages(&sid, 100).await?.continuation_token;
    let mut first = true;
    let stream=t.api.post_desktop_message(&sid,&token,"Check Python in your Linux computer",vec![],move|prompt|{
        let initial=std::mem::take(&mut first);
        async move {
            if initial {
                assert!(prompt.contains("dedicated Linux computer"));
                let marker=prompt.split_once(r#""boots_call":""#).unwrap().1.split('"').next().unwrap();
                Ok(json!({"boots_call":marker,"name":terminal::TOOL,"arguments":{"action":"shell","command":"python3 -V"}}).to_string())
            }else{
                assert!(prompt.contains("fixture-interpreter"));
                let defs=prompt.split("Conversation in order").next().unwrap();
                assert!(!defs.contains("save_memory") && !defs.contains("agent_run"));
                Ok("Verified".into())
            }
        }
    }).await?;
    let events: Vec<_> = stream.try_collect().await?;
    assert!(
        events.iter().any(
            |e| matches!(e,StreamItem::ToolCompleted{tool,ok:true,..} if tool==terminal::TOOL)
        )
    );
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn installer_pairs_blocks_retries_and_consumes_approval_once() -> anyhow::Result<()> {
    use tokio::io::AsyncWriteExt;
    let t = Test::start().await?;
    let other = BootsClient::new(&t.base).with_token(t.other.clone());
    let begin = json!({"action":"begin","runtime":"docker"});
    assert!(other.installer(Some(begin.clone())).await.is_err());
    assert!(other.installer(None).await.is_err());
    let initial = t.api.installer(Some(begin)).await?.unwrap();
    let code = initial.code.unwrap();
    assert!(t.api.installer(None).await?.unwrap().code.is_none());
    let root = &t.state.config.data_dir;
    let mut helper = tokio::process::Command::new("python3")
        .args(["-I", "tests/installer_fixture.py", &t.base])
        .arg(root)
        .stdin(std::process::Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    helper
        .stdin
        .take()
        .unwrap()
        .write_all(format!("{code}\n").as_bytes())
        .await?;
    let blocked = t.wait_phase("blocked").await?;
    assert!(blocked.approval().is_none());
    t.worker(
        &code,
        "installer",
        json!({"event":"pair","hostname":"again"}),
        403,
    )
    .await;
    assert!(
        t.api
            .installer(Some(
                json!({"action":"approve","id":blocked.id,"approval":blocked.plan["approval"]})
            ))
            .await
            .is_err()
    );
    std::fs::write(root.join("fixed"), "")?;
    t.api
        .installer(Some(json!({"action":"retry","id":blocked.id})))
        .await?;
    let review = t.wait_phase("review").await?;
    let request = review.approval().unwrap();
    assert!(other.installer(Some(request.clone())).await.is_err());
    assert!(
        t.api
            .installer(Some(
                json!({"action":"approve","id":review.id,"approval":"wrong"})
            ))
            .await
            .is_err()
    );
    t.state.install.lock().await.as_mut().unwrap().review_until = 0;
    assert!(t.api.installer(Some(request.clone())).await.is_err());
    assert!(!root.join("built").exists());
    t.api
        .installer(Some(json!({"action":"retry","id":review.id})))
        .await?;
    let fresh = t.wait_phase("review").await?;
    assert!(t.api.installer(Some(request)).await.is_err());
    // Even if the server approval still matches, a modified host input must invalidate apply.
    std::fs::write(root.join("Dockerfile"), "changed locally")?;
    t.api.installer(fresh.approval()).await?;
    let changed = t.wait_phase("failed").await?;
    assert!(!root.join("built").exists());
    std::fs::copy("../vm-runner/worker/Dockerfile", root.join("Dockerfile"))?;
    t.api
        .installer(Some(json!({"action":"retry","id":changed.id})))
        .await?;
    let valid = t.wait_phase("review").await?.approval().unwrap();
    t.api.installer(Some(valid.clone())).await?;
    assert!(t.api.installer(Some(valid)).await.is_err());
    let ready = t.wait_phase("ready").await?;
    assert_eq!(ready.events, ["validating", "building", "rechecking"]);
    assert_eq!(ready.probe["image"], true);
    assert!(root.join("built").exists());
    let (bot, sid) = t.chat("Computer").await?;
    let name = bot.to_string();
    use boots_client::runners::ComputerAction::{Inspect, Stop, Wake};
    assert_eq!(t.api.computer(&name, Inspect).await?.state, "not_set_up");
    assert!(t.api.computer(&name, Wake).await.is_err());
    let connect = json!({"action":"connect","id":ready.id});
    assert!(other.installer(Some(connect.clone())).await.is_err());
    t.api.installer(Some(connect)).await?;
    assert_eq!(
        t.wait_phase("connected").await?.browser_sandbox,
        Some(false)
    );
    let mut tools = build_tool_set(&[]);
    tools.chat = Some(ChatScope {
        owner: t.owner.as_bytes().to_vec(),
        bot: bot.as_bytes().to_vec(),
        private_session: None,
    });
    terminal::attach(&t.state, &mut tools, true).await;
    assert!(tools.computer_host.is_none());
    tools.chat.as_mut().unwrap().private_session = Some(sid);
    terminal::attach(&t.state, &mut tools, true).await;
    assert!(tools.computer_host.is_some());
    assert!(tools.computer_images);
    for args in [
        r#"{"action":"screen"}"#,
        r#"{"action":"click","x":0,"y":0}"#,
        r#"{"action":"click","x":0,"y":0,"workspace":"other"}"#,
    ] {
        assert!(
            terminal::invoke(&t.state, &tools, args, &mut None)
                .await
                .is_err()
        );
    }
    let status = r#"{"action":"status"}"#;
    assert_eq!(
        terminal::invoke(&t.state, &tools, status, &mut None)
            .await
            .unwrap()["state"],
        "sleeping"
    );
    assert!(
        terminal::invoke(
            &t.state,
            &tools,
            r#"{"action":"shell","command":"whoami","workspace":"other"}"#,
            &mut None
        )
        .await
        .is_err()
    );
    assert_eq!(t.api.computer(&name, Inspect).await?.state, "sleeping");
    assert!(!root.join("wakes").exists());
    assert!(other.computer(&name, Inspect).await.is_err());
    assert!(other.computer(&name, Wake).await.is_err());
    let mut policy = t.api.runner_policy().await?;
    policy["max_vms"] = json!(1);
    t.api.save_runner_policy(&policy).await?;
    let active = t.api.computer(&name, Wake).await?;
    assert_eq!(active.state, "starting");
    assert!(t.api.computer(&name, Wake).await.is_err());
    let second = t.chat("Other bot").await?.0.to_string();
    assert!(t.api.computer(&second, Wake).await.is_err());
    assert!(t.claim().await.is_null());
    let running = t.wait_computer(&name, "running").await?;
    assert!(running.inventory.unwrap().contains("test.txt"));
    assert!(running.preview.unwrap().starts_with("iVBORw0KGgo"));
    assert!(t.api.computer(&second, Inspect).await?.preview.is_none());
    assert!(t.api.computer(&second, Inspect).await?.inventory.is_none());
    let id = active.generation.unwrap();
    // A legacy helper has no display. Inject only a display registration to
    // exercise owner, bot, generation, and stop checks against a real session.
    let watch = json!({"generation":id,"viewer":new_entity_id(),"mode":"watch","after":0});
    assert!(!running.desktop);
    assert!(!running.web);
    assert!(t.api.patch_computers(&json!({"web":true})).await.is_err());
    assert!(t.api.computer_desktop(&name, &watch).await.is_err());
    t.state
        .install
        .lock()
        .await
        .as_mut()
        .unwrap()
        .screens
        .insert(id.parse()?, Default::default());
    assert!(t.api.computer(&name, Inspect).await?.desktop);
    assert!(other.computer_desktop(&name, &watch).await.is_err());
    assert!(t.api.computer_desktop(&second, &watch).await.is_err());
    assert_eq!(
        t.api.computer_desktop(&name, &watch).await?["control"],
        false
    );
    let mut close = watch.clone();
    close["mode"] = json!("close");
    t.api.computer_desktop(&name, &close).await?;
    assert!(other.computer(&name, Stop(id.clone())).await.is_err());
    assert!(t.api.computer(&second, Stop(id.clone())).await.is_err());
    assert_eq!(
        t.api.computer(&name, Stop(id.clone())).await?.state,
        "stopping"
    );
    assert!(t.api.computer_desktop(&name, &watch).await.is_err());
    t.wait_computer(&name, "sleeping").await?;
    t.api.save_display_mode("headless").await?;
    chat_terminal(&t, sid).await?;
    chat_vault(&t, bot, sid).await?;
    t.api.save_display_mode("on_demand").await?;
    assert_eq!(
        t.api
            .computer(&name, Inspect)
            .await?
            .display_mode
            .as_deref(),
        Some("headless")
    );
    assert!(t.api.computer_desktop(&name, &watch).await.is_err());
    assert!(t.api.computer(&name, Stop(id)).await.is_err());
    t.wait_computer(&name, "running").await?;
    let keys = std::fs::read_to_string(root.join("wakes"))?;
    let expected = queue::workspace(t.owner, bot);
    assert_eq!(
        keys.lines().collect::<Vec<_>>(),
        [expected.as_str(), expected.as_str()]
    );
    sqlx::query("UPDATE runner_vms SET idle_since=1")
        .execute(&t.state.pool)
        .await?;
    t.wait_computer(&name, "sleeping").await?;
    sqlx::query("UPDATE bots SET is_global=1 WHERE id=?")
        .bind(bot)
        .execute(&t.state.pool)
        .await?;
    assert!(t.api.computer(&name, Inspect).await.is_err());
    assert!(t.api.computer(&name, Wake).await.is_err());
    assert!(
        terminal::invoke(&t.state, &tools, status, &mut None)
            .await
            .is_err()
    );
    helper.kill().await?;
    Ok(())
}

#[cfg(unix)]
async fn chat_vault(t: &Test, bot: Uuid, sid: Uuid) -> anyhow::Result<()> {
    let save: boots_client::vault::Save = serde_json::from_value(json!({
        "revision":0, "item":{"name":"DATABASE_URL","auth":"basic","computer":true},
        "value":"postgresql://analyst:fixture-password@db.example.org/reports"
    }))?;
    let list = t.api.save_vault(&bot.to_string(), &save).await?;
    let mut tools = build_tool_set(&[]);
    tools.chat = Some(ChatScope {
        owner: t.owner.as_bytes().to_vec(),
        bot: bot.as_bytes().to_vec(),
        private_session: Some(sid),
    });
    let args = json!({"action":"shell", "vault_env":"DATABASE_URL", "command":"boots-vault \"$DATABASE_URL\" 'SELECT 1'"}).to_string();
    crate::vault::attach(&t.state, &mut tools).await;
    terminal::attach(&t.state, &mut tools, false).await;
    assert!(!tools.system_note.contains("DATABASE_URL"));
    assert!(
        terminal::invoke(&t.state, &tools, &args, &mut None)
            .await
            .is_err()
    );
    t.api.patch_computers(&json!({"vault_env":true})).await?;
    let sid = sid.to_string();
    let token = t.api.list_messages(&sid, 100).await?.continuation_token;
    let mut first = true;
    let stream=t.api.post_desktop_message(&sid,&token,"Read the database on your computer",vec![],move|prompt|{
        let initial=std::mem::take(&mut first);
        async move {
            assert!(!prompt.contains("fixture-password") && !prompt.contains("db.example.org"));
            if initial {
                assert!(prompt.contains("DATABASE_URL") && prompt.contains("vault_env"));
                let marker=prompt.split_once(r#""boots_call":""#).unwrap().1.split('"').next().unwrap();
                Ok(json!({"boots_call":marker,"name":terminal::TOOL,"arguments":{
                    "action":"shell","command":"boots-vault \"$DATABASE_URL\" 'SELECT 1'","vault_env":"DATABASE_URL"
                }}).to_string())
            }else{
                assert!(prompt.contains("fixture-rows"));
                Ok("Verified".into())
            }
        }
    }).await?;
    let events: Vec<_> = stream.try_collect().await?;
    assert!(
        events.iter().any(
            |e| matches!(e,StreamItem::ToolCompleted{tool,ok:true,..} if tool==terminal::TOOL)
        )
    );
    for bad in [
        args.replace("DATABASE_URL", "OTHER"),
        args.replace("SELECT 1", "reflect"),
    ] {
        assert!(
            terminal::invoke(&t.state, &tools, &bad, &mut None)
                .await
                .is_err()
        );
    }
    t.api
        .remove_vault(&bot.to_string(), "DATABASE_URL", list.revision)
        .await?;
    assert!(
        terminal::invoke(&t.state, &tools, &args, &mut None)
            .await
            .is_err()
    );
    Ok(())
}
