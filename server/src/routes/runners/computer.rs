//! A paired Computer provides a workspace snapshot and an optional isolated desktop.
//! GET never wakes, prolongs a lease or exposes another owner's workspace.
use super::*;
use crate::auth::AuthPrincipal;
use base64::{Engine, engine::general_purpose::STANDARD};
use sqlx::SqliteConnection;

#[derive(Deserialize, PartialEq)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Action {
    Wake {},
    Stop { generation: Uuid },
}

pub(super) async fn get(
    State(s): State<AppState>,
    a: AuthPrincipal,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, Status> {
    computer(s, a, id, None).await
}
pub(super) async fn change(
    State(s): State<AppState>,
    a: AuthPrincipal,
    Path(id): Path<Uuid>,
    Json(action): Json<Action>,
) -> Result<Json<Value>, Status> {
    computer(s, a, id, Some(action)).await
}
async fn log(conn: &mut SqliteConnection, bot: Uuid, event: &str) -> Result<(), Status> {
    sqlx::query(
        "INSERT INTO computer_events(bot_id,event,at) SELECT id,?,? FROM bots WHERE id=?
        ON CONFLICT(bot_id) DO UPDATE SET event=excluded.event,at=excluded.at",
    )
    .bind(event)
    .bind(now_unix())
    .bind(bot)
    .execute(conn)
    .await
    .map_err(db)?;
    Ok(())
}
pub(super) async fn reserve(
    conn: &mut SqliteConnection,
    policy: &policy::Policy,
    owner: Uuid,
    bot: Uuid,
    key: &str,
) -> Result<Uuid, Status> {
    let generation = new_entity_id();
    let size = policy.size(bot);
    if !policy.fits(conn, Some(size)).await? {
        return Err(Status::TOO_MANY_REQUESTS);
    }
    let added = sqlx::query(
        "INSERT INTO runner_vms(generation,owner,bot_id,vcpu,ram_mib,disk_mib,computer,started_at)
                VALUES(?,?,?,?,?,?,?,?) ON CONFLICT(bot_id) DO NOTHING",
    )
    .bind(generation)
    .bind(owner)
    .bind(bot)
    .bind(size.vcpu)
    .bind(size.ram_mib)
    .bind(size.disk_mib)
    .bind(key)
    .bind(now_unix())
    .execute(&mut *conn)
    .await
    .map_err(db)?;
    if added.rows_affected() != 1 {
        return Err(Status::CONFLICT);
    }
    log(conn, bot, "Wake requested").await?;
    Ok(generation)
}

async fn computer(
    s: AppState,
    a: AuthPrincipal,
    bot: Uuid,
    action: Option<Action>,
) -> Result<Json<Value>, Status> {
    let owner = Uuid::parse_str(&a.principal_id).map_err(|_| Status::FORBIDDEN)?;
    let mut tx = if action.is_none() {
        s.pool.begin().await
    } else {
        s.pool.begin_with("BEGIN IMMEDIATE").await
    }
    .map_err(db)?;
    sqlx::query("SELECT 1 FROM bot_scope WHERE owner=? AND bot=? AND NOT shared")
        .bind(owner)
        .bind(bot)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db)?
        .ok_or(Status::NOT_FOUND)?;
    let policy = policy::Policy::load(&mut tx).await?;
    let (host, web) = {
        let lock = s.install.lock().await;
        let current = lock
            .as_ref()
            .filter(|x| x.phase == "connected" && x.runtime == policy.runtime && x.online());
        (
            current.and_then(|x| x.computer.clone()),
            current.is_some_and(|x| x.web(&policy)),
        )
    };
    match action {
        Some(Action::Wake {}) => {
            let key = host.as_ref().ok_or(Status::CONFLICT)?;
            reserve(&mut tx, &policy, owner, bot, key).await?;
        }
        Some(Action::Stop { generation }) => {
            let found=sqlx::query("UPDATE runner_vms SET stopping=1 WHERE generation=? AND owner=? AND bot_id=? AND (computer IS NOT NULL OR idle_since IS NOT NULL)")
                .bind(generation).bind(owner).bind(bot).execute(&mut *tx).await.map_err(db)?;
            if found.rows_affected() != 1 {
                return Err(Status::CONFLICT);
            }
            log(&mut tx, bot, "Stop requested").await?;
        }
        None => {}
    }
    let last =
        sqlx::query_as::<_, (String, i64)>("SELECT event,at FROM computer_events WHERE bot_id=?")
            .bind(bot)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db)?;
    let failed = last.as_ref().is_some_and(|x| x.0 == "Start failed");
    let mut view = json!({"web":web,"runtime":policy.runtime,"display_mode":policy.display_mode,"configured":host.is_some(),"log":last,"idle_seconds":policy.idle_seconds,
        "state":if host.is_none(){"not_set_up"}else if failed{"error"}else{"sleeping"}});
    #[derive(sqlx::FromRow)]
    struct Machine {
        generation: Uuid,
        computer: Option<String>,
        idle_since: Option<i64>,
        stopping: bool,
        inventory: Option<String>,
        preview: Option<String>,
    }
    if let Some(vm)=sqlx::query_as::<_,Machine>("SELECT generation,computer,idle_since,stopping,inventory,preview FROM runner_vms WHERE bot_id=? AND owner=?")
        .bind(bot).bind(owner).fetch_optional(&mut *tx).await.map_err(db)?{
        let delegated=vm.computer.is_none();
        let connected=if delegated {s.runners.iter().any(|r|r.owner==owner && r.target==Target::Remote && r.ready(policy.runtime))}else{host==vm.computer};
        let starting=if delegated {sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM agent_runs WHERE bot_id=? AND target='remote' AND status='starting')")
            .bind(bot).fetch_one(&mut *tx).await.map_err(db)?}else{vm.idle_since.is_none()};
        view["state"]=json!(if !connected{"error"}else if vm.stopping{"stopping"}else if starting{"starting"}else{"running"});
        view["generation"]=json!(vm.generation);
        view["delegated"]=json!(delegated);
        view["web"]=json!(web && !delegated);
        view["can_stop"]=json!(!vm.stopping && (!delegated || vm.idle_since.is_some()));
        if !delegated&&connected&&!vm.stopping {
            view["inventory"]=json!(vm.inventory);
            view["preview"]=json!(vm.preview);
            if let Some(host)=s.install.lock().await.as_ref() {
                view["desktop"]=json!(host.screens.contains_key(&vm.generation));
                view["display_mode"]=json!(host.modes.get(&vm.generation).unwrap_or(&policy.display_mode));
            }
        }
    }
    tx.commit().await.map_err(db)?;
    Ok(Json(view))
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Update {
    Connected {
        identity: String,
        #[serde(default)]
        terminal: bool,
        #[serde(default)]
        vault_env: bool,
        #[serde(default)]
        interactive: bool,
        browser_sandbox: Option<bool>,
    },
    Next {},
    Heartbeat {
        generation: Uuid,
    },
    Running {
        generation: Uuid,
        inventory: String,
        preview: Option<String>,
        #[serde(default)]
        desktop: bool,
    },
    Output {
        generation: Uuid,
        job: Uuid,
        exit: Option<i32>,
        output: String,
        truncated: bool,
    },
    Frame {
        generation: Uuid,
        jpeg: Option<String>,
        job: Option<Uuid>,
    },
    Failed {
        generation: Uuid,
    },
    Stopped {
        generation: Uuid,
    },
}
impl Install {
    pub(super) fn web(&self, policy: &policy::Policy) -> bool {
        policy.web
            && self.interactive
            && self.browser_sandbox == Some(true)
            && self.runtime == runtime::Runtime::Docker
    }
}
fn preview_ok(data: &str) -> bool {
    if data.len() > 49152 {
        return false;
    }
    let Ok(v) = STANDARD.decode(data) else {
        return false;
    };
    v.len() >= 33
        && v.starts_with(b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR")
        && (1..=1024).contains(&u32::from_be_bytes(v[16..20].try_into().unwrap()))
        && (1..=768).contains(&u32::from_be_bytes(v[20..24].try_into().unwrap()))
}
pub(super) async fn exchange(
    s: &AppState,
    key: String,
    update: Update,
) -> Result<Json<Value>, Status> {
    let mut tx = s.pool.begin_with("BEGIN IMMEDIATE").await.map_err(db)?;
    let policy = policy::Policy::load(&mut tx).await?;
    let mut lock = s.install.lock().await;
    let x = lock
        .as_mut()
        .filter(|x| x.key == key && x.alive() && x.runtime == policy.runtime)
        .ok_or(Status::FORBIDDEN)?;
    let now = now_unix();
    if let Update::Connected {
        identity,
        terminal,
        vault_env,
        interactive,
        browser_sandbox,
    } = update
    {
        if x.phase != "connecting"
            || identity.len() != 64
            || !identity.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err(Status::CONFLICT);
        }
        if sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM runner_vms WHERE computer IS NOT NULL AND computer<>?)",
        )
        .bind(&identity)
        .fetch_one(&mut *tx)
        .await
        .map_err(db)?
        {
            return Err(Status::CONFLICT);
        }
        // A restarted helper verifies its host namespace is empty before this acknowledgement.
        sqlx::query("DELETE FROM runner_vms WHERE computer=?")
            .bind(&identity)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        tx.commit().await.map_err(db)?;
        x.phase = "connected";
        x.computer = Some(identity);
        x.terminal = terminal;
        x.vault_env = vault_env && x.runtime == runtime::Runtime::Docker;
        x.interactive = interactive;
        x.browser_sandbox = browser_sandbox;
        x.last = now;
        x.expires = now + 60;
        return Ok(Json(Value::Null));
    }
    let identity = x
        .computer
        .clone()
        .filter(|_| x.phase == "connected")
        .ok_or(Status::FORBIDDEN)?;
    let mut result = Value::Null;
    match update {
        Update::Heartbeat { generation } => {
            let stopping=sqlx::query_scalar::<_,bool>("SELECT stopping OR NOT EXISTS
                (SELECT 1 FROM bot_scope b WHERE b.bot=runner_vms.bot_id AND b.owner=runner_vms.owner AND NOT b.shared)
                FROM runner_vms WHERE generation=? AND computer=?")
                .bind(generation).bind(&identity).fetch_optional(&mut *tx).await.map_err(db)?.ok_or(Status::CONFLICT)?;
            result = json!({"stopping":stopping});
        }
        Update::Next {} => {
            terminal::keep_active(x, &mut tx, now).await?;
            sqlx::query("UPDATE runner_vms SET stopping=1 WHERE computer=? AND
                (idle_since<=? OR (idle_since IS NULL AND started_at<=?) OR NOT EXISTS
                (SELECT 1 FROM bot_scope b WHERE b.bot=runner_vms.bot_id AND b.owner=runner_vms.owner AND NOT b.shared))")
                .bind(&identity).bind(now-policy.idle_seconds as i64).bind(now-180).execute(&mut *tx).await.map_err(db)?;
            if let Some((generation,owner,bot,stopping,cpu,ram,disk))=sqlx::query_as::<_,(Uuid,Uuid,Uuid,bool,u32,u32,u32)>(
                "SELECT generation,owner,bot_id,stopping,vcpu,ram_mib,disk_mib FROM runner_vms
                WHERE computer=? AND (stopping OR dispatched=0) ORDER BY stopping DESC,rowid LIMIT 1")
                .bind(&identity).fetch_optional(&mut *tx).await.map_err(db)?{
                sqlx::query("UPDATE runner_vms SET dispatched=1 WHERE generation=?").bind(generation).execute(&mut *tx).await.map_err(db)?;
                if stopping {
                    x.jobs.remove(&generation);
                } else {
                    x.modes.insert(generation,policy.display_mode);
                }
                result=json!({"web": x.web(&policy),"display_mode":policy.display_mode,"action":if stopping{"stop"}else{"wake"},"workspace":queue::workspace(owner,bot),"generation":generation,
                    "limits":{"vcpu":cpu,"ram_mib":ram,"disk_mib":disk}});
            } else {
                result=terminal::next(s,x,&mut tx, &policy).await?;
                if result.is_null() {
                    result=desktop::next(&mut x.screens,&mut tx,&identity).await?;
                }
            }
        }
        Update::Output {
            generation,
            job,
            exit,
            output,
            truncated,
        } => {
            if output.len() > 16384 {
                return Err(Status::BAD_REQUEST);
            }
            if let Some(waiter) = x
                .jobs
                .get(&generation)
                .filter(|j| j.id == job && j.sent() && !j.visual)
            {
                let allowed = terminal::current(&mut tx, waiter, generation, &identity).await?;
                let allowed = allowed && waiter.safe_output(&s, &mut tx, &policy, &output).await;
                if allowed {
                    sqlx::query("UPDATE runner_vms SET idle_since=? WHERE generation=?")
                        .bind(now)
                        .bind(generation)
                        .execute(&mut *tx)
                        .await
                        .map_err(db)?;
                }
                tx.commit().await.map_err(db)?;
                if let Some(waiter) = x.jobs.remove(&generation)
                    && allowed
                {
                    let _ = waiter
                        .reply
                        .send(json!({"exit":exit,"output":output,"truncated":truncated}));
                }
            }
            x.last = now;
            x.expires = now + 60;
            return Ok(Json(Value::Null));
        }
        Update::Frame {
            generation,
            jpeg,
            job: Some(id),
        } => {
            if let Some(waiter) = x
                .jobs
                .get(&generation)
                .filter(|j| j.id == id && j.sent() && j.visual)
            {
                let allowed = terminal::current(&mut tx, waiter, generation, &identity).await?;
                let screen = x.screens.get_mut(&generation).filter(|_| allowed);
                let jpeg = jpeg.filter(|j| desktop::valid_frame(j));
                if let Some(screen) = screen
                    && !screen.controlled()
                    && let Some(data) = jpeg
                {
                    screen.receive(Some(data.clone()));
                    let result =
                        json!({"jpeg":data,"width":1152,"height":720,"observation":screen.token()});
                    tx.commit().await.map_err(db)?;
                    if let Some(waiter) = x.jobs.remove(&generation) {
                        let _ = waiter.reply.send(result);
                    }
                    x.last = now;
                    x.expires = now + 60;
                    return Ok(Json(Value::Null));
                }
                x.jobs.remove(&generation);
            }
        }
        Update::Frame {
            generation,
            jpeg,
            job: None,
        } => {
            if let Some(screen) = x.screens.get_mut(&generation) {
                screen.receive(jpeg)
            }
        }
        Update::Running {
            generation,
            inventory,
            preview,
            desktop,
        } => {
            if inventory.len() > 4096 || preview.as_deref().is_some_and(|p| !preview_ok(p)) {
                return Err(Status::BAD_REQUEST);
            }
            let bot=sqlx::query_scalar::<_,Uuid>("UPDATE runner_vms SET idle_since=?,inventory=?,preview=? WHERE generation=? AND computer=? AND dispatched=1 AND idle_since IS NULL RETURNING bot_id")
                .bind(now).bind(inventory).bind(preview).bind(generation).bind(&identity).fetch_optional(&mut *tx).await.map_err(db)?.ok_or(Status::CONFLICT)?;
            log(&mut tx, bot, "Workspace inspected").await?;
            if desktop && x.modes.get(&generation) != Some(&policy::DisplayMode::Headless) {
                x.screens.insert(generation, Default::default());
            }
        }
        Update::Failed { generation } => {
            x.screens.remove(&generation);
            x.modes.remove(&generation);
            x.jobs.remove(&generation);
            let bot=sqlx::query_scalar::<_,Uuid>("UPDATE runner_vms SET stopping=1 WHERE generation=? AND computer=? RETURNING bot_id")
                .bind(generation).bind(&identity).fetch_optional(&mut *tx).await.map_err(db)?.ok_or(Status::CONFLICT)?;
            log(&mut tx, bot, "Start failed").await?;
        }
        Update::Stopped { generation } => {
            x.screens.remove(&generation);
            x.modes.remove(&generation);
            x.jobs.remove(&generation);
            let bot=sqlx::query_scalar::<_,Uuid>("DELETE FROM runner_vms WHERE generation=? AND computer=? AND stopping=1 RETURNING bot_id")
                .bind(generation).bind(&identity).fetch_optional(&mut *tx).await.map_err(db)?.ok_or(Status::CONFLICT)?;
            sqlx::query("UPDATE computer_events SET event='Stopped',at=? WHERE bot_id=? AND event<>'Start failed'")
                .bind(now).bind(bot).execute(&mut *tx).await.map_err(db)?;
        }
        _ => return Err(Status::CONFLICT),
    }
    tx.commit().await.map_err(db)?;
    x.last = now;
    x.expires = now + 60;
    Ok(Json(result))
}
