-- A review's comments, see src/app/reviews_comments.rs: one on a line,
-- or a range of lines, of a file the project changed. It keeps the
-- line's text and the commit it was written at, so it can follow its
-- line when the code changes. An online table, as reviews are.
CREATE TABLE app_reviews_comments (
  id TEXT PRIMARY KEY NOT NULL,
  review_id TEXT NOT NULL REFERENCES app_reviews (id) ON DELETE CASCADE,
  project_id TEXT NOT NULL REFERENCES app_projects (id) ON DELETE CASCADE,
  user_id TEXT NOT NULL REFERENCES app_users (id) ON DELETE CASCADE,
  path TEXT NOT NULL,
  line INTEGER NOT NULL,
  end_line INTEGER NOT NULL,
  line_text TEXT NOT NULL,
  commit_sha TEXT NOT NULL,
  body TEXT NOT NULL,
  resolved_at TEXT,
  inserted_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  version INTEGER NOT NULL DEFAULT 1,
  deleted_at TEXT
);

CREATE INDEX app_reviews_comments_review_id ON app_reviews_comments (review_id);
CREATE INDEX app_reviews_comments_project_id ON app_reviews_comments (project_id);
