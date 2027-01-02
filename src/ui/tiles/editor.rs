//! Edits live only in the draft until Done. One drop is one undo step,
//! no matter how many other positions or sizes the pointer passed over.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Draft {
    pub layout: Tiles,
    pub selected: usize,
}

impl Draft {
    pub fn new(layout: Tiles) -> Self {
        let selected = layout.iter().position(|t| t.visible).unwrap_or(0);
        Self { layout, selected }
    }

    pub fn neighbor(&self, i: usize, step: isize) -> Option<usize> {
        let mut index = i;
        loop {
            index = index.checked_add_signed(step)?;
            if self.layout.get(index)?.visible {
                return Some(index);
            }
        }
    }

    pub fn hide(&mut self, i: usize) {
        self.layout[i].visible = false;
        self.selected = self
            .neighbor(i, 1)
            .or_else(|| self.neighbor(i, -1))
            .unwrap_or(0);
    }

    pub fn move_to(&mut self, from: usize, to: usize) {
        self.selected = self.layout.move_to(from, to);
    }

    fn resize(&mut self, step: isize) {
        let tile = self.layout[self.selected];
        let n = Size::ALL.iter().position(|&s| s == tile.size).unwrap();
        if tile.visible
            && let Some(&size) = n.checked_add_signed(step).and_then(|n| Size::ALL.get(n))
        {
            self.layout.preset(self.selected, size);
        }
    }
}

pub(in crate::ui) struct Editor {
    pub(super) draft: Draft,
    pub(super) past: Vec<Draft>,
    pub(super) future: Vec<Draft>,
    pub(super) focus_add: bool,
    pub(super) width_step: f32,
}

#[derive(PartialEq, Eq)]
pub(in crate::ui) enum Finish {
    Done,
    Cancel,
}

impl Editor {
    pub fn new(layout: Tiles) -> Self {
        Self {
            draft: Draft::new(layout),
            past: Vec::new(),
            future: Vec::new(),
            focus_add: false,
            width_step: 0.,
        }
    }

    pub fn layout(&self) -> Tiles {
        self.draft.layout
    }

    pub(super) fn change(&mut self, mut draft: Draft) {
        if draft.layout != self.draft.layout {
            draft.layout.retain_widths(self.draft.layout);
            if self.past.len() == 100 {
                self.past.remove(0);
            }
            self.past.push(self.draft);
            self.future.clear();
        }
        self.draft = draft;
    }

    pub(super) fn history(&mut self, redo: bool) {
        let (pop, push) = if redo {
            (&mut self.future, &mut self.past)
        } else {
            (&mut self.past, &mut self.future)
        };
        if let Some(previous) = pop.pop() {
            push.push(std::mem::replace(&mut self.draft, previous));
        }
    }

    // Called only outside text fields, sheets and menus. Leave Space,
    // number keys, search and process navigation to the main window.
    pub fn keyboard(&mut self, ctx: &Context) -> Option<Finish> {
        let hit = |m, k| ctx.input_mut(|i| i.consume_key(m, k));
        if hit(Modifiers::NONE, Key::Escape) {
            // Egui has already stopped a pointer drag before dispatching
            // Escape. Consume that key without also discarding the draft.
            return ctx.drag_stopped_id().is_none().then_some(Finish::Cancel);
        }
        if ctx.dragged_id().is_some() {
            return None;
        }
        if hit(Modifiers::COMMAND, Key::Enter) {
            return Some(Finish::Done);
        }
        if hit(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) {
            self.history(true);
        } else if hit(Modifiers::COMMAND, Key::Z) {
            self.history(false);
        } else {
            let mut next = self.draft;
            let i = next.selected;
            for (key, step) in [(Key::ArrowLeft, -1), (Key::ArrowRight, 1)] {
                let moving = hit(Modifiers::SHIFT, key);
                if (moving || hit(Modifiers::NONE, key))
                    && let Some(to) = next.neighbor(i, step)
                {
                    if moving {
                        next.move_to(i, to);
                    } else {
                        next.selected = to;
                    }
                }
            }
            let key = |k| hit(Modifiers::NONE, k);
            let mut resize = |step| {
                let owner = next.layout.width_owner(next.selected);
                if next.layout[owner].width == 0 {
                    next.resize(step);
                } else {
                    // Apply the step to the actual card widths during layout.
                    self.width_step = step as f32 * WIDTH_STEP;
                }
            };
            if key(Key::A) {
                self.focus_add = next.layout.iter().any(|t| !t.visible);
            } else if key(Key::Minus) {
                resize(-1);
            } else if key(Key::Plus) || key(Key::Equals) {
                resize(1);
            } else if key(Key::Backspace) || key(Key::Delete) {
                next.hide(i);
            }
            self.change(next);
        }
        None
    }
}

impl Tiles {
    pub fn context_menu(&self, ui: &Ui, panel: Rect, kind: Kind) -> Option<Editor> {
        let mut edit = None;
        ui.interact(
            panel,
            ui.scope_id().with(("layout-menu", kind)),
            Sense::hover(),
        )
        .container_context_menu(|ui| {
            let mut editor = Editor::new(*self);
            let i = self.iter().position(|t| t.kind == kind).unwrap();
            editor.draft.selected = i;
            let mut next = editor.draft;
            let mut open = ui.button("Edit Layout").clicked();
            ui.separator();
            for (size, label) in Size::ALL.into_iter().zip(["Small", "Medium", "Large"]) {
                if ui.selectable_label(self.uses(i, size), label).clicked() {
                    next.layout.preset(i, size);
                    open = true;
                }
            }
            ui.separator();
            if ui
                .button(format!("Hide {}", kind.style(&palette(ui.ctx())).0))
                .clicked()
            {
                next.hide(i);
                open = true;
            }
            if open {
                editor.change(next);
                edit = Some(editor);
                ui.close();
            }
        });
        edit
    }
}
