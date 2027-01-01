//! Limits and display mode of bot computers.

use super::*;
use crate::auth::AuthPrincipal;
use sqlx::{SqliteConnection, types::Json as DbJson};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Deserialize, Serialize, sqlx::FromRow)]
#[serde(deny_unknown_fields)]
pub(super) struct Size {
    pub vcpu: u32,
    pub ram_mib: u32,
    pub disk_mib: u32,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum DisplayMode {
    Headless,
    #[default]
    OnDemand,
    Desktop,
}

#[derive(Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Policy {
    pub runtime: runtime::Runtime,
    pub display_mode: DisplayMode,
    pub web: bool,
    pub vault_env: bool,
    pub vm: Size,
    pub overrides: BTreeMap<Uuid, Size>,
    pub max_vms: u32,
    pub idle_seconds: u32,
    pub cpu_budget: u32,
    pub ram_budget_mib: u32,
    pub reserve_cpu: u32,
    pub reserve_ram_mib: u32,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            runtime: Default::default(),
            display_mode: Default::default(),
            web: false,
            vault_env: false,
            vm: Size {
                vcpu: 1,
                ram_mib: 2048,
                disk_mib: 8192,
            },
            overrides: Default::default(),
            max_vms: 2,
            idle_seconds: 120,
            cpu_budget: 4,
            ram_budget_mib: 8192,
            reserve_cpu: 1,
            reserve_ram_mib: 2048,
        }
    }
}

impl Policy {
    pub fn size(&self, bot: Uuid) -> Size {
        self.overrides.get(&bot).copied().unwrap_or(self.vm)
    }

    // The v2 KVM backend adds this memory to each systemd scope.
    fn overhead(&self) -> u32 {
        if self.runtime == runtime::Runtime::Kvm {
            256
        } else {
            0
        }
    }

    fn valid(&self) -> bool {
        (1..=1024).contains(&self.max_vms)
            && (1..=86400).contains(&self.idle_seconds)
            && std::iter::once(&self.vm)
                .chain(self.overrides.values())
                .all(|s| {
                    (1..=256).contains(&s.vcpu)
                        && (256..=1048576).contains(&s.ram_mib)
                        && (256..=16777216).contains(&s.disk_mib)
                        && s.vcpu <= self.cpu_budget.saturating_sub(self.reserve_cpu)
                        && s.ram_mib + self.overhead()
                            <= self.ram_budget_mib.saturating_sub(self.reserve_ram_mib)
                })
    }

    pub async fn load(conn: &mut SqliteConnection) -> Result<Self, Status> {
        let p = sqlx::query_scalar::<_, DbJson<Self>>(
            "SELECT value_json FROM server_settings WHERE key='runners'",
        )
        .fetch_optional(conn)
        .await
        .map_err(db)?
        .map(|p| p.0)
        .unwrap_or_default();
        if !p.valid() {
            return Err(Status::INTERNAL_SERVER_ERROR);
        }
        Ok(p)
    }

    // Count starting, idle and stopping VMs until confirmed stopped.
    pub async fn fits(
        &self,
        conn: &mut SqliteConnection,
        extra: Option<Size>,
    ) -> Result<bool, Status> {
        let (count, cpu, ram) = sqlx::query_as::<_, (i64, i64, i64)>(
            "SELECT count(*),coalesce(sum(vcpu),0),coalesce(sum(ram_mib),0) FROM runner_vms",
        )
        .fetch_one(conn)
        .await
        .map_err(db)?;
        Ok(count + i64::from(extra.is_some()) <= self.max_vms as i64
            && cpu + extra.map_or(0, |s| s.vcpu as i64)
                <= (self.cpu_budget - self.reserve_cpu) as i64
            && ram
                + (count + i64::from(extra.is_some())) * self.overhead() as i64
                + extra.map_or(0, |s| s.ram_mib as i64)
                <= (self.ram_budget_mib - self.reserve_ram_mib) as i64)
    }
}

pub(super) async fn get(
    State(s): State<AppState>,
    a: AuthPrincipal,
) -> Result<Json<Policy>, Status> {
    super::super::members::admin(&s.pool, &a).await?;
    Ok(Json(
        Policy::load(&mut *s.pool.acquire().await.map_err(db)?).await?,
    ))
}

pub(super) async fn put(
    State(s): State<AppState>,
    a: AuthPrincipal,
    Json(p): Json<Policy>,
) -> Result<Status, Status> {
    super::super::members::admin(&s.pool, &a).await?;
    if !p.valid() {
        return Err(Status::UNPROCESSABLE_ENTITY);
    }
    let mut tx = s.pool.begin_with("BEGIN IMMEDIATE").await.map_err(db)?;
    if Policy::load(&mut tx).await?.runtime != p.runtime {
        let mut configured = {
            let setup = s.install.lock().await;
            if setup
                .as_ref()
                .is_some_and(|x| x.online() && matches!(x.phase, "connecting" | "connected"))
            {
                return Err(Status::CONFLICT);
            }
            setup
                .as_ref()
                .is_some_and(|x| x.phase == "ready" && x.online() && x.runtime == p.runtime)
        };
        for host in s.runners.iter() {
            if host.target == Target::Remote {
                configured = true;
                if !host.ready(p.runtime) {
                    return Err(Status::CONFLICT);
                }
            }
        }
        if !configured
            || sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM runner_vms)")
                .fetch_one(&mut *tx)
                .await
                .map_err(db)?
        {
            return Err(Status::CONFLICT);
        }
    }
    if !p.fits(&mut tx, None).await? {
        return Err(Status::CONFLICT);
    }
    save(tx, p).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[serde(untagged)]
pub(super) enum DisplayChange {
    Display { display_mode: DisplayMode },
    Web { web: bool },
    Vault { vault_env: bool },
}

// A one-click change must not submit edits in the separate resource form.
pub(super) async fn display(
    State(s): State<AppState>,
    a: AuthPrincipal,
    Json(change): Json<DisplayChange>,
) -> Result<Status, Status> {
    super::super::members::admin(&s.pool, &a).await?;
    let mut tx = s.pool.begin_with("BEGIN IMMEDIATE").await.map_err(db)?;
    let mut p = Policy::load(&mut tx).await?;
    match change {
        DisplayChange::Display { display_mode } => p.display_mode = display_mode,
        DisplayChange::Web { web } => p.web = web,
        DisplayChange::Vault { vault_env } => p.vault_env = vault_env,
    }
    save(tx, p).await
}

async fn save(mut tx: sqlx::Transaction<'_, sqlx::Sqlite>, p: Policy) -> Result<Status, Status> {
    // A changed network policy must never misrepresent an already running guest.
    if p.web != Policy::load(&mut tx).await?.web
        && sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM runner_vms WHERE computer IS NOT NULL)",
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(db)?
    {
        return Err(Status::CONFLICT);
    }
    sqlx::query("INSERT INTO server_settings(key,value_json,updated_at) VALUES('runners',?,?)
        ON CONFLICT(key) DO UPDATE SET value_json=excluded.value_json,updated_at=excluded.updated_at")
        .bind(DbJson(p)).bind(now_unix()).execute(&mut *tx).await.map_err(db)?;
    tx.commit().await.map_err(db)?;
    Ok(Status::NO_CONTENT)
}
