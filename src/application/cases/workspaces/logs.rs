use super::LogOptions;

use super::session::Session;
use anyhow::{Result, ensure};
use infrastructure::{
    environment::{ContextEnv, Vars},
    peer::PeerSnapshot,
    providers::application_state::ApplicationState,
};
use std::{
    io::{self, Write},
    thread,
};
use workspaces::Operation as Op;

use workspaces::{Diagnostic, Resource, storage::selection::SelectionStore};

pub fn logs(station: &ApplicationState, name: Option<&str>, options: LogOptions) -> Result<()> {
    let LogOptions { tail, follow } = options;
    ensure!(!station.preview, Diagnostic::preview_read_only());
    let doc = &station.config;
    let ws = station
        .store
        .load()?
        .resolve_workspace(doc, &station.profile, station.mode)?;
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
        parallelism: None,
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
                    options.remote_logs(&session.env, r, print)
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
