//! pppd/chat — PPP link CLI.

use sigmaos_ppp::{find_chat, find_pppd, links, run_chat, run_pppd, validate_pppd_args};
use std::env;
use std::ffi::OsString;
use std::process::ExitCode;

const USAGE: &str = "usage: pppd [options] <peer>     (validated passthrough to pppd)\n       ppp status                  list live ppp interfaces\n       ppp chat SCRIPT [DEVICE]    run chat script\n       ppp which                   backend paths";

fn usage() -> ! {
    eprintln!("{USAGE}");
    std::process::exit(2);
}

fn help() -> ! {
    println!("{USAGE}");
    std::process::exit(0);
}

fn main() -> ExitCode {
    let argv0 = env::args().next().unwrap_or_default();
    let base = std::path::Path::new(&argv0)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();
    let mut args: Vec<OsString> = env::args_os().skip(1).collect();
    // multicall: `ppp status|chat|which` dispatches internally
    if base == "ppp" || base == "sigmaos-ppp" || base == "SigmaOS-ppp" {
        if args.is_empty() {
            usage();
        }
        let sub = args[0].to_string_lossy().to_string();
        args.remove(0);
        match sub.as_str() {
            "status" | "list" => {
                let ls = links();
                if ls.is_empty() {
                    println!("No active PPP links.");
                } else {
                    for l in &ls {
                        println!(
                            "{} pid={}{}",
                            l.iface,
                            l.pid,
                            l.peer
                                .as_deref()
                                .map(|p| format!(" peer={p}"))
                                .unwrap_or_default()
                        );
                    }
                }
                return ExitCode::SUCCESS;
            }
            "chat" => {
                let script = args.first().map(|s| s.to_string_lossy().to_string());
                let Some(script) = script else { usage() };
                let dev = args.get(1).map(|s| s.to_string_lossy().to_string());
                return match run_chat(&script, dev.as_deref()) {
                    Ok(st) => ExitCode::from(if st.success() { 0 } else { 1 }),
                    Err(e) => {
                        eprintln!("ppp: {e}");
                        ExitCode::FAILURE
                    }
                };
            }
            "which" => {
                println!("pppd: {}", find_pppd().unwrap_or_else(|| "MISSING".into()));
                println!("chat: {}", find_chat().unwrap_or_else(|| "MISSING".into()));
                return ExitCode::SUCCESS;
            }
            "--help" | "-h" | "help" => help(),
            _ => {
                // treat as pppd passthrough
                if let Err(e) = validate_pppd_args(&args) {
                    eprintln!("ppp: {e}");
                    return ExitCode::from(2);
                }
                return match run_pppd(&args) {
                    Ok(st) => ExitCode::from(if st.success() { 0 } else { 1 }),
                    Err(e) => {
                        eprintln!("ppp: {e}");
                        ExitCode::FAILURE
                    }
                };
            }
        }
    }
    // invoked as pppd directly: validate + passthrough
    if let Err(e) = validate_pppd_args(&args) {
        eprintln!("pppd: {e}");
        return ExitCode::from(2);
    }
    match run_pppd(&args) {
        Ok(st) => ExitCode::from(if st.success() { 0 } else { 1 }),
        Err(e) => {
            eprintln!("pppd: {e}");
            ExitCode::FAILURE
        }
    }
}
