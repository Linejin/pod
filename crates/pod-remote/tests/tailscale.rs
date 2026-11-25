//! Pure status fixtures: no installed Tailscale, tailnet or SSH server needed.
use pod_remote::tailscale::Status;
use pod_remote::{ConnectionMethod, ErrorKind, Machine, MachineStore};
use serde_json::{Value, json};

const RUNNING: &str = include_str!("fixtures/tailscale-running.json");

fn raw() -> Value {
    serde_json::from_str(RUNNING).unwrap()
}
fn status(v: Value) -> Status {
    Status::from_json(&serde_json::to_vec(&v).unwrap()).unwrap()
}
fn machine() -> Machine {
    serde_json::from_value(json!({"name":"build", "host":"build-box", "transport":"tailscale"}))
        .unwrap()
}

#[test]
fn legacy_profiles_stay_ssh_new_profiles_default_to_tailscale() {
    let m: Machine = serde_json::from_value(json!({"name":"old", "host":"example.com"})).unwrap();
    assert_eq!(m.transport, ConnectionMethod::Ssh);
    assert_eq!(m.trust_target(), m.target());
    assert_eq!(ConnectionMethod::default(), ConnectionMethod::Tailscale);
    let new = machine();
    assert_eq!(new.transport, ConnectionMethod::Tailscale);
    assert_eq!(
        status(raw()).verify(&new).unwrap_err().kind,
        ErrorKind::TailscaleTargetChanged
    );
    for invalid in [
        json!({"name":"x","host":"h","transport":"auto"}),
        json!({"name":"x","host":"h","proxy_command":"x"}),
    ] {
        assert!(serde_json::from_value::<Machine>(invalid).is_err());
    }
}

#[test]
fn exact_peer_resolution_is_the_ssh_address_and_trust_scope() {
    let s = status(raw());
    let mut m = machine();
    s.bind(&mut m).unwrap();
    for name in ["build-box", "BUILD-BOX.EXAMPLE.TS.NET.", "100.64.0.2"] {
        assert_eq!(s.select(name).unwrap(), m.tailscale.clone().unwrap());
    }
    s.verify(&m).unwrap();
    assert_eq!(m.connection_host(), "100.64.0.2");
    let config = pod_remote::ssh::config_text(&m);
    assert!(config.contains("HostName 100.64.0.2\n"));
    assert!(!config.contains("build-box"));
    assert!(
        m.trust_target()
            .starts_with("tailscale:local-one:peer-one:100.64.0.2:")
    );
    let ipv6 = s.select("fd7a:115c:a1e0::2").unwrap();
    assert_eq!(ipv6.address, "fd7a:115c:a1e0::2");
    for bad in [
        "203.0.113.2",
        "example.com",
        "not-a-magicdns-alias",
        "100.64.0.1",
        "100.64.0.99",
        "localhost",
    ] {
        assert_eq!(
            s.select(bad).unwrap_err().kind,
            ErrorKind::TailscalePeerMissing,
            "{bad}"
        );
    }
    for bad in ["-option", "host;cmd", "h\ncommand", "%host", ""] {
        assert!(s.select(bad).is_err());
    }
}

#[test]
fn state_and_peer_failures_are_closed_and_do_not_leak_accounts() {
    assert!(ErrorKind::TailscalePeerOffline.retryable());
    assert!(ErrorKind::TailscaleTimeout.retryable());
    for kind in [
        ErrorKind::TailscaleTargetChanged,
        ErrorKind::TailscaleAmbiguous,
        ErrorKind::HostKeyChanged,
        ErrorKind::AuthFailed,
    ] {
        assert!(!kind.retryable());
    }
    for (state, kind) in [
        ("Stopped", ErrorKind::TailscaleStopped),
        ("NeedsLogin", ErrorKind::TailscaleLogin),
        ("NeedsMachineAuth", ErrorKind::TailscaleLogin),
        ("Starting", ErrorKind::TailscaleStatus),
    ] {
        let mut v = raw();
        v["BackendState"] = state.into();
        assert_eq!(
            Status::from_json(&serde_json::to_vec(&v).unwrap())
                .unwrap_err()
                .kind,
            kind
        );
    }
    assert_eq!(
        Status::from_json(b"private-account malformed")
            .unwrap_err()
            .kind,
        ErrorKind::TailscaleStatus
    );
    let mut v = raw();
    v["Self"] = Value::Null;
    assert_eq!(
        Status::from_json(&serde_json::to_vec(&v).unwrap())
            .unwrap_err()
            .kind,
        ErrorKind::TailscaleStatus
    );
    for field in ["Online", "Expired"] {
        let mut v = raw();
        v["Peer"]["nodekey:fixture"][field] = (field == "Expired").into();
        assert_eq!(
            status(v).select("build-box").unwrap_err().kind,
            ErrorKind::TailscalePeerOffline
        );
    }
    let mut v = raw();
    v["Peer"] = Value::Null;
    assert_eq!(
        status(v).select("build-box").unwrap_err().kind,
        ErrorKind::TailscalePeerMissing
    );
    let mut v = raw();
    v["Peer"]["nodekey:fixture"]["TailscaleIPs"] = json!(["203.0.113.2", "192.168.1.2", "::1"]);
    assert_eq!(
        status(v).select("build-box").unwrap_err().kind,
        ErrorKind::TailscalePeerMissing
    );
    let serialized = serde_json::to_string(&status(raw()).peers).unwrap();
    assert!(!serialized.contains("private-account"));
    assert!(!serialized.contains("203.0.113"));
}

