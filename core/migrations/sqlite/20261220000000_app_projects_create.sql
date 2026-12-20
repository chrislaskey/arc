-- Projects, see src/app/projects.rs: one feature, a branch in a git
-- worktree of a repository, in a community. An online table, which no
-- device holds, see docs/design/sync-modes.md. It keeps `version`, for a
-- change made from a stale copy, and none of the other sync columns.
-- The paths are on the server's machine, where the worktree is made.
CREATE TABLE app_projects (
  id TEXT PRIMARY KEY NOT NULL,
  community_id TEXT NOT NULL REFERENCES app_communities (id) ON DELETE CASCADE,
  user_id TEXT NOT NULL REFERENCES app_users (id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  repository_path TEXT NOT NULL,
  branch TEXT NOT NULL,
  base_branch TEXT NOT NULL,
  worktree_path TEXT NOT NULL,
  artifacts_directory TEXT NOT NULL,
  status TEXT NOT NULL,
  inserted_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  version INTEGER NOT NULL DEFAULT 1,
  deleted_at TEXT
);

CREATE INDEX app_projects_community_id_inserted_at ON app_projects (community_id, inserted_at);
CREATE INDEX app_projects_user_id ON app_projects (user_id);
