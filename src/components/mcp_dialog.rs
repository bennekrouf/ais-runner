//! How to use AIS Runner from Claude: adds it to the clients on this computer,
//! and takes it out again.
//!
//! The server is `ais-mcp`, a separate executable shipped next to the app
//! (inside the .app on macOS, in the install folder on Windows, in the tarball
//! on Linux). Its path is read from where this app runs rather than written
//! down, so what is added is right wherever it was installed, and in a
//! development build once `ais-mcp` has been built next to it. The kit's own
//! connect window needs a newer Dioxus than this app runs, so this one is drawn
//! here over the kit's installer.

use std::collections::HashMap;
use std::path::PathBuf;

use desktop_kit::mcp::clients::{self, Client, State};
use dioxus::prelude::*;

const ID: &str = "ais-runner";

/// `ais-mcp` next to this executable.
fn server() -> PathBuf {
    let name = format!("ais-mcp{}", std::env::consts::EXE_SUFFIX);
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(&name)))
        .unwrap_or_else(|| PathBuf::from(name))
}

#[component]
pub fn McpDialog(on_close: EventHandler<()>) -> Element {
    let server = server();
    let found = server.is_file();
    let command = use_signal(move || server.to_string_lossy().into_owned());
    let mut states = use_signal(|| None::<Vec<(Client, State)>>);
    let mut busy = use_signal(|| None::<Client>);
    let mut failed = use_signal(HashMap::<Client, String>::new);
    let mut changed = use_signal(|| false);

    use_future(move || async move {
        let c = command.peek().clone();
        states.set(Some(clients::states(ID, &c).await));
    });

    let act = move |client: Client, install: bool| {
        spawn(async move {
            busy.set(Some(client));
            failed.write().remove(&client);
            let c = command.peek().clone();
            let done = if install {
                clients::install(client, ID, &c).await
            } else {
                clients::uninstall(client, ID).await
            };
            match done {
                Ok(()) => changed.set(true),
                Err(why) => {
                    failed.write().insert(client, why);
                }
            }
            states.set(Some(clients::states(ID, &c).await));
            busy.set(None);
        });
    };

    rsx! {
        div { id: "dialog-backdrop", onclick: move |_| on_close.call(()) }
        div { class: "mcp-dialog",
            div { class: "mcp-dialog-header",
                div {
                    h3 { "Use AIS Runner from Claude or Codex" }
                    p { class: "dialog-hint",
                        "Ask Claude about this project in chat: why the last run of a workflow failed, which \
                         workflows write to a queue, why last night's build broke. It reads only: it never starts \
                         the local stack, runs a workflow, sends a message or changes a file."
                    }
                }
                button { class: "view-btn", title: "Close", onclick: move |_| on_close.call(()), "✕" }
            }
            div { class: "mcp-dialog-body",
                if !found {
                    p { class: "mcp-missing",
                        "ais-mcp isn't next to this build of AIS Runner. Builds from mayorana.ch include it; \
                         from a checkout, run "
                        code { "cargo build --bin ais-mcp" }
                        " first."
                    }
                }
                match states() {
                    None => rsx! { p { class: "dialog-hint", "Looking at what is on this computer…" } },
                    Some(list) => rsx! {
                        for (client, state) in list {
                            ClientRow {
                                client,
                                state,
                                busy: busy() == Some(client),
                                locked: busy().is_some() || !found,
                                error: failed.read().get(&client).cloned(),
                                on_install: move |_| act(client, true),
                                on_uninstall: move |_| act(client, false),
                            }
                        }
                    },
                }
                if changed() {
                    p { class: "dialog-hint mcp-note",
                        "Done. Quit Claude and open it again, or start a new Claude Code or Codex session, \
                         for AIS Runner to appear."
                    }
                }
                p { class: "dialog-label", "Try it" }
                p { class: "dialog-hint",
                    "Start Azurite and ▶ func here as usual, then ask: “Why did the last run of my order workflow \
                     fail?” Tools follow the project last opened here."
                }
                p { class: "dialog-hint mcp-note",
                    "Claude in the browser (claude.ai) can’t use this: it only connects to servers on the internet, \
                     and AIS Runner runs on your computer. Any other app that speaks MCP can, with the same command."
                }
            }
        }
    }
}

/// One client: what it has of AIS Runner, and the button that changes it.
#[component]
fn ClientRow(
    client: Client,
    state: State,
    busy: bool,
    locked: bool,
    error: Option<String>,
    on_install: EventHandler<()>,
    on_uninstall: EventHandler<()>,
) -> Element {
    let status = match &state {
        State::Missing => "Not on this computer".to_string(),
        State::Absent => "Not added yet".to_string(),
        State::Installed => "Added ✓".to_string(),
        State::Elsewhere(path) => format!("Added, but it starts another copy: {path}"),
        State::Unreadable(why) => format!("Could not be read: {why}"),
    };
    rsx! {
        div { class: "mcp-client",
            div { class: "mcp-client-info",
                p { class: "dialog-label", "{client.name()}" span { class: "dialog-hint", " · {client.about()}" } }
                p { class: "dialog-hint", "{status}" }
                if let Some(why) = error {
                    p { class: "dialog-hint mcp-error", "{why}" }
                }
            }
            div { class: "mcp-client-actions",
                if state.installable() {
                    button {
                        class: "view-btn",
                        disabled: locked,
                        onclick: move |_| on_install.call(()),
                        if busy { "…" } else if state.added() { "Update" } else { "Add" }
                    }
                }
                if state.added() {
                    button {
                        class: "view-btn",
                        disabled: locked,
                        onclick: move |_| on_uninstall.call(()),
                        "Remove"
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_server_is_looked_for_next_to_the_app() {
        assert!(server().ends_with(format!("ais-mcp{}", std::env::consts::EXE_SUFFIX)));
    }
}