#[test]
fn ambiguous_short_names_and_duplicate_ips_are_refused() {
    let mut v = raw();
    let mut other = v["Peer"]["nodekey:fixture"].clone();
    other["ID"] = "peer-two".into();
    other["DNSName"] = "build-box.other.ts.net.".into();
    other["TailscaleIPs"] = json!(["100.64.0.3"]);
    v["Peer"]["nodekey:other"] = other;
    let s = status(v.clone());
    assert_eq!(
        s.select("build-box").unwrap_err().kind,
        ErrorKind::TailscaleAmbiguous
    );
    assert_eq!(
        s.select("build-box.example.ts.net").unwrap().peer_id,
        "peer-one"
    );
    assert_eq!(s.select("100.64.0.3").unwrap().peer_id, "peer-two");
    v["Peer"]["nodekey:other"]["TailscaleIPs"] = json!(["100.64.0.2"]);
    assert_eq!(
        status(v.clone())
            .select("build-box.example.ts.net")
            .unwrap_err()
            .kind,
        ErrorKind::TailscaleAmbiguous
    );
    assert_eq!(
        status(v).select("100.64.0.2").unwrap_err().kind,
        ErrorKind::TailscaleAmbiguous
    );
}

#[test]
fn reconnect_refuses_peer_address_name_reuse_and_local_identity_changes() {
    let mut m = machine();
    status(raw()).bind(&mut m).unwrap();
    let original_scope = m.trust_target();
    for change in ["address", "peer", "local"] {
        let mut v = raw();
        match change {
            "address" => v["Peer"]["nodekey:fixture"]["TailscaleIPs"] = json!(["100.64.0.3"]),
            "peer" => v["Peer"]["nodekey:fixture"]["ID"] = "reused-name".into(),
            _ => v["Self"]["ID"] = "new-local".into(),
        }
        let s = status(v);
        assert_eq!(
            s.verify(&m).unwrap_err().kind,
            ErrorKind::TailscaleTargetChanged
        );
        let mut reselected = m.clone();
        s.bind(&mut reselected).unwrap();
        assert_ne!(reselected.trust_target(), original_scope);
        s.verify(&reselected).unwrap();
    }
    // Metadata/counters changing do not change the selected identity.
    let mut v = raw();
    v["Peer"]["nodekey:fixture"]["RxBytes"] = 123.into();
    status(v).verify(&m).unwrap();
}

#[test]
fn binding_roundtrip_and_atomic_replacement_preserve_other_profiles() {
    let dir = std::env::temp_dir().join(format!("pod-ts-store-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let store = MachineStore::at(dir.join("machines.json"));
    std::fs::write(
        store.path(),
        r#"{"version":1,"machines":[{"name":"old","host":"legacy.example"}]}"#,
    )
    .unwrap();
    let old = store.get("old").unwrap();
    let mut m = machine();
    status(raw()).bind(&mut m).unwrap();
    store.add(m.clone()).unwrap();
    assert_eq!(store.get("build").unwrap(), m);
    let before = std::fs::read(store.path()).unwrap();
    let mut collision = m.clone();
    collision.name = "old".into();
    assert!(store.replace("build", collision).is_err());
    assert_eq!(std::fs::read(store.path()).unwrap(), before);
    let mut invalid = m.clone();
    invalid.host = "-invalid".into();
    assert!(store.replace("build", invalid).is_err());
    assert_eq!(std::fs::read(store.path()).unwrap(), before);
    // Windows deny-delete handle makes the actual replacement fail. The old
    // profile must survive, with no remove/add window or abandoned temp file.
    use std::os::windows::fs::OpenOptionsExt;
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(store.path())
        .unwrap();
    assert!(store.replace("build", m.clone()).is_err());
    assert_eq!(std::fs::read(store.path()).unwrap(), before);
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    drop(held);
    m.host = "100.64.0.2".into();
    store.replace("build", m.clone()).unwrap();
    assert_eq!(store.get("build").unwrap(), m);
    assert_eq!(store.get("old").unwrap(), old);
    std::fs::remove_dir_all(dir).unwrap();
}
