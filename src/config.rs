pub const SUPABASE_URL: &str = match option_env!("SUPABASE_URL") {
    Some(value) => value,
    None => "",
};

pub const SUPABASE_ANON_KEY: &str = match option_env!("SUPABASE_ANON_KEY") {
    Some(value) => value,
    None => "",
};

pub fn is_configured() -> bool {
    !SUPABASE_URL.is_empty() && !SUPABASE_ANON_KEY.is_empty()
}

pub fn redirect_url() -> String {
    web_sys::window()
        .and_then(|window| window.location().origin().ok())
        .and_then(|origin| {
            web_sys::window()
                .and_then(|window| window.location().pathname().ok())
                .map(|path| format!("{origin}{path}"))
        })
        .unwrap_or_else(|| "/".to_string())
}

pub fn app_base_url() -> String {
    web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.base_uri().ok().flatten())
        .map(ensure_trailing_slash)
        .unwrap_or_else(redirect_url)
}

fn ensure_trailing_slash(value: String) -> String {
    if value.ends_with('/') {
        value
    } else {
        format!("{value}/")
    }
}
