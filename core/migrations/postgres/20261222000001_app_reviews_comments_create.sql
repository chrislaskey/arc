-- A review's comments, see src/app/reviews_comments.rs: one on a line,
-- or a range of lines, of a file the project changed. It keeps the
-- line's text and the commit it was written at, so it can follow its
-- line when the code changes. An online table, as reviews are.
CREATE TABLE app_reviews_comments (
  id uuid PRIMARY KEY,
  review_id uuid NOT NULL REFERENCES app_reviews (id) ON DELETE CASCADE,
  project_id uuid NOT NULL REFERENCES app_projects (id) ON DELETE CASCADE,
  user_id uuid NOT NULL REFERENCES app_users (id) ON DELETE CASCADE,
  path text NOT NULL,
  line integer NOT NULL,
  end_line integer NOT NULL,
  line_text text NOT NULL,
  commit_sha text NOT NULL,
  body text NOT NULL,
  resolved_at timestamptz,
  inserted_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  version bigint NOT NULL DEFAULT 1,
  deleted_at timestamptz
);

CREATE INDEX app_reviews_comments_review_id ON app_reviews_comments (review_id);
CREATE INDEX app_reviews_comments_project_id ON app_reviews_comments (project_id);
