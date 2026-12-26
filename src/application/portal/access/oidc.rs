use super::credentials::{hash, random};
use crate::portal::{Portal, now};
use anyhow::{Context, Result, ensure};
use infrastructure::portal::RecordKind;
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header};
use reqwest::{Client, RequestBuilder, redirect::Policy};
use serde_json::{Value, json};
use std::time::Duration;
use url::Url;

fn client() -> Result<Client> {
    Ok(Client::builder()
        .timeout(Duration::from_secs(12))
        .redirect(Policy::none())
        .build()?)
}

fn endpoint(raw: &str) -> Result<Url> {
    let url = Url::parse(raw)?;
    // A plaintext issuer is only available in the isolated mock-provider tests.
    let test_server = cfg!(test) && url.scheme() == "http" && url.host_str() == Some("127.0.0.1");
    ensure!(
        (url.scheme() == "https" || test_server)
            && url.username().is_empty()
            && url.password().is_none()
            && url.fragment().is_none()
            && url.host().is_some(),
        "invalid OIDC endpoint"
    );
    Ok(url)
}

async fn request(builder: RequestBuilder) -> Result<Value> {
    let mut r = builder.send().await?.error_for_status()?;
    ensure!(r.status().is_success(), "OIDC endpoint unavailable");
    let mut bytes = Vec::new();
    while let Some(chunk) = r.chunk().await? {
        ensure!(
            chunk.len() + bytes.len() <= 1024 * 1024,
            "oversized OIDC response"
        );
        bytes.extend_from_slice(&chunk);
    }
    Ok(serde_json::from_slice(&bytes)?)
}

pub(super) async fn begin(p: &Portal, input: &Value) -> Result<(String, String)> {
    ensure!(p.team, "organization login required");
    let cfg = &p.settings()?["oidc"];
    let issuer = cfg["issuer"].as_str().context("missing issuer")?;
    ensure!(endpoint(issuer)?.query().is_none(), "invalid issuer");
    let client_id = cfg["client_id"]
        .as_str()
        .filter(|s| !s.is_empty())
        .context("missing client id")?;
    let (mut login, token, jwks) = discover(issuer).await?;
    let state = random();
    let browser = random();
    let nonce = random();
    let verifier = random();
    let redirect = format!("{}/api/portal/callback", p.origin);
    login
        .query_pairs_mut()
        .append_pair("response_type", "code")
        .append_pair("client_id", client_id)
        .append_pair("redirect_uri", &redirect)
        .append_pair(
            "scope",
            cfg["scope"].as_str().unwrap_or("openid profile email"),
        )
        .append_pair("state", &state)
        .append_pair("nonce", &nonce)
        .append_pair("code_challenge_method", "S256")
        .append_pair("code_challenge", &hash(&verifier))
        .append_pair("prompt", "login");
    let pending = json!({"id":hash(&state),"token":token.as_str(),"jwks":jwks.as_str(),"redirect":redirect,
        "issuer":issuer,"client_id":client_id,"nonce":nonce,"verifier":verifier,
        "browser":hash(&browser),"bootstrap":input["bootstrap"].as_str().map(hash),
        "invite":input["invite"].as_str().map(hash),"expires":now()+300});
    p.db.put(RecordKind::OidcState, &hash(&state), &pending)
        .await?;
    Ok((login.into(), browser))
}

