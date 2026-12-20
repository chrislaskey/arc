-- Projects, see src/app/projects.rs: one feature, a branch in a git
-- worktree of a repository, in a community. An online table, which no
-- device holds, see docs/design/sync-modes.md. It keeps `version`, for a
-- change made from a stale copy, and none of the other sync columns.
-- The paths are on the server's machine, where the worktree is made.
CREATE TABLE app_projects (
  id uuid PRIMARY KEY,
  community_id uuid NOT NULL REFERENCES app_communities (id) ON DELETE CASCADE,
  user_id uuid NOT NULL REFERENCES app_users (id) ON DELETE CASCADE,
  name text NOT NULL,
  repository_path text NOT NULL,
  branch text NOT NULL,
  base_branch text NOT NULL,
  worktree_path text NOT NULL,
  artifacts_directory text NOT NULL,
  status text NOT NULL,
  inserted_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  version bigint NOT NULL DEFAULT 1,
  deleted_at timestamptz
);

CREATE INDEX app_projects_community_id_inserted_at ON app_projects (community_id, inserted_at);
CREATE INDEX app_projects_user_id ON app_projects (user_id);
