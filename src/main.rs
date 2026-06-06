mod cache;
mod config;
mod models;
mod supabase;

use leptos::ev::SubmitEvent;
use leptos::prelude::*;
use wasm_bindgen_futures::spawn_local;

use models::{
    InventoryTransaction, Item, Role, Screen, Session, Workspace, WorkspaceMember,
    WorkspaceSnapshot,
};

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(App);
}

#[component]
fn App() -> impl IntoView {
    let initial_session = supabase::session_from_url().or_else(supabase::load_session);
    if let Some(session) = &initial_session {
        supabase::save_session(session);
    }

    let (session, set_session) = signal(initial_session);
    let (workspaces, set_workspaces) = signal(Vec::<Workspace>::new());
    let (members, set_members) = signal(Vec::<WorkspaceMember>::new());
    let (active_workspace, set_active_workspace) = signal(None::<String>);
    let (items, set_items) = signal(Vec::<Item>::new());
    let (transactions, set_transactions) = signal(Vec::<InventoryTransaction>::new());
    let (screen, set_screen) = signal(Screen::Dashboard);
    let (status, set_status) = signal(String::new());
    let (is_syncing, set_is_syncing) = signal(false);
    let (search, set_search) = signal(String::new());
    let invite_token = supabase::invite_token_from_path();
    let reload_invite_token = invite_token.clone();

    let reload = Callback::new(move |_| {
        if let Some(current_session) = session.get_untracked() {
            load_workspaces(
                current_session,
                set_workspaces,
                set_active_workspace,
                set_status,
                reload_invite_token.clone(),
            );
        }
    });

    Effect::new(move |_| {
        if let Some(current_session) = session.get() {
            load_workspaces(
                current_session,
                set_workspaces,
                set_active_workspace,
                set_status,
                invite_token.clone(),
            );
        }
    });

    Effect::new(move |_| {
        let workspace_id = active_workspace.get();
        let current_session = session.get();
        if let (Some(workspace_id), Some(current_session)) = (workspace_id, current_session) {
            load_workspace_data(
                current_session,
                workspace_id,
                set_items,
                set_transactions,
                set_members,
                set_status,
                set_is_syncing,
            );
        }
    });

    let logout = move |_| {
        supabase::clear_session();
        set_session.set(None);
        set_workspaces.set(Vec::new());
        set_active_workspace.set(None);
        set_items.set(Vec::new());
        set_transactions.set(Vec::new());
        set_status.set(String::new());
    };

    view! {
        <div class="app-shell">
            <header class="topbar">
                <nav class="navbar px-4" role="navigation" aria-label="main navigation">
                    <div class="navbar-brand">
                        <div class="navbar-item">
                            <span class="brand-mark">"I"</span>
                            <span class="ml-3 has-text-weight-semibold">"Inventory"</span>
                        </div>
                    </div>
                    <div class="navbar-menu is-active">
                        <div class="navbar-end">
                            <div class="navbar-item">
                                <span class="offline-pill">
                                    {move || if is_syncing.get() { "Syncing" } else { "Local cache ready" }}
                                </span>
                            </div>
                            <Show when=move || session.get().is_some()>
                                <div class="navbar-item">
                                    <button class="button is-light" on:click=logout>"Sign out"</button>
                                </div>
                            </Show>
                        </div>
                    </div>
                </nav>
            </header>

            <Show
                when=move || config::is_configured()
                fallback=move || view! {
                    <section class="section">
                        <div class="container">
                            <div class="notification is-warning">
                                "Set SUPABASE_URL and SUPABASE_ANON_KEY before building to connect authentication and data sync."
                            </div>
                        </div>
                    </section>
                }
            >
                <Show
                    when=move || session.get().is_some()
                    fallback=move || view! { <Login /> }
                >
                    <WorkspaceStrip
                        workspaces=workspaces
                        active_workspace=active_workspace
                        set_active_workspace=set_active_workspace
                        set_screen=set_screen
                    />

                    <main class="main-grid">
                        <SideNav screen=screen set_screen=set_screen />
                        <section class="content-panel">
                            <Show when=move || !status.get().is_empty()>
                                <div class="notification is-info is-light">{move || status.get()}</div>
                            </Show>
                            <Show
                                when=move || active_workspace.get().is_some()
                                fallback=move || view! {
                                    <WorkspaceSetup session=session set_workspaces=set_workspaces set_active_workspace=set_active_workspace set_status=set_status />
                                }
                            >
                                {move || match screen.get() {
                                    Screen::Dashboard => view! {
                                        <Dashboard items=items transactions=transactions />
                                    }.into_any(),
                                    Screen::Inventory => view! {
                                        <InventoryList
                                            session=session
                                            active_workspace=active_workspace
                                            items=items
                                            search=search
                                            set_search=set_search
                                            set_items=set_items
                                            set_transactions=set_transactions
                                            set_status=set_status
                                            set_screen=set_screen
                                            reload=reload
                                        />
                                    }.into_any(),
                                    Screen::ItemDetail(item_id) => view! {
                                        <ItemDetail
                                            item_id=item_id
                                            items=items
                                            transactions=transactions
                                            set_screen=set_screen
                                        />
                                    }.into_any(),
                                    Screen::Workspace => view! {
                                        <WorkspaceManagement
                                            session=session
                                            active_workspace=active_workspace
                                            workspaces=workspaces
                                            members=members
                                            set_workspaces=set_workspaces
                                            set_active_workspace=set_active_workspace
                                            set_status=set_status
                                        />
                                    }.into_any(),
                                }}
                            </Show>
                        </section>
                    </main>
                </Show>
            </Show>
        </div>
    }
}

