//! Work waiting for computer hosts.

use super::*;
use policy::{Policy, Size};
use sqlx::SqliteConnection;

// The worker accepts at most 48 lowercase characters. Keep this key stable
// across sessions and generations, and never let a model choose the namespace.
pub(super) fn workspace(owner: Uuid, bot: Uuid) -> String {
    use ring::digest::{Context, SHA256};
    let mut hash = Context::new(&SHA256);
    hash.update(owner.as_bytes());
    hash.update(bot.as_bytes());
    hash.finish().as_ref()[..24]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

// Every transition, including policy updates, runs under BEGIN IMMEDIATE.
// No lock is held during boot, execution, or a network round trip.
pub(super) async fn expire(conn: &mut SqliteConnection, now: i64) -> Result<(), Status> {
    sqlx::query("UPDATE agent_runs SET status='expired'
        WHERE status IN ('queued','starting','running','cancelling') AND
        (deadline<=? OR lease_until<=? OR NOT EXISTS
        (SELECT 1 FROM bot_scope b WHERE b.bot=agent_runs.bot_id AND b.owner=agent_runs.owner AND NOT b.shared))")
        .bind(now).bind(now).execute(&mut *conn).await.map_err(db)?;
    sqlx::query(
        "UPDATE runner_vms SET stopping=1 WHERE computer IS NULL AND stopping=0 AND idle_since IS NULL
        AND NOT EXISTS (SELECT 1 FROM agent_runs j WHERE j.bot_id=runner_vms.bot_id
            AND j.target='remote' AND j.status IN ('starting','running','cancelling'))",
    )
    .execute(conn)
    .await
    .map_err(db)?;
    Ok(())
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Poll {
    stop_only: bool,
}

pub(super) async fn claim(
    axum::extract::Query(poll): axum::extract::Query<Poll>,
    State(s): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, Status> {
    let runner = authenticate(&s, &headers)?;
    let mut tx = s.pool.begin_with("BEGIN IMMEDIATE").await.map_err(db)?;
    let now = now_unix();
    expire(&mut tx, now).await?;
    let work = next(
        &mut tx,
        runner,
        now,
        poll.stop_only || install::building(&s).await,
    )
    .await?;
    tx.commit().await.map_err(db)?;
    Ok(Json(work))
}

async fn next(
    conn: &mut SqliteConnection,
    r: &Runner,
    now: i64,
    stop_only: bool,
) -> Result<Value, Status> {
    let policy = Policy::load(conn).await?;
    if r.target == Target::Remote {
        // Stop is idempotent and fenced by generation, never by bot name alone.
        let stop = sqlx::query_as::<_, (Uuid, Uuid)>(
            "UPDATE runner_vms SET stopping=1,retry_at=?
            WHERE generation=(SELECT generation FROM runner_vms WHERE computer IS NULL AND owner=? AND retry_at<=?
            AND (stopping OR idle_since<=?) ORDER BY retry_at,idle_since LIMIT 1)
            RETURNING generation,bot_id",
        )
        .bind(now + 15)
        .bind(r.owner)
        .bind(now)
        .bind(now - policy.idle_seconds as i64)
        .fetch_optional(&mut *conn)
        .await
        .map_err(db)?;
        if let Some((id, bot)) = stop {
            return Ok(
                json!({"action":"stop","runtime":policy.runtime,"generation":id,"bot_id":bot,"workspace":workspace(r.owner,bot)}),
            );
        }
    }

    // Stop remains available after capability loss. Never downgrade a run.
    if stop_only || (r.target == Target::Remote && !r.ready(policy.runtime)) {
        return Ok(Value::Null);
    }
    #[derive(sqlx::FromRow)]
    struct Job {
        id: Uuid,
        bot_id: Uuid,
        agent: String,
        task: String,
    }
    let jobs = sqlx::query_as::<_, Job>(
        "SELECT id,bot_id,agent,task FROM agent_runs q
        WHERE owner=? AND target=? AND status='queued'
        AND (q.target='local' OR NOT EXISTS
            (SELECT 1 FROM runner_vms v WHERE v.bot_id=q.bot_id AND (v.stopping OR v.computer IS NOT NULL)))
        AND NOT EXISTS (SELECT 1 FROM agent_runs j WHERE q.bot_id=j.bot_id
            AND q.target=j.target AND j.status IN ('starting','running','cancelling'))
        ORDER BY rowid LIMIT 32",
    )
    .bind(r.owner)
    .bind(r.target.name())
    .fetch_all(&mut *conn)
    .await
    .map_err(db)?;
    for j in jobs {
        let bot = j.bot_id;
        let mut work = json!({"action":"run","id":j.id,"bot_id":bot,"agent":j.agent,
            "task":j.task,"target":r.target,"workspace":workspace(r.owner,bot),"deadline":now+900,"lease_seconds":45});
        if r.target == Target::Remote {
            #[derive(sqlx::FromRow)]
            struct Vm {
                generation: Uuid,
                #[sqlx(flatten)]
                size: Size,
            }
            let vm = sqlx::query_as::<_, Vm>(
                "SELECT generation,vcpu,ram_mib,disk_mib
                FROM runner_vms WHERE bot_id=? AND owner=? AND NOT stopping",
            )
            .bind(bot)
            .bind(r.owner)
            .fetch_optional(&mut *conn)
            .await
            .map_err(db)?;
            let limits = policy.size(bot);
            let generation = if let Some(Vm {
                generation: id,
                size,
            }) = vm
            {
                if limits != size {
                    sqlx::query("UPDATE runner_vms SET stopping=1,retry_at=? WHERE generation=?")
                        .bind(now + 15)
                        .bind(id)
                        .execute(&mut *conn)
                        .await
                        .map_err(db)?;
                    return Ok(
                        json!({"action":"stop","runtime":policy.runtime,"generation":id,"bot_id":bot,"workspace":workspace(r.owner,bot)}),
                    );
                }
                sqlx::query("UPDATE runner_vms SET idle_since=NULL WHERE generation=?")
                    .bind(id)
                    .execute(&mut *conn)
                    .await
                    .map_err(db)?;
                work["wake"] = json!(false);
                id
            } else {
                if !policy.fits(conn, Some(limits)).await? {
                    continue;
                }
                let id = new_entity_id();
                sqlx::query(
                    "INSERT INTO runner_vms(generation,owner,bot_id,vcpu,ram_mib,disk_mib)
                    VALUES(?,?,?,?,?,?)",
                )
                .bind(id)
                .bind(r.owner)
                .bind(bot)
                .bind(limits.vcpu)
                .bind(limits.ram_mib)
                .bind(limits.disk_mib)
                .execute(&mut *conn)
                .await
                .map_err(db)?;
                work["wake"] = json!(true);
                id
            };
            work["runtime"] = json!(policy.runtime);
            work["limits"] = json!(limits);
            work["generation"] = json!(generation);
        }
        sqlx::query("UPDATE agent_runs SET status='starting',deadline=?,lease_until=? WHERE id=?")
            .bind(now + 900)
            .bind(now + 45)
            .bind(j.id)
            .execute(&mut *conn)
            .await
            .map_err(db)?;
        return Ok(work);
    }
    Ok(Value::Null)
}

#[derive(Deserialize)]
#[serde(tag = "status", rename_all = "lowercase", deny_unknown_fields)]
pub(super) enum Report {
    Starting {},
    Running {},
    Cancelled {},
    Stopped {},
    Done { result: String },
    Failed { result: String },
}

pub(super) async fn report(
    State(s): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(update): Json<Report>,
) -> Result<Json<Value>, Status> {
    let r = authenticate(&s, &headers)?;
    let mut tx = s.pool.begin_with("BEGIN IMMEDIATE").await.map_err(db)?;
    let now = now_unix();
    if matches!(update, Report::Stopped {}) {
        if r.target != Target::Remote {
            return Err(Status::FORBIDDEN);
        }
        let removed =
            sqlx::query("DELETE FROM runner_vms WHERE generation=? AND owner=? AND stopping=1 AND computer IS NULL")
                .bind(id)
                .bind(r.owner)
                .execute(&mut *tx)
                .await
                .map_err(db)?;
        if removed.rows_affected() != 1 {
            return Err(Status::CONFLICT);
        }
        tx.commit().await.map_err(db)?;
        return Ok(Json(json!({"status":"stopped"})));
    }
    expire(&mut tx, now).await?;
    let row = sqlx::query_as::<_, (Uuid, String)>(
        "SELECT bot_id,status FROM agent_runs
        WHERE id=? AND owner=? AND target=?",
    )
    .bind(id)
    .bind(r.owner)
    .bind(r.target.name())
    .fetch_optional(&mut *tx)
    .await
    .map_err(db)?;
    let Some((bot, current)) = row else {
        return Err(Status::NOT_FOUND);
    };
    let (status, result) = match (current.as_str(), update) {
        ("starting", Report::Starting {}) => ("starting", None),
        ("starting" | "running", Report::Running {}) => ("running", None),
        ("cancelling", Report::Running {} | Report::Starting {}) => ("cancelling", None),
        ("cancelling", Report::Cancelled {}) => ("cancelled", None),
        ("running" | "cancelling", Report::Done { result }) => ("done", Some(result)),
        ("starting" | "running" | "cancelling", Report::Failed { result }) => {
            ("failed", Some(result))
        }
        _ => {
            tx.commit().await.map_err(db)?;
            return Err(Status::CONFLICT);
        }
    };
    if result.as_ref().is_some_and(|s| s.chars().count() > 10000) {
        return Err(Status::PAYLOAD_TOO_LARGE);
    }
    let finished = result.is_some() || status == "cancelled";
    sqlx::query("UPDATE agent_runs SET status=?,result=?,lease_until=? WHERE id=?")
        .bind(status)
        .bind(result)
        .bind((!finished).then_some(now + 45))
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
    if finished && r.target == Target::Remote {
        // A failed/interrupted wake may have left a partial VM. Require cleanup.
        sqlx::query("UPDATE runner_vms SET idle_since=?,stopping=? WHERE bot_id=?")
            .bind(now)
            .bind(status != "done")
            .bind(bot)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
    }
    tx.commit().await.map_err(db)?;
    Ok(Json(json!({"status":status})))
}
