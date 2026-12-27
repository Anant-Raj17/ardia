use super::super::pin_mirror::key_field;
use super::*;
use crate::pin_share::is_top_app;
use crate::tab_share::shares_tabs;

type Family = (ProfileId, String);

trait Keyed {
    fn family(&self) -> Family;
    fn is_first_holder(&self) -> bool;
}

impl Keyed for Tab {
    fn family(&self) -> Family {
        (self.profile_id.clone(), self.pin_key().to_owned())
    }

    fn is_first_holder(&self) -> bool {
        self.pin_key() == self.id.as_str()
    }
}

impl Keyed for TabGroup {
    fn family(&self) -> Family {
        (self.profile_id.clone(), self.pin_key().to_owned())
    }

    fn is_first_holder(&self) -> bool {
        self.pin_key() == self.id.as_str()
    }
}

struct Holder<T> {
    item: Arc<T>,
    pinned: bool,
    had_key: bool,
    in_other_profiles: bool,
}

fn families_of<T: Keyed>(
    items: impl Iterator<Item = Holder<T>>,
    asked: &HashSet<Family>,
) -> IndexMap<Family, Vec<Holder<T>>> {
    let mut families: IndexMap<Family, Vec<Holder<T>>> = IndexMap::new();
    for holder in items {
        let family = holder.item.family();
        if asked.contains(&family) {
            families.entry(family).or_default().push(holder);
        }
    }
    families.retain(|_, holders| holders.len() > 1);
    families
}

fn without_the_owner<T: Keyed>(holders: Vec<Holder<T>>, open_is_shared: bool) -> Vec<Vec<Arc<T>>> {
    let (pins, open): (Vec<_>, Vec<_>) = holders.into_iter().partition(|h| h.pinned);
    let mut entries = vec![pins];
    if open_is_shared {
        entries.push(open);
    } else {
        entries.extend(open.into_iter().map(|h| vec![h]));
    }
    entries.retain(|copies| !copies.is_empty());
    let rank = |copies: &Vec<Holder<T>>| {
        (
            copies.iter().any(|h| h.in_other_profiles),
            copies.iter().any(|h| h.had_key),
            copies.iter().any(|h| h.pinned),
            copies.iter().any(|h| h.item.is_first_holder()),
        )
    };
    let owner = (0..entries.len()).rev().max_by_key(|i| rank(&entries[*i]));
    if let Some(owner) = owner {
        entries.remove(owner);
    }
    let items = |copies: Vec<Holder<T>>| copies.into_iter().map(|h| h.item).collect();
    entries.into_iter().map(items).collect()
}

impl Tx<'_> {
    pub(in crate::actions) fn settle_keys(&mut self, prev: &BrowserState) {
        self.unshare_tabs(prev);
        self.keep_keys_apart(prev);
    }

    pub(in crate::actions) fn settle_pins_at_load(&mut self, empty: &BrowserState) {
        self.settle_pins(empty, &HashSet::new());
        self.keep_keys_apart(empty);
    }

    fn keep_keys_apart(&mut self, prev: &BrowserState) {
        let same_groups = Arc::ptr_eq(&self.s.groups, &prev.groups);
        if same_groups && Arc::ptr_eq(&self.s.tabs, &prev.tabs) {
            return;
        }
        if !same_groups {
            self.keep_group_keys_apart(prev);
        }
        self.keep_tab_keys_apart(prev, same_groups);
    }

    fn keep_group_keys_apart(&mut self, prev: &BrowserState) {
        let is_same = |was: &TabGroup, now: &TabGroup| was.family() == now.family();
        let was = |g: &TabGroup| prev.groups.get(&g.id).filter(|was| is_same(was, g));
        let asked: HashSet<Family> = self
            .s
            .groups
            .values()
            .filter(|g| was(g).is_none_or(|was| was.pinned != g.pinned))
            .map(|g| g.family())
            .collect();
        if asked.is_empty() {
            return;
        }
        let from_sync = crate::sync_writes::writing_from_sync();
        let holders = self.s.groups.values().map(|g| Holder {
            item: Arc::clone(g),
            pinned: g.pinned,
            had_key: !from_sync && was(g).is_some(),
            in_other_profiles: false,
        });
        let families = families_of(holders, &asked);
        for (family, holders) in families {
            for copies in without_the_owner(holders, shares_tabs(self.s)) {
                let taken = |id: &str| {
                    let mut others = self.s.groups.values();
                    others.any(|g| g.profile_id == family.0 && g.pin_key() == id)
                };
                let own = copies.iter().map(|g| g.id.as_str()).find(|id| !taken(id));
                let key = own.map_or_else(|| self.ids.group().to_string(), str::to_owned);
                for copy in &copies {
                    if let Some(g) = self.group_mut(&copy.id) {
                        g.pin_key = key_field(copy.id.as_str(), &key);
                    }
                }
            }
        }
    }

    fn keep_tab_keys_apart(&mut self, prev: &BrowserState, same_groups: bool) {
        let is_same = |was: &Tab, now: &Tab| {
            was.profile_id == now.profile_id && was.pin_key() == now.pin_key()
        };
        let was = |t: &Tab| prev.tabs.get(&t.id).filter(|was| is_same(was, t));
        let takes_part = |t: &Tab| match was(t) {
            Some(was) => was.pin.is_some() != t.pin.is_some(),
            None => t.pin_key.is_some() || prev.tabs.contains_key(&t.id),
        };
        let mut ids = crate::state::changed_tab_ids(&self.s.tabs, &prev.tabs);
        ids.retain(|id| self.s.tabs.get(id).is_some_and(|t| takes_part(t)));
        if ids.is_empty() && same_groups {
            return;
        }
        let members = groups::pinned_group_members(&self.s.groups);
        if !same_groups {
            let before = groups::pinned_group_members(&prev.groups);
            ids.extend(members.symmetric_difference(&before).cloned());
        }
        let asked: HashSet<Family> = ids
            .iter()
            .filter_map(|id| self.s.tabs.get(id))
            .map(|t| t.family())
            .collect();
        if asked.is_empty() {
            return;
        }
        let shares_top_apps = |t: &Tab| {
            let profile = self.s.profiles.get(&t.profile_id);
            is_top_app(t) && profile.is_some_and(|p| p.share_top_apps)
        };
        let from_sync = crate::sync_writes::writing_from_sync();
        let holders = self.s.tabs.values().map(|t| Holder {
            item: Arc::clone(t),
            pinned: t.pin.is_some() || members.contains(&t.id),
            had_key: !from_sync && was(t).is_some(),
            in_other_profiles: shares_top_apps(t),
        });
        let families = families_of(holders, &asked);
        for (family, holders) in families {
            for copies in without_the_owner(holders, shares_tabs(self.s)) {
                let taken = |id: &str| {
                    let mut others = self.s.tabs.values();
                    others.any(|t| t.profile_id == family.0 && t.pin_key() == id)
                };
                let own = copies.iter().map(|t| t.id.as_str()).find(|id| !taken(id));
                let key = own.map_or_else(|| self.ids.tab().to_string(), str::to_owned);
                for copy in &copies {
                    let _ = self.edit_tab(&copy.id, Topics::TABS, false, |t| {
                        t.pin_key = key_field(t.id.as_str(), &key);
                    });
                }
            }
        }
    }
}