#[component]
fn Login() -> impl IntoView {
    view! {
        <section class="section">
            <div class="container is-max-tablet">
                <div class="form-card">
                    <h1 class="title is-3">"Shared Inventory"</h1>
                    <p class="subtitle is-5">"Track stock, locations, and adjustments across workspaces."</p>
                    <a class="button is-primary" href=supabase::google_login_url()>"Sign in with Google"</a>
                </div>
            </div>
        </section>
    }
}

#[component]
fn WorkspaceStrip(
    workspaces: ReadSignal<Vec<Workspace>>,
    active_workspace: ReadSignal<Option<String>>,
    set_active_workspace: WriteSignal<Option<String>>,
    set_screen: WriteSignal<Screen>,
) -> impl IntoView {
    view! {
        <div class="workspace-strip px-4 py-3">
            <div class="select">
                <select on:change=move |ev| {
                    let value = event_target_value(&ev);
                    if !value.is_empty() {
                        set_active_workspace.set(Some(value));
                        set_screen.set(Screen::Dashboard);
                    }
                }>
                    <option value="">"Select workspace"</option>
                    <For
                        each=move || workspaces.get()
                        key=|workspace| workspace.id.clone()
                        children=move |workspace| {
                            let id = workspace.id.clone();
                            view! {
                                <option value=workspace.id.clone() selected=move || active_workspace.get() == Some(id.clone())>
                                    {workspace.name}
                                </option>
                            }
                        }
                    />
                </select>
            </div>
        </div>
    }
}

#[component]
fn SideNav(screen: ReadSignal<Screen>, set_screen: WriteSignal<Screen>) -> impl IntoView {
    let nav_class = move |target: Screen| {
        if screen.get() == target {
            "button is-ghost nav-button is-active-soft"
        } else {
            "button is-ghost nav-button"
        }
    };

    view! {
        <aside class="side-panel">
            <div class="buttons are-small is-flex-direction-column">
                <button class=move || nav_class(Screen::Dashboard) on:click=move |_| set_screen.set(Screen::Dashboard)>"Dashboard"</button>
                <button class=move || nav_class(Screen::Inventory) on:click=move |_| set_screen.set(Screen::Inventory)>"Inventory"</button>
                <button class=move || nav_class(Screen::Workspace) on:click=move |_| set_screen.set(Screen::Workspace)>"Workspace"</button>
            </div>
        </aside>
    }
}

