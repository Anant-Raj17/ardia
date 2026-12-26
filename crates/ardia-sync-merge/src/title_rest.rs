use crate::Millis;
use serde_json::Value;
use std::collections::HashMap;

pub const TITLE_REST_MS: Millis = 10 * 60_000;

#[derive(Clone, Debug, Default)]
pub struct TitleRest {
    titled_at: HashMap<String, Millis>,
    waits: bool,
}

fn tabs_of(list: &Value) -> impl Iterator<Item = (&str, Option<&Value>)> {
    let tabs = list.get("tabs").and_then(Value::as_array);
    tabs.into_iter().flatten().map(|tab| {
        let url = tab.get("u").and_then(Value::as_str);
        (url.unwrap_or_default(), tab.get("t"))
    })
}

fn new_titles(list: &Value, told: &Value) -> Option<Vec<String>> {
    let named = |list: &Value| (list.get("n").cloned(), tabs_of(list).count());
    if named(list) != named(told) {
        return None;
    }
    let mut changed = Vec::new();
    for ((url, title), (told_url, told_title)) in tabs_of(list).zip(tabs_of(told)) {
        if url != told_url {
            return None;
        }
        if title != told_title {
            changed.push(url.to_owned());
        }
    }
    Some(changed)
}

impl TitleRest {
    pub fn waits(&self) -> bool {
        self.waits
    }

    pub fn hold(&mut self, list: &mut Value, told: Option<&Value>, now: Millis) -> Vec<String> {
        self.titled_at
            .retain(|url, _| tabs_of(list).any(|(open, _)| open == url));
        self.waits = false;
        let Some((told, titles)) = told.and_then(|told| Some((told, new_titles(list, told)?)))
        else {
            return Vec::new();
        };
        let rests = |url: &String| {
            let at = self.titled_at.get(url).copied();
            at.is_some_and(|at| (at..at.saturating_add(TITLE_REST_MS)).contains(&now))
        };
        if !titles.is_empty() && titles.iter().all(rests) {
            self.waits = true;
            list.clone_from(told);
        }
        titles
    }

    pub fn sent(&mut self, titles: Vec<String>, now: Millis) {
        self.titled_at
            .extend(titles.into_iter().map(|url| (url, now)));
    }
}

#[cfg(test)]
#[path = "title_rest_tests.rs"]
mod tests;
