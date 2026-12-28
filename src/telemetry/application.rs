//! Resolve application names from the executable path already read by the
//! sampler. Keep neither full paths nor arguments in a process sample.
use super::host::ProcessSample;
use std::{collections::HashMap, sync::Arc};

const CODEX: &str = "Codex";

fn codex_component(name: &str) -> bool {
    name.eq_ignore_ascii_case(CODEX)
        || matches!(
            name,
            "codex-code-mode-host"
                | "codex-app-server"
                | "codex-cli"
                | "CodexCLI"
                | "Codex Computer Use"
                | "Codex Helper"
                | "Codex (Aperitif) Helper"
        )
        || ((name.starts_with("Codex (") || name.starts_with("Codex Helper ("))
            && name.ends_with(')'))
}

fn embedded_codex(rest: &str) -> bool {
    rest.starts_with("Resources/codex-cli/")
        || rest.split('/').any(|part| {
            part == "Codex Framework.framework"
                || part.strip_suffix(".app").is_some_and(codex_component)
        })
}

#[derive(Default, Clone)]
pub(super) struct Label {
    pub owner: Option<Arc<str>>,
    pub tool_of: Option<Arc<str>>,
    pub system_service: bool,
}

pub(super) fn label(path: Option<&str>, executable: &str) -> Label {
    let mut result = Label::default();
    result.owner = classify(path, executable, &mut result.tool_of);
    // Retain only a coarse category for Usage. A bundled app wins, and
    // an inaccessible path gives no evidence of a system service.
    result.system_service = result.owner.is_none()
        && path.is_some_and(|p| {
            [
                "/System/Library/",
                "/usr/libexec/",
                "/usr/sbin/",
                "/sbin/",
                "/usr/lib/",
            ]
            .iter()
            .any(|root| p.starts_with(root))
        });
    result
}

fn classify(
    path: Option<&str>,
    executable: &str,
    tool_of: &mut Option<Arc<str>>,
) -> Option<Arc<str>> {
    // A protected process may only have the kernel's 16-byte short name.
    let short_codex = path.is_none()
        && executable.len() == 16
        && (executable == "codex-code-mode-"
            || executable.starts_with("Codex (Aperitif ")
            || executable.starts_with("Codex Helper ("));
    let path = path.unwrap_or_default();
    if short_codex
        || codex_component(executable)
        || path.contains("/Library/Application Support/Codex/artifact-sessions/")
    {
        return Some(CODEX.into());
    }
    // Prefer the outer bundle for nested helper apps, except for the
    // independently running Codex components shipped inside ChatGPT.
    let (prefix, rest) = path.split_once(".app/Contents/")?;
    let app = prefix.rsplit('/').next()?;
    if codex_component(app) || (app == "ChatGPT" && embedded_codex(rest)) {
        return Some(CODEX.into());
    }
    // A bundle can also ship command-line tools. The invoking process tree
    // owns those commands, even when a symlink resolves inside a GUI app.
    let cli = rest
        .split('/')
        .any(|part| matches!(part, "bin" | "sbin" | "xbin" | "cli-plugins"))
        || (app.starts_with("Xcode") && rest.starts_with("Developer/"))
        || (app == "Python"
            && (path.contains("/Python.framework/") || path.contains("/Python3.framework/")))
        || (app == "ChatGPT" && rest.starts_with("Resources/cua_node/"));
    if cli {
        *tool_of = Some(app.into());
        None
    } else {
        (!app.is_empty()).then(|| app.into())
    }
}

