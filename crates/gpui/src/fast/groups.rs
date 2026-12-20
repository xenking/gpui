use crate::{Hitbox, HitboxId, SharedString, Window};
use std::{cell::Cell, rc::Rc};

#[derive(Clone)]
pub(crate) struct Group {
    name: SharedString,
    id: HitboxId,
    inside: bool,
}

impl Group {
    pub(crate) fn new(name: SharedString, hitbox: &Hitbox, window: &Window) -> Self {
        Self {
            name,
            id: hitbox.id,
            inside: hitbox
                .bounds
                .intersect(&hitbox.content_mask.bounds)
                .contains(&window.mouse_position()),
        }
    }
}

#[derive(Clone)]
pub(crate) struct Binding {
    name: SharedString,
    target: Option<Rc<Cell<HitboxId>>>,
    hovered: bool,
    inside: bool,
}

impl Binding {
    pub(crate) fn is_hovered(&self, window: &Window) -> bool {
        self.target
            .as_ref()
            .is_some_and(|cell| cell.get().hovered_now(window))
    }

    fn matches(&self, groups: &[Group], window: &Window) -> bool {
        let group = groups.iter().rev().find(|g| g.name == self.name);
        match (&self.target, group) {
            (None, None) => true,
            (Some(_), Some(group)) => {
                group.inside == self.inside && self.is_hovered(window) == self.hovered
            }
            _ => false,
        }
    }
}

impl Window {
    pub(crate) fn bind_group(
        &mut self,
        name: &SharedString,
        group: Option<(HitboxId, usize, bool)>,
    ) -> Option<Binding> {
        let (id, depth, inside) = group.map_or((None, 0, false), |(id, depth, inside)| {
            (Some(id), depth, inside)
        });
        let binding = Binding {
            name: name.clone(),
            target: id.map(|id| Rc::new(Cell::new(id))),
            inside,
            hovered: id.is_some_and(|id| id.hovered_now(self)),
        };
        if !self.retained_state.open_paints.is_empty() {
            for key in self.retained_state.subtree_stack.iter().skip(depth) {
                let records = &mut self.next_frame.retained;
                if let Some(&index) = records.by_id.get(key) {
                    records.records[index].groups.push(binding.clone());
                }
            }
        }
        id.map(|_| binding)
    }

    pub(crate) fn group_context_matches(&self, previous: usize) -> bool {
        let groups = &self.retained_state.groups;
        self.rendered_frame.retained.records[previous]
            .groups
            .iter()
            .all(|link| link.matches(groups, self))
    }

    pub(crate) fn rebind_groups(&mut self, previous: usize) {
        let record = &self.rendered_frame.retained.records[previous];
        for binding in &record.groups {
            let group = self
                .retained_state
                .groups
                .iter()
                .rev()
                .find(|g| g.name == binding.name);
            if let (Some(target), Some(group)) = (&binding.target, group) {
                target.set(group.id);
            }
        }
    }
}
