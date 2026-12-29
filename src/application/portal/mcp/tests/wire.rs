use super::queries::workspace;
use crate::portal::Portal;
use crate::portal::mcp::{serve, transport::frame};
use anyhow::Result;
use serde_json::{Value, json};
use std::{fs, time::Duration};
use tokio::{
    io::{AsyncWriteExt, BufReader},
    net::UnixStream,
};
use uuid::Uuid;

async fn send(io: &mut BufReader<UnixStream>, request: Value) -> Result<()> {
    io.get_mut()
        .write_all(format!("{request}\n").as_bytes())
        .await?;
    Ok(())
}
async fn read(io: &mut BufReader<UnixStream>) -> Result<Value> {
    Ok(serde_json::from_slice(
        &tokio::time::timeout(Duration::from_secs(10), frame(io)).await??,
    )?)
}
async fn connect(p: &Portal) -> Result<BufReader<UnixStream>> {
    let (server, client) = UnixStream::pair()?;
    tokio::spawn(serve(p.clone(), BufReader::new(server)));
    let mut io = BufReader::new(client);
    send(&mut io, json!({"workspace":"demo","team":false})).await?;
    send(&mut io,json!({"jsonrpc":"2.0","method":"initialize","id":1,"params":{"protocolVersion":"2025-06-18","capabilities":{"elicitation":{}}}})).await?;
    assert_eq!(
        read(&mut io).await?["result"]["protocolVersion"],
        "2025-06-18"
    );
    send(
        &mut io,
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
    )
    .await?;
    Ok(io)
}
fn restart() -> Value {
    json!({"jsonrpc":"2.0","method":"tools/call","id":2,"params":{"name":"restart","arguments":{"resource":"api","request_id":Uuid::new_v4().to_string()}}})
}
fn approval(prompt: &Value) -> Value {
    assert_eq!(prompt["method"], "elicitation/create", "{prompt}");
    assert!(prompt["params"]["message"].as_str().unwrap().contains("db"));
    json!({"jsonrpc":"2.0","id":prompt["id"],"result":{"action":"accept","content":{"approve":true}}})
}
#[tokio::test]
async fn stale_and_declined_confirmations_do_not_start_commands() -> Result<()> {
    let (p, w) = workspace().await?;
    let mut io = connect(&p).await?;
    let mut invalid = restart();
    invalid["params"]["arguments"]["approve"] = json!(true);
    send(&mut io, invalid).await?;
    assert_eq!(read(&mut io).await?["error"]["code"], -32602);
    send(&mut io, restart()).await?;
    let mut decline = approval(&read(&mut io).await?);
    decline["result"]["action"] = json!("decline");
    send(&mut io, decline).await?;
    assert_eq!(read(&mut io).await?["result"]["isError"], true);
    send(&mut io, restart()).await?;
    let accept = approval(&read(&mut io).await?);
    let path = w["path"].as_str().unwrap();
    fs::write(path, fs::read_to_string(path)?.replace("[db]", "[]"))?;
    send(&mut io, accept).await?;
    assert_eq!(read(&mut io).await?["result"]["isError"], true);
    assert!(
        p.db.list(infrastructure::portal::RecordKind::Operation)
            .await?
            .is_empty()
    );
    Ok(())
}
#[tokio::test]
async fn lost_response_reuses_persisted_operation() -> Result<()> {
    let (p, _) = workspace().await?;
    let mut io = connect(&p).await?;
    let request = restart();
    send(&mut io, request.clone()).await?;
    let accept = approval(&read(&mut io).await?);
    send(&mut io, accept).await?;
    drop(io);
    let rows = tokio::time::timeout(Duration::from_secs(15), async {
        loop {
            let rows =
                p.db.list(infrastructure::portal::RecordKind::Operation)
                    .await
                    .unwrap();
            if rows
                .first()
                .is_some_and(|r| !portal_domain::active(&r["status"]))
            {
                break rows;
            }
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
    })
    .await?;
    assert_eq!(rows[0]["status"], "succeeded", "{rows:?}");
    let mut io = connect(&p).await?;
    send(&mut io, request).await?;
    let reply = read(&mut io).await?;
    let receipt: Value =
        serde_json::from_str(reply["result"]["content"][0]["text"].as_str().unwrap())?;
    assert_eq!(receipt["operation_id"], rows[0]["id"]);
    assert_eq!(
        fs::read_to_string(p.configuration.home.join("marker"))?,
        "started\n"
    );
    assert_eq!(
        p.db.list(infrastructure::portal::RecordKind::Operation)
            .await?
            .len(),
        1
    );
    Ok(())
}

#[test]
fn advertised_tools_match_decoders() {
    use crate::portal::mcp::protocol::Tool;
    let catalog = Tool::list();
    let tools = catalog["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 5);
    for tool in tools {
        let arguments = match tool["name"].as_str().unwrap() {
            "restart" => json!({"resource":"api","request_id":Uuid::new_v4().to_string()}),
            "logs" | "dependencies" => json!({"resource":"db"}),
            "status" | "operations" => json!({}),
            other => panic!("unknown tool {other}"),
        };
        let mut params = json!({"name":tool["name"],"arguments":arguments});
        assert!(Tool::parse(&params).is_ok());
        params["arguments"]["command"] = json!("forbidden");
        assert!(Tool::parse(&params).is_err());
    }
}
