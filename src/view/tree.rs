use super::*;
use crate::Identity;
use std::collections::{HashMap, HashSet};

type Id = (u32, Option<u64>);

#[derive(Default)]
pub(crate) struct Tree {
    pub(super) enabled: bool,
    collapsed: HashSet<Id>,
    pub(super) visible: Vec<Node>,
}

pub(super) struct Node {
    pub parent: Option<usize>,
    pub depth: usize,
    pub expanded: Option<bool>,
}

fn id(r: &Row) -> Id {
    (r.pid, r.start)
}

impl Tree {
    pub(crate) fn refresh(&mut self, rows: &[Row]) {
        if !self.collapsed.is_empty() {
            self.collapsed = rows
                .iter()
                .filter(|r| r.start.is_some())
                .map(id)
                .filter(|key| self.collapsed.contains(key))
                .collect();
        }
    }

    pub(super) fn flatten(
        &mut self,
        rows: &[Row],
        order: &mut Vec<usize>,
        pins: &HashSet<Identity>,
        selected: Option<Id>,
    ) {
        let by_pid: HashMap<_, _> = rows.iter().enumerate().map(|(i, r)| (r.pid, i)).collect();
        let mut parents: Vec<_> = rows
            .iter()
            .map(|r| by_pid.get(&r.parent).copied())
            .collect();
        // A repeat in this walk (not an earlier walk) starts a cycle. Detach every member.
        let mut seen = vec![None; rows.len()];
        for start in 0..rows.len() {
            let mut next = Some(start);
            while let Some(i) = next {
                if let Some(walk) = seen[i] {
                    if walk == start {
                        while let Some(j) = next {
                            next = parents[j].take();
                        }
                    }
                    break;
                }
                seen[i] = Some(start);
                next = parents[i];
            }
        }

        let mut children = vec![Vec::new(); rows.len()];
        let mut stack = Vec::new();
        for &i in order.iter() {
            let r = &rows[i];
            if let Some(p) = parents[i]
                && r.parent != 0
                && !r.start.is_some_and(|t| pins.contains(&(r.pid, t)))
                && !matches!((rows[p].start, r.start), (Some(a), Some(b)) if a > b)
            {
                children[p].push(i);
            } else {
                parents[i] = None;
                stack.push((i, None));
            }
        }
        if let Some(key) = selected
            && let Some(&i) = by_pid.get(&key.0)
            && id(&rows[i]) == key
        {
            let mut next = parents[i];
            while let Some(p) = next {
                self.collapsed.remove(&id(&rows[p]));
                next = parents[p];
            }
        }
        order.clear();
        stack.reverse();
        while let Some((i, parent)) = stack.pop() {
            let depth = parent.map_or(0, |p: usize| self.visible[p].depth + 1);
            let expanded =
                (!children[i].is_empty()).then(|| !self.collapsed.contains(&id(&rows[i])));
            if expanded == Some(true) {
                stack.extend(
                    children[i]
                        .iter()
                        .rev()
                        .map(|&child| (child, Some(order.len()))),
                );
            }
            self.visible.push(Node {
                parent,
                depth,
                expanded,
            });
            order.push(i);
        }
    }
}

impl State {
    pub(super) fn toggle_branch(&mut self, i: usize) {
        let key = id(self.at(i));
        if !self.tree.collapsed.remove(&key) {
            self.tree.collapsed.insert(key);
            let mut next = self.selection_index();
            while let Some(j) = next {
                if j == i {
                    self.select(Some(key));
                    break;
                }
                next = self.tree.visible[j].parent;
            }
        }
        self.reorder();
    }
}
