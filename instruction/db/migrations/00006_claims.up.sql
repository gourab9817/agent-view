SET LOCAL search_path=agentdb,public;
-- A cursor may lock several eligible rows in its first batch. Serialize selection per ticket.
ALTER FUNCTION work(bigint,text,jsonb) RENAME TO run_work;
CREATE FUNCTION work(caller bigint,op text,b jsonb) RETURNS jsonb LANGUAGE plpgsql SET search_path=agentdb,public AS $$
BEGIN
 IF op IN ('task.claim','task.done','task.fail','task.park','result.add','version','draft.publish') THEN
  PERFORM pg_advisory_xact_lock(s.ticket_id) FROM agents a JOIN sessions s ON s.id=a.session_id WHERE a.short_no=caller;
 END IF;
 RETURN run_work(caller,op,b);
END $$;
