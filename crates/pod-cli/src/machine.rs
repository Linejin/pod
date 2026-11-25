//! `pod machine add|list|remove|test` and the `--machine` connection (docs/17 R3).

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Subcommand, ValueEnum};
use pod_remote::{ConnectionMethod, Machine, MachineStore};
use podd::client::Client;

#[derive(Subcommand)]
pub enum MachineCmd {
    /// Add a Tailscale machine (use --transport ssh for legacy SSH).
    Add {
        name: String,
        #[arg(long)]
        host: String,
        #[arg(long, value_enum, default_value = "tailscale")]
        transport: TransportArg,
        #[arg(long)]
        user: Option<String>,
        #[arg(long)]
        port: Option<u16>,
        /// Private key file (absolute path). Default: ssh-agent / ssh's default keys.
        #[arg(long, value_name = "PATH")]
        identity_file: Option<PathBuf>,
        /// known_hosts file (absolute path). Default: ~/.ssh/known_hosts.
        #[arg(long, value_name = "PATH")]
        known_hosts: Option<PathBuf>,
    },
    /// List machine profiles.
    #[command(alias = "ls")]
    List,
    /// List current Tailscale devices, without account data or connecting.
    Peers,
    /// Explicitly select/reselect a target or switch transport; preserves SSH fields.
    SetTarget {
        name: String,
        #[arg(long)]
        host: String,
        #[arg(long, value_enum, default_value = "tailscale")]
        transport: TransportArg,
    },
    /// Remove a machine profile (nothing on the remote side changes).
    #[command(alias = "rm")]
    Remove { name: String },
    /// Connect over SSH and run the v12 handshake; prints the remote podd.
    Test { name: String },
}

#[derive(Clone, Copy, ValueEnum)]
pub enum TransportArg {
    Tailscale,
    Ssh,
}

impl From<TransportArg> for ConnectionMethod {
    fn from(value: TransportArg) -> Self {
        match value {
            TransportArg::Tailscale => Self::Tailscale,
            TransportArg::Ssh => Self::Ssh,
        }
    }
}

fn select_target(m: &mut Machine) -> anyhow::Result<()> {
    m.validate().map_err(err)?;
    if m.transport == ConnectionMethod::Tailscale {
        pod_remote::tailscale::status()?.bind(m)?;
    }
    Ok(())
}

fn err(e: String) -> anyhow::Error {
    anyhow::anyhow!(e)
}

pub fn run(cmd: MachineCmd, json: bool) -> anyhow::Result<ExitCode> {
    let store = MachineStore::open_default();
    match cmd {
        MachineCmd::Add {
            name,
            host,
            transport,
            user,
            port,
            identity_file,
            known_hosts,
        } => {
            let mut m = Machine {
                transport: transport.into(),
                tailscale: None,
                name,
                host,
                user,
                port,
                identity_file,
                known_hosts,
            };
            select_target(&mut m)?;
            store.add(m.clone()).map_err(err)?;
            if json {
                crate::print_json(&m);
            } else {
                println!("{} 추가됨: {}", m.name, m.target());
            }
        }
        MachineCmd::Peers => {
            let status = pod_remote::tailscale::status()?;
            if json {
                crate::print_json(&serde_json::json!({ "peers": status.peers }));
            } else {
                crate::print_rows(
                    &["MAGICDNS", "TAILSCALE_IP", "ONLINE"],
                    status
                        .peers
                        .iter()
                        .map(|p| {
                            vec![
                                p.dns_name.clone(),
                                p.addresses
                                    .iter()
                                    .map(ToString::to_string)
                                    .collect::<Vec<_>>()
                                    .join(", "),
                                (p.online && !p.expired).to_string(),
                            ]
                        })
                        .collect(),
                );
            }
        }
        MachineCmd::SetTarget {
            name,
            host,
            transport,
        } => {
            let mut m = store.get(&name).map_err(err)?;
            m.host = host;
            m.transport = transport.into();
            m.tailscale = None;
            select_target(&mut m)?;
            store.replace(&name, m.clone()).map_err(err)?;
            if json {
                crate::print_json(&m);
            } else {
                println!("{} 대상 저장됨: {}", m.name, m.trust_target());
            }
        }
        MachineCmd::List => {
            let all = store.load().map_err(err)?;
            if json {
                crate::print_json(&serde_json::json!({ "machines": all }));
            } else if all.is_empty() {
                println!("머신 없음 (pod machine add <name> --host <host>)");
            } else {
                let rows = all
                    .iter()
                    .map(|m| {
                        let p = |o: &Option<PathBuf>| {
                            o.as_ref()
                                .map(|p| p.display().to_string())
                                .unwrap_or_else(|| "-".into())
                        };
                        vec![
                            m.name.clone(),
                            format!("{:?}", m.transport),
                            m.target(),
                            p(&m.identity_file),
                            p(&m.known_hosts),
                        ]
                    })
                    .collect();
                crate::print_rows(&["NAME", "TRANSPORT", "TARGET", "KEY", "KNOWN_HOSTS"], rows);
            }
        }
        MachineCmd::Remove { name } => {
            if !store.remove(&name).map_err(err)? {
                anyhow::bail!("머신 {name:?}이(가) 없습니다");
            }
            if json {
                crate::print_json(&serde_json::json!({ "removed": name }));
            } else {
                println!("{name} 삭제됨");
            }
        }
        MachineCmd::Test { name } => {
            let m = store.get(&name).map_err(err)?;
            match pod_remote::connect(&m) {
                Ok(conn) => {
                    let h = conn.hello.clone();
                    let _ = conn.close();
                    if json {
                        crate::print_json(&serde_json::json!({
                            "ok": true, "machine": name, "hello": h }));
                    } else {
                        println!(
                            "{name} 연결됨 ({}): podd {}, protocol {}, os {}, machine_id {}, boot_id {}",
                            m.target(),
                            h.version,
                            h.protocol,
                            h.os,
                            h.machine_id,
                            h.boot_id
                        );
                    }
                }
                Err(e) => {
                    if json {
                        crate::print_json(&serde_json::json!({
                            "ok": false,
                            "machine": name,
                            "kind": e.kind.code(),
                            "message": e.kind.summary(),
                            "detail": e.detail,
                            "stderr": e.stderr,
                            "exit_code": e.exit_code,
                        }));
                    }
                    eprintln!("pod: {e}");
                    return Ok(ExitCode::from(2));
                }
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// A client on machine `name` over SSH (after the v12 handshake).
pub fn connect(name: &str) -> anyhow::Result<Client> {
    let m = MachineStore::open_default().get(name).map_err(err)?;
    let conn = pod_remote::connect(&m)?;
    Ok(conn.into_client())
}
