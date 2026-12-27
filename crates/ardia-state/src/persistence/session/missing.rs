use super::{DAILY_BACKUP, MIGRATION_BACKUP, backups};
use crate::model::Millis;
use crate::persistence::DataDir;

pub(super) const LISTS_OF_CLOSED_PAGES: [&str; 5] = [
    "closedTabs",
    "closedWindows",
    "closedGroups",
    "deletedGroups",
    "cleanedTabs",
];

pub(crate) fn newest_copy_at(dir: &DataDir, now: Millis) -> Option<Millis> {
    let copies = backups(dir, &[DAILY_BACKUP, MIGRATION_BACKUP], now);
    let newest = copies.first().map(|copy| copy.at);
    newest.filter(|at| *at <= now)
}
