use super::{ClosedLists, HistoryKeys, MAX_CLOSED_TABS};
use crate::actions::same_address;
use crate::ids::ProfileId;
use crate::json;
use crate::tabs::Tab;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LeftHistory {
    pub profile_id: ProfileId,
    pub key: String,
}

impl LeftHistory {
    pub(crate) fn entry(left: &[Self]) -> Option<(String, Value)> {
        let rows = serde_json::to_value(left).ok()?;
        (!left.is_empty()).then(|| ("leftHistories".to_owned(), rows))
    }

    pub fn row_is_valid(row: &Value) -> bool {
        let filled = |name: &str| {
            let value = row.get(name);
            json::string(value) && value.and_then(Value::as_str) != Some("")
        };
        filled("profileId") && filled("key")
    }
}

impl ClosedLists {
    pub(crate) fn push_left_histories(&mut self, keys: HistoryKeys) {
        for (profile_id, key) in keys {
            let row = LeftHistory { profile_id, key };
            if !self.left_histories.contains(&row) {
                self.left_histories.push(row);
            }
        }
        let over = self.left_histories.len().saturating_sub(MAX_CLOSED_TABS);
        self.left_histories.drain(..over);
    }
}

pub(crate) fn left_its_page(closed: &ClosedLists, tab: &Tab) -> bool {
    if tab.page.has_page() || tab.page.pending_restore().is_some() {
        return false;
    }
    let mut newest = closed.tabs.iter().rev();
    let entry = newest.find(|entry| entry.tab_id.as_ref() == Some(&tab.id));
    entry.is_some_and(|entry| {
        entry.closed_at >= tab.last_active_at && !same_address(&entry.tab.url, &tab.url)
    })
}
