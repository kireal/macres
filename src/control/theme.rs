//! A small local surface for people and skills. Theme discovery is independent
//! of the user profile. A failed live update never falls back to a file edit.
use super::{Command, Reply, directory, exchange, settings};
use crate::ui::Skin;
use serde_json::json;
use std::{io, path::Path};

pub(super) const USAGE: &str = "MacRes · themes and companions

  macres theme list [--json]
  macres theme status [--json]
  macres theme set ID [--dry-run] [--json]

Use an ID, quoted theme name or companion name from the list.
Set applies now and saves for the next launch. If MacRes is closed,
it saves the choice without starting the app. A dry run changes nothing.
All commands accept --private. No measurements or host names are returned.";

type Error = (i32, String);
const UNAVAILABLE: &str = "Cannot confirm the theme. Check macres theme status before retrying.";
const LEGACY: &str = "The running MacRes does not support themes. Open MacRes 0.6.2 or later.";

fn unavailable() -> Error {
    (3, UNAVAILABLE.into())
}

fn catalog(as_json: bool) -> String {
    if as_json {
        let themes = Skin::ALL.map(|skin| {
            json!({"key":skin.key(), "name":skin.name(), "guide":skin.guide().name(),
                "role":skin.guide().role()})
        });
        return json!({"schema_version":1, "command":"list", "version":env!("CARGO_PKG_VERSION"),
            "default":Skin::default(), "themes":themes})
        .to_string();
    }
    Skin::ALL
        .map(|skin| {
            let default = if skin == Skin::default() {
                " (default)"
            } else {
                ""
            };
            format!(
                "{:<10} {:<16} {} · {}{default}",
                skin.key(),
                skin.name(),
                skin.guide().name(),
                skin.guide().role()
            )
        })
        .join("\n")
}

#[derive(Debug, PartialEq, Eq)]
enum Action {
    List,
    Status,
    Set(Skin, bool),
}

fn parse(args: &[String]) -> Result<Action, &'static str> {
    let mut args = args
        .iter()
        .map(String::as_str)
        .filter(|s| !matches!(*s, "--private" | "--json"));
    let action = match args.next() {
        Some("list") => Action::List,
        None | Some("status") => Action::Status,
        Some("set") => {
            let value = args.next().ok_or(Skin::USAGE)?;
            let skin = Skin::ALL
                .into_iter()
                .find(|skin| {
                    [skin.key(), skin.name(), skin.guide().name()]
                        .iter()
                        .any(|name| name.eq_ignore_ascii_case(value))
                })
                .ok_or(Skin::USAGE)?;
            let dry_run = match args.next() {
                None => false,
                Some("--dry-run") => true,
                _ => return Err("Unexpected theme option. Run macres theme --help."),
            };
            Action::Set(skin, dry_run)
        }
        _ => return Err("Choose macres theme list, status or set."),
    };
    if args.next().is_some() {
        return Err("Unexpected theme option. Run macres theme --help.");
    }
    Ok(action)
}

fn reply(answer: super::Answer) -> Result<settings::Status, Error> {
    match answer {
        Ok(Reply::Settings(status)) if status.theme.is_some() => Ok(status),
        Ok(Reply::Settings(_)) => Err((2, LEGACY.into())),
        Ok(Reply::Viewer(_)) => Err(unavailable()),
        Err(message) => Err((2, message)),
    }
}

// Only a missing listener on a read-only probe may select next-launch mode.
// Check the endpoint lock as well, since the owner may still be starting up.
fn active(dir: &Path) -> Result<Option<Skin>, Error> {
    match exchange(dir, &Command::Settings(settings::Request::default())) {
        Ok(answer) => Ok(reply(answer)?.theme),
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
            ) =>
        {
            match super::check_dir(dir) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
                Err(_) => Err(unavailable()),
                Ok(()) => {
                    crate::config_lock::ConfigLock::acquire(dir).map_err(|_| unavailable())?;
                    Ok(None)
                }
            }
        }
        Err(_) => Err(unavailable()),
    }
}

