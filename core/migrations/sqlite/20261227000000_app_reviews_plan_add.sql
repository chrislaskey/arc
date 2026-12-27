-- A review of a plan's files, see src/app/reviews.rs and
-- docs/suggestions/arc-plans.md: the plan's folder name, under plans/ in
-- the project's artifacts directory. None for a review of the code. Its
-- comments are on lines of the plan's files, by their path from the
-- plan's folder, with no commit.
ALTER TABLE app_reviews ADD COLUMN plan TEXT;