#[component]
fn Dashboard(
    items: ReadSignal<Vec<Item>>,
    transactions: ReadSignal<Vec<InventoryTransaction>>,
) -> impl IntoView {
    let total_items = move || items.get().len();
    let total_quantity = move || items.get().iter().map(|item| item.quantity).sum::<i32>();
    let low_stock = move || {
        items
            .get()
            .iter()
            .filter(|item| item.quantity <= item.low_stock_threshold)
            .count()
    };

    view! {
        <div class="is-flex is-flex-direction-column is-gap-4">
            <div class="metric-grid">
                <div class="metric"><p class="heading">"Items"</p><p class="value">{total_items}</p></div>
                <div class="metric"><p class="heading">"Units"</p><p class="value">{total_quantity}</p></div>
                <div class="metric"><p class="heading">"Low stock"</p><p class="value">{low_stock}</p></div>
            </div>

            <div class="table-card">
                <h2 class="title is-5">"Recent activity"</h2>
                <TransactionTable transactions=transactions item_id=None />
            </div>
        </div>
    }
}

#[component]
fn InventoryList(
    session: ReadSignal<Option<Session>>,
    active_workspace: ReadSignal<Option<String>>,
    items: ReadSignal<Vec<Item>>,
    search: ReadSignal<String>,
    set_search: WriteSignal<String>,
    set_items: WriteSignal<Vec<Item>>,
    set_transactions: WriteSignal<Vec<InventoryTransaction>>,
    set_status: WriteSignal<String>,
    set_screen: WriteSignal<Screen>,
    reload: Callback<()>,
) -> impl IntoView {
    let filtered_items = move || {
        let needle = search.get().to_lowercase();
        items
            .get()
            .into_iter()
            .filter(|item| {
                needle.is_empty()
                    || item.name.to_lowercase().contains(&needle)
                    || item
                        .sku
                        .clone()
                        .unwrap_or_default()
                        .to_lowercase()
                        .contains(&needle)
                    || item
                        .location
                        .clone()
                        .unwrap_or_default()
                        .to_lowercase()
                        .contains(&needle)
            })
            .collect::<Vec<_>>()
    };

    view! {
        <div class="is-flex is-flex-direction-column is-gap-4">
            <div class="table-card">
                <div class="level">
                    <div class="level-left"><h1 class="title is-4">"Inventory"</h1></div>
                    <div class="level-right">
                        <div class="field">
                            <div class="control">
                                <input
                                    class="input"
                                    placeholder="Search sku, name, location"
                                    prop:value=move || search.get()
                                    on:input=move |ev| set_search.set(event_target_value(&ev))
                                />
                            </div>
                        </div>
                    </div>
                </div>

                <div class="table-container">
                    <table class="table is-fullwidth is-hoverable">
                        <thead>
                            <tr>
                                <th>"SKU"</th>
                                <th>"Name"</th>
                                <th>"Location"</th>
                                <th class="has-text-right">"Qty"</th>
                                <th></th>
                            </tr>
                        </thead>
                        <tbody>
                            <For
                                each=filtered_items
                                key=|item| item.id.clone()
                                children=move |item| {
                                    let detail_id = item.id.clone();
                                    view! {
                                        <tr>
                                            <td>{item.sku.unwrap_or_else(|| "-".to_string())}</td>
                                            <td>{item.name}</td>
                                            <td>{item.location.unwrap_or_else(|| "-".to_string())}</td>
                                            <td class="quantity">{item.quantity}</td>
                                            <td class="has-text-right">
                                                <button class="button is-small" on:click=move |_| set_screen.set(Screen::ItemDetail(detail_id.clone()))>
                                                    "Open"
                                                </button>
                                            </td>
                                        </tr>
                                    }
                                }
                            />
                        </tbody>
                    </table>
                </div>
                <Show when=move || items.get().is_empty()>
                    <div class="empty-state">"No items yet."</div>
                </Show>
            </div>

            <div class="columns">
                <div class="column">
                    <NewItemForm
                        session=session
                        active_workspace=active_workspace
                        set_items=set_items
                        set_status=set_status
                        reload=reload
                    />
                </div>
                <div class="column">
                    <AdjustmentForm
                        session=session
                        active_workspace=active_workspace
                        items=items
                        set_items=set_items
                        set_transactions=set_transactions
                        set_status=set_status
                        reload=reload
                    />
                </div>
            </div>
        </div>
    }
}

