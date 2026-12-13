use crate::history::{History, Key};
use std::collections::{HashMap, HashSet};

pub struct Node {
    pub key: Key,
    pub depth: usize,
    pub children: usize,
    pub folded: bool,
    pub ancestor: bool,
}
impl Node {
    pub fn leaf(key: Key) -> Self {
        Self {
            key,
            depth: 0,
            children: 0,
            folded: false,
            ancestor: false,
        }
    }
}
pub fn id(key: Key) -> String {
    format!("{}-{}", key.0, key.1)
}

pub fn ordered(h: &History, end: u64, ranked: &[Key], collapsed: &[String]) -> Vec<Node> {
    let hits: HashSet<_> = ranked.iter().copied().collect();
    let closed: HashSet<_> = collapsed.iter().map(String::as_str).collect();
    let mut branches = HashMap::<Key, Vec<Key>>::new();
    let mut roots = vec![];
    let mut added = HashSet::new();
    for &hit in ranked {
        let mut key = hit;
        while added.insert(key) {
            let Some(parent) = h.cards[&key]
                .parent_at(end)
                .filter(|p| p.1 < key.1 && h.cards.contains_key(p))
            else {
                roots.push(key);
                break;
            };
            branches.entry(parent).or_default().push(key);
            key = parent;
        }
    }
    let mut stack: Vec<_> = roots.into_iter().rev().map(|k| (k, 0)).collect();
    let mut rows = Vec::with_capacity(added.len());
    while let Some((key, depth)) = stack.pop() {
        let children = branches.get(&key).map(Vec::as_slice).unwrap_or_default();
        let folded = !children.is_empty() && closed.contains(id(key).as_str());
        if !folded {
            stack.extend(children.iter().rev().map(|&k| (k, depth + 1)));
        }
        rows.push(Node {
            key,
            depth,
            children: children.len(),
            folded,
            ancestor: !hits.contains(&key),
        });
    }
    rows
}
