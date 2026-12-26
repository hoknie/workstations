use super::session::Session;
use anyhow::{Result, ensure};
use infrastructure::{
    environment::{ContextEnv, Vars},
    peer::{self, PeerSnapshot},
    providers::application_state::ApplicationState,
};
use std::{
    io::{self, Write},
    thread,
    time::Duration,
};
use workspaces::Operation as Op;
use workspaces::{Diagnostic, Resource, Workspace, storage::selection::SelectionStore, text};

pub fn logs(
    station: &ApplicationState,
    name: Option<&str>,
    tail: usize,
    follow: bool,
) -> Result<()> {
    ensure!(!station.preview, Diagnostic::preview_read_only());
    let doc = &station.config;
    let ws = Workspace::selected(doc, &station.profile, station.mode, &station.store.load()?)?;
    let readable = |r: &Resource| {
        if r.placement.remote {
            r.permits_remote(doc, Op::Logs)
        } else {
            r.permits(Op::Logs)
        }
    };
    let resources = if let Some(id) = name {
        let r = ws.get(id)?;
        ensure!(readable(r), Diagnostic::operation_denied(Op::Logs).at(id));
        vec![r]
    } else {
        ws.resources.values().filter(|r| readable(r)).collect()
    };
    ensure!(!resources.is_empty(), Diagnostic::no_eligible_resources());
    let peers = PeerSnapshot::default();
    let env = ContextEnv {
        root: &station.paths.root,
        doc,
        ws: &ws,
        cli: &station.vars,
        peers: &peers,
    };
    let session = &Session {
        env,
        station,
        public: Vars::new(),
    };
    thread::scope(|scope| {
        let mut readers = Vec::new();
        for r in resources {
            readers.push(scope.spawn(move || {
                let print = |line: &str| -> Result<()> {
                    if name.is_some() {
                        writeln!(io::stdout().lock(), "{line}")?;
                    } else {
                        writeln!(io::stdout().lock(), "[{}] {line}", r.name)?;
                    }
                    Ok(())
                };
                let result = if r.placement.remote {
                    remote_logs(&session.env, r, tail, follow, print)
                } else {
                    session
                        .runtime(r)
                        .and_then(|rt| rt.stream_logs(tail, follow, print))
                };
                if name.is_none()
                    && let Err(e) = &result
                {
                    eprintln!("[{}] {e}", r.name);
                }
                result
            }));
        }
        for reader in readers {
            reader.join().expect("log reader panicked")?;
        }
        Ok(())
    })
}

// Peers expose paginated snapshots only. Read backwards to the last seen boundary.
fn remote_logs(
    env: &ContextEnv<'_>,
    r: &Resource,
    tail: usize,
    follow: bool,
    print: impl Fn(&str) -> Result<()>,
) -> Result<()> {
    let mut previous = Vec::<String>::new();
    let mut first = true;
    loop {
        let mut latest = Vec::new();
        let mut offset = 0u16;
        loop {
            let page = peer::operate(env, r, Op::Logs, offset)?;
            latest.extend(text(&page["output"]).lines().rev().map(String::from));
            if (first && latest.len() >= tail)
                || (!first
                    && (previous.is_empty()
                        || latest.windows(previous.len()).any(|w| w == previous)))
                || page["has_more"] != true
            {
                break;
            }
            let Some(next) = offset.checked_add(100) else {
                break;
            };
            offset = next;
        }
        let count = if first {
            tail.min(latest.len())
        } else if previous.is_empty() {
            latest.len()
        } else {
            latest
                .windows(previous.len())
                .position(|w| w == previous)
                .unwrap_or(latest.len())
        };
        for line in latest[..count].iter().rev() {
            print(line)?;
        }
        if !follow {
            return Ok(());
        }
        latest.truncate(8);
        previous = latest;
        first = false;
        thread::sleep(Duration::from_secs(1));
    }
}
