//! The saved order of bots and their groups.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct Group {
    pub name: String,
    pub bots: Vec<String>,
    pub collapsed: bool,
}

/// The last section is always Ungrouped. An empty name is reserved for it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Sidebar {
    pub groups: Vec<Group>,
}

impl Default for Sidebar {
    fn default() -> Self {
        Self {
            groups: vec![Group::default()],
        }
    }
}

impl Sidebar {
    // Keep unavailable IDs in place. A later refresh may restore access to a shared bot.
    pub fn sync<'a>(
        &mut self,
        ids: impl Iterator<Item = &'a str>,
        legacy: &mut HashMap<String, String>,
    ) {
        if self.groups.last().is_none_or(|g| !g.name.is_empty()) {
            self.groups.push(Group::default());
        }
        let mut known: HashSet<_> = self.groups.iter().flat_map(|g| &g.bots).cloned().collect();
        let mut imported = BTreeMap::<String, Vec<String>>::new();
        for id in ids {
            if known.insert(id.to_owned()) {
                imported
                    .entry(legacy.remove(id).unwrap_or_default())
                    .or_default()
                    .push(id.to_owned());
            }
        }
        for (name, bots) in imported {
            if let Some(group) = self.groups.iter_mut().find(|g| g.name == name) {
                group.bots.extend(bots);
            } else {
                self.groups.insert(
                    self.groups.len() - 1,
                    Group {
                        name,
                        bots,
                        collapsed: false,
                    },
                );
            }
        }
    }

    pub fn group_of(&self, id: &str) -> Option<&Group> {
        self.groups.iter().find(|g| g.bots.iter().any(|b| b == id))
    }

    pub fn remove(&mut self, id: &str) {
        for group in &mut self.groups {
            group.bots.retain(|bot| bot != id);
        }
    }

    pub fn edit(&mut self, old: &str, new: Option<&str>) -> Result<(), &'static str> {
        if let Some(name) = new {
            let name = name.trim();
            if name.is_empty() || name.chars().count() > 40 {
                return Err("Use 1–40 characters for the group name");
            }
            if name.eq_ignore_ascii_case("Ungrouped")
                || self
                    .groups
                    .iter()
                    .any(|g| g.name != old && g.name.to_lowercase() == name.to_lowercase())
            {
                return Err("That group already exists");
            }
            if old.is_empty() {
                self.groups.insert(
                    self.groups.len() - 1,
                    Group {
                        name: name.into(),
                        ..Default::default()
                    },
                );
            } else if let Some(group) = self.groups.iter_mut().find(|g| g.name == old) {
                group.name = name.into();
            }
        } else if !old.is_empty()
            && let Some(index) = self.groups.iter().position(|g| g.name == old)
        {
            let removed = self.groups.remove(index);
            let ungrouped = self.groups.last_mut().unwrap();
            ungrouped.bots.extend(removed.bots);
            ungrouped.collapsed = false;
        }
        Ok(())
    }

    /// Slots are measured before removal, including when moving down inside a group.
    pub fn move_bot(&mut self, id: &str, target: &str, slot: usize) {
        let Some(dest) = self.groups.iter().position(|g| g.name == target) else {
            return;
        };
        let Some((source, pos)) = self
            .groups
            .iter()
            .enumerate()
            .find_map(|(i, g)| g.bots.iter().position(|b| b == id).map(|p| (i, p)))
        else {
            return;
        };
        let bot = self.groups[source].bots.remove(pos);
        let group = &mut self.groups[dest];
        let index = slot - usize::from(source == dest && pos < slot);
        group.bots.insert(index.min(group.bots.len()), bot);
        group.collapsed = false;
    }

    pub fn move_group(&mut self, name: &str, slot: usize) {
        if name.is_empty() {
            return;
        }
        let Some(index) = self.groups.iter().position(|g| g.name == name) else {
            return;
        };
        let group = self.groups.remove(index);
        let slot = slot - usize::from(index < slot);
        self.groups.insert(slot.min(self.groups.len() - 1), group);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn list() -> Sidebar {
        let mut list = Sidebar::default();
        list.sync(["a", "b", "c", "d"].into_iter(), &mut HashMap::new());
        list
    }

    #[test]
    fn reorder_in_both_directions_and_ignore_self_drop() {
        let mut s = list();
        s.move_bot("a", "", 3);
        assert_eq!(s.groups[0].bots, ["b", "c", "a", "d"]);
        s.move_bot("d", "", 1);
        s.move_bot("d", "", 2);
        s.move_bot("d", "", 1);
        assert_eq!(s.groups[0].bots, ["b", "d", "c", "a"]);
        s.move_bot("b", "", 4);
        s.move_bot("a", "", 0);
        assert_eq!(s.groups[0].bots, ["a", "d", "c", "b"]);
    }

    #[test]
    fn empty_groups_and_exact_positions_survive_reload() {
        let mut s = list();
        s.edit("", Some("Work")).unwrap();
        s.edit("", Some("Empty")).unwrap();
        s.move_bot("a", "Work", 0);
        s.move_bot("b", "Work", 1);
        s.groups[0].collapsed = true;
        s.move_bot("c", "Work", 1);
        assert!(!s.groups[0].collapsed);
        s.move_bot("c", "Work", 3);
        s.move_bot("b", "", 0);
        s.move_group("Work", 2);
        s.groups[0].collapsed = true;
        let mut s: Sidebar = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        s.sync(["c", "b", "a", "e", "d"].into_iter(), &mut HashMap::new());
        assert_eq!(s.groups[0].name, "Empty");
        assert!(s.groups[0].collapsed);
        assert_eq!(s.groups[1].bots, ["a", "c"]);
        assert_eq!(s.groups[2].bots, ["b", "d", "e"]);
        s.move_group("Work", 0);
        assert_eq!(s.groups[0].name, "Work");
    }

    #[test]
    fn rename_and_dissolve_keep_members_and_order() {
        let mut s = list();
        s.edit("", Some("One")).unwrap();
        s.edit("", Some("Two")).unwrap();
        s.move_bot("b", "One", 0);
        s.move_bot("a", "One", 1);
        assert!(s.edit("One", Some(" two ")).is_err());
        assert!(s.edit("One", Some(" ")).is_err());
        s.edit("One", Some(" Team ")).unwrap();
        assert_eq!(s.group_of("a").unwrap().name, "Team");
        s.edit("Team", None).unwrap();
        assert_eq!(s.groups[1].bots, ["c", "d", "b", "a"]);
        assert_eq!(s.groups[0].name, "Two");
    }
}
