-- The only correct copy of the schema. Never edit this file after step 2:
-- add 00002_...up.sql and .down.sql instead. See docs/database.md.
CREATE SCHEMA agentdb;
SET LOCAL search_path = agentdb, public;

-- What an agent is doing. What it needs from you is never stored here: the
-- "board" view works that out from open requests and held drafts.
CREATE TYPE execution_state AS ENUM ('queued','working','waiting','idle',
  'finished','failed','stopped','disconnected','unknown');

-- 1. WHAT THE WORK IS ------------------------------------------------------

CREATE TABLE repositories (
  id    bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  path  text NOT NULL UNIQUE,          -- folder on this Mac
  name  text NOT NULL
);

CREATE TABLE tickets (
  id          bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  ticket_key  text UNIQUE,             -- 'ABC-123' as text; NULL for research work
  title       text,
  created_at  timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE acceptance_criteria (
  id         bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  ticket_id  bigint NOT NULL REFERENCES tickets,
  position   int  NOT NULL,
  body       text NOT NULL,
  UNIQUE (ticket_id, position)         -- met or not: see the criteria_status view
);

CREATE TABLE code_versions (           -- the newest code seen on each branch
  repository_id  bigint NOT NULL REFERENCES repositories,
  branch         text NOT NULL,
  code_version   text NOT NULL,        -- commit, plus a fingerprint of uncommitted edits
  seen_at        timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (repository_id, branch)
);

CREATE TABLE excluded_paths (          -- folders the board must ignore
  path      text PRIMARY KEY,
  added_at  timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE sleeps (                  -- times this Mac was asleep; see record_sleep
  started_at  timestamptz PRIMARY KEY,
  ended_at    timestamptz NOT NULL,
  CHECK (ended_at > started_at)
);

CREATE TABLE settings (                -- quiet hours, grouping, alert times
  key    text PRIMARY KEY,
  value  jsonb NOT NULL
);

-- 2. WHO IS WORKING --------------------------------------------------------

CREATE TABLE agent_definitions (       -- your prebuilt agents
  id           bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  brand        text NOT NULL,          -- 'claude_code', 'codex', later others
  name         text NOT NULL,          -- 'backend-review'
  role         text,                   -- 'code', 'review', 'qa', 'research'
  source_path  text,
  UNIQUE (brand, name)
);

CREATE TABLE sessions (
  id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  brand          text NOT NULL,
  external_id    text NOT NULL,        -- the session id the agent reports
  repository_id  bigint REFERENCES repositories,
  ticket_id      bigint REFERENCES tickets,
  cwd            text NOT NULL,
  branch         text,
  model          text,
  kind           text NOT NULL DEFAULT 'terminal' CHECK (kind IN ('terminal','background')),
  background_id  text,                 -- for 'claude attach'; a background session has no window
  message_socket text,                 -- Claude Code's own message channel; its token is never stored
  terminal_app   text,                 -- 'Terminal' or 'Ghostty'
  terminal_ref   text,                 -- exact window, tab or pane
  tty            text,
  pid            int,
  pid_started_at timestamptz,          -- a reused process number is not the same session
  resumed_from   uuid REFERENCES sessions,
  started_at     timestamptz NOT NULL DEFAULT now(),
  ended_at       timestamptz,
  end_reason     text,
  UNIQUE (brand, external_id),
  CHECK (background_id IS NULL OR kind = 'background')
);

CREATE TABLE agents (                  -- one row per card
  id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  short_no         bigint GENERATED ALWAYS AS IDENTITY UNIQUE,  -- shown as A41
  session_id       uuid NOT NULL REFERENCES sessions,
  parent_agent_id  uuid REFERENCES agents,   -- NULL = the session's main agent
  external_id      text NOT NULL DEFAULT 'main',
  definition_id    bigint REFERENCES agent_definitions,         -- set if prebuilt
  criterion_id     bigint REFERENCES acceptance_criteria,
  name             text NOT NULL,
  execution        execution_state NOT NULL DEFAULT 'queued',
  execution_since  timestamptz NOT NULL DEFAULT now(),
  last_seen_at     timestamptz,
  stage            text CHECK (stage IN ('research','planning','coding','testing','review','writing')),
  current_action   text,
  stalled_reason   text,
  summary          text,                     -- its own final message
  transcript_path   text,                    -- the file the collector follows
  transcript_offset bigint NOT NULL DEFAULT 0,  -- how far it has read
  seen_at          timestamptz,              -- when you last opened its card
  accepted_at      timestamptz,              -- Done
  accepted_by      text CHECK (accepted_by IN ('you','rule')),
  CHECK ((accepted_at IS NULL) = (accepted_by IS NULL)),
  UNIQUE (session_id, external_id)
);
CREATE INDEX ON agents (execution, execution_since);
CREATE INDEX ON agents (parent_agent_id);

CREATE TABLE session_tools (           -- connected MCP servers, plugins, skills
  session_id  uuid NOT NULL REFERENCES sessions,
  kind        text NOT NULL CHECK (kind IN ('mcp','plugin','skill')),
  name        text NOT NULL,
  status      text,
  PRIMARY KEY (session_id, kind, name)
);

CREATE TABLE session_abilities (       -- what the board can really do, per session
  session_id  uuid NOT NULL REFERENCES sessions,
  ability     text NOT NULL CHECK (ability IN ('allow_deny','hold_draft','answer_question',
                'send_prompt','message_channel','open_terminal','save_context')),
  level       text NOT NULL DEFAULT 'untested' CHECK (level IN ('yes','no','untested')),
  checked_at  timestamptz,
  PRIMARY KEY (session_id, ability)    -- a button appears only for 'yes'
);

-- 3. WHAT HAPPENED ---------------------------------------------------------

CREATE TABLE events (                  -- added to, never changed
  id           bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  event_key    uuid NOT NULL UNIQUE,   -- made by the hook; a replay is ignored
  agent_id     uuid NOT NULL REFERENCES agents,
  type         text NOT NULL,
  payload      jsonb NOT NULL DEFAULT '{}',
  occurred_at  timestamptz NOT NULL,
  received_at  timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ON events (agent_id, occurred_at);

CREATE TABLE file_changes (            -- warns when two agents touch one file
  id             bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  agent_id       uuid NOT NULL REFERENCES agents,
  repository_id  bigint NOT NULL REFERENCES repositories,
  branch         text,
  path           text NOT NULL,
  changed_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ON file_changes (repository_id, path, changed_at);

CREATE TABLE token_usage (
  id             bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  agent_id       uuid NOT NULL REFERENCES agents,
  model          text NOT NULL,
  input_tokens   bigint NOT NULL DEFAULT 0,
  output_tokens  bigint NOT NULL DEFAULT 0,
  cached_tokens  bigint NOT NULL DEFAULT 0,
  recorded_at    timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ON token_usage (agent_id);

-- 4. WHAT WAITS FOR YOU ----------------------------------------------------

CREATE TABLE rules (                   -- standing rules you write
  id             bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  kind           text NOT NULL CHECK (kind IN ('permission','checkout')),
  action         text NOT NULL,        -- 'jira.comment', 'git.commit', 'shell:npm test'
  agent_name     text,                 -- NULL = every agent
  repository_id  bigint REFERENCES repositories,
  decision       text NOT NULL CHECK (decision IN ('allow','ask','deny')),
  UNIQUE NULLS NOT DISTINCT (kind, action, agent_name, repository_id)
);

CREATE TABLE requests (                -- Waiting for response
  id           bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  agent_id     uuid NOT NULL REFERENCES agents,
  kind         text NOT NULL CHECK (kind IN ('permission','question','plan','next_prompt')),
  tool_name    text,
  source       text NOT NULL DEFAULT 'signal' CHECK (source IN ('signal','text')),
                                       -- 'text' = found in the agent's last message
  detail       jsonb NOT NULL,         -- full command, folder, question
  asked_at     timestamptz NOT NULL DEFAULT now(),
  outcome      text CHECK (outcome IN ('allowed','denied','answered','expired','dismissed')),
  answered_in  text CHECK (answered_in IN ('board','terminal','rule')),
  rule_id      bigint REFERENCES rules,
  answer       jsonb,
  answered_at  timestamptz,
  CHECK ((outcome IS NULL) = (answered_at IS NULL))
);
CREATE INDEX ON requests (agent_id) WHERE outcome IS NULL;

CREATE TABLE action_protection (       -- how well checkout covers each outside action
  brand        text NOT NULL,
  action       text NOT NULL,
  level        text NOT NULL DEFAULT 'untested'
               CHECK (level IN ('blocked','seen','not_detected','untested')),
  verified_at  timestamptz,
  PRIMARY KEY (brand, action),
  CHECK (level = 'untested' OR verified_at IS NOT NULL)
);

-- A fingerprint of exactly what would be released, and where. For a commit or a
-- push it includes the code, so editing one file after approval cancels it.
CREATE FUNCTION draft_fingerprint(p_action text, p_destination text, p_body text, p_code text)
RETURNS text LANGUAGE sql IMMUTABLE AS $$
  SELECT encode(sha256(convert_to(jsonb_build_array(p_action, p_destination, p_body, p_code)::text, 'UTF8')), 'hex')
$$;

CREATE TABLE drafts (                  -- Waiting for checkout
  id             bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  agent_id       uuid NOT NULL REFERENCES agents,
  previous_id    bigint REFERENCES drafts,   -- the draft you sent back
  action         text NOT NULL,              -- 'jira.comment', 'git.commit'
  destination    text NOT NULL,              -- a ticket, a channel, or folder and branch
  body           text NOT NULL,              -- the exact text, or the exact git command
  code_version   text,                       -- git actions only: the code you were shown
  fingerprint    text NOT NULL,              -- always set by the trigger below
  state          text NOT NULL DEFAULT 'held'
                 CHECK (state IN ('held','approved','changes_requested','discarded')),
  approved_by    text CHECK (approved_by IN ('you','rule')),
  approved_print text,                       -- the exact content that was approved
  rule_id        bigint REFERENCES rules,
  note           text,
  go_ahead_via   text CHECK (go_ahead_via IN ('in_time','message','typed','copied')),
  created_at     timestamptz NOT NULL DEFAULT now(),
  decided_at     timestamptz,
  CHECK (action NOT LIKE 'git.%' OR code_version IS NOT NULL),
  -- nothing is approved without you, or a rule you wrote, for this exact content
  CHECK ((state = 'approved') = (approved_by IS NOT NULL)),
  CHECK (state <> 'approved' OR approved_print IS NOT DISTINCT FROM fingerprint),
  CHECK (approved_by IS DISTINCT FROM 'rule' OR rule_id IS NOT NULL)
);
CREATE INDEX ON drafts (agent_id);
CREATE INDEX ON drafts (created_at) WHERE state = 'held';

CREATE TABLE publications (            -- each try at releasing an approved draft
  id            bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  draft_id      bigint NOT NULL REFERENCES drafts,
  agent_id      uuid NOT NULL REFERENCES agents,
  state         text NOT NULL DEFAULT 'started'
                CHECK (state IN ('started','published','failed','unknown')),
  external_ref  text,                        -- link or id of what was posted
  error         text,
  started_at    timestamptz NOT NULL DEFAULT now(),
  finished_at   timestamptz
);
-- a new try is possible only after the last one is known to have failed
CREATE UNIQUE INDEX one_live_publication ON publications (draft_id) WHERE state <> 'failed';

-- Changing a draft cancels its approval; a draft being released cannot change.
CREATE FUNCTION guard_draft() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  NEW.fingerprint := agentdb.draft_fingerprint(NEW.action, NEW.destination, NEW.body, NEW.code_version);
  IF TG_OP = 'UPDATE' AND NEW.fingerprint <> OLD.fingerprint THEN
    IF EXISTS (SELECT 1 FROM agentdb.publications p WHERE p.draft_id = OLD.id AND p.state <> 'failed') THEN
      RAISE EXCEPTION 'draft % is already being released', OLD.id;
    END IF;
    IF OLD.state = 'approved' THEN
      NEW.state := 'held'; NEW.approved_by := NULL; NEW.approved_print := NULL;
      NEW.rule_id := NULL; NEW.decided_at := NULL; NEW.go_ahead_via := NULL;
    END IF;
  END IF;
  RETURN NEW;
END $$;
CREATE TRIGGER guard_draft BEFORE INSERT OR UPDATE ON drafts
  FOR EACH ROW EXECUTE FUNCTION guard_draft();

-- Only an approved draft can be released.
CREATE FUNCTION guard_publication() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  PERFORM 1 FROM agentdb.drafts WHERE id = NEW.draft_id AND state = 'approved' FOR UPDATE;
  IF NOT FOUND THEN RAISE EXCEPTION 'draft % is not approved', NEW.draft_id; END IF;
  RETURN NEW;
END $$;
CREATE TRIGGER guard_publication BEFORE INSERT ON publications
  FOR EACH ROW EXECUTE FUNCTION guard_publication();

-- 5. PARALLEL AND QUEUED WORK ----------------------------------------------

CREATE TABLE chains (                  -- one automatic run, with its limits
  id           bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  ticket_id    bigint REFERENCES tickets,
  state        text NOT NULL DEFAULT 'running'
               CHECK (state IN ('running','stopped','finished')),
  max_steps    int NOT NULL DEFAULT 5,
  max_agents   int NOT NULL DEFAULT 4,       -- working at the same time
  max_minutes  int NOT NULL DEFAULT 120,     -- time asleep is not counted
  slept        interval NOT NULL DEFAULT '0',
  started_at   timestamptz NOT NULL DEFAULT now(),
  stop_reason  text
);

CREATE TABLE tasks (
  id            bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  ticket_id     bigint REFERENCES tickets,
  criterion_id  bigint REFERENCES acceptance_criteria,
  created_by    uuid REFERENCES agents,     -- NULL = you
  role          text NOT NULL,              -- which kind of agent may take it
  title         text NOT NULL,
  instructions  text NOT NULL,
  needs         text[] NOT NULL DEFAULT '{}',   -- what the tasks it waits for must have left
  produces      text[] NOT NULL DEFAULT '{}',   -- what its own results must hold before 'done'
  priority      int  NOT NULL DEFAULT 0,
  state         text NOT NULL DEFAULT 'open'
                CHECK (state IN ('open','claimed','parked','done','failed','cancelled')),
  claimed_by    uuid REFERENCES agents,
  lease_until   timestamptz,                -- a lost agent's task is freed after this
  attempts      int NOT NULL DEFAULT 0,
  max_attempts  int NOT NULL DEFAULT 3,
  chain_id      bigint REFERENCES chains,   -- NULL = not part of an automatic run
  chain_step    int NOT NULL DEFAULT 1,
  handoff_key   text UNIQUE,                -- rule, ticket and step: a hand-off fires once
  created_at    timestamptz NOT NULL DEFAULT now(),
  finished_at   timestamptz,
  CHECK (state <> 'claimed' OR (claimed_by IS NOT NULL AND lease_until IS NOT NULL)),
  CHECK (needs    <@ '{summary,files,tests,code_version,verdict}'),
  CHECK (produces <@ '{summary,files,tests,code_version,verdict}')
);
CREATE INDEX ON tasks (role, priority DESC, id) WHERE state IN ('open','claimed');
CREATE INDEX ON tasks (claimed_by) WHERE state = 'claimed';

CREATE TABLE stops (                   -- an agent that gave up says why
  id           bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  agent_id     uuid NOT NULL REFERENCES agents,
  task_id      bigint REFERENCES tasks,
  reason       text NOT NULL CHECK (reason <> ''),   -- why it stopped
  needs        text NOT NULL CHECK (needs <> ''),    -- what it needs from you
  tried        text NOT NULL CHECK (tried <> ''),    -- what it already tried
  stopped_at   timestamptz NOT NULL DEFAULT now(),
  resolved_at  timestamptz
);
CREATE INDEX ON stops (agent_id) WHERE resolved_at IS NULL;

CREATE TABLE task_dependencies (       -- none = run side by side
  task_id     bigint NOT NULL REFERENCES tasks,
  waits_for   bigint NOT NULL REFERENCES tasks,
  PRIMARY KEY (task_id, waits_for),
  CHECK (task_id <> waits_for)
);
CREATE INDEX ON task_dependencies (waits_for);

-- Refuse tasks that would wait for each other in a circle.
CREATE FUNCTION guard_dependency() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  PERFORM pg_advisory_xact_lock(hashtext('agentdb.task_dependencies'));
  IF EXISTS (
    WITH RECURSIVE up(id) AS (
      SELECT NEW.waits_for
      UNION SELECT d.waits_for FROM agentdb.task_dependencies d JOIN up ON d.task_id = up.id)
    SELECT 1 FROM up WHERE id = NEW.task_id) THEN
    RAISE EXCEPTION 'task % and task % would wait for each other', NEW.task_id, NEW.waits_for;
  END IF;
  RETURN NEW;
END $$;
CREATE TRIGGER guard_dependency BEFORE INSERT OR UPDATE ON task_dependencies
  FOR EACH ROW EXECUTE FUNCTION guard_dependency();

CREATE TABLE results (                 -- the shared record
  id              bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  agent_id        uuid NOT NULL REFERENCES agents,
  task_id         bigint REFERENCES tasks,
  ticket_id       bigint REFERENCES tickets,
  criterion_id    bigint REFERENCES acceptance_criteria,
  verdict         text CHECK (verdict IN ('pass','fail','needs_changes','info')),
  repository_id   bigint REFERENCES repositories,
  branch          text,
  code_version    text,                -- the code this result is about
  outdated_at     timestamptz,         -- set when that code changes
  summary         text NOT NULL,
  files_changed   text[] NOT NULL DEFAULT '{}',
  tests           jsonb NOT NULL DEFAULT '[]',
  open_questions  text[] NOT NULL DEFAULT '{}',
  created_at      timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ON results (ticket_id, created_at);
CREATE INDEX ON results (task_id);
CREATE INDEX ON results (repository_id, branch) WHERE outdated_at IS NULL;

-- A result about older code is out of date from the start.
CREATE FUNCTION guard_result() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE v text;
BEGIN
  IF NEW.code_version IS NOT NULL THEN
    SELECT code_version INTO v FROM agentdb.code_versions
     WHERE repository_id = NEW.repository_id AND branch = NEW.branch FOR SHARE;
    IF v IS DISTINCT FROM NEW.code_version AND v IS NOT NULL THEN NEW.outdated_at := now(); END IF;
  END IF;
  RETURN NEW;
END $$;
CREATE TRIGGER guard_result BEFORE INSERT ON results
  FOR EACH ROW EXECUTE FUNCTION guard_result();

-- What a set of results holds, in the words used by tasks.needs and tasks.produces.
CREATE FUNCTION results_hold(p_tasks bigint[]) RETURNS text[] LANGUAGE sql STABLE AS $$
  SELECT array_remove(ARRAY[
           CASE WHEN bool_or(summary <> '')           THEN 'summary' END,
           CASE WHEN bool_or(files_changed <> '{}')   THEN 'files' END,
           CASE WHEN bool_or(tests <> '[]')           THEN 'tests' END,
           CASE WHEN bool_or(code_version IS NOT NULL) THEN 'code_version' END,
           CASE WHEN bool_or(verdict <> 'info')       THEN 'verdict' END], NULL)
    FROM agentdb.results WHERE task_id = ANY (p_tasks) AND outdated_at IS NULL
$$;

-- What a task is still waiting for, and what it still owes. Empty = nothing.
CREATE VIEW task_status AS
SELECT t.id AS task_id, t.state,
       ARRAY(SELECT unnest(t.needs)    EXCEPT SELECT unnest(agentdb.results_hold(
             ARRAY(SELECT d.waits_for FROM task_dependencies d WHERE d.task_id = t.id)))) AS missing_needs,
       ARRAY(SELECT unnest(t.produces) EXCEPT SELECT unnest(agentdb.results_hold(ARRAY[t.id]))) AS still_owes
  FROM tasks t;

CREATE TABLE handoff_rules (
  id           bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  ticket_id    bigint REFERENCES tickets,   -- NULL = every ticket
  when_role    text NOT NULL,               -- 'code': when all of these finish
  then_role    text NOT NULL,               -- 'qa': create a task for this one
  enabled      boolean NOT NULL DEFAULT true
);

-- 6. AGENTS TALKING --------------------------------------------------------

CREATE TABLE threads (
  id          bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  ticket_id   bigint REFERENCES tickets,
  subject     text NOT NULL,
  created_at  timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE messages (                -- information only, never a permission
  id          bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  thread_id   bigint NOT NULL REFERENCES threads,
  from_agent  uuid REFERENCES agents,       -- NULL = you
  reply_to    bigint REFERENCES messages,
  body        text NOT NULL CHECK (length(body) <= 4000),
  result_id   bigint REFERENCES results,    -- point to work, do not paste it
  sent_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ON messages (thread_id, id);

CREATE TABLE message_recipients (
  message_id    bigint NOT NULL REFERENCES messages,
  agent_id      uuid NOT NULL REFERENCES agents,
  delivered_at  timestamptz,
  read_at       timestamptz,
  PRIMARY KEY (message_id, agent_id)
);
CREATE INDEX ON message_recipients (agent_id) WHERE read_at IS NULL;

-- 7. SESSION AND AGENT CONTEXT ---------------------------------------------

CREATE TABLE transcript_entries (      -- every line once, never changed
  agent_id     uuid   NOT NULL REFERENCES agents,
  seq          bigint NOT NULL,             -- 1, 2, 3 ... within the agent
  kind         text   NOT NULL,             -- 'user','assistant','tool_call','tool_result','compact_summary'
  raw          text   NOT NULL,             -- the original line, secrets masked
  search_text  text,
  occurred_at  timestamptz NOT NULL,
  PRIMARY KEY (agent_id, seq)
);
CREATE INDEX transcript_search ON transcript_entries
  USING gin (to_tsvector('simple', left(coalesce(search_text,''), 100000)));

CREATE TABLE context_versions (        -- a numbered bookmark over those lines
  id              bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  agent_id        uuid NOT NULL REFERENCES agents,
  version_no      int  NOT NULL,            -- A41.v3 = agent 41, version 3
  reason          text NOT NULL CHECK (reason IN ('before_compaction','session_end','manual')),
  from_seq        bigint NOT NULL,
  to_seq          bigint NOT NULL,
  context_tokens  bigint,
  complete        boolean NOT NULL DEFAULT true,  -- false = part could not be saved
  label           text,
  created_at      timestamptz NOT NULL DEFAULT now(),
  UNIQUE (agent_id, version_no),
  FOREIGN KEY (agent_id, from_seq) REFERENCES transcript_entries (agent_id, seq),
  FOREIGN KEY (agent_id, to_seq)   REFERENCES transcript_entries (agent_id, seq),
  CHECK (from_seq <= to_seq)
);

-- 8. FUNCTIONS THE BOARD SERVICE CALLS -------------------------------------

-- Save one event and update the agent. A repeated event does nothing, and a late
-- one is stored without moving the agent backwards.
CREATE FUNCTION record_event(p_key uuid, p_agent uuid, p_type text, p_execution execution_state,
                             p_payload jsonb, p_at timestamptz) RETURNS boolean
LANGUAGE plpgsql AS $$
BEGIN
  INSERT INTO agentdb.events (event_key, agent_id, type, payload, occurred_at)
  VALUES (p_key, p_agent, p_type, p_payload, p_at) ON CONFLICT (event_key) DO NOTHING;
  IF NOT FOUND THEN RETURN false; END IF;
  UPDATE agentdb.agents SET last_seen_at = greatest(last_seen_at, p_at) WHERE id = p_agent;
  UPDATE agentdb.agents SET execution = p_execution, execution_since = p_at,
         accepted_at = CASE WHEN p_execution = 'working' THEN NULL ELSE accepted_at END,
         accepted_by = CASE WHEN p_execution = 'working' THEN NULL ELSE accepted_by END
   WHERE id = p_agent AND p_execution IS NOT NULL AND execution <> p_execution
     AND execution_since <= p_at;
  UPDATE agentdb.tasks SET lease_until = now() + interval '30 minutes'  -- still alive
   WHERE claimed_by = p_agent AND state = 'claimed'
     AND lease_until < now() + interval '25 minutes';                    -- not on every event
  RETURN true;
END $$;

-- Approve a draft only if it is still exactly what you were shown.
CREATE FUNCTION approve_draft(p_draft bigint, p_seen_fingerprint text) RETURNS boolean
LANGUAGE sql AS $$
  WITH u AS (UPDATE agentdb.drafts
                SET state = 'approved', approved_by = 'you', approved_print = fingerprint, decided_at = now()
              WHERE id = p_draft AND state = 'held' AND fingerprint = p_seen_fingerprint RETURNING 1)
  SELECT EXISTS (SELECT 1 FROM u);
$$;

-- Note new code on a branch. Results about the older code become out of date.
CREATE FUNCTION record_code_version(p_repo bigint, p_branch text, p_version text) RETURNS int
LANGUAGE plpgsql AS $$
DECLARE n int;
BEGIN
  INSERT INTO agentdb.code_versions (repository_id, branch, code_version)
  VALUES (p_repo, p_branch, p_version)
  ON CONFLICT (repository_id, branch) DO UPDATE SET code_version = EXCLUDED.code_version, seen_at = now();
  UPDATE agentdb.results SET outdated_at = now()
   WHERE repository_id = p_repo AND branch = p_branch AND outdated_at IS NULL
     AND code_version IS NOT NULL AND code_version <> p_version;
  GET DIAGNOSTICS n = ROW_COUNT;
  RETURN n;
END $$;

-- Give one free task to one agent, within the limits of its automatic run.
CREATE FUNCTION claim_task(p_agent uuid, p_role text, p_lease interval DEFAULT '30 minutes')
RETURNS SETOF agentdb.tasks LANGUAGE plpgsql AS $$
DECLARE v_task agentdb.tasks; v_chain agentdb.chains; v_full bigint[] := '{}';
BEGIN
  LOOP
    SELECT t.* INTO v_task FROM agentdb.tasks t
      LEFT JOIN agentdb.chains c ON c.id = t.chain_id
     WHERE t.role = p_role AND t.attempts < t.max_attempts
       AND (t.state = 'open' OR (t.state = 'claimed' AND t.lease_until < now()))
       AND (t.chain_id IS NULL OR (c.state = 'running' AND t.chain_step <= c.max_steps
            AND now() < c.started_at + make_interval(mins => c.max_minutes) + c.slept
            AND NOT t.chain_id = ANY (v_full)))
       AND NOT EXISTS (SELECT 1 FROM agentdb.task_dependencies d
                         JOIN agentdb.tasks w ON w.id = d.waits_for
                        WHERE d.task_id = t.id AND w.state <> 'done')
       AND (t.needs = '{}' OR (SELECT s.missing_needs FROM agentdb.task_status s WHERE s.task_id = t.id) = '{}')
     ORDER BY t.priority DESC, t.id
     LIMIT 1 FOR UPDATE OF t SKIP LOCKED;
    IF NOT FOUND THEN RETURN; END IF;
    IF v_task.chain_id IS NOT NULL THEN
      SELECT * INTO v_chain FROM agentdb.chains WHERE id = v_task.chain_id FOR UPDATE;
      IF v_chain.state <> 'running' OR v_chain.max_agents <= (
           SELECT count(*) FROM agentdb.tasks x WHERE x.chain_id = v_chain.id
              AND x.state = 'claimed' AND x.lease_until >= now()) THEN
        v_full := v_full || v_chain.id;
        CONTINUE;
      END IF;
    END IF;
    RETURN QUERY UPDATE agentdb.tasks SET state = 'claimed', claimed_by = p_agent,
           lease_until = now() + p_lease, attempts = attempts + 1
     WHERE id = v_task.id RETURNING *;
    RETURN;
  END LOOP;
END $$;

-- Emergency stop: one run, or every run when no number is given.
CREATE FUNCTION stop_chains(p_chain bigint DEFAULT NULL, p_reason text DEFAULT 'stopped by you')
RETURNS bigint LANGUAGE sql AS $$
  WITH u AS (UPDATE agentdb.chains SET state = 'stopped', stop_reason = p_reason
              WHERE state = 'running' AND (p_chain IS NULL OR id = p_chain) RETURNING 1)
  SELECT count(*) FROM u;
$$;

-- Close a task. Only the agent holding it can, so a lost agent that comes back
-- cannot overwrite the work of the one that replaced it. A task is not done
-- until its results hold everything it promised.
CREATE FUNCTION finish_task(p_task bigint, p_agent uuid, p_ok boolean) RETURNS text
LANGUAGE plpgsql AS $$
DECLARE v_owes text[]; v_state text;
BEGIN
  IF p_ok THEN
    SELECT still_owes INTO v_owes FROM agentdb.task_status WHERE task_id = p_task;
    IF v_owes <> '{}' THEN
      RAISE EXCEPTION 'task % must still produce: %', p_task, array_to_string(v_owes, ', ');
    END IF;
  END IF;
  UPDATE agentdb.tasks
     SET state = CASE WHEN p_ok THEN 'done' WHEN attempts < max_attempts THEN 'open' ELSE 'failed' END,
         finished_at = CASE WHEN p_ok OR attempts >= max_attempts THEN now() END
   WHERE id = p_task AND claimed_by = p_agent AND state = 'claimed'
  RETURNING state INTO v_state;
  RETURN v_state;
END $$;

-- Give a task back to you, saying why. No agent takes it until you resume it.
CREATE FUNCTION park_task(p_task bigint, p_agent uuid, p_reason text, p_needs text, p_tried text)
RETURNS boolean LANGUAGE plpgsql AS $$
BEGIN
  UPDATE agentdb.tasks SET state = 'parked'
   WHERE id = p_task AND claimed_by = p_agent AND state = 'claimed';
  IF NOT FOUND THEN RETURN false; END IF;
  INSERT INTO agentdb.stops (agent_id, task_id, reason, needs, tried)
  VALUES (p_agent, p_task, p_reason, p_needs, p_tried);
  RETURN true;
END $$;

-- You dealt with it: the task can be taken again, with a fresh set of tries.
CREATE FUNCTION resume_task(p_task bigint) RETURNS boolean LANGUAGE plpgsql AS $$
BEGIN
  UPDATE agentdb.tasks SET state = 'open', claimed_by = NULL, lease_until = NULL, attempts = 0
   WHERE id = p_task AND state = 'parked';
  IF NOT FOUND THEN RETURN false; END IF;
  UPDATE agentdb.stops SET resolved_at = now() WHERE task_id = p_task AND resolved_at IS NULL;
  RETURN true;
END $$;

-- The Mac slept. Move every hold and run limit by the time asleep, so no task is
-- taken from an agent that was only asleep. Call it before allowing any claim.
-- Returns how many tasks were moved; the same sleep reported twice moves none.
CREATE FUNCTION record_sleep(p_from timestamptz, p_to timestamptz) RETURNS int
LANGUAGE plpgsql AS $$
DECLARE n int;
BEGIN
  INSERT INTO agentdb.sleeps VALUES (p_from, p_to) ON CONFLICT DO NOTHING;
  IF NOT FOUND THEN RETURN 0; END IF;
  UPDATE agentdb.chains SET slept = slept + (p_to - greatest(p_from, started_at))
   WHERE state = 'running' AND started_at < p_to;
  UPDATE agentdb.tasks SET lease_until = lease_until + (p_to - p_from)
   WHERE state = 'claimed' AND lease_until >= p_from;   -- already lost before the sleep: leave it
  GET DIAGNOSTICS n = ROW_COUNT;
  RETURN n;
END $$;

-- Bookmark the agent's current context as its next version.
CREATE FUNCTION save_context_version(p_agent uuid, p_reason text, p_tokens bigint DEFAULT NULL,
                                     p_complete boolean DEFAULT true)
RETURNS text LANGUAGE plpgsql AS $$
DECLARE v_no int; v_from bigint; v_to bigint; v_short bigint;
BEGIN
  SELECT short_no INTO v_short FROM agentdb.agents WHERE id = p_agent FOR UPDATE;
  SELECT max(seq) INTO v_to FROM agentdb.transcript_entries WHERE agent_id = p_agent;
  IF v_to IS NULL THEN RETURN NULL; END IF;
  -- the live context starts at the last compaction summary, or at line 1
  SELECT coalesce(max(seq), 1) INTO v_from FROM agentdb.transcript_entries
   WHERE agent_id = p_agent AND kind = 'compact_summary';
  SELECT coalesce(max(version_no), 0) + 1 INTO v_no
    FROM agentdb.context_versions WHERE agent_id = p_agent;
  INSERT INTO agentdb.context_versions (agent_id, version_no, reason, from_seq, to_seq,
                                        context_tokens, complete)
  VALUES (p_agent, v_no, p_reason, v_from, v_to, p_tokens, p_complete);
  RETURN format('A%s.v%s', v_short, v_no);
END $$;

-- 9. WHAT THE BOARD SHOWS --------------------------------------------------

-- Three separate facts per agent (what it is doing, its stage, what it needs
-- from you) and the column they add up to.
CREATE VIEW board AS
SELECT a.id AS agent_id, a.short_no, a.session_id, a.parent_agent_id, a.name,
       a.execution, a.stage, n.needs_you,
       -- finished, failed or stopped, and you have not opened it since
       a.accepted_at IS NULL AND a.execution IN ('finished','failed','stopped','disconnected')
         AND coalesce(a.seen_at < a.execution_since, true) AS not_seen,
       CASE
         WHEN 'answer' = ANY (n.needs_you)               THEN 'waiting_for_response'
         WHEN n.needs_you && '{checkout,publish_check}'  THEN 'waiting_for_checkout'
         WHEN a.accepted_at IS NOT NULL                  THEN 'done'
         WHEN a.execution IN ('failed','stopped','disconnected','unknown') THEN 'stalled'
         WHEN a.execution = 'idle'                       THEN 'waiting_for_response'
         WHEN a.execution = 'finished' AND a.parent_agent_id IS NOT NULL THEN 'done'
         WHEN a.execution = 'finished'                   THEN 'waiting_for_checkout'
         WHEN a.execution = 'working' AND a.stage = 'review' THEN 'in_review'
         WHEN a.execution = 'working'                    THEN 'working'
         ELSE 'queued'
       END AS board_column
  FROM agents a CROSS JOIN LATERAL (SELECT array_remove(ARRAY[
    CASE WHEN EXISTS (SELECT 1 FROM requests r WHERE r.agent_id = a.id AND r.outcome IS NULL)
           OR EXISTS (SELECT 1 FROM stops s WHERE s.agent_id = a.id AND s.resolved_at IS NULL)
         THEN 'answer' END,
    CASE WHEN EXISTS (SELECT 1 FROM drafts d WHERE d.agent_id = a.id AND d.state = 'held')
         THEN 'checkout' END,
    CASE WHEN EXISTS (SELECT 1 FROM drafts d CROSS JOIN LATERAL (
                        SELECT p.state FROM publications p WHERE p.draft_id = d.id ORDER BY p.id DESC LIMIT 1) l
                       WHERE d.agent_id = a.id AND d.state = 'approved' AND l.state IN ('failed','unknown'))
         THEN 'publish_check' END], NULL) AS needs_you) n;

-- A criterion is met only by a passing result about the current code.
CREATE VIEW criteria_status AS
SELECT c.id AS criterion_id, c.ticket_id, c.position, l.verdict, l.outdated_at IS NOT NULL AS outdated,
       coalesce(l.verdict = 'pass' AND l.outdated_at IS NULL, false) AS met
  FROM acceptance_criteria c LEFT JOIN LATERAL (
    SELECT r.verdict, r.outdated_at FROM results r
     WHERE r.criterion_id = c.id AND r.verdict <> 'info' ORDER BY r.id DESC LIMIT 1) l ON true;

-- 10. FIRST CHECKOUT RULES --------------------------------------------------

INSERT INTO rules (kind, action, decision) VALUES
  ('checkout','jira.comment','ask'),       ('checkout','confluence.comment','ask'),
  ('checkout','confluence.page','ask'),    ('checkout','github.pr_comment','ask'),
  ('checkout','github.pr_open','ask'),     ('checkout','slack.message','ask'),
  ('checkout','github.pr_review','ask'),   ('checkout','jira.status','ask'),
  ('checkout','email.send','ask'),
  ('checkout','file.save_outside_project','ask'),
  ('checkout','file.edit_in_project','allow'), ('checkout','test.run','allow'),
  ('checkout','research.read','allow'),    ('checkout','git.commit','ask'),
  ('checkout','git.push','ask'),           ('checkout','github.pr_merge','ask');
