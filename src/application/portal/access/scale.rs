use super::{credentials::hash, session, tests::fixture};
use crate::portal::access::session_grant::SessionGrant;
use crate::portal::{now, server};
use anyhow::Result;
use futures_util::{SinkExt, StreamExt};
use infrastructure::portal::RecordKind;
use serde_json::{Value, json};
use std::{
    fs,
    time::{Duration, Instant},
};
use tokio_tungstenite::{
    connect_async,
    tungstenite::{Message, client::IntoClientRequest},
};

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "binds loopback for an isolated Medium workload"]
async fn medium_catalog_sessions_and_live_revocation() -> Result<()> {
    let (mut p, dir) = fixture(
        json!({"oidc":{"issuer":"https://issuer.test","client_id":"fixture"}}),
        true,
    )
    .await?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let host = listener.local_addr()?;
    p.configuration.origin = format!("http://{host}");
    let mut tokens = vec![];
    let mut source = String::from(
        "version: 1\nscopes: {default: local, registry: {local: {type: local}}}\nservices:\n",
    );
    for n in 0..20 {
        source.push_str(&format!(
            "  svc{n}: {{control: {{local: {{run: 'echo fixture'}}}}}}\n"
        ));
    }
    for i in 0..100 {
        let id = format!("user{i}");
        let user = json!({"id":id,"roles":[if i==0{"owner"}else{"viewer"}]});
        p.db.put(RecordKind::Users, &id, &user).await?;
        tokens.push(
            session::issue(
                &p,
                &p.configuration.cfg,
                SessionGrant {
                    identity: &user,
                    groups: &Value::Null,
                    authenticated: now(),
                    parent: None,
                },
            )
            .await?,
        );
        let path = dir.join(format!("w{i}.yaml"));
        fs::write(&path, &source)?;
        let name = format!("w{i}");
        p.db.put(
            RecordKind::Workspace,
            &name,
            &json!({"id":name,"name":name,"path":path.canonicalize()?}),
        )
        .await?;
    }
    let routes = server::router(p.clone());
    let task = tokio::spawn(async move { axum::serve(listener, routes).await.unwrap() });
    let start = Instant::now();
    let mut sockets = vec![];
    for token in tokens.iter().take(50) {
        let mut request = format!("ws://{host}/ws/portal").into_client_request()?;
        request
            .headers_mut()
            .insert("origin", p.configuration.origin.parse()?);
        let (mut stream, _) = connect_async(request).await?;
        stream
            .send(Message::Text(json!({"token":token}).to_string().into()))
            .await?;
        assert!(
            stream
                .next()
                .await
                .unwrap()?
                .to_text()?
                .contains("heartbeat")
        );
        sockets.push(stream);
    }
    assert_eq!(p.lifecycle.events.receiver_count(), 50);
    let mut requests = tokio::task::JoinSet::new();
    for (i, t) in tokens.iter().enumerate() {
        let url = format!("{}/api/portal/workspaces", p.configuration.origin);
        let client = p.client.clone();
        let token = t.clone();
        requests.spawn(async move {
            let list = client
                .get(&url)
                .bearer_auth(&token)
                .send()
                .await?
                .error_for_status()?
                .json::<Vec<Value>>()
                .await?;
            assert_eq!(list.len(), 100);
            let snapshot = client
                .get(format!("{url}/w{i}"))
                .bearer_auth(&token)
                .send()
                .await?
                .error_for_status()?
                .json::<Value>()
                .await?;
            assert_eq!(snapshot["services"].as_array().unwrap().len(), 20);
            Ok::<_, anyhow::Error>(())
        });
    }
    while let Some(result) = requests.join_next().await {
        result??;
    }
    eprintln!(
        "Medium: 100 members, 100 workspaces, 2000 resources, 50 sockets, elapsed {:?}",
        start.elapsed()
    );
    let metrics = format!("{}/metrics", p.configuration.origin);
    assert_eq!(p.client.get(&metrics).send().await?.status(), 403);
    assert_eq!(
        p.client
            .get(&metrics)
            .bearer_auth(&tokens[0])
            .send()
            .await?
            .status(),
        200
    );
    assert_eq!(
        p.client
            .get(&metrics)
            .header("origin", "https://other.test")
            .bearer_auth(&tokens[0])
            .send()
            .await?
            .status(),
        403
    );
    p.db.remove(RecordKind::Sessions, &hash(&tokens[0])).await?;
    p.lifecycle.events.send(())?;
    tokio::time::timeout(Duration::from_secs(5), async {
        while let Some(Ok(message)) = sockets[0].next().await {
            if message.to_text().unwrap().contains("expired") {
                return;
            }
        }
        panic!("socket remained authorized");
    })
    .await?;
    task.abort();
    fs::remove_dir_all(dir)?;
    Ok(())
}
