use crate::config::ObsConfig;
use crate::runtime::Runtime;
use futures_util::StreamExt;
use kyoshi_core::{CommandError, Event, ObsAction, ObsState, ObsStatus};
use obws::Client;
use obws::events::Event as ObsEvent;
use obws::requests::filters::SetEnabled as SetFilterEnabled;
use obws::requests::scene_items::{Id, SetEnabled as SetItemEnabled};
use obws::responses::StatusCode;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::watch;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const HEALTH_CHECK: Duration = Duration::from_secs(10);
const MAX_BACKOFF: Duration = Duration::from_secs(30);

/// Shared handle to the OBS connection: its status and the client, when there is one.
#[derive(Clone)]
pub struct ObsBridge {
    client: Arc<Mutex<Option<Arc<Client>>>>,
    state: Arc<Mutex<ObsState>>,
}

fn invalid(reason: impl Into<String>) -> CommandError {
    return CommandError::Invalid {
        reason: reason.into(),
    };
}

fn map_error(e: obws::error::Error) -> CommandError {
    return match e {
        obws::error::Error::Api {
            code: StatusCode::ResourceNotFound,
            ..
        } => CommandError::NotFound,
        other => invalid(format!("OBS: {other}")),
    };
}

impl ObsBridge {
    pub fn new(enabled: bool) -> Self {
        let status = if enabled {
            ObsStatus::Disconnected
        } else {
            ObsStatus::Disabled
        };
        return Self {
            client: Arc::new(Mutex::new(None)),
            state: Arc::new(Mutex::new(ObsState {
                status,
                scene: None,
            })),
        };
    }

    pub fn state(&self) -> ObsState {
        return self.state.lock().unwrap_or_else(|e| e.into_inner()).clone();
    }

    /// Applies a change and returns the new state if anything differs.
    fn update(&self, f: impl FnOnce(&mut ObsState)) -> Option<ObsState> {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let before = s.clone();
        f(&mut s);
        return (*s != before).then(|| s.clone());
    }

    fn client(&self) -> Option<Arc<Client>> {
        return self
            .client
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
    }

    fn set_client(&self, client: Option<Arc<Client>>) {
        *self.client.lock().unwrap_or_else(|e| e.into_inner()) = client;
    }

    pub async fn run(&self, action: &ObsAction) -> Result<(), CommandError> {
        let Some(client) = self.client() else {
            return Err(invalid("OBS is not connected"));
        };

        return execute(&client, action).await;
    }
}

async fn execute(client: &Client, action: &ObsAction) -> Result<(), CommandError> {
    match action {
        ObsAction::SwitchScene { scene } => {
            return client
                .scenes()
                .set_current_program_scene(scene.as_str())
                .await
                .map_err(map_error);
        }

        ObsAction::SetSourceVisible {
            scene,
            source,
            visible,
        } => {
            let items = client.scene_items();
            let item_id = items
                .id(Id {
                    scene: scene.as_str().into(),
                    source,
                    search_offset: None,
                })
                .await
                .map_err(map_error)?;
            let enabled = match visible {
                Some(v) => *v,
                None => !items
                    .enabled(scene.as_str().into(), item_id)
                    .await
                    .map_err(map_error)?,
            };

            return items
                .set_enabled(SetItemEnabled {
                    scene: scene.as_str().into(),
                    item_id,
                    enabled,
                })
                .await
                .map_err(map_error);
        }

        ObsAction::SetFilterEnabled {
            source,
            filter,
            enabled,
        } => {
            let filters = client.filters();
            let enabled = match enabled {
                Some(v) => *v,
                None => {
                    !filters
                        .get(source.as_str().into(), filter)
                        .await
                        .map_err(map_error)?
                        .enabled
                }
            };

            return filters
                .set_enabled(SetFilterEnabled {
                    source: source.as_str().into(),
                    filter,
                    enabled,
                })
                .await
                .map_err(map_error);
        }
    }
}