#[component]
fn NewItemForm(
    session: ReadSignal<Option<Session>>,
    active_workspace: ReadSignal<Option<String>>,
    set_items: WriteSignal<Vec<Item>>,
    set_status: WriteSignal<String>,
    reload: Callback<()>,
) -> impl IntoView {
    let (name, set_name) = signal(String::new());
    let (sku, set_sku) = signal(String::new());
    let (location, set_location) = signal(String::new());
    let (description, set_description) = signal(String::new());
    let (threshold, set_threshold) = signal("1".to_string());

    let submit = move |ev: SubmitEvent| {
        ev.prevent_default();
        let Some(current_session) = session.get_untracked() else {
            return;
        };
        let Some(workspace_id) = active_workspace.get_untracked() else {
            return;
        };
        let item_name = name.get_untracked();
        if item_name.trim().is_empty() {
            set_status.set("Item name is required.".to_string());
            return;
        }
        let low_stock_threshold = threshold.get_untracked().parse::<i32>().unwrap_or(1);
        let sku_value = sku.get_untracked();
        let location_value = location.get_untracked();
        let description_value = description.get_untracked();

        spawn_local(async move {
            match supabase::create_item(
                &current_session,
                &workspace_id,
                &item_name,
                &sku_value,
                &location_value,
                &description_value,
                low_stock_threshold,
            )
            .await
            {
                Ok(item) => {
                    set_items.update(|items| items.push(item));
                    set_status.set("Item added.".to_string());
                    reload.run(());
                }
                Err(err) => set_status.set(err),
            }
        });
    };

    view! {
        <form class="form-card" on:submit=submit>
            <h2 class="title is-5">"Add item"</h2>
            <InputField label="Name" value=name set_value=set_name required=true />
            <InputField label="SKU" value=sku set_value=set_sku required=false />
            <InputField label="Location" value=location set_value=set_location required=false />
            <InputField label="Description" value=description set_value=set_description required=false />
            <InputField label="Low stock threshold" value=threshold set_value=set_threshold required=false />
            <button class="button is-primary" type="submit">"Add item"</button>
        </form>
    }
}

#[component]
fn AdjustmentForm(
    session: ReadSignal<Option<Session>>,
    active_workspace: ReadSignal<Option<String>>,
    items: ReadSignal<Vec<Item>>,
    set_items: WriteSignal<Vec<Item>>,
    set_transactions: WriteSignal<Vec<InventoryTransaction>>,
    set_status: WriteSignal<String>,
    reload: Callback<()>,
) -> impl IntoView {
    let (item_id, set_item_id) = signal(String::new());
    let (amount, set_amount) = signal(String::new());
    let (reason, set_reason) = signal("adjustment".to_string());
    let (notes, set_notes) = signal(String::new());

    let submit = move |ev: SubmitEvent| {
        ev.prevent_default();
        let Some(current_session) = session.get_untracked() else {
            return;
        };
        let Some(workspace_id) = active_workspace.get_untracked() else {
            return;
        };
        let selected_item = item_id.get_untracked();
        let change_amount = amount.get_untracked().parse::<i32>().unwrap_or(0);
        if selected_item.is_empty() || change_amount == 0 {
            set_status.set("Choose an item and enter a non-zero amount.".to_string());
            return;
        }
        let reason_value = reason.get_untracked();
        let notes_value = notes.get_untracked();

        set_items.update(|items| {
            if let Some(item) = items.iter_mut().find(|item| item.id == selected_item) {
                item.quantity += change_amount;
            }
        });

        spawn_local(async move {
            match supabase::apply_transaction(
                &current_session,
                &workspace_id,
                &selected_item,
                change_amount,
                &reason_value,
                &notes_value,
            )
            .await
            {
                Ok(transaction) => {
                    set_transactions.update(|transactions| transactions.insert(0, transaction));
                    set_status.set("Inventory adjusted.".to_string());
                    reload.run(());
                }
                Err(err) => {
                    set_status.set(format!("Adjustment failed, refreshing cache: {err}"));
                    reload.run(());
                }
            }
        });
    };

    view! {
        <form class="form-card" on:submit=submit>
            <h2 class="title is-5">"Record adjustment"</h2>
            <div class="field">
                <label class="label">"Item"</label>
                <div class="control select is-fullwidth">
                    <select on:change=move |ev| set_item_id.set(event_target_value(&ev))>
                        <option value="">"Choose item"</option>
                        <For
                            each=move || items.get()
                            key=|item| item.id.clone()
                            children=move |item| view! { <option value=item.id>{item.name}</option> }
                        />
                    </select>
                </div>
            </div>
            <InputField label="Change amount" value=amount set_value=set_amount required=true />
            <InputField label="Reason" value=reason set_value=set_reason required=true />
            <InputField label="Notes" value=notes set_value=set_notes required=false />
            <button class="button is-primary" type="submit">"Record"</button>
        </form>
    }
}

