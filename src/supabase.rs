use gloo_net::http::{Headers, Request};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};

use crate::config::{redirect_url, SUPABASE_ANON_KEY, SUPABASE_URL};
use crate::models::{
    InventoryTransaction, Item, Role, Session, Workspace, WorkspaceInvite, WorkspaceMember,
};

pub fn google_login_url() -> String {
    let redirect = urlencoding::encode(&redirect_url()).into_owned();
    format!("{SUPABASE_URL}/auth/v1/authorize?provider=google&redirect_to={redirect}")
}

pub fn session_from_url() -> Option<Session> {
    let window = web_sys::window()?;
    let location = window.location();
    let hash = location.hash().ok()?;
    let search = if hash.len() > 1 { &hash[1..] } else { "" };
    let params = web_sys::UrlSearchParams::new_with_str(search).ok()?;
    let access_token = params.get("access_token")?;
    let refresh_token = params.get("refresh_token");

    let _ = window.history().ok()?.replace_state_with_url(
        &wasm_bindgen::JsValue::NULL,
        "",
        Some(&location.pathname().ok()?),
    );

    Some(Session {
        access_token,
        refresh_token,
        user_id: None,
    })
}

pub fn save_session(session: &Session) {
    if let Some(storage) = local_storage() {
        let _ = storage.set_item(
            "inventory.session",
            &serde_json::to_string(session).unwrap_or_default(),
        );
    }
}

pub fn load_session() -> Option<Session> {
    local_storage()
        .and_then(|storage| storage.get_item("inventory.session").ok().flatten())
        .and_then(|value| serde_json::from_str(&value).ok())
}

pub fn clear_session() {
    if let Some(storage) = local_storage() {
        let _ = storage.remove_item("inventory.session");
    }
}

pub fn invite_token_from_path() -> Option<String> {
    let path = web_sys::window()?.location().pathname().ok()?;
    path.split("/invite/")
        .nth(1)
        .and_then(|rest| rest.split('/').next())
        .filter(|token| !token.is_empty())
        .map(ToOwned::to_owned)
}

pub async fn fetch_workspaces(session: &Session) -> Result<Vec<Workspace>, String> {
    rest_get(session, "workspaces?select=*&order=created_at.desc").await
}

pub async fn fetch_members(
    session: &Session,
    workspace_id: &str,
) -> Result<Vec<WorkspaceMember>, String> {
    rest_get(
        session,
        &format!("workspace_members?select=*&workspace_id=eq.{workspace_id}"),
    )
    .await
}

pub async fn fetch_items(session: &Session, workspace_id: &str) -> Result<Vec<Item>, String> {
    rest_get(
        session,
        &format!("items?select=*&workspace_id=eq.{workspace_id}&order=name.asc"),
    )
    .await
}

pub async fn fetch_transactions(
    session: &Session,
    workspace_id: &str,
) -> Result<Vec<InventoryTransaction>, String> {
    rest_get(
        session,
        &format!(
            "inventory_transactions?select=*&workspace_id=eq.{workspace_id}&order=created_at.desc&limit=50"
        ),
    )
    .await
}

pub async fn create_workspace(session: &Session, name: &str) -> Result<Workspace, String> {
    rpc_one(
        session,
        "create_workspace",
        json!({ "workspace_name": name }),
    )
    .await
}

pub async fn create_invite(
    session: &Session,
    workspace_id: &str,
    role: Role,
) -> Result<WorkspaceInvite, String> {
    rpc_one(
        session,
        "create_workspace_invite",
        json!({ "target_workspace": workspace_id, "invite_role": role.as_str() }),
    )
    .await
}

pub async fn accept_invite(session: &Session, token: &str) -> Result<(), String> {
    rpc_value(
        session,
        "accept_workspace_invite",
        json!({ "invite_token": token }),
    )
    .await
    .map(|_| ())
}

pub async fn create_item(
    session: &Session,
    workspace_id: &str,
    name: &str,
    sku: &str,
    location: &str,
    description: &str,
    low_stock_threshold: i32,
) -> Result<Item, String> {
    let body = json!({
        "workspace_id": workspace_id,
        "name": name,
        "sku": empty_to_null(sku),
        "location": empty_to_null(location),
        "description": empty_to_null(description),
        "low_stock_threshold": low_stock_threshold
    });

    rest_post_one(session, "items", body).await
}

pub async fn apply_transaction(
    session: &Session,
    workspace_id: &str,
    item_id: &str,
    amount: i32,
    reason: &str,
    notes: &str,
) -> Result<InventoryTransaction, String> {
    rpc_one(
        session,
        "apply_inventory_transaction",
        json!({
            "target_workspace": workspace_id,
            "target_item": item_id,
            "amount": amount,
            "transaction_reason": reason,
            "transaction_notes": empty_to_null(notes)
        }),
    )
    .await
}

async fn rest_get<T: DeserializeOwned>(session: &Session, path: &str) -> Result<T, String> {
    let response = Request::get(&format!("{SUPABASE_URL}/rest/v1/{path}"))
        .headers(auth_headers(session))
        .send()
        .await
        .map_err(|err| err.to_string())?;

    parse_response(response).await
}

async fn rest_post_one<T: DeserializeOwned>(
    session: &Session,
    table: &str,
    body: Value,
) -> Result<T, String> {
    let response = Request::post(&format!("{SUPABASE_URL}/rest/v1/{table}"))
        .headers(auth_headers(session))
        .header("Prefer", "return=representation")
        .json(&body)
        .map_err(|err| err.to_string())?
        .send()
        .await
        .map_err(|err| err.to_string())?;

    let mut values: Vec<T> = parse_response(response).await?;
    values
        .pop()
        .ok_or_else(|| "Supabase returned no row".to_string())
}

async fn rpc_one<T: DeserializeOwned>(
    session: &Session,
    function_name: &str,
    body: Value,
) -> Result<T, String> {
    let value = rpc_value(session, function_name, body).await?;
    serde_json::from_value(value).map_err(|err| err.to_string())
}

async fn rpc_value(session: &Session, function_name: &str, body: Value) -> Result<Value, String> {
    let response = Request::post(&format!("{SUPABASE_URL}/rest/v1/rpc/{function_name}"))
        .headers(auth_headers(session))
        .json(&body)
        .map_err(|err| err.to_string())?
        .send()
        .await
        .map_err(|err| err.to_string())?;

    parse_response(response).await
}

async fn parse_response<T: DeserializeOwned>(
    response: gloo_net::http::Response,
) -> Result<T, String> {
    if response.ok() {
        response.json::<T>().await.map_err(|err| err.to_string())
    } else {
        let status = response.status();
        let text = response.text().await.unwrap_or_default();
        Err(format!("Supabase request failed ({status}): {text}"))
    }
}

fn auth_headers(session: &Session) -> Headers {
    let headers = Headers::new();
    headers.set("apikey", SUPABASE_ANON_KEY);
    headers.set("Authorization", &format!("Bearer {}", session.access_token));
    headers.set("Content-Type", "application/json");
    headers
}

fn empty_to_null(value: &str) -> Value {
    if value.trim().is_empty() {
        Value::Null
    } else {
        Value::String(value.trim().to_string())
    }
}

fn local_storage() -> Option<web_sys::Storage> {
    web_sys::window().and_then(|window| window.local_storage().ok().flatten())
}