fn publish(rt: &Runtime, changed: Option<ObsState>) {
    if let Some(state) = changed {
        rt.bus.publish(Event::ObsChanged { state });
    }
}

enum SessionEnd {
    Disconnected,
    Shutdown,
    /// The settings or password changed; reconnect straight away.
    Reconfigured,
}

/// Follows scene changes and watches that the connection is alive. It also ends when the OBS settings
/// or the password change, so the loop can reconnect with the new ones.
async fn session(
    rt: &Runtime,
    client: &Client,
    used: &ObsConfig,
    settings: &mut watch::Receiver<u64>,
    links: &mut watch::Receiver<u64>,
) -> SessionEnd {
    let Ok(mut events) = client.events() else {
        return SessionEnd::Disconnected;
    };

    let mut health = tokio::time::interval(HEALTH_CHECK);
    health.tick().await;
    loop {
        tokio::select! {
            _ = rt.shutdown.cancelled() => return SessionEnd::Shutdown,
            _ = settings.changed() => {
                if rt.cfg().obs != *used {
                    return SessionEnd::Reconfigured;
                }
            }

            _ = links.changed() => return SessionEnd::Reconfigured,
            ev = events.next() => match ev {
                None => return SessionEnd::Disconnected,
                Some(ObsEvent::CurrentProgramSceneChanged { id }) => {
                    publish(rt, rt.obs.update(|s| s.scene = Some(id.name)));
                }

                Some(ObsEvent::ServerStopping | ObsEvent::ExitStarted) => return SessionEnd::Disconnected,
                Some(_) => {}
            },
            _ = health.tick() => {
                if client.general().version().await.is_err() {
                    return SessionEnd::Disconnected;
                }
            }
        }
    }
}