#[component]
fn ItemDetail(
    item_id: String,
    items: ReadSignal<Vec<Item>>,
    transactions: ReadSignal<Vec<InventoryTransaction>>,
    set_screen: WriteSignal<Screen>,
) -> impl IntoView {
    let selected_item = move || items.get().into_iter().find(|item| item.id == item_id);

    view! {
        <div class="table-card">
            <button class="button is-small mb-4" on:click=move |_| set_screen.set(Screen::Inventory)>"Back"</button>
            {move || selected_item().map(|item| view! {
                <h1 class="title is-4">{item.name}</h1>
                <div class="columns">
                    <div class="column"><p class="heading">"SKU"</p><p>{item.sku.unwrap_or_else(|| "-".to_string())}</p></div>
                    <div class="column"><p class="heading">"Location"</p><p>{item.location.unwrap_or_else(|| "-".to_string())}</p></div>
                    <div class="column"><p class="heading">"Quantity"</p><p class="title is-3">{item.quantity}</p></div>
                </div>
                <p class="mb-5">{item.description.unwrap_or_default()}</p>
                <h2 class="title is-5">"Transaction history"</h2>
                <TransactionTable transactions=transactions item_id=Some(item.id) />
            })}
        </div>
    }
}

#[component]
fn TransactionTable(
    transactions: ReadSignal<Vec<InventoryTransaction>>,
    item_id: Option<String>,
) -> impl IntoView {
    let filtered = move || {
        transactions
            .get()
            .into_iter()
            .filter(|transaction| {
                item_id
                    .as_ref()
                    .map(|id| transaction.item_id == *id)
                    .unwrap_or(true)
            })
            .collect::<Vec<_>>()
    };

    view! {
        <div class="table-container">
            <table class="table is-fullwidth">
                <thead>
                    <tr>
                        <th>"Date"</th>
                        <th class="has-text-right">"Change"</th>
                        <th>"Reason"</th>
                        <th>"Notes"</th>
                    </tr>
                </thead>
                <tbody>
                    <For
                        each=filtered
                        key=|transaction| transaction.id.clone()
                        children=move |transaction| view! {
                            <tr>
                                <td>{transaction.created_at}</td>
                                <td class="has-text-right">{transaction.change_amount}</td>
                                <td>{transaction.reason}</td>
                                <td>{transaction.notes.unwrap_or_default()}</td>
                            </tr>
                        }
                    />
                </tbody>
            </table>
        </div>
    }
}

