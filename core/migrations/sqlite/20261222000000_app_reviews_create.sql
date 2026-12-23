-- Reviews, see src/app/reviews.rs: comments on lines of a project's
-- code, sent together to an agent of their own. An online table, which
-- no device holds, see docs/design/sync-modes.md. A review is a draft,
-- its comments still editable, until it is submitted: then it has an
-- agent, which answers each comment.
CREATE TABLE app_reviews (
  id TEXT PRIMARY KEY NOT NULL,
  project_id TEXT NOT NULL REFERENCES app_projects (id) ON DELETE CASCADE,
  user_id TEXT NOT NULL REFERENCES app_users (id) ON DELETE CASCADE,
  number INTEGER NOT NULL,
  note TEXT NOT NULL DEFAULT '',
  agent_id TEXT REFERENCES app_agents (id) ON DELETE SET NULL,
  submitted_at TEXT,
  inserted_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  version INTEGER NOT NULL DEFAULT 1,
  deleted_at TEXT
);

CREATE UNIQUE INDEX app_reviews_project_id_number ON app_reviews (project_id, number);
CREATE INDEX app_reviews_user_id ON app_reviews (user_id);