/// Keeps a connection to OBS for as long as the daemon runs, retrying with backoff. It follows the OBS
/// settings and password as they change, and stays idle while OBS control is switched off.
pub fn spawn(rt: &Runtime) {
    let rt = rt.clone();
    let mut settings = rt.settings.subscribe();
    let mut links = rt.links.subscribe();
    rt.clone().tasks.spawn(async move {
        let mut backoff = Duration::from_secs(1);
        loop {
            let cfg = rt.cfg().obs.clone();
            if !cfg.enabled {
                rt.obs.set_client(None);
                publish(
                    &rt,
                    rt.obs
                        .update(|s| (s.status, s.scene) = (ObsStatus::Disabled, None)),
                );
                tokio::select! {
                    _ = rt.shutdown.cancelled() => return,
                    _ = settings.changed() => {}
                    _ = links.changed() => {}
                }

                continue;
            }

            publish(&rt, rt.obs.update(|s| s.status = ObsStatus::Connecting));
            let password = rt.secrets.get(crate::auth::SECRET_OBS).ok().flatten();
            let connect = tokio::time::timeout(
                CONNECT_TIMEOUT,
                Client::connect(&cfg.host, cfg.port, password.as_deref()),
            );
            let connected = tokio::select! {
                _ = rt.shutdown.cancelled() => return,
                c = connect => c,
            };

            match connected {
                Ok(Ok(client)) => {
                    let client = Arc::new(client);
                    let scene = match client.scenes().current_program_scene().await {
                        Ok(s) => Some(s.id.name),
                        Err(e) => {
                            tracing::warn!("reading OBS's current scene: {e}");
                            None
                        }
                    };

                    rt.obs.set_client(Some(client.clone()));
                    publish(
                        &rt,
                        rt.obs
                            .update(|s| (s.status, s.scene) = (ObsStatus::Connected, scene)),
                    );
                    tracing::info!(host = %cfg.host, port = cfg.port, "connected to OBS");
                    backoff = Duration::from_secs(1);
                    let end = session(&rt, &client, &cfg, &mut settings, &mut links).await;
                    rt.obs.set_client(None);
                    publish(
                        &rt,
                        rt.obs
                            .update(|s| (s.status, s.scene) = (ObsStatus::Disconnected, None)),
                    );
                    match end {
                        SessionEnd::Shutdown => return,
                        SessionEnd::Reconfigured => continue,
                        SessionEnd::Disconnected => tracing::warn!("lost the connection to OBS"),
                    }
                }

                Ok(Err(e)) => {
                    publish(&rt, rt.obs.update(|s| s.status = ObsStatus::Disconnected));
                    tracing::debug!("OBS not reachable: {e}");
                }

                Err(_) => publish(&rt, rt.obs.update(|s| s.status = ObsStatus::Disconnected)),
            }

            tokio::select! {
                _ = rt.shutdown.cancelled() => return,
                _ = tokio::time::sleep(backoff) => {}
                _ = settings.changed() => backoff = Duration::from_secs(1),
                _ = links.changed() => backoff = Duration::from_secs(1),
            }

            backoff = (backoff * 2).min(MAX_BACKOFF);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::storage::Storage;
    use axum::Router;
    use axum::extract::State;
    use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
    use axum::response::Response;
    use axum::routing::get;
    use serde_json::{Value, json};
    use tokio::sync::broadcast;

    /// A stand-in for OBS's websocket server (protocol v5) with one scene item and one filter.
    struct Mock {
        port: u16,
        requests: Arc<Mutex<Vec<(String, Value)>>>,
        item_enabled: Arc<Mutex<bool>>,
        filter_enabled: Arc<Mutex<bool>>,
        scene: Arc<Mutex<String>>,
        control: broadcast::Sender<Control>,
    }

    #[derive(Clone, Debug)]
    enum Control {
        Event(Value),
        Kick,
    }

    #[derive(Clone)]
    struct MockState {
        requests: Arc<Mutex<Vec<(String, Value)>>>,
        item_enabled: Arc<Mutex<bool>>,
        filter_enabled: Arc<Mutex<bool>>,
        scene: Arc<Mutex<String>>,
        control: broadcast::Sender<Control>,
    }

    const UUID: &str = "00000000-0000-0000-0000-000000000001";

    fn scene_event(name: &str) -> Value {
        return json!({"op": 5, "d": {"eventType": "CurrentProgramSceneChanged", "eventIntent": 4,
            "eventData": {"sceneName": name, "sceneUuid": UUID}}});
    }

    fn reply(id: &str, kind: &str, ok: bool, code: u32, data: Value) -> Message {
        let v = json!({"op": 7, "d": {"requestType": kind, "requestId": id,
            "requestStatus": {"result": ok, "code": code, "comment": if ok { Value::Null } else { json!("not found") }},
            "responseData": data}});
        return Message::Text(v.to_string().into());
    }

    async fn socket(mut ws: WebSocket, st: MockState) {
        let hello = json!({"op": 0, "d": {"obsWebSocketVersion": "5.5.0", "rpcVersion": 1}});
        let _ = ws.send(Message::Text(hello.to_string().into())).await;
        let mut control = st.control.subscribe();
        loop {
            tokio::select! {
                c = control.recv() => match c {
                    Ok(Control::Event(v)) => { let _ = ws.send(Message::Text(v.to_string().into())).await; }
                    Ok(Control::Kick) | Err(_) => return,
                },
                msg = ws.recv() => {
                    let Some(Ok(Message::Text(text))) = msg else { return };
                    let v: Value = serde_json::from_str(&text).unwrap();
                    match v["op"].as_u64() {
                        Some(1) => {
                            let _ = ws.send(Message::Text(json!({"op": 2, "d": {"negotiatedRpcVersion": 1}}).to_string().into())).await;
                        }

                        Some(6) => {
                            let d = &v["d"];
                            let (kind, id, data) = (d["requestType"].as_str().unwrap(), d["requestId"].as_str().unwrap(), d["requestData"].clone());
                            st.requests.lock().unwrap().push((kind.to_string(), data.clone()));
                            let scene = st.scene.lock().unwrap().clone();
                            let found_item = data["sceneName"] == "Main" && data["sourceName"] == "Webcam";
                            let out = match kind {
                                "GetVersion" => reply(id, kind, true, 100, json!({"obsVersion": "31.0.0", "obsWebSocketVersion": "5.5.0", "rpcVersion": 1,
                                    "availableRequests": [], "supportedImageFormats": [], "platform": "macos", "platformDescription": "mock"})),
                                "GetCurrentProgramScene" => reply(id, kind, true, 100, json!({"sceneName": scene, "sceneUuid": UUID,
                                    "currentProgramSceneName": scene, "currentProgramSceneUuid": UUID})),
                                "SetCurrentProgramScene" => {
                                    let name = data["sceneName"].as_str().unwrap().to_string();
                                    *st.scene.lock().unwrap() = name.clone();
                                    let _ = st.control.send(Control::Event(scene_event(&name)));
                                    reply(id, kind, true, 100, Value::Null)
                                }

                                "GetSceneItemId" if found_item => reply(id, kind, true, 100, json!({"sceneItemId": 7})),
                                "GetSceneItemId" => reply(id, kind, false, 600, Value::Null),
                                "GetSceneItemEnabled" => reply(id, kind, true, 100, json!({"sceneItemEnabled": *st.item_enabled.lock().unwrap()})),
                                "SetSceneItemEnabled" => {
                                    *st.item_enabled.lock().unwrap() = data["sceneItemEnabled"].as_bool().unwrap();
                                    reply(id, kind, true, 100, Value::Null)
                                }

                                "GetSourceFilter" if data["filterName"] == "Blur" => reply(id, kind, true, 100, json!({
                                    "filterEnabled": *st.filter_enabled.lock().unwrap(), "filterIndex": 0, "filterKind": "blur", "filterSettings": {}})),
                                "GetSourceFilter" => reply(id, kind, false, 600, Value::Null),
                                "SetSourceFilterEnabled" if data["filterName"] == "Blur" => {
                                    *st.filter_enabled.lock().unwrap() = data["filterEnabled"].as_bool().unwrap();
                                    reply(id, kind, true, 100, Value::Null)
                                }

                                "SetSourceFilterEnabled" => reply(id, kind, false, 600, Value::Null),
                                _ => reply(id, kind, false, 204, Value::Null),
                            };

                            let _ = ws.send(out).await;
                        }

                        _ => {}
                    }
                }
            }
        }
    }

    async fn mock() -> Mock {
        let (control, _) = broadcast::channel(16);
        let st = MockState {
            requests: Arc::default(),
            item_enabled: Arc::new(Mutex::new(true)),
            filter_enabled: Arc::new(Mutex::new(false)),
            scene: Arc::new(Mutex::new("Main".into())),
            control: control.clone(),
        };

        async fn upgrade(ws: WebSocketUpgrade, State(st): State<MockState>) -> Response {
            return ws
                .protocols(["obswebsocket.json"])
                .on_upgrade(move |s| socket(s, st));
        }

        let app = Router::new()
            .route("/", get(upgrade))
            .with_state(st.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        return Mock {
            port,
            requests: st.requests,
            item_enabled: st.item_enabled,
            filter_enabled: st.filter_enabled,
            scene: st.scene,
            control,
        };
    }

    async fn connected(mock: &Mock, config: Config) -> Runtime {
        let config = Config {
            obs: ObsConfig {
                enabled: true,
                port: mock.port,
                ..Default::default()
            },
            ..config
        };
        let rt = Runtime::new(config, Storage::open_memory().await.unwrap());
        spawn(&rt);
        wait_for(&rt, ObsStatus::Connected).await;
        return rt;
    }

    async fn wait_for(rt: &Runtime, status: ObsStatus) {
        for _ in 0..100 {
            if rt.obs.state().status == status {
                return;
            }

            tokio::time::sleep(Duration::from_millis(50)).await;
        }

        panic!(
            "OBS status never became {status:?}; is {:?}",
            rt.obs.state()
        );
    }

    fn requests(mock: &Mock, kind: &str) -> Vec<Value> {
        return mock
            .requests
            .lock()
            .unwrap()
            .iter()
            .filter(|(k, _)| k == kind)
            .map(|(_, d)| d.clone())
            .collect();
    }

    #[tokio::test]
    async fn disabled_by_default_and_reports_it() {
        let rt = Runtime::new(Config::default(), Storage::open_memory().await.unwrap());
        assert_eq!(
            rt.obs.state(),
            ObsState {
                status: ObsStatus::Disabled,
                scene: None
            }
        );
        let action = ObsAction::SwitchScene { scene: "x".into() };
        assert!(matches!(
            rt.obs.run(&action).await,
            Err(CommandError::Invalid { .. })
        ));
    }

    #[tokio::test]
    async fn connects_reports_status_and_the_current_scene() {
        let m = mock().await;
        let config = Config {
            obs: ObsConfig {
                enabled: true,
                port: m.port,
                ..Default::default()
            },
            ..Config::default()
        };
        let rt = Runtime::new(config, Storage::open_memory().await.unwrap());
        let mut sub = rt.bus.subscribe();
        spawn(&rt);
        wait_for(&rt, ObsStatus::Connected).await;
        assert_eq!(
            rt.obs.state(),
            ObsState {
                status: ObsStatus::Connected,
                scene: Some("Main".into())
            }
        );

        let mut statuses = Vec::new();
        while let Ok(Event::ObsChanged { state }) = sub.try_recv() {
            statuses.push(state.status);
        }

        assert_eq!(statuses, [ObsStatus::Connecting, ObsStatus::Connected]);
        assert_eq!(
            rt.snapshot().await.unwrap().obs.status,
            ObsStatus::Connected
        );
        rt.shutdown.cancel();
    }

    #[tokio::test]
    async fn switching_scene_updates_obs_and_our_view_of_it() {
        let m = mock().await;
        let rt = connected(&m, Config::default()).await;
        rt.obs
            .run(&ObsAction::SwitchScene {
                scene: "BRB".into(),
            })
            .await
            .unwrap();
        assert_eq!(
            requests(&m, "SetCurrentProgramScene")[0]["sceneName"],
            "BRB"
        );
        for _ in 0..50 {
            if rt.obs.state().scene.as_deref() == Some("BRB") {
                break;
            }

            tokio::time::sleep(Duration::from_millis(50)).await;
        }

        assert_eq!(
            rt.obs.state().scene.as_deref(),
            Some("BRB"),
            "follows the scene-change event"
        );

        // A change made in OBS itself is picked up too.
        *m.scene.lock().unwrap() = "Main".into();
        m.control.send(Control::Event(scene_event("Main"))).unwrap();
        for _ in 0..50 {
            if rt.obs.state().scene.as_deref() == Some("Main") {
                break;
            }

            tokio::time::sleep(Duration::from_millis(50)).await;
        }

        assert_eq!(rt.obs.state().scene.as_deref(), Some("Main"));
        rt.shutdown.cancel();
    }

    #[tokio::test]
    async fn source_visibility_can_be_set_or_toggled() {
        let m = mock().await;
        let rt = connected(&m, Config::default()).await;
        let act = |visible| ObsAction::SetSourceVisible {
            scene: "Main".into(),
            source: "Webcam".into(),
            visible,
        };

        rt.obs.run(&act(None)).await.unwrap();
        assert!(!*m.item_enabled.lock().unwrap(), "toggle flips it off");
        rt.obs.run(&act(None)).await.unwrap();
        assert!(*m.item_enabled.lock().unwrap(), "and back on");
        rt.obs.run(&act(Some(false))).await.unwrap();
        rt.obs.run(&act(Some(false))).await.unwrap();
        assert!(!*m.item_enabled.lock().unwrap(), "explicit off stays off");
        assert_eq!(requests(&m, "GetSceneItemId")[0]["sourceName"], "Webcam");
        rt.shutdown.cancel();
    }

    #[tokio::test]
    async fn filters_can_be_enabled_disabled_or_toggled() {
        let m = mock().await;
        let rt = connected(&m, Config::default()).await;
        let act = |enabled| ObsAction::SetFilterEnabled {
            source: "Webcam".into(),
            filter: "Blur".into(),
            enabled,
        };
        rt.obs.run(&act(Some(true))).await.unwrap();
        assert!(*m.filter_enabled.lock().unwrap());
        rt.obs.run(&act(None)).await.unwrap();
        assert!(!*m.filter_enabled.lock().unwrap());
        rt.shutdown.cancel();
    }

    #[tokio::test]
    async fn missing_things_in_obs_are_not_found() {
        let m = mock().await;
        let rt = connected(&m, Config::default()).await;
        let no_item = ObsAction::SetSourceVisible {
            scene: "Main".into(),
            source: "Nope".into(),
            visible: None,
        };
        assert_eq!(rt.obs.run(&no_item).await, Err(CommandError::NotFound));
        let no_filter = ObsAction::SetFilterEnabled {
            source: "Webcam".into(),
            filter: "Nope".into(),
            enabled: Some(true),
        };
        assert_eq!(rt.obs.run(&no_filter).await, Err(CommandError::NotFound));
        rt.shutdown.cancel();
    }

    #[tokio::test]
    async fn reconnects_after_the_connection_drops() {
        let m = mock().await;
        let rt = connected(&m, Config::default()).await;
        m.control.send(Control::Kick).unwrap();
        wait_for(&rt, ObsStatus::Disconnected).await;
        assert_eq!(rt.obs.state().scene, None);
        let action = ObsAction::SwitchScene {
            scene: "BRB".into(),
        };
        assert!(
            matches!(rt.obs.run(&action).await, Err(CommandError::Invalid { .. })),
            "no calls while disconnected"
        );
        wait_for(&rt, ObsStatus::Connected).await;
        rt.obs.run(&action).await.unwrap();
        rt.shutdown.cancel();
    }

    #[tokio::test]
    async fn custom_commands_run_their_obs_and_reply_actions_in_order() {
        use crate::commands::{Builtin, Effect, effects};
        use crate::config::CustomCommand;
        use crate::router::Run;
        use kyoshi_core::CommandAction as CustomAction;
        let m = mock().await;
        let config = Config {
            custom_commands: vec![CustomCommand {
                name: "brb".into(),
                aliases: vec![],
                permission: kyoshi_core::Role::Moderator,
                user_cooldown_secs: 0,
                global_cooldown_secs: 10,
                actions: vec![
                    CustomAction::SwitchScene {
                        scene: "BRB".into(),
                    },
                    CustomAction::SetSourceVisible {
                        scene: "Main".into(),
                        source: "Webcam".into(),
                        visible: Some(false),
                    },
                    CustomAction::SetFilterEnabled {
                        source: "Webcam".into(),
                        filter: "Missing".into(),
                        enabled: Some(true),
                    },
                    CustomAction::Reply {
                        text: "Be right back!".into(),
                    },
                ],
            }],
            ..Config::default()
        };

        let rt = connected(&m, config).await;
        let run = Run {
            name: "brb".into(),
            action: Builtin::Custom(0),
            args: String::new(),
            user: "u".into(),
        };
        let out = effects(&rt, "", &run).await;
        assert_eq!(
            out,
            [Effect::Reply("Be right back!".into())],
            "a failing OBS action doesn't stop the reply"
        );
        assert_eq!(
            requests(&m, "SetCurrentProgramScene")[0]["sceneName"],
            "BRB"
        );
        assert!(!*m.item_enabled.lock().unwrap());
        rt.shutdown.cancel();
    }
}
