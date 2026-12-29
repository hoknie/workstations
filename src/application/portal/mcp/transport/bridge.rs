use anyhow::{Context, Result, ensure};
use std::{
    io::{self, Write},
    net::Shutdown,
    os::unix::net::UnixStream,
    path::Path,
};

pub(in crate::portal) fn bridge(path: &Path, workspace: &str, team: bool) -> Result<()> {
    let token = if team {
        std::env::var("WS_MCP_SESSION").context("set WS_MCP_SESSION for Team")?
    } else {
        String::new()
    };
    ensure!(
        !workspace.is_empty() && (!team || !token.is_empty()),
        "missing workspace or session"
    );
    let mut socket = UnixStream::connect(path).context("start Portal first")?;
    socket.write_all(b"mcp\0")?;
    writeln!(
        socket,
        "{}",
        serde_json::json!({"workspace":workspace,"team":team,"token":token})
    )?;
    let mut input = socket.try_clone()?;
    std::thread::spawn(move || {
        let _ = io::copy(&mut io::stdin().lock(), &mut input);
        let _ = input.shutdown(Shutdown::Write);
    });
    io::copy(&mut socket, &mut io::stdout().lock())?;
    Ok(())
}
