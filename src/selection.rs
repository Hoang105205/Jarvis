use super::*;
use std::collections::HashSet;

#[derive(Default)]
pub struct Selection {
    ids: Vec<String>,
    anchor: Option<String>,
    pub shelf: Vec<Row>,
}
fn id(row: &Row) -> Option<&str> {
    if let Target::Open(path) = &row.target
        && drag::candidate(row)
    {
        Some(path)
    } else {
        None
    }
}
impl Selection {
    pub fn clear(&mut self) {
        self.ids.clear();
        self.anchor = None
    }
    pub fn selected(&self, row: &Row) -> bool {
        id(row).is_some_and(|p| self.ids.iter().any(|k| k == p))
    }
    pub fn len(&self) -> usize {
        self.ids.len()
    }
    pub fn toggle(&mut self, rows: &[Row], index: usize) {
        let Some(path) = rows.get(index).and_then(id) else {
            return;
        };
        self.anchor = Some(path.into());
        if let Some(i) = self.ids.iter().position(|k| k == path) {
            self.ids.remove(i);
        } else {
            self.ids.push(path.into())
        }
    }
    pub fn range(&mut self, rows: &[Row], from: usize, to: usize) {
        if from >= rows.len() || to >= rows.len() {
            return;
        }
        let start = self
            .anchor
            .as_deref()
            .and_then(|key| rows.iter().position(|r| id(r) == Some(key)))
            .unwrap_or(from);
        self.all(&rows[start.min(to)..=start.max(to)]);
        self.anchor = id(&rows[start]).map(str::to_owned);
    }
    pub fn all(&mut self, rows: &[Row]) {
        self.clear();
        let mut seen = HashSet::new();
        self.ids.extend(
            rows.iter()
                .filter_map(id)
                .filter(|k| seen.insert(*k))
                .map(str::to_owned),
        )
    }
    pub fn batch(&self, rows: &[Row], index: usize) -> Vec<Row> {
        if self.ids.is_empty() {
            return rows
                .get(index)
                .filter(|r| drag::candidate(r))
                .cloned()
                .into_iter()
                .collect();
        }
        let lookup: std::collections::HashMap<_, _> =
            rows.iter().filter_map(|r| Some((id(r)?, r))).collect();
        self.ids
            .iter()
            .filter_map(|k| lookup.get(k.as_str()).copied().cloned())
            .collect()
    }
    pub fn stash(&mut self, rows: Vec<Row>) -> usize {
        let before = self.shelf.len();
        for row in rows {
            if self.shelf.len() >= 100 {
                break;
            }
            if let Some(k) = id(&row)
                && !self.shelf.iter().any(|r| id(r) == Some(k))
            {
                self.shelf.push(row)
            }
        }
        self.shelf.len() - before
    }
    pub fn remove(&mut self, rows: Vec<Row>) {
        let keys: HashSet<_> = rows.iter().filter_map(id).collect();
        self.shelf
            .retain(|r| id(r).is_none_or(|k| !keys.contains(k)));
        self.clear()
    }
}
#[test]
fn stable_selection_and_session_shelf() {
    let mut rows = vec![
        Row::link("doc", "", 1, r"D:\a\doc"),
        Row::link("site", "", 5, "https://example.com"),
        Row::link("doc", "", 1, r"D:\b\doc"),
    ];
    let mut sel = Selection::default();
    sel.range(&rows, 0, 2);
    rows.reverse();
    assert_eq!(sel.len(), 2);
    assert_eq!(id(&sel.batch(&rows, 2)[0]), Some(r"D:\a\doc"));
    assert_eq!(sel.stash(sel.batch(&rows, 2)), 2);
    assert_eq!(sel.stash(sel.batch(&rows, 2)), 0);
    sel.toggle(&rows, 2);
    assert!(!sel.selected(&rows[2]));
    sel.remove(sel.batch(&rows, 2));
    assert_eq!(sel.len(), 0);
    assert_eq!(sel.shelf.len(), 1);
    assert_eq!(id(&sel.shelf[0]), Some(r"D:\a\doc"))
}
