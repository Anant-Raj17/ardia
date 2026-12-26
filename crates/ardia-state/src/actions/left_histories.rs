use super::*;
use crate::closed::{HistoryKeys, LeftHistory, drop_history_keys_in_use};

fn may_have_a_history(tab: &Tab) -> bool {
    let opened = tab.page.wake.is_some() || tab.last_active_at > tab.created_at;
    !tab.url.is_empty() && (opened || tab.page.has_page())
}

impl Tx<'_> {
    pub(super) fn pins_with_a_history(
        &self,
        window: &BrowserWindow,
        left: &[Arc<Tab>],
    ) -> Vec<Arc<Tab>> {
        if window.kind != WindowKind::Main {
            return Vec::new();
        }
        let tabs = window.tab_ids.iter().filter_map(|id| self.s.tabs.get(id));
        tabs.filter(|tab| self.s.in_pinned_container(tab.id.as_str()))
            .chain(left)
            .filter(|tab| !tab.profile_id.is_incognito() && may_have_a_history(tab))
            .cloned()
            .collect()
    }

    pub(super) fn keep_left_histories(&mut self, closed: &[Arc<Tab>]) {
        let mut keys: HistoryKeys = closed
            .iter()
            .map(|tab| (tab.profile_id.clone(), tab.history_key().to_string()))
            .filter(|(_, key)| !self.s.tabs.contains_key(key.as_str()))
            .collect();
        if keys.is_empty() {
            return;
        }
        drop_history_keys_in_use(self.s, &mut keys);
        if !keys.is_empty() {
            self.closed_mut().push_left_histories(keys);
        }
    }
    pub(super) fn clear_left_histories(&mut self, window: Option<&WindowId>) {
        let Some(w) = crate::closed::cleared_window(self.s, window) else {
            return;
        };
        let named = |row: &LeftHistory| self.s.lists_closed_in(w, Some(&row.profile_id), None);
        let rows = &self.s.closed.left_histories;
        let kept: Vec<LeftHistory> = rows.iter().filter(|row| !named(row)).cloned().collect();
        if kept.len() != rows.len() {
            self.closed_mut().left_histories = kept.into();
        }
    }
}