fn verify(raw: &str, keys: &Value, flow: &Value) -> Result<Value> {
    let header = decode_header(raw)?;
    ensure!(
        matches!(
            header.alg,
            Algorithm::RS256 | Algorithm::ES256 | Algorithm::PS256
        ),
        "unsupported ID token algorithm"
    );
    let alg = format!("{:?}", header.alg);
    let mut matching = keys["keys"]
        .as_array()
        .context("missing keys")?
        .iter()
        .filter(|k| {
            header
                .kid
                .as_ref()
                .is_none_or(|kid| k["kid"] == kid.as_str())
                && (k["alg"].is_null() || k["alg"] == alg)
                && (k["use"].is_null() || k["use"] == "sig")
                && (k["key_ops"].is_null()
                    || super::directory::strings(&k["key_ops"]).any(|x| x == "verify"))
                && matches!(k["kty"].as_str(), Some("RSA" | "EC"))
        });
    let key = matching.next().context("no signing key")?;
    ensure!(matching.next().is_none(), "ambiguous signing key");
    let key = DecodingKey::from_jwk(&serde_json::from_value(key.clone())?)?;
    let client_id = flow["client_id"].as_str().context("missing client id")?;
    let issuer = flow["issuer"].as_str().context("missing issuer")?;
    let mut validation = Validation::new(header.alg);
    validation.set_required_spec_claims(&["iss", "aud", "sub", "exp"]);
    validation.set_issuer(&[issuer]);
    validation.set_audience(&[client_id]);
    validation.validate_nbf = true;
    validation.leeway = 0;
    let c = decode::<Value>(raw, &key, &validation)?.claims;
    ensure!(
        c["iss"] == issuer && c["nonce"] == flow["nonce"] && c["nonce"].is_string(),
        "invalid token binding"
    );
    ensure!(
        c["sub"]
            .as_str()
            .is_some_and(|s| !s.is_empty() && s.len() <= 255),
        "missing subject"
    );
    let many = c["aud"].as_array().is_some_and(|ids| ids.len() > 1);
    ensure!(
        (!many && c["azp"].is_null()) || c["azp"] == client_id,
        "invalid authorized party"
    );
    let issued = c["iat"].as_i64().context("missing issue time")?;
    ensure!(
        (now() - 360..=now() + 60).contains(&issued)
            && c["exp"].as_i64().is_some_and(|e| e > now()),
        "invalid ID token time"
    );
    Ok(c)
}

pub(super) async fn exchange(p: &Portal, flow: &Value, code: &str) -> Result<Value> {
    let cfg = &p.settings()?["oidc"];
    ensure!(
        cfg["issuer"] == flow["issuer"] && cfg["client_id"] == flow["client_id"],
        "login settings changed"
    );
    let client = client()?;
    let id = flow["client_id"].as_str().context("no client id")?;
    let mut req = client.post(endpoint(
        flow["token"].as_str().context("missing endpoint")?,
    )?);
    let mut form = vec![
        ("grant_type", "authorization_code"),
        ("code", code),
        (
            "redirect_uri",
            flow["redirect"].as_str().context("missing redirect")?,
        ),
        (
            "code_verifier",
            flow["verifier"].as_str().context("missing verifier")?,
        ),
    ];
    if let Some(reference) = cfg["client_secret"].as_str() {
        req = req.basic_auth(id, Some(p.secret(reference)?));
    } else {
        form.push(("client_id", id));
    }
    let token = request(req.form(&form)).await?;
    let raw = token["id_token"].as_str().context("missing ID token")?;
    let keys = request(client.get(endpoint(
        flow["jwks"].as_str().context("missing JWKS endpoint")?,
    )?))
    .await?;
    verify(raw, &keys, flow)
}

pub(super) async fn discover(issuer: &str) -> Result<(Url, Url, Url)> {
    ensure!(endpoint(issuer)?.query().is_none(), "invalid issuer");
    let well_known = format!(
        "{}/.well-known/openid-configuration",
        issuer.trim_end_matches('/')
    );
    let metadata = request(client()?.get(well_known)).await?;
    ensure!(metadata["issuer"] == issuer, "issuer mismatch");
    let login = endpoint(
        metadata["authorization_endpoint"]
            .as_str()
            .context("missing login")?,
    )?;
    let token = endpoint(
        metadata["token_endpoint"]
            .as_str()
            .context("missing token endpoint")?,
    )?;
    let jwks = endpoint(
        metadata["jwks_uri"]
            .as_str()
            .context("missing key endpoint")?,
    )?;
    Ok((login, token, jwks))
}
