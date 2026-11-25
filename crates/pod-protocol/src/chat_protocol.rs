//! Selected, locally owned agent conversations. No transcript is persisted by Pod.
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

method!(
    AgentChatRead,
    "agent.chat.read",
    ChatReadParams,
    ChatSnapshot
);
method!(
    AgentChatSend,
    "agent.chat.send",
    ChatSendParams,
    ChatReceipt
);

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ChatReadParams {
    pub terminal: String,
    /// A client with an existing view must pin it; a changed session is refused.
    #[serde(default)]
    pub session: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ChatSendParams {
    pub terminal: String,
    pub session: String,
    /// Single-use, daemon-lifetime capability obtained by a successful read.
    pub ticket: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ChatState {
    Idle,
    Working,
    Approval,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ChatRole {
    User,
    Assistant,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ChatMessage {
    pub id: String,
    pub role: ChatRole,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ChatSnapshot {
    pub session: String,
    pub cwd: String,
    pub provider: String,
    pub version: String,
    pub state: ChatState,
    pub messages: Vec<ChatMessage>,
    pub truncated: bool,
    pub ticket: Option<String>,
    pub notice: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ChatReceipt {
    /// accepted / unknown. Unknown MUST NOT be automatically retried.
    pub outcome: String,
    pub turn: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{Method, schema};
    use serde_json::json;

    #[test]
    fn additive_methods_and_required_send_identity() {
        let schema = schema();
        for method in [AgentChatRead::NAME, AgentChatSend::NAME] {
            assert!(schema["methods"].get(method).is_some());
        }
        assert!(
            serde_json::from_value::<ChatSendParams>(json!({"terminal":"t1","text":"hello"}))
                .is_err()
        );
        let p: ChatReadParams = serde_json::from_value(json!({"terminal":"t1"})).unwrap();
        assert!(p.session.is_none());
        let m = ChatMessage {
            id: "m1".into(),
            role: ChatRole::Assistant,
            text: "fixture".into(),
        };
        let value = serde_json::to_value(&m).unwrap();
        assert_eq!(value["role"], "assistant");
        assert_eq!(serde_json::from_value::<ChatMessage>(value).unwrap(), m);
    }
}
