SET LOCAL search_path=agentdb,public;
-- Replayed events must not revive expired claims or extend them during an outage.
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
     AND lease_until > now() AND p_at >= now() - interval '5 minutes'
     AND lease_until < now() + interval '25 minutes';                    -- not on every event
  RETURN true;
END $$;

CREATE FUNCTION reopen_ticket() RETURNS trigger LANGUAGE plpgsql SET search_path=agentdb,public AS $$
BEGIN
 UPDATE tickets SET accepted_at=NULL WHERE id=NEW.ticket_id AND accepted_at IS NOT NULL;
 IF FOUND THEN
  UPDATE agents SET accepted_at=NULL,accepted_by=NULL
   WHERE session_id IN (SELECT id FROM sessions WHERE ticket_id=NEW.ticket_id);
 END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER task_reopens AFTER INSERT ON tasks FOR EACH ROW EXECUTE FUNCTION reopen_ticket();
CREATE TRIGGER criterion_reopens AFTER INSERT ON acceptance_criteria FOR EACH ROW EXECUTE FUNCTION reopen_ticket();
