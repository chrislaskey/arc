//! The app's own state the web server keeps while it is up, such as a
//! cache its routes share: one `ServerState`, made with `default()` when
//! the server starts, which a handler takes as `State<Arc<ServerState>>`.
//! Every app edits it to add its own; the template keeps none.

use crate::app::artifacts_links::ArtifactsLinks;
use crate::app::quick_agent::QuickAgentStarts;

/// What the app keeps on the server between requests.
#[derive(Debug, Default)]
pub struct ServerState {
    /// The links to projects' artifacts it has given.
    pub artifacts_links: ArtifactsLinks,
    /// Keeps the Quick Agent from starting twice at once.
    pub quick_agent_starts: QuickAgentStarts,
}
