-- Enforce process ownership even on a second SessionStart. Preserve the original event transaction.
SET LOCAL search_path=agentdb,public;
ALTER FUNCTION ingest(jsonb) RENAME TO apply_event;
CREATE FUNCTION ingest(e jsonb) RETURNS jsonb LANGUAGE plpgsql SET search_path=agentdb,public AS $$
DECLARE s sessions; result jsonb; server text;
BEGIN
 PERFORM pg_advisory_xact_lock(hashtext(e->>'brand'),hashtext(e->>'session'));
 SELECT * INTO s FROM sessions WHERE brand=e->>'brand' AND external_id=e->>'session' FOR UPDATE;
 IF s.pid IS NOT NULL AND e->>'type'<>'background'
    AND (s.pid,s.pid_started_at) IS DISTINCT FROM
        ((e->>'pid')::int,to_timestamp((e->>'birth')::double precision/1000000))
    AND (s.ended_at IS NULL OR e->>'type'<>'session.started') THEN
   RETURN '{"refused":true}';
 END IF;
 result := apply_event(e);
 IF result->>'no' IS NULL THEN RETURN result; END IF;
 IF s.id IS NULL THEN
   SELECT * INTO s FROM sessions WHERE brand=e->>'brand' AND external_id=e->>'session';
 END IF;
 IF e->>'tool' LIKE 'mcp\_\_%' THEN
   server := split_part(e->>'tool','__',2);
   IF server<>'' THEN
    INSERT INTO session_tools(session_id,kind,name) VALUES(s.id,'mcp',server) ON CONFLICT DO NOTHING;
   END IF;
 END IF;
 IF s.last_signal > to_timestamp((e->>'at')::double precision/1000) THEN RETURN result; END IF;
 IF e->>'type' IN ('session.ended','session.started') THEN
   UPDATE requests SET outcome='expired',answered_at=now(),answered_in='terminal'
    WHERE outcome IS NULL AND agent_id IN (SELECT id FROM agents WHERE session_id=s.id);
   IF e->>'type'='session.ended' THEN
    UPDATE agents SET execution='disconnected',stalled_reason='Parent session ended',execution_since=now()
     WHERE session_id=s.id AND parent_agent_id IS NOT NULL AND execution NOT IN ('finished','failed','stopped');
   END IF;
 END IF;
 RETURN result;
END $$;
