//! Emacs-style linear undo.
//!
//! Changes are grouped (one group per command). Undoing applies the inverse of
//! a group, and that inverse is itself recorded as a new group, so undoing an
//! undo acts as redo. Consecutive undo commands form a *chain* that walks
//! further back in history; any other command breaks the chain.

use std::collections::VecDeque;

const DEFAULT_LIMIT: usize = 10_000;

/// A single edit: `removed` was replaced by `inserted` at char index `pos`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub pos: usize,
    pub removed: String,
    pub inserted: String,
}

/// The changes made by one command.
#[derive(Clone, Debug)]
pub struct Group {
    pub changes: Vec<Change>,
    pub point_before: usize,
    /// The buffer was unmodified (saved) before this group was applied.
    pub was_unmodified: bool,
}

#[derive(Debug)]
pub struct UndoList {
    groups: VecDeque<Group>,
    open: bool,
    chain: Option<usize>,
    limit: usize,
}

impl Default for UndoList {
    fn default() -> Self {
        Self {
            groups: VecDeque::new(),
            open: false,
            chain: None,
            limit: DEFAULT_LIMIT,
        }
    }
}

impl UndoList {
    /// Records a change into the current group, starting a new group after a boundary.
    pub fn record(&mut self, change: Change, point_before: usize, was_unmodified: bool) {
        if !self.open || self.groups.is_empty() {
            if self.groups.len() >= self.limit {
                self.groups.pop_front();
                if let Some(c) = &mut self.chain {
                    *c = c.saturating_sub(1);
                }
            }
            self.groups.push_back(Group {
                changes: Vec::new(),
                point_before,
                was_unmodified,
            });
            self.open = true;
        }
        let Some(group) = self.groups.back_mut() else {
            return;
        };
        if let Some(last) = group.changes.last_mut() {
            if merge(last, &change) {
                return;
            }
        }
        group.changes.push(change);
    }

    /// Closes the current group; the next change starts a new one.
    pub fn boundary(&mut self) {
        self.open = false;
    }

    /// Ends the current undo chain so the next undo starts from the newest group.
    pub fn break_chain(&mut self) {
        self.chain = None;
    }

    /// Returns the next group to undo in the current chain.
    pub fn next_undo(&mut self) -> Option<Group> {
        let c = self
            .chain
            .unwrap_or(self.groups.len())
            .min(self.groups.len());
        if c == 0 {
            self.chain = Some(0);
            return None;
        }
        self.chain = Some(c - 1);
        self.groups.get(c - 1).cloned()
    }

    /// Called after saving: older groups no longer lead back to the saved state.
    pub fn mark_saved(&mut self) {
        for g in &mut self.groups {
            g.was_unmodified = false;
        }
    }

    pub fn len(&self) -> usize {
        self.groups.len()
    }

    pub fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }
}

/// Merges `new` into `last` when they form one contiguous insertion or deletion.
fn merge(last: &mut Change, new: &Change) -> bool {
    let pure_insert = |c: &Change| c.removed.is_empty() && !c.inserted.is_empty();
    let pure_delete = |c: &Change| c.inserted.is_empty() && !c.removed.is_empty();
    if pure_insert(last) && pure_insert(new) {
        if new.pos == last.pos + last.inserted.chars().count() {
            last.inserted.push_str(&new.inserted);
            return true;
        }
    } else if pure_delete(last) && pure_delete(new) {
        if new.pos == last.pos {
            last.removed.push_str(&new.removed);
            return true;
        }
        if new.pos + new.removed.chars().count() == last.pos {
            last.removed.insert_str(0, &new.removed);
            last.pos = new.pos;
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ins(pos: usize, s: &str) -> Change {
        Change {
            pos,
            removed: String::new(),
            inserted: s.into(),
        }
    }

    #[test]
    fn merges_typing_into_one_change() {
        let mut u = UndoList::default();
        u.record(ins(0, "a"), 0, true);
        u.record(ins(1, "b"), 1, true);
        let g = u.next_undo().unwrap();
        assert_eq!(g.changes, vec![ins(0, "ab")]);
    }

    #[test]
    fn boundary_starts_new_group() {
        let mut u = UndoList::default();
        u.record(ins(0, "a"), 0, true);
        u.boundary();
        u.record(ins(1, "b"), 1, false);
        assert_eq!(u.len(), 2);
        assert_eq!(u.next_undo().unwrap().changes, vec![ins(1, "b")]);
        assert_eq!(u.next_undo().unwrap().changes, vec![ins(0, "a")]);
        assert!(u.next_undo().is_none());
    }
}
