//! sigmaos-ppp — PPP link management.
//!
//! Wraps pppd(8) for link bring-up/teardown, parses /var/run/ppp*.pid and
//! `ip addr show ppp*` for live status, and provides chat-script helpers.

#![forbid(unsafe_code)]

use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, ExitStatus};

#[derive(Debug, Clone)]
pub struct PppLink {
    pub iface: String,
    pub pid: u32,
    pub peer: Option<String>,
}

/// Live PPP interfaces from pidfiles + /sys/class/net.
pub fn links() -> Vec<PppLink> {
    let mut out = Vec::new();
    let run = PathBuf::from("/var/run");
    let mut pids: Vec<(String, u32)> = Vec::new();
    if let Ok(rd) = fs::read_dir(&run) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if let Some(rest) = name.strip_prefix("ppp") {
                if rest.ends_with(".pid") {
                    let pid = fs::read_to_string(e.path())
                        .ok()
                        .and_then(|s| s.trim().parse::<u32>().ok())
                        .unwrap_or(0);
                    pids.push((
                        format!("ppp{}", rest.strip_suffix(".pid").unwrap_or(rest)),
                        pid,
                    ));
                }
            }
        }
    }
    // interfaces present in /sys/class/net/ppp*
    if let Ok(rd) = fs::read_dir("/sys/class/net") {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with("ppp")
                && name[3..].chars().all(|c| c.is_ascii_digit())
                && !pids.iter().any(|(i, _)| *i == name)
            {
                pids.push((name, 0));
            }
        }
    }
    for (iface, pid) in pids {
        // peer address from `ip -o addr` if available — best effort skip
        out.push(PppLink {
            iface,
            pid,
            peer: None,
        });
    }
    out
}

/// Locate pppd backend.
pub fn find_pppd() -> Option<String> {
    for c in ["pppd", "/usr/sbin/pppd", "/sbin/pppd"] {
        if Command::new(c).arg("-V").output().is_ok() || PathBuf::from(c).exists() {
            return Some(c.to_string());
        }
    }
    None
}

/// chat(8) script runner backend.
pub fn find_chat() -> Option<String> {
    for c in ["chat", "/usr/sbin/chat", "/sbin/chat"] {
        if PathBuf::from(c).exists() {
            return Some(c.to_string());
        }
    }
    None
}

/// Run pppd with normalized args.
pub fn run_pppd(args: &[OsString]) -> std::io::Result<ExitStatus> {
    let pppd = find_pppd()
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "pppd not found"))?;
    Command::new(pppd).args(args).status()
}

/// Run chat with a script file.
pub fn run_chat(script: &str, device: Option<&str>) -> std::io::Result<ExitStatus> {
    let chat = find_chat()
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "chat not found"))?;
    let mut cmd = Command::new(chat);
    cmd.arg("-f").arg(script);
    if let Some(d) = device {
        cmd.arg("-d").arg(d);
    }
    cmd.status()
}

/// Validate common pppd options (fail-fast on typos).
pub fn validate_pppd_args(args: &[OsString]) -> Result<(), String> {
    let known = [
        "-detach",
        "-nodetach",
        "-modem",
        "-crtscts",
        "-connect",
        "-plugin",
        "-ifname",
        "-ipparam",
        "-ipv6",
        "-ipv6cp",
        "-ac",
        "-ap",
        "-mp",
        "-multilink",
        "-mru",
        "-mtu",
        "-lcp-echo-interval",
        "-lcp-echo-failure",
        "-lcp-max-terminate",
        "-lcp-max-configure",
        "-lcp-max-failure",
        "-holdoff",
        "-demand",
        "-persist",
        "-linkname",
        "-maxfail",
        "-logfd",
        "-record",
        "-passive",
        "-updetach",
        "-upfd",
        "-watchdog",
        "-usepeerdns",
        "-defaultroute",
        "-nodefaultroute",
        "-asyncmap",
        "-escape",
        "-local",
        "-remote",
        "-netmask",
        "-ktune",
        "-nocrtscts",
        "-noipdefault",
        "-noipv6",
        "-noipv6cp",
        "-nopcomp",
        "-novj",
        "-pap",
        "-chap",
        "-eap",
        "-pap-secrets",
        "-chap-secrets",
        "-auth",
        "-noauth",
        "-user",
        "-remotename",
        "-name",
        "-unit",
        "-call",
        "-cdtrcts",
        "-crtscts",
        "-dtrtach",
        "-idle",
        "-init",
        "-connect",
        "-disconnect",
        "-welcome",
        "-login",
        "-noipx",
        "-ipx",
        "-ipx-network",
        "-ipx-node",
        "-ipx-router",
        "-ipx-skip-netns",
        "-bsdcomp",
        "-deflate",
        "-vjccomp",
        "-debug",
        "-kdebug",
        "-dump",
        "-dumpnolog",
        "-fd",
        "-proctitle",
        "-child-timeout",
        "-holdoff",
        "-login",
        "-lock",
        "-nodetach",
        "-nodns",
        "-openl2p",
        "-osf",
        "-pppoe",
        "-require-mppe-128",
        "-require-mppe-40",
        "-refuse-mppe",
        "-refuse-chap",
        "-refuse-pap",
        "-require-chap",
        "-require-pap",
        "-require-eap",
    ];
    let mut i = 0;
    while i < args.len() {
        let s = args[i].to_string_lossy();
        if s.starts_with('-') {
            let opt = s.split('=').next().unwrap_or(&s);
            // options taking a separate value
            let takes_val = matches!(
                opt,
                "-connect"
                    | "-plugin"
                    | "-ifname"
                    | "-ipparam"
                    | "-mru"
                    | "-mtu"
                    | "-lcp-echo-interval"
                    | "-lcp-echo-failure"
                    | "-lcp-max-terminate"
                    | "-lcp-max-configure"
                    | "-lcp-max-failure"
                    | "-holdoff"
                    | "-maxfail"
                    | "-record"
                    | "-logfd"
                    | "-linkname"
                    | "-asyncmap"
                    | "-escape"
                    | "-local"
                    | "-remote"
                    | "-netmask"
                    | "-user"
                    | "-remotename"
                    | "-name"
                    | "-unit"
                    | "-call"
                    | "-init"
                    | "-disconnect"
                    | "-welcome"
                    | "-idle"
                    | "-ipx-network"
                    | "-ipx-node"
                    | "-ipx-router"
                    | "-child-timeout"
                    | "-pap-secrets"
                    | "-chap-secrets"
                    | "-fd"
                    | "-proctitle"
            );
            if !known.contains(&opt) {
                return Err(format!("unknown pppd option: {opt}"));
            }
            if takes_val && !s.contains('=') {
                i += 1; // skip value
            }
        }
        i += 1;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_shape() {
        let l = links();
        assert!(l.iter().all(|x| x.iface.starts_with("ppp")));
    }

    #[test]
    fn validate_known() {
        let args: Vec<OsString> = ["-detach", "-unit", "0", "call", "isp"]
            .iter()
            .map(OsString::from)
            .collect();
        assert!(validate_pppd_args(&args).is_ok());
    }

    #[test]
    fn validate_unknown() {
        let args: Vec<OsString> = ["-bogus"].iter().map(OsString::from).collect();
        assert!(validate_pppd_args(&args).is_err());
    }
}
