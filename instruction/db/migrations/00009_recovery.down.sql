SET LOCAL search_path=agentdb,public;
DROP TRIGGER task_reopens ON tasks;
DROP TRIGGER criterion_reopens ON acceptance_criteria;
DROP FUNCTION reopen_ticket();
CREATE OR REPLACE FUNCTION record_event(p_key uuid, p_agent uuid, p_type text, p_execution execution_state,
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