/// Pass the nearest unambiguous application down the current process tree.
/// A bundled CLI belongs to its own app only if invoked by that app. Codex
/// can also launch arbitrary commands. Stop at any other application and
/// never cross a parent PID that has since been reused.
pub(super) fn assign_commands(rows: &mut [ProcessSample], tools: &HashMap<u32, Arc<str>>) {
    if tools.is_empty()
        && !rows
            .iter()
            .any(|row| row.application.as_deref() == Some(CODEX))
    {
        return;
    }
    let mut pending = Vec::new();
    let mut children = HashMap::<u32, Vec<usize>>::new();
    for (i, row) in rows.iter().enumerate() {
        if row.started == 0 {
            continue;
        }
        if row.application.is_some() {
            pending.push((i, i));
        } else if row.parent_pid > 1 {
            children.entry(row.parent_pid).or_default().push(i);
        }
    }
    while let Some((i, root)) = pending.pop() {
        let Some(indices) = children.remove(&rows[i].pid) else {
            continue;
        };
        for j in indices {
            if rows[i].started > rows[j].started {
                continue;
            }
            let owner = rows[root].application.as_ref().unwrap();
            if &**owner == CODEX || tools.get(&rows[j].pid) == Some(owner) {
                rows[j].application = Some(owner.clone());
            }
            pending.push((j, root));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(path: &str) -> Option<Arc<str>> {
        label(Some(path), path.rsplit('/').next().unwrap()).owner
    }

    #[test]
    fn system_service_requires_an_os_directory_and_no_app_bundle() {
        assert!(label(Some("/usr/libexec/sample"), "sample").system_service);
        assert!(
            label(
                Some("/System/Library/Frameworks/Sample/XPCServices/service"),
                "service"
            )
            .system_service
        );
        for path in [
            None,
            Some("/Users/me/usr/libexec/sample"),
            Some("/usr/local/bin/sample"),
            Some("/System/Library/CoreServices/Viewer.app/Contents/MacOS/Viewer"),
        ] {
            assert!(!label(path, "sample").system_service);
        }
    }

    #[test]
    fn embedded_and_standalone_codex_are_one_app_without_swallowing_chatgpt() {
        for path in [
            "/Applications/ChatGPT.app/Contents/Frameworks/Codex Framework.framework/Versions/1/Helpers/browser_crashpad_handler",
            "/Applications/ChatGPT.app/Contents/Resources/codex-cli/CodexCLI.app/Contents/MacOS/codex",
            "/Applications/ChatGPT.app/Contents/Library/LoginItems/Codex Computer Use.app/Contents/MacOS/SkyComputerUseService",
            "/Applications/ChatGPT.app/Contents/Library/Codex (Aperitif) Helper (Renderer).app/Contents/MacOS/renderer",
            "/Applications/Codex.app/Contents/Frameworks/Codex Helper.app/Contents/MacOS/Codex Helper",
            "/tmp/Codex Computer Use.app/Contents/MacOS/SkyComputerUseService",
            "/opt/homebrew/bin/codex",
            "/bin/codex-code-mode-host",
            "/Library/Application Support/Codex/artifact-sessions/runtime/bin/node",
        ] {
            assert_eq!(app(path).as_deref(), Some(CODEX), "{path}");
        }
        for exe in [
            "Codex (Aperitif)",
            "Codex (Aperitif Renderer)",
            "Codex Helper (GPU)",
            "Codex (GPU)",
            "Codex (Service)",
            "Codex (Aperitif ",
            "codex-code-mode-",
            "Codex Helper (Re",
        ] {
            assert_eq!(label(None, exe).owner.as_deref(), Some(CODEX));
        }
        for path in [
            "/Applications/ChatGPT.app/Contents/MacOS/ChatGPT",
            "/Applications/ChatGPT.app/Contents/Resources/native/bare-modifier-monitor",
        ] {
            assert_eq!(app(path).as_deref(), Some("ChatGPT"));
        }
        assert_eq!(
            app("/tmp/Codex Notes.app/Contents/MacOS/Reader").as_deref(),
            Some("Codex Notes")
        );
        assert_eq!(app("/tmp/codex-build"), None);
        assert_eq!(app("/tmp/codex-code-mode-"), None);
        assert_eq!(app("/tmp/.codex/projects/demo/node"), None);
    }

    #[test]
    fn nested_helpers_use_the_outer_bundle_and_tools_keep_their_name() {
        let path = "/Applications/My Browser.app/Contents/Frameworks/My Helper.app/Contents/MacOS/Renderer";
        assert_eq!(app(path).as_deref(), Some("My Browser"));
        assert_eq!(app("/usr/local/node"), None);
        assert_eq!(app("/tmp/fake.app/bin/node"), None);
        assert_eq!(
            app("/Applications/Xcode.app/Contents/Developer/usr/bin/git"),
            None
        );
    }

    fn task(pid: u32, parent_pid: u32, start: u64, path: &str) -> ProcessSample {
        ProcessSample {
            pid,
            parent_pid,
            started: start,
            application: app(path),
            name: path.rsplit('/').next().unwrap().into(),
            ..Default::default()
        }
    }

    #[test]
    fn bundled_command_line_tools_follow_the_invoker() {
        for path in [
            "/Applications/Docker.app/Contents/Resources/bin/docker",
            "/Applications/Docker.app/Contents/Resources/cli-plugins/docker-compose",
            "/Applications/OrbStack.app/Contents/MacOS/xbin/docker-tools",
            "/Applications/Postgres.app/Contents/Versions/17/bin/psql",
            "/Applications/Sublime Text.app/Contents/SharedSupport/bin/subl",
            "/Library/Developer/CommandLineTools/Library/Frameworks/Python3.framework/Versions/3.9/Resources/Python.app/Contents/MacOS/Python",
        ] {
            let mut rows = [
                task(10, 1, 100, "/bin/zsh"),
                task(11, 10, 101, "/bin/codex"),
                task(12, 11, 102, path),
                task(13, 12, 103, "/usr/local/bin/worker"),
                task(14, 10, 104, path),
            ];
            let tool = label(Some(path), path.rsplit('/').next().unwrap())
                .tool_of
                .unwrap();
            let tools = HashMap::from([(12, tool.clone()), (14, tool)]);
            assign_commands(&mut rows, &tools);
            assert_eq!(rows[2].application.as_deref(), Some(CODEX), "{path}");
            assert_eq!(rows[3].application.as_deref(), Some(CODEX), "{path}");
            assert_eq!(rows[4].application, None, "{path}");
        }
    }

    #[test]
    fn a_bundled_search_tool_stays_with_its_editor_through_a_shell() {
        let tool = "/Applications/Editor.app/Contents/Resources/app/ripgrep/bin/rg";
        let mut rows = [
            task(10, 1, 100, "/Applications/Editor.app/Contents/MacOS/Editor"),
            task(11, 10, 101, "/bin/zsh"),
            task(12, 11, 102, tool),
            task(13, 11, 102, "/bin/rg"),
        ];
        let tools = HashMap::from([(12, label(Some(tool), "rg").tool_of.unwrap())]);
        assign_commands(&mut rows, &tools);
        assert_eq!(rows[2].application.as_deref(), Some("Editor"));
        assert_eq!(rows[1].application, None);
        assert_eq!(rows[3].application, None);
    }

    #[test]
    fn only_live_command_descendants_join_codex_in_any_order() {
        let mut rows = [
            task(43, 42, 103, "/usr/bin/git"),
            task(42, 41, 102, "/bin/zsh"),
            task(41, 40, 101, "/usr/bin/codex"),
            task(40, 1, 100, "/bin/zsh"),
            task(44, 40, 103, "/usr/bin/git"),
            task(
                45,
                42,
                104,
                "/Applications/My Editor.app/Contents/MacOS/Editor",
            ),
            task(46, 45, 105, "/bin/zsh"),
            task(47, 41, 90, "/bin/zsh"),
            task(48, 41, 0, "/bin/zsh"),
            task(
                49,
                41,
                105,
                "/Applications/ChatGPT.app/Contents/Resources/cua_node/bin/node_repl",
            ),
            task(50, 51, 107, "/usr/bin/git"),
            task(51, 50, 107, "/bin/zsh"),
            task(
                52,
                42,
                105,
                "/Library/Frameworks/Python.framework/Versions/3/Resources/Python.app/Contents/MacOS/Python",
            ),
            task(53, 1, 106, "/bin/zsh"),
        ];
        for _ in 0..2 {
            let mut snapshot = rows.clone();
            assign_commands(&mut snapshot, &HashMap::new());
            for row in snapshot {
                assert_eq!(
                    row.application.as_deref() == Some(CODEX),
                    matches!(row.pid, 41..=43 | 49 | 52),
                    "{}",
                    row.pid
                );
            }
            rows.reverse();
        }
    }
}

#[cfg(test)]
mod live {
    use super::CODEX;
    use crate::{
        process::{self, Query},
        telemetry::{Sample, processes::Processes},
    };

    #[test]
    #[ignore = "Read two local process samples and reconcile grouped applications"]
    fn live_groups_reconcile_with_the_current_snapshot() {
        let mut sampler = Processes::default();
        let mut data = Sample::default();
        let cores = std::thread::available_parallelism().unwrap().get() as u32;
        sampler.sample(cores);
        std::thread::sleep(std::time::Duration::from_millis(1050));
        (data.host.processes, data.host.processes_valid) = sampler.sample(cores);
        assert!(data.host.processes_valid);
        let rows = process::take_rows(&mut data);
        let groups = process::group(&rows, &data.gpu.engines);
        let mut seen = vec![false; rows.len()];
        for group in &groups {
            let filter = Query::new(&Query::for_app(&group.name));
            let mut totals = (0, 0, 0, 0., 0);
            for &index in &group.members {
                assert!(!std::mem::replace(&mut seen[index], true));
                let p = &rows[index];
                assert!(filter.matches(p));
                totals.0 += p.memory;
                totals.1 += p.read;
                totals.2 += p.write;
                totals.3 = (totals.3 + p.cpu).min(100.);
                totals.4 += p.network.unwrap_or_default();
            }
            assert_eq!(
                totals,
                (
                    group.memory,
                    group.read,
                    group.write,
                    group.cpu,
                    group.network.unwrap_or_default()
                )
            );
            assert_eq!(group.count as usize, group.members.len());
        }
        assert!(seen.iter().all(|&value| value));
        println!(
            "{} processes accounted for once across {} groups",
            rows.len(),
            groups.len()
        );
        let codex: Vec<_> = groups.iter().filter(|g| g.name == CODEX).collect();
        if let [group] = codex.as_slice() {
            let members = group.members.iter().map(|&i| &rows[i]).collect::<Vec<_>>();
            let helpers = members
                .iter()
                .filter(|p| p.name.to_lowercase().contains("codex"))
                .count();
            let shells = members
                .iter()
                .filter(|p| matches!(p.name.as_str(), "zsh" | "bash" | "sh"))
                .count();
            println!(
                "Codex group • {} processes, {} named helpers, {} shell processes",
                members.len(),
                helpers,
                shells
            );
        }
    }
}
