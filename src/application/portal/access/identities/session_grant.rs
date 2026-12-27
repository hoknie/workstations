use serde_json::Value;
pub(crate) struct SessionGrant<'a> {
    pub identity: &'a Value,
    pub groups: &'a Value,
    pub authenticated: i64,
    pub parent: Option<&'a str>,
}

impl SessionGrant<'_> {
    pub(in crate::portal::access) fn record(self, id: &str, settings: &Value, time: i64) -> Value {
        let expires = time + super::super::credentials::duration(settings, "lifetime", 86400);
        serde_json::json!({
        "id":id,"issuer":settings["oidc"]["issuer"],"client_id":settings["oidc"]["client_id"],
        "user":self.identity["id"],"name":self.identity["name"],"groups":self.groups,
        "created":time,"authenticated":self.authenticated,"expires":expires,"parent":self.parent
        })
    }
}