pub(super) fn run(args: &[String], as_json: bool) -> Result<String, Error> {
    let action = parse(args).map_err(|e| (1, e.to_owned()))?;
    if action == Action::List {
        return Ok(catalog(as_json));
    }
    let dir = directory().map_err(|_| unavailable())?;
    let live = active(&dir)?;
    let mut saved = Skin::saved().map_err(|e| (3, e.to_owned()))?;
    let current = live.unwrap_or(saved);
    let mut changed = false;
    let mut would_change = false;
    let (command, theme, dry_run) = if let Action::Set(target, preview) = action {
        if live.is_some() {
            let request = settings::Request {
                settings: settings::Operation::Configure,
                theme: Some(target),
                dry_run: preview,
                ..Default::default()
            };
            let state =
                reply(exchange(&dir, &Command::Settings(request)).map_err(|_| unavailable())?)?;
            if state.theme != Some(target) || state.dry_run != preview {
                return Err(unavailable());
            }
            changed = state.changed;
            would_change = state.would_change;
        } else if preview {
            would_change = target != saved;
        } else {
            changed = target.save().map_err(|e| (2, e.to_owned()))?;
            would_change = changed;
        }
        if !preview {
            saved = Skin::saved().map_err(|_| unavailable())?;
            if saved != target {
                return Err(unavailable());
            }
        }
        ("set", target, preview)
    } else {
        ("status", current, false)
    };
    if as_json {
        return Ok(json!({
            "schema_version":1, "command":command, "theme":theme, "name":theme.name(),
            "guide":theme.guide().name(), "running":live.is_some(), "saved_theme":saved,
            "changed":changed, "would_change":would_change, "dry_run":dry_run
        })
        .to_string());
    }
    let scope = if live.is_some() {
        "Running"
    } else {
        "Next launch"
    };
    let prefix = if dry_run { "Preview · " } else { "" };
    let mut out = format!(
        "{prefix}{scope} · {} · {} ({})",
        theme.name(),
        theme.guide().name(),
        theme.key()
    );
    if theme != saved {
        out.push_str(&format!(" · Saved {}", saved.name()));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_and_picker_accept_the_same_keys_names_and_guides() {
        let catalog: serde_json::Value = serde_json::from_str(&catalog(true)).unwrap();
        assert_eq!(catalog["default"], Skin::default().key());
        let themes = catalog["themes"].as_array().unwrap();
        assert_eq!(themes.len(), Skin::ALL.len());
        for (id, row) in Skin::ALL.into_iter().zip(themes) {
            for field in ["key", "name", "guide"] {
                let args = [
                    "set".into(),
                    row[field].as_str().unwrap().into(),
                    "--dry-run".into(),
                ];
                assert_eq!(parse(&args), Ok(Action::Set(id, true)));
            }
        }
        for invalid in [
            "set",
            "set --dry-run",
            "set unknown",
            "set night extra",
            "set macos --byte off",
            "list --dry-run",
            "status studio",
            "change quill",
            "set terminal",
            "set dash",
        ] {
            assert!(
                parse(
                    &invalid
                        .split_whitespace()
                        .map(String::from)
                        .collect::<Vec<_>>()
                )
                .is_err()
            );
        }
    }

    #[test]
    fn older_apps_never_report_a_fictitious_default_theme() {
        let legacy = serde_json::json!({"view":"this-mac","interval_ms":1000,"monitor":"swarm",
            "recording":"load","byte":true,"local_containers":false,"paused":false,
            "dry_run":false,"changed":false,"would_change":false});
        let state: settings::Status = serde_json::from_value(legacy).unwrap();
        assert_eq!(state.theme, None);
        let data: serde_json::Value = serde_json::from_str(&settings::format(
            &settings::Request::default(),
            &state,
            true,
        ))
        .unwrap();
        assert!(data["theme"].is_null() && data["guide"].is_null());
        assert_eq!(reply(Ok(Reply::Settings(state))).unwrap_err().0, 2);
    }
}
