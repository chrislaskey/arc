-- What a person sent a review's agent after submitting it, see
-- src/app/reviews_messages.rs: a reply under a comment, or a message
-- about the whole review. It keeps the prompt Arc typed into the agent's
-- terminal, to find the agent's answer to it in the transcript. The
-- answers are read from the transcript, never stored. An online table,
-- as reviews are.
CREATE TABLE app_reviews_messages (
  id TEXT PRIMARY KEY NOT NULL,
  review_id TEXT NOT NULL REFERENCES app_reviews (id) ON DELETE CASCADE,
  comment_id TEXT REFERENCES app_reviews_comments (id) ON DELETE CASCADE,
  user_id TEXT NOT NULL REFERENCES app_users (id) ON DELETE CASCADE,
  body TEXT NOT NULL,
  prompt TEXT NOT NULL,
  inserted_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  version INTEGER NOT NULL DEFAULT 1,
  deleted_at TEXT
);

CREATE INDEX app_reviews_messages_review_id ON app_reviews_messages (review_id);
