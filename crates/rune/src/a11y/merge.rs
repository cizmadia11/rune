//! `El::a11y_merge`: elements under one accessibility parent that share a key are one node, so
//! a table, list or quote that a virtualized list splits across rows reads as one container.

use accesskit::Rect as AkRect;

use super::tree::{Walk, hash_str, rect};
use crate::runtime::{HashMap, RuntimeCore};

/// What a walk learned of merged elements.
#[derive(Default)]
pub(super) struct Merges {
    /// The slot the first element keyed so under a parent slot became: (parent slot, key).
    first: HashMap<(usize, u64), usize>,
    /// The later members' bounds, folded per slot they joined.
    bounds: HashMap<usize, AkRect>,
}

impl Merges {
    /// The slot an element keyed `key` under parent slot `parent` joins, when an earlier one
    /// took it.
    pub(super) fn joins(&self, parent: usize, key: u64) -> Option<usize> { self.first.get(&(parent, key)).copied() }

    /// The element keyed `key` under `parent` became `slot`.
    pub(super) fn starts(&mut self, parent: usize, key: u64, slot: usize) { self.first.insert((parent, key), slot); }

    /// A later member with box `r` joined `slot`.
    pub(super) fn joined(&mut self, slot: usize, r: AkRect) {
        self.bounds.entry(slot).and_modify(|b| *b = b.union(r)).or_insert(r);
    }

    /// The later members' bounds, by the slot they joined.
    pub(super) fn into_bounds(self) -> HashMap<usize, AkRect> { self.bounds }
}

impl RuntimeCore {
    /// Node `i`'s `El::a11y_merge` key, hashed, when it can merge: not one that scrolls, edits
    /// or shows text of its own, whose nodes hang off its own.
    pub(super) fn a11y_merge_key(&self, i: usize) -> Option<u64> {
        let n = &self.tree.nodes[i];
        let key = n.a11y.more.as_deref()?.merge.as_deref()?;
        let scrolls = n.scroll.is_some() && self.scroll.scrolls.contains_key(&n.id);
        (n.text.is_none() && n.input.is_none() && !scrolls).then(|| hash_str(key))
    }

    /// Node `i`'s box as a merged member, in its viewport's content space.
    pub(super) fn a11y_member_rect(&self, i: usize, w: &Walk) -> AkRect { rect(self.paint.drawn[i], w.shift) }
}
