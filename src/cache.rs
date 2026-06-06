use wasm_bindgen::prelude::*;

use crate::models::WorkspaceSnapshot;

#[wasm_bindgen(module = "/src/cache.js")]
extern "C" {
    #[wasm_bindgen(catch, js_name = cachePut)]
    async fn cache_put(key: String, value: String) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(catch, js_name = cacheGet)]
    async fn cache_get(key: String) -> Result<JsValue, JsValue>;
}

pub async fn save_snapshot(workspace_id: &str, snapshot: &WorkspaceSnapshot) -> Result<(), String> {
    let value = serde_json::to_string(snapshot).map_err(|err| err.to_string())?;
    cache_put(cache_key(workspace_id), value)
        .await
        .map(|_| ())
        .map_err(|err| format!("{err:?}"))
}

pub async fn load_snapshot(workspace_id: &str) -> Result<Option<WorkspaceSnapshot>, String> {
    let value = cache_get(cache_key(workspace_id))
        .await
        .map_err(|err| format!("{err:?}"))?
        .as_string()
        .unwrap_or_default();

    if value.is_empty() {
        Ok(None)
    } else {
        serde_json::from_str(&value)
            .map(Some)
            .map_err(|err| err.to_string())
    }
}

fn cache_key(workspace_id: &str) -> String {
    format!("workspace:{workspace_id}")
}
