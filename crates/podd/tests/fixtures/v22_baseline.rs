use serde_json::Value;

/// Normalize only additive, method-probed features that postdate the v22
/// wire golden (`wire-v22.json`), so the method table and samples compare with
/// it. `schema-v22.json` includes these features and is compared unnormalized.
pub fn baseline_schema(mut schema: Value) -> Value {
    let methods = schema["methods"].as_object_mut().unwrap();
    for name in ["task.createLocal", "agent.chat.read", "agent.chat.send"] {
        assert!(methods.remove(name).is_some(), "{name} missing from schema");
    }
    remove_local_task_kind(&mut schema);
    schema
}

fn remove_local_task_kind(value: &mut Value) {
    match value {
        Value::Object(fields) => {
            if let Some(props) = fields.get_mut("properties").and_then(Value::as_object_mut)
                && props.contains_key("worktree_exists")
                && props.contains_key("base_commit")
            {
                props.remove("kind");
            }
            if let Some(defs) = fields.get_mut("$defs").and_then(Value::as_object_mut) {
                defs.remove("TaskKind");
            }
            for child in fields.values_mut() {
                remove_local_task_kind(child);
            }
        }
        Value::Array(children) => {
            for child in children {
                remove_local_task_kind(child);
            }
        }
        _ => {}
    }
}
