use super::session::Session;
use crate::portal::{Portal, mcp::cases::Workspace};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, BufReader},
    net::UnixStream,
};

pub(in crate::portal::mcp) async fn frame(io: &mut BufReader<UnixStream>) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let size = io.take(65537).read_until(b'\n', &mut bytes).await?;
    ensure!(
        size <= 65536 && (size == 0 || bytes.last() == Some(&b'\n')),
        "invalid frame"
    );
    Ok(bytes)
}

pub(in crate::portal) async fn serve(portal: Portal, mut io: BufReader<UnixStream>) -> Result<()> {
    let header: Value = serde_json::from_slice(&frame(&mut io).await?)?;
    ensure!(header["team"] == portal.configuration.team, "wrong Portal");
    let id = header["workspace"]
        .as_str()
        .context("missing workspace")?
        .to_owned();
    let workspace = Workspace::open(portal, id, header["token"].as_str()).await?;
    Session::new(io).run(workspace).await
}
