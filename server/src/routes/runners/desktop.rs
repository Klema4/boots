//! Short-lived, per-generation display state. Never write pixels or input to SQLite.
use super::*;
use crate::auth::AuthPrincipal;
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

const LEASE: Duration = Duration::from_secs(3);

#[derive(Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Input {
    Pointer {
        x: u16,
        y: u16,
        button: u8,
        down: bool,
    },
    Key {
        key: String,
        ctrl: bool,
        shift: bool,
        alt: bool,
    },
    Reset {},
}
impl Input {
    pub(super) fn valid(&self) -> bool {
        match self {
            Self::Pointer { x, y, button, .. } => *x < 1152 && *y < 720 && *button <= 5,
            Self::Key { key, .. } => {
                (key.chars().count() == 1 && !key.contains(char::is_control))
                    || matches!(
                        key.as_str(),
                        "enter"
                            | "space"
                            | "tab"
                            | "backspace"
                            | "escape"
                            | "delete"
                            | "up"
                            | "down"
                            | "left"
                            | "right"
                            | "home"
                            | "end"
                            | "pageup"
                            | "pagedown"
                            | "f1"
                            | "f2"
                            | "f3"
                            | "f4"
                            | "f5"
                            | "f6"
                            | "f7"
                            | "f8"
                            | "f9"
                            | "f10"
                            | "f11"
                            | "f12"
                    )
            }
            Self::Reset {} => true,
        }
    }
}

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Mode {
    Watch,
    Take,
    Control,
    Release,
    Close,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Request {
    generation: Uuid,
    viewer: Uuid,
    mode: Mode,
    after: u64,
    #[serde(default)]
    events: Vec<Input>,
}

#[derive(Default)]
pub(super) struct Screen {
    viewers: HashMap<Uuid, Instant>,
    controller: Option<Uuid>,
    events: Vec<Input>,
    sent: Option<Instant>,
    seq: u64,
    frame: Option<String>,
    failed: bool,
    ready: bool,
    observation: Option<Uuid>,
}
impl Screen {
    pub(super) fn invalidate(&mut self) {
        self.observation = None;
    }
    pub(super) fn token(&mut self) -> Uuid {
        *self.observation.get_or_insert_with(new_entity_id)
    }
    pub(super) fn ready(&self, mode: policy::DisplayMode) -> bool {
        !self.failed && (mode == policy::DisplayMode::Desktop || self.ready)
    }
    pub(super) fn controlled(&mut self) -> bool {
        self.expire();
        self.controller.is_some()
    }
    fn release(&mut self) {
        self.controller = None;
        self.events.clear();
        self.events.push(Input::Reset {});
    }
    fn expire(&mut self) {
        self.viewers.retain(|_, at| at.elapsed() < LEASE);
        if self
            .controller
            .is_some_and(|id| !self.viewers.contains_key(&id))
        {
            self.release();
        }
        if self.viewers.is_empty() {
            self.frame = None;
        }
    }
    fn update(&mut self, r: Request) -> Result<Value, Status> {
        self.expire();
        if self.failed {
            return Err(Status::SERVICE_UNAVAILABLE);
        }
        if r.events.len() > 64
            || !r.events.iter().all(Input::valid)
            || (!r.events.is_empty() && r.mode != Mode::Control)
        {
            return Err(Status::BAD_REQUEST);
        }
        let owns = self.controller == Some(r.viewer);
        if r.mode == Mode::Close {
            if owns {
                self.release();
            }
            self.viewers.remove(&r.viewer);
            self.expire();
            return Ok(Value::Null);
        }
        if self.viewers.len() >= 8 && !self.viewers.contains_key(&r.viewer) {
            return Err(Status::TOO_MANY_REQUESTS);
        }
        match r.mode {
            Mode::Take if self.controller.is_none() && self.frame.is_some() => {
                self.observation = None;
                self.controller = Some(r.viewer)
            }
            Mode::Release | Mode::Watch if owns => self.release(),
            Mode::Control if owns => {
                if self.events.len() + r.events.len() > 128 {
                    self.release();
                    return Err(Status::TOO_MANY_REQUESTS);
                }
                self.events.extend(r.events);
            }
            Mode::Control if !r.events.is_empty() => return Err(Status::CONFLICT),
            _ => {}
        }
        self.viewers.insert(r.viewer, Instant::now());
        Ok(
            json!({"seq":self.seq,"frame":if r.after!=self.seq{self.frame.as_ref()}else{None},
            "control":self.controller==Some(r.viewer),"busy":self.controller.is_some() && self.controller!=Some(r.viewer)}),
        )
    }
    pub(super) fn receive(&mut self, jpeg: Option<String>) {
        self.expire();
        if self.viewers.is_empty() {
            return;
        }
        let Some(jpeg) = jpeg.filter(|j| valid_frame(j)) else {
            self.failed = true;
            self.frame = None;
            self.controller = None;
            self.events.clear();
            return;
        };
        self.ready = true;
        if self.frame.as_ref() != Some(&jpeg) {
            self.frame = Some(jpeg);
            self.seq += 1;
        }
    }
}

// Strictly the worker's bounded, fixed-size baseline JPEG from Pillow.
pub(super) fn valid_frame(jpeg: &str) -> bool {
    if jpeg.len() > 61440 {
        return false;
    }
    let Ok(data) = STANDARD.decode(jpeg) else {
        return false;
    };
    data.len() > 170
        && data.starts_with(b"\xff\xd8\xff\xe0\x00\x10JFIF\0")
        && &data[20..25] == b"\xff\xdb\0\x43\0"
        && &data[89..94] == b"\xff\xdb\0\x43\x01"
        && &data[158..168] == b"\xff\xc0\0\x11\x08\x02\xd0\x04\x80\x03"
        && data.ends_with(b"\xff\xd9")
}

// Lifecycle operations take priority. Round-robin across visible desktops.
pub(super) async fn next(
    screens: &mut HashMap<Uuid, Screen>,
    conn: &mut sqlx::SqliteConnection,
    host: &str,
) -> Result<Value, Status> {
    for screen in screens.values_mut() {
        screen.expire()
    }
    let Some((generation, screen)) = screens
        .iter_mut()
        .filter(|(_, s)| !s.failed && (!s.viewers.is_empty() || !s.events.is_empty()))
        .min_by_key(|(_, s)| s.sent)
    else {
        return Ok(Value::Null);
    };
    let row=sqlx::query_as::<_,(Uuid,Uuid)>("SELECT owner,bot_id FROM runner_vms WHERE generation=? AND computer=? AND NOT stopping AND idle_since IS NOT NULL")
        .bind(*generation).bind(host).fetch_optional(conn).await.map_err(db)?;
    let Some((owner, bot)) = row else {
        return Ok(Value::Null);
    };
    screen.sent = Some(Instant::now());
    Ok(
        json!({"action":"desktop","generation":generation,"workspace":queue::workspace(owner,bot),
        "events":std::mem::take(&mut screen.events),"cached":screen.frame.is_some()}),
    )
}

pub(super) async fn view(
    State(s): State<AppState>,
    a: AuthPrincipal,
    Path(bot): Path<Uuid>,
    Json(r): Json<Request>,
) -> Result<Json<Value>, Status> {
    let owner = Uuid::parse_str(&a.principal_id).map_err(|_| Status::FORBIDDEN)?;
    let mut tx = s.pool.begin_with("BEGIN IMMEDIATE").await.map_err(db)?;
    let (host,idle)=sqlx::query_as::<_,(String,i64)>("SELECT r.computer,r.idle_since FROM runner_vms r JOIN bot_scope b
        ON b.bot=r.bot_id AND b.owner=r.owner AND NOT b.shared WHERE r.bot_id=? AND r.owner=? AND r.generation=?
        AND r.computer IS NOT NULL AND r.idle_since IS NOT NULL AND NOT r.stopping")
        .bind(bot).bind(owner).bind(r.generation).fetch_optional(&mut *tx).await.map_err(db)?.ok_or(Status::NOT_FOUND)?;
    let mut lock = s.install.lock().await;
    let host = lock
        .as_mut()
        .filter(|x| x.phase == "connected" && x.online() && x.computer.as_ref() == Some(&host))
        .ok_or(Status::CONFLICT)?;
    // A dispatched click is atomic. Do not grant the owner control midway.
    if r.mode == Mode::Take
        && host
            .jobs
            .get(&r.generation)
            .is_some_and(|j| j.visual && j.sent())
    {
        return Ok(Json(
            json!({"seq":r.after,"frame":null,"control":false,"busy":true,"retry_take":true}),
        ));
    }
    let screen = host
        .screens
        .get_mut(&r.generation)
        .ok_or(Status::CONFLICT)?;
    let now = now_unix();
    if r.mode != Mode::Close && idle < now {
        sqlx::query("UPDATE runner_vms SET idle_since=? WHERE generation=?")
            .bind(now)
            .bind(r.generation)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
    }
    let taking = (r.mode == Mode::Take).then_some(r.generation);
    let reply = screen.update(r)?;
    if let Some(g) = taking
        && reply["control"] == true
        && host.jobs.get(&g).is_some_and(|job| !job.sent())
    {
        // A later release cannot resurrect queued input from an earlier screen.
        host.jobs.remove(&g);
    }
    tx.commit().await.map_err(db)?;
    Ok(Json(reply))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(viewer: Uuid, mode: Mode, events: Vec<Input>) -> Request {
        Request {
            viewer,
            mode,
            events,
            generation: Uuid::nil(),
            after: 0,
        }
    }
    fn click() -> Input {
        Input::Pointer {
            x: 1151,
            y: 719,
            button: 1,
            down: true,
        }
    }

    #[test]
    fn only_a_live_controller_can_send_input() {
        let mut screen = Screen::default();
        let a = new_entity_id();
        let b = new_entity_id();
        screen.update(request(a, Mode::Watch, vec![])).unwrap();
        screen.frame = Some("test".into());
        screen.seq = 1;
        let observed = screen.token();
        assert!(
            screen
                .update(request(a, Mode::Watch, vec![click()]))
                .is_err()
        );
        assert_eq!(
            screen.update(request(a, Mode::Take, vec![])).unwrap()["control"],
            true
        );
        assert_eq!(
            screen.update(request(b, Mode::Take, vec![])).unwrap()["busy"],
            true
        );
        assert!(
            screen
                .update(request(b, Mode::Control, vec![click()]))
                .is_err()
        );
        screen
            .update(request(a, Mode::Control, vec![click()]))
            .unwrap();
        screen.update(request(b, Mode::Release, vec![])).unwrap();
        assert_eq!(screen.controller, Some(a));
        assert_ne!(observed, screen.token());
        screen.viewers.insert(a, Instant::now() - LEASE);
        assert!(
            screen
                .update(request(a, Mode::Control, vec![click()]))
                .is_err()
        );
        assert!(matches!(screen.events.as_slice(), [Input::Reset {}]));
        assert_eq!(
            screen.update(request(b, Mode::Take, vec![])).unwrap()["control"],
            true
        );
        screen.update(request(b, Mode::Close, vec![])).unwrap();
        assert!(screen.controller.is_none() && screen.frame.is_none());
    }

    #[test]
    fn rejects_invalid_events_and_frames() {
        assert!(
            !Input::Pointer {
                x: 1152,
                y: 0,
                button: 0,
                down: false
            }
            .valid()
        );
        assert!(
            !Input::Key {
                key: "run".into(),
                ctrl: false,
                shift: false,
                alt: false
            }
            .valid()
        );
        assert!(serde_json::from_value::<Input>(json!({"type":"reset","cmd":"x"})).is_err());
        assert!(!valid_frame("abc"));
        assert!(!valid_frame(&"A".repeat(61444)));
        assert!(!valid_frame(&STANDARD.encode([0u8; 180])));
    }
}
