-- Agents, see src/app/agents.rs: a coding agent (claude or codex) running
-- in a terminal in a project's worktree. An online table, which no
-- device holds, see docs/design/sync-modes.md. It keeps the ids that find
-- the agent's terminal and its own session again; its status and
-- messages are looked up, never stored. The terminals are on the
-- server's machine.
CREATE TABLE app_agents (
  id TEXT PRIMARY KEY NOT NULL,
  project_id TEXT NOT NULL REFERENCES app_projects (id) ON DELETE CASCADE,
  user_id TEXT NOT NULL REFERENCES app_users (id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  agent TEXT NOT NULL,
  terminal TEXT NOT NULL,
  terminal_session_id TEXT NOT NULL,
  terminal_block_id TEXT,
  agent_session_id TEXT,
  port INTEGER NOT NULL,
  inserted_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  version INTEGER NOT NULL DEFAULT 1,
  deleted_at TEXT
);

CREATE INDEX app_agents_project_id_inserted_at ON app_agents (project_id, inserted_at);
CREATE INDEX app_agents_user_id ON app_agents (user_id);