#[component]
fn WorkspaceSetup(
    session: ReadSignal<Option<Session>>,
    set_workspaces: WriteSignal<Vec<Workspace>>,
    set_active_workspace: WriteSignal<Option<String>>,
    set_status: WriteSignal<String>,
) -> impl IntoView {
    view! {
        <div class="form-card">
            <h1 class="title is-4">"Create your first workspace"</h1>
            <WorkspaceCreateForm
                session=session
                set_workspaces=set_workspaces
                set_active_workspace=set_active_workspace
                set_status=set_status
            />
        </div>
    }
}

#[component]
fn WorkspaceManagement(
    session: ReadSignal<Option<Session>>,
    active_workspace: ReadSignal<Option<String>>,
    workspaces: ReadSignal<Vec<Workspace>>,
    members: ReadSignal<Vec<WorkspaceMember>>,
    set_workspaces: WriteSignal<Vec<Workspace>>,
    set_active_workspace: WriteSignal<Option<String>>,
    set_status: WriteSignal<String>,
) -> impl IntoView {
    let active_name = move || {
        let active_id = active_workspace.get();
        workspaces
            .get()
            .into_iter()
            .find(|workspace| Some(workspace.id.clone()) == active_id)
            .map(|workspace| workspace.name)
            .unwrap_or_else(|| "Workspace".to_string())
    };

    view! {
        <div class="is-flex is-flex-direction-column is-gap-4">
            <div class="form-card">
                <h1 class="title is-4">{active_name}</h1>
                <WorkspaceInviteForm session=session active_workspace=active_workspace set_status=set_status />
            </div>
            <div class="form-card">
                <h2 class="title is-5">"Members"</h2>
                <table class="table is-fullwidth">
                    <thead><tr><th>"User"</th><th>"Role"</th></tr></thead>
                    <tbody>
                        <For
                            each=move || members.get()
                            key=|member| format!("{}:{}", member.workspace_id, member.user_id)
                            children=move |member| view! {
                                <tr><td>{member.user_id}</td><td>{member.role.as_str()}</td></tr>
                            }
                        />
                    </tbody>
                </table>
            </div>
            <div class="form-card">
                <h2 class="title is-5">"New workspace"</h2>
                <WorkspaceCreateForm
                    session=session
                    set_workspaces=set_workspaces
                    set_active_workspace=set_active_workspace
                    set_status=set_status
                />
            </div>
        </div>
    }
}

#[component]
fn WorkspaceCreateForm(
    session: ReadSignal<Option<Session>>,
    set_workspaces: WriteSignal<Vec<Workspace>>,
    set_active_workspace: WriteSignal<Option<String>>,
    set_status: WriteSignal<String>,
) -> impl IntoView {
    let (name, set_name) = signal(String::new());
    let submit = move |ev: SubmitEvent| {
        ev.prevent_default();
        let Some(current_session) = session.get_untracked() else {
            return;
        };
        let workspace_name = name.get_untracked();
        if workspace_name.trim().is_empty() {
            set_status.set("Workspace name is required.".to_string());
            return;
        }

        spawn_local(async move {
            match supabase::create_workspace(&current_session, &workspace_name).await {
                Ok(workspace) => {
                    set_active_workspace.set(Some(workspace.id.clone()));
                    set_workspaces.update(|workspaces| workspaces.insert(0, workspace));
                    set_status.set("Workspace created.".to_string());
                }
                Err(err) => set_status.set(err),
            }
        });
    };

    view! {
        <form on:submit=submit>
            <InputField label="Workspace name" value=name set_value=set_name required=true />
            <button class="button is-primary" type="submit">"Create workspace"</button>
        </form>
    }
}

