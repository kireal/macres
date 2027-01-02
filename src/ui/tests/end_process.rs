use super::*;
use std::process::{Child, Command};

const SIZES: [Vec2; 2] = [vec2(740., 480.), vec2(1760., 930.)];

fn open(app: &mut App, rows: &[(u32, u64)], key: Identity) {
    let mut sample = Sample::default();
    sample.host.processes_valid = true;
    for &(pid, started) in rows {
        sample.host.processes.push(ProcessSample {
            pid,
            started,
            name: "sleep".into(),
            ..Default::default()
        });
    }
    app.table.update(&mut sample, false);
    app.dialog = Some(Dialog::Process(key));
}

fn shown(ctx: &Context, app: &mut App, size: Vec2, label: &str) -> Option<Pos2> {
    for _ in 0..3 {
        render(ctx, app, size, vec![]);
    }
    let out = render(ctx, app, size, vec![]);
    labels(&out)
        .find(|(s, _)| *s == label)
        .map(|(_, r)| r.center())
}

fn press(ctx: &Context, app: &mut App, size: Vec2, label: &str) {
    let pos = shown(ctx, app, size, label).unwrap_or_else(|| panic!("no {label} at {size:?}"));
    click_at(ctx, app, size, pos);
}

fn sleep() -> (Child, u64) {
    let child = Command::new("/bin/sleep").arg("30").spawn().unwrap();
    let (rows, _) = crate::telemetry::processes::Processes::default().sample(1);
    let start = rows.iter().find(|p| p.pid == child.id()).unwrap().started;
    (child, start)
}

#[test]
fn ending_a_process_needs_a_second_button_and_can_be_cancelled() {
    for size in SIZES {
        for button in ["End", "Force end"] {
            let (ctx, mut app) = fixture();
            let (mut child, start) = sleep();
            let id = (child.id(), start);
            open(&mut app, &[id], Identity::Process(id.0, id.1));

            // a double click on the first button only asks
            let pos = shown(&ctx, &mut app, size, "End process").unwrap();
            click_at(&ctx, &mut app, size, pos);
            click_at(&ctx, &mut app, size, pos);
            assert!(shown(&ctx, &mut app, size, "Copy PID").is_none());
            press(&ctx, &mut app, size, "Cancel");
            assert!(shown(&ctx, &mut app, size, "Copy PID").is_some());

            // closing the window forgets the question
            press(&ctx, &mut app, size, "End process");
            app.dialog = None;
            render(&ctx, &mut app, size, vec![]);
            app.dialog = Some(Dialog::Process(Identity::Process(id.0, id.1)));
            assert!(shown(&ctx, &mut app, size, "Cancel").is_none());
            assert!(child.try_wait().unwrap().is_none());

            press(&ctx, &mut app, size, "End process");
            press(&ctx, &mut app, size, button);
            assert!(!child.wait().unwrap().success());
            assert!(shown(&ctx, &mut app, size, "Back").is_some());
        }
    }
}

#[test]
fn a_reused_pid_is_left_alone() {
    let size = SIZES[1];
    let (ctx, mut app) = fixture();
    let (mut child, start) = sleep();
    let id = (child.id(), start - 1);
    open(&mut app, &[id], Identity::Process(id.0, id.1));
    press(&ctx, &mut app, size, "End process");
    press(&ctx, &mut app, size, "End");
    assert!(shown(&ctx, &mut app, size, "This process has already ended.").is_some());
    assert!(shown(&ctx, &mut app, size, "Force end").is_none());
    assert!(child.try_wait().unwrap().is_none());
    child.kill().unwrap();
    child.wait().unwrap();
}

#[test]
fn protected_processes_and_groups_have_no_end_button() {
    let size = SIZES[1];
    for (pid, start) in [(std::process::id(), 1), (1, 1), (910, 0)] {
        let (ctx, mut app) = fixture();
        open(&mut app, &[(pid, start)], Identity::Process(pid, start));
        assert!(shown(&ctx, &mut app, size, "Copy PID").is_some());
        assert!(shown(&ctx, &mut app, size, "End process").is_none());
    }

    let (ctx, mut app) = fixture();
    let group = Identity::Group("sleep".into());
    render(&ctx, &mut app, size, vec![key(Key::G)]);
    open(&mut app, &[(910, 1)], group.clone());
    press(&ctx, &mut app, size, "End process");
    assert!(app.ending.is_some());
    open(&mut app, &[(910, 1), (911, 1)], group.clone());
    assert!(shown(&ctx, &mut app, size, "Show processes").is_some());
    assert!(shown(&ctx, &mut app, size, "End process").is_none());
    // Returning to one member must require a fresh confirmation.
    open(&mut app, &[(910, 1)], group);
    assert!(shown(&ctx, &mut app, size, "End process").is_some());
}
