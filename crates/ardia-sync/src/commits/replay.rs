use ardia_state::sync_engine::scope::note_saved_waits;

use super::*;

impl Live<'_> {
    pub(crate) fn every_state<'a>(
        &'a mut self,
        scopes: &'a mut Scopes,
    ) -> impl Iterator<Item = (&'a str, &'a mut ScopeState)> {
        let one = match self {
            Live::State(name, state) => Some((&**name, &mut **state)),
            Live::None | Live::Named(_) => None,
        };
        let all = scopes
            .iter_mut()
            .map(|(name, state)| (name.as_str(), state));
        all.chain(one)
    }
}

pub(super) fn note_saved(head: &Head, scopes: &mut Scopes, live: &mut Live<'_>) {
    note_saved_waits(&head.scopes, live.every_state(scopes));
}

pub fn replay_edits(base: &SyncDoc, mine: &SyncDoc, theirs: &SyncDoc) -> SyncDoc {
    let mut out = theirs.clone();
    merge_map(&base.types, &mine.types, &mut out.types);
    merge_links(base, mine, &mut out);
    merge_fields(&base.extra, &mine.extra, &mut out.extra);
    if mine.folder != base.folder {
        out.folder = mine.folder.clone();
    }
    if mine.setup_at != base.setup_at {
        out.setup_at = mine.setup_at;
    }
    out
}