#[component]
fn WorkspaceInviteForm(
    session: ReadSignal<Option<Session>>,
    active_workspace: ReadSignal<Option<String>>,
    set_status: WriteSignal<String>,
) -> impl IntoView {
    let (role, set_role) = signal("viewer".to_string());
    let (link, set_link) = signal(String::new());

    let submit = move |ev: SubmitEvent| {
        ev.prevent_default();
        let Some(current_session) = session.get_untracked() else {
            return;
        };
        let Some(workspace_id) = active_workspace.get_untracked() else {
            return;
        };
        let invite_role = match role.get_untracked().as_str() {
            "editor" => Role::Editor,
            "owner" => Role::Owner,
            _ => Role::Viewer,
        };

        spawn_local(async move {
            match supabase::create_invite(&current_session, &workspace_id, invite_role).await {
                Ok(invite) => {
                    let origin = web_sys::window()
                        .and_then(|window| window.location().origin().ok())
                        .unwrap_or_default();
                    let invite_link = format!("{origin}/invite/{}", invite.token);
                    set_link.set(invite_link);
                    set_status.set("Invite link created.".to_string());
                }
                Err(err) => set_status.set(err),
            }
        });
    };

    view! {
        <form on:submit=submit>
            <div class="field">
                <label class="label">"Invite role"</label>
                <div class="control select">
                    <select on:change=move |ev| set_role.set(event_target_value(&ev))>
                        <option value="viewer">"Viewer"</option>
                        <option value="editor">"Editor"</option>
                    </select>
                </div>
            </div>
            <button class="button is-primary" type="submit">"Create invite link"</button>
            <Show when=move || !link.get().is_empty()>
                <p class="mt-3"><code>{move || link.get()}</code></p>
            </Show>
        </form>
    }
}

#[component]
fn InputField(
    label: &'static str,
    value: ReadSignal<String>,
    set_value: WriteSignal<String>,
    required: bool,
) -> impl IntoView {
    view! {
        <div class="field">
            <label class="label">{label}</label>
            <div class="control">
                <input
                    class="input"
                    required=required
                    prop:value=move || value.get()
                    on:input=move |ev| set_value.set(event_target_value(&ev))
                />
            </div>
        </div>
    }
}

fn load_workspaces(
    session: Session,
    set_workspaces: WriteSignal<Vec<Workspace>>,
    set_active_workspace: WriteSignal<Option<String>>,
    set_status: WriteSignal<String>,
    invite_token: Option<String>,
) {
    spawn_local(async move {
        if let Some(token) = invite_token {
            match supabase::accept_invite(&session, &token).await {
                Ok(()) => set_status.set("Invite accepted.".to_string()),
                Err(err) => set_status.set(format!("Invite could not be accepted: {err}")),
            }
        }

        match supabase::fetch_workspaces(&session).await {
            Ok(workspaces) => {
                let active = workspaces.first().map(|workspace| workspace.id.clone());
                set_workspaces.set(workspaces);
                set_active_workspace.set(active);
            }
            Err(err) => set_status.set(err),
        }
    });
}

fn load_workspace_data(
    session: Session,
    workspace_id: String,
    set_items: WriteSignal<Vec<Item>>,
    set_transactions: WriteSignal<Vec<InventoryTransaction>>,
    set_members: WriteSignal<Vec<WorkspaceMember>>,
    set_status: WriteSignal<String>,
    set_is_syncing: WriteSignal<bool>,
) {
    spawn_local(async move {
        set_is_syncing.set(true);
        if let Ok(Some(snapshot)) = cache::load_snapshot(&workspace_id).await {
            set_items.set(snapshot.items);
            set_transactions.set(snapshot.transactions);
        }

        let items_result = supabase::fetch_items(&session, &workspace_id).await;
        let transactions_result = supabase::fetch_transactions(&session, &workspace_id).await;
        let members_result = supabase::fetch_members(&session, &workspace_id).await;

        match (items_result, transactions_result) {
            (Ok(fresh_items), Ok(fresh_transactions)) => {
                let snapshot = WorkspaceSnapshot {
                    items: fresh_items.clone(),
                    transactions: fresh_transactions.clone(),
                };
                let _ = cache::save_snapshot(&workspace_id, &snapshot).await;
                set_items.set(fresh_items);
                set_transactions.set(fresh_transactions);
                set_status.set(String::new());
            }
            (Err(err), _) | (_, Err(err)) => {
                set_status.set(format!("Using cached data. Sync failed: {err}"));
            }
        }

        if let Ok(fresh_members) = members_result {
            set_members.set(fresh_members);
        }
        set_is_syncing.set(false);
    });
}
