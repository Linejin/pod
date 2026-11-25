//! Read-only local Tailscale discovery. Never DNS, `tailscale ssh`, login,
//! route configuration or a public-address fallback. Raw status is not logged.

use std::collections::BTreeMap;
use std::io::Read;
use std::net::IpAddr;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::ssh::ErrorKind;
use crate::{ConnectionMethod, Machine};

pub const ENV_TAILSCALE: &str = "POD_TAILSCALE";
const TIMEOUT: Duration = Duration::from_secs(5);
const MAX_STATUS: u64 = 4 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub local_id: String,
    pub peer_id: String,
    pub address: String,
}

impl Binding {
    pub fn validate(&self) -> Result<(), String> {
        for id in [&self.local_id, &self.peer_id] {
            if id.is_empty()
                || id.len() > 256
                || !id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            {
                return Err("Tailscale 기기 ID가 올바르지 않습니다".into());
            }
        }
        if !self.address.parse::<IpAddr>().is_ok_and(is_mesh_ip) {
            return Err("Tailscale 메시 주소가 아닙니다".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct Error {
    pub kind: ErrorKind,
    pub message: &'static str,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.kind.code(), self.message)
    }
}

impl std::error::Error for Error {}

fn error(kind: ErrorKind, message: &'static str) -> Error {
    Error { kind, message }
}

pub fn is_mesh_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let b = ip.octets();
            b[0] == 100 && (64..=127).contains(&b[1])
        }
        IpAddr::V6(ip) => ip.octets()[..6] == [0xfd, 0x7a, 0x11, 0x5c, 0xa1, 0xe0],
    }
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawPeer {
    #[serde(default, rename = "ID")]
    id: String,
    #[serde(default, rename = "DNSName")]
    dns_name: String,
    #[serde(default, rename = "TailscaleIPs")]
    ips: Vec<IpAddr>,
    #[serde(default)]
    online: bool,
    #[serde(default)]
    expired: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawStatus {
    backend_state: String,
    #[serde(rename = "Self")]
    this: Option<RawPeer>,
    peer: Option<BTreeMap<String, RawPeer>>,
}

/// Only device fields needed for an explicit selection; no account/user data.
#[derive(Clone, Debug, Serialize)]
pub struct Peer {
    pub id: String,
    pub dns_name: String,
    pub addresses: Vec<IpAddr>,
    pub online: bool,
    pub expired: bool,
}

#[derive(Clone, Debug)]
pub struct Status {
    local_id: String,
    pub peers: Vec<Peer>,
}

impl Status {
    /// Strict about required identity/address fields; ignore unrelated status
    /// and user fields, including unknown additions to Tailscale's JSON format.
    pub fn from_json(bytes: &[u8]) -> Result<Self, Error> {
        let invalid = || {
            error(
                ErrorKind::TailscaleStatus,
                "Tailscale 상태 형식을 확인할 수 없습니다. CLI 버전을 확인하세요.",
            )
        };
        let raw: RawStatus = serde_json::from_slice(bytes).map_err(|_| invalid())?;
        match raw.backend_state.as_str() {
            "Running" => {}
            "NeedsLogin" | "NeedsMachineAuth" => {
                return Err(error(
                    ErrorKind::TailscaleLogin,
                    "Tailscale 로그인 또는 기기 승인을 직접 완료하세요.",
                ));
            }
            "Stopped" => {
                return Err(error(
                    ErrorKind::TailscaleStopped,
                    "Tailscale을 직접 시작하세요.",
                ));
            }
            _ => {
                return Err(error(
                    ErrorKind::TailscaleStatus,
                    "Tailscale이 준비되지 않았습니다. 로컬 앱 상태를 확인하세요.",
                ));
            }
        }
        let this = raw.this.ok_or_else(invalid)?;
        if this.expired || this.id.is_empty() || !this.ips.iter().copied().any(is_mesh_ip) {
            return Err(error(
                ErrorKind::TailscaleLogin,
                "이 PC의 Tailscale 참여/기기 신원을 확인할 수 없습니다.",
            ));
        }
        let peers = raw
            .peer
            .unwrap_or_default()
            .into_values()
            .map(|p| Peer {
                id: p.id,
                dns_name: p.dns_name.trim_end_matches('.').to_ascii_lowercase(),
                addresses: p.ips.into_iter().filter(|ip| is_mesh_ip(*ip)).collect(),
                online: p.online,
                expired: p.expired,
            })
            .collect();
        Ok(Self {
            local_id: this.id,
            peers,
        })
    }

    /// Exact current peer IP, full MagicDNS name or unique short MagicDNS name.
    /// HostName and public endpoint/Addrs fields are deliberately not used.
    pub fn select(&self, target: &str) -> Result<Binding, Error> {
        crate::machine::validate_host(target).map_err(|_| {
            error(
                ErrorKind::InvalidProfile,
                "Tailscale 대상 이름/IP가 올바르지 않습니다.",
            )
        })?;
        let name = target.trim_end_matches('.').to_ascii_lowercase();
        let ip = target.parse::<IpAddr>().ok();
        let matches: Vec<_> = self
            .peers
            .iter()
            .filter(|p| {
                if let Some(ip) = ip {
                    p.addresses.contains(&ip)
                } else {
                    !p.dns_name.is_empty()
                        && (p.dns_name == name
                            || (!name.contains('.')
                                && p.dns_name.split('.').next() == Some(name.as_str())))
                }
            })
            .collect();
        let p = match matches.as_slice() {
            [] => {
                return Err(error(
                    ErrorKind::TailscalePeerMissing,
                    "현재 Tailscale 피어에서 대상을 찾지 못했습니다. 기기 목록과 이름/IP를 확인하세요.",
                ));
            }
            [p] => *p,
            _ => {
                return Err(error(
                    ErrorKind::TailscaleAmbiguous,
                    "이름/IP가 여러 Tailscale 피어와 일치합니다. 고유한 전체 MagicDNS 이름 또는 IP를 선택하세요.",
                ));
            }
        };
        if !p.online || p.expired {
            return Err(error(
                ErrorKind::TailscalePeerOffline,
                "선택한 Tailscale 기기가 오프라인이거나 키가 만료됐습니다.",
            ));
        }
        let address = ip
            .or_else(|| p.addresses.iter().find(|ip| ip.is_ipv4()).copied())
            .or_else(|| p.addresses.first().copied())
            .ok_or_else(|| {
                error(
                    ErrorKind::TailscalePeerMissing,
                    "대상에 검증 가능한 Tailscale 메시 주소가 없습니다.",
                )
            })?;
        let binding = Binding {
            local_id: self.local_id.clone(),
            peer_id: p.id.clone(),
            address: address.to_string(),
        };
        if self
            .peers
            .iter()
            .filter(|peer| peer.addresses.contains(&address))
            .count()
            != 1
        {
            return Err(error(
                ErrorKind::TailscaleAmbiguous,
                "선택한 메시 IP가 여러 피어에 있습니다. Tailscale 상태를 확인하세요.",
            ));
        }
        binding.validate().map_err(|_| {
            error(
                ErrorKind::TailscaleStatus,
                "Tailscale 기기 신원/주소가 올바르지 않습니다.",
            )
        })?;
        Ok(binding)
    }

    /// Explicit add/edit selection. The caller presents/saves this binding.
    pub fn bind(&self, m: &mut Machine) -> Result<(), Error> {
        m.validate().map_err(|_| {
            error(
                ErrorKind::InvalidProfile,
                "머신 프로필이 올바르지 않습니다.",
            )
        })?;
        m.tailscale = Some(self.select(&m.host)?);
        m.transport = ConnectionMethod::Tailscale;
        Ok(())
    }

    pub fn verify(&self, m: &Machine) -> Result<(), Error> {
        if m.tailscale.is_none() {
            return Err(error(
                ErrorKind::TailscaleTargetChanged,
                "저장된 Tailscale 대상 확인 기록이 없습니다. 머신 설정에서 대상을 확인·저장하세요.",
            ));
        }
        let selected = self.select(&m.host)?;
        if m.tailscale.as_ref() != Some(&selected) {
            return Err(error(
                ErrorKind::TailscaleTargetChanged,
                "Tailscale 대상/주소 또는 이 PC의 신원이 바뀌었습니다. 머신 설정에서 대상을 다시 확인·선택하고 저장하세요.",
            ));
        }
        Ok(())
    }
}

fn valid_executable(path: &Path) -> bool {
    path.is_absolute()
        && path.is_file()
        && path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
}

pub fn locate() -> Result<PathBuf, Error> {
    let missing = || {
        error(
            ErrorKind::TailscaleMissing,
            "Tailscale CLI를 찾지 못했습니다. 설치를 확인하세요. POD_TAILSCALE은 존재하는 .exe 절대 경로여야 합니다.",
        )
    };
    if let Some(path) = std::env::var_os(ENV_TAILSCALE).filter(|p| !p.is_empty()) {
        let path = PathBuf::from(path);
        return if valid_executable(&path) {
            Ok(path)
        } else {
            Err(missing())
        };
    }
    let mut paths = Vec::new();
    if let Some(pf) = std::env::var_os("ProgramFiles") {
        paths.push(PathBuf::from(pf).join(r"Tailscale\tailscale.exe"));
    }
    if let Some(path) = std::env::var_os("PATH") {
        paths.extend(
            std::env::split_paths(&path)
                .filter(|p| p.is_absolute())
                .map(|p| p.join("tailscale.exe")),
        );
    }
    paths
        .into_iter()
        .find(|p| valid_executable(p))
        .ok_or_else(missing)
}

/// One bounded, argv-only, read-only status command. Discard stderr (may
/// contain account/login URLs); cap stdout and never include raw JSON in errors.
pub fn status() -> Result<Status, Error> {
    read_status(&locate()?, TIMEOUT)
}

fn read_status(exe: &Path, timeout: Duration) -> Result<Status, Error> {
    let failed = || {
        error(
            ErrorKind::TailscaleStatus,
            "Tailscale 상태를 읽지 못했습니다. 로컬 서비스/로그인을 확인하세요.",
        )
    };
    let mut child = Command::new(exe)
        .args(["status", "--json"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(0x0800_0000)
        .spawn()
        .map_err(|_| failed())?;
    let stdout = child.stdout.take().expect("piped stdout");
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let result = stdout
            .take(MAX_STATUS + 1)
            .read_to_end(&mut bytes)
            .map(|_| bytes);
        let _ = tx.send(result);
    });
    let deadline = Instant::now() + timeout;
    let result = (|| {
        let bytes = rx
            .recv_timeout(timeout)
            .map_err(|_| {
                error(
                    ErrorKind::TailscaleTimeout,
                    "Tailscale 상태 확인 시간이 초과됐습니다.",
                )
            })?
            .map_err(|_| failed())?;
        if bytes.len() as u64 > MAX_STATUS {
            return Err(failed());
        }
        loop {
            match child.try_wait() {
                Ok(Some(exit)) => {
                    // Stopped/NeedsLogin status can accompany a nonzero exit.
                    let parsed = Status::from_json(&bytes);
                    return if exit.success() || parsed.is_err() {
                        parsed
                    } else {
                        Err(failed())
                    };
                }
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(10))
                }
                Ok(None) => {
                    return Err(error(
                        ErrorKind::TailscaleTimeout,
                        "Tailscale 상태 확인 시간이 초과됐습니다.",
                    ));
                }
                Err(_) => return Err(failed()),
            }
        }
    })();
    let _ = child.kill();
    let _ = child.wait();
    result
}

/// Shared by CLI, desktop, every reconnect and every attach connection.
pub fn verify(m: &Machine) -> Result<(), Error> {
    if m.transport == ConnectionMethod::Tailscale {
        status()?.verify(m)?;
    }
    Ok(())
}
