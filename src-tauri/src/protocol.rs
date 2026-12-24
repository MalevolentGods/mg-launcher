use serde::{Deserialize, Serialize};
use uuid::Uuid;
#[derive(Debug, Clone, Deserialize)]
#[serde(try_from = "String")]
pub struct Id(pub String);
impl TryFrom<String> for Id {
    type Error = &'static str;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        catalog::valid_id(&s).then_some(Id(s)).ok_or("invalid ID")
    }
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Install,
    Components,
    Update,
    Repair,
    Restore,
    Uninstall,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Control {
    Pause,
    Resume,
    Cancel,
    Retry,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Purpose {
    Default,
    Product,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Scope {
    User,
    System,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Selection {
    pub components: Option<Vec<Id>>,
    pub root_id: Option<Uuid>,
    pub release_id: Option<u64>,
    pub scope: Option<Scope>,
}
#[derive(Debug, Deserialize)]
#[serde(
    tag = "command",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Request {
    Snapshot {},
    CatalogSnapshot {},
    Refresh {},
    Details {
        product_id: Id,
    },
    ChooseRoot {
        purpose: Purpose,
    },
    SetDefaultRoot {
        root_id: Uuid,
    },
    SetPreference {
        product_id: Id,
        revision: i64,
        change: manager::preferences::Change,
    },
    Preview {
        product_id: Id,
        action: Action,
        selection: Selection,
    },
    Confirm {
        quote_id: Uuid,
        request_id: Uuid,
    },
    Verify {
        product_id: Id,
    },
    Control {
        operation_id: Uuid,
        action: Control,
    },
    OpenLibrary {},
    OpenFolder {
        product_id: Id,
        component_id: Id,
    },
    Launch {
        product_id: Id,
        component_id: Id,
    },
    CheckLauncher {},
    ApplyLauncher {
        update_id: Uuid,
    },
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot<P, O> {
    pub revision: u64,
    pub products: Vec<P>,
    pub operations: Vec<O>,
    pub last_success: Option<i64>,
    pub status: String,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    LibraryChanged,
    CatalogStatus,
    OperationChanged,
    LauncherUpdate,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Event<T> {
    pub kind: Kind,
    pub sequence: u64,
    pub revision: u64,
    pub payload: T,
}
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Code {
    Offline,
    Throttled,
    Unsupported,
    InsufficientSpace,
    AccessDenied,
    Conflict,
    StaleQuote,
    Pinned,
    Withdrawn,
    Busy,
    IntegrityFailure,
    Interrupted,
    RecoveryRequired,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Failure {
    pub code: Code,
    pub operation_id: Option<Uuid>,
    pub retry_at: Option<i64>,
    pub message: &'static str,
    pub next_action: Option<&'static str>,
}

#[cfg(any(feature = "fixtures", feature = "preview"))]
#[derive(Default)]
pub struct Events {
    sequence: u64,
    channel: Option<tauri::ipc::Channel<Event<serde_json::Value>>>,
}
#[cfg(any(feature = "fixtures", feature = "preview"))]
impl Events {
    pub fn subscribe(&mut self, channel: tauri::ipc::Channel<Event<serde_json::Value>>) {
        self.sequence = 0;
        self.channel = Some(channel);
    }
    pub fn emit(&mut self, revision: impl FnOnce() -> u64, kind: Kind, payload: serde_json::Value) {
        if let Some(channel) = &self.channel {
            self.sequence += 1;
            let _ = channel.send(Event {
                sequence: self.sequence,
                revision: revision(),
                kind,
                payload,
            });
        }
    }
}
