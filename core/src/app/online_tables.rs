//! The app's online tables: written through events, as every app table
//! is, but never synced, so no device holds them, see
//! `docs/design/sync-modes.md`. A push answers their events through
//! `sync::tables`: a table the app adds is listed here, see
//! `sync::event_table`.

use crate::app::{agents, comments, projects, reviews, reviews_comments, reviews_messages};
use crate::sync::event_table::EventTable;

/// Every online table.
pub fn list() -> &'static [&'static dyn EventTable] {
    &[
        &agents::Online,
        &comments::Online,
        &projects::Online,
        &reviews::Online,
        &reviews_comments::Online,
        &reviews_messages::Online,
    ]
}
