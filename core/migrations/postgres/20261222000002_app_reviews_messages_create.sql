-- What a person sent a review's agent after submitting it, see
-- src/app/reviews_messages.rs: a reply under a comment, or a message
-- about the whole review. It keeps the prompt Arc typed into the agent's
-- terminal, to find the agent's answer to it in the transcript. The
-- answers are read from the transcript, never stored. An online table,
-- as reviews are.
CREATE TABLE app_reviews_messages (
  id uuid PRIMARY KEY,
  review_id uuid NOT NULL REFERENCES app_reviews (id) ON DELETE CASCADE,
  comment_id uuid REFERENCES app_reviews_comments (id) ON DELETE CASCADE,
  user_id uuid NOT NULL REFERENCES app_users (id) ON DELETE CASCADE,
  body text NOT NULL,
  prompt text NOT NULL,
  inserted_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  version bigint NOT NULL DEFAULT 1,
  deleted_at timestamptz
);

CREATE INDEX app_reviews_messages_review_id ON app_reviews_messages (review_id);
