SET LOCAL search_path=agentdb,public;
CREATE FUNCTION work_hints(visible bigint[]) RETURNS SETOF jsonb LANGUAGE sql STABLE SET search_path=agentdb,public AS $$
 SELECT jsonb_build_object('no',a.short_no,'stop',
 (SELECT jsonb_build_object('task',task_id,'reason',reason,'needs',needs,'tried',tried)
    FROM stops WHERE agent_id=a.id AND resolved_at IS NULL ORDER BY id DESC LIMIT 1),
 'conflicts',ARRAY(SELECT DISTINCT 'Shared work with A'||other||' · '||coalesce(branch,path)
    FROM collisions WHERE no=a.short_no AND other=ANY(visible)))
 FROM agents a WHERE a.short_no=ANY(visible)
$$;

-- Centralize actor-only views and exclude cross-ticket reads.
ALTER FUNCTION work(bigint,text,jsonb) RENAME TO execute_work;
CREATE FUNCTION work(caller bigint,op text,b jsonb) RETURNS jsonb LANGUAGE plpgsql SET search_path=agentdb,public AS $$
DECLARE a agents; s sessions; payload jsonb; d drafts;
BEGIN
 IF caller IS NOT NULL THEN
  SELECT * INTO a FROM agents WHERE short_no=caller;
  SELECT * INTO s FROM sessions WHERE id=a.session_id AND ended_at IS NULL;
  IF s.id IS NULL THEN RETURN issue('unknown_agent','Session closed.'); END IF;
  IF op='gate' THEN
    PERFORM work_limits();
    RETURN jsonb_build_object('blocked',EXISTS(SELECT FROM tasks t JOIN chains c ON c.id=t.chain_id JOIN agents g ON g.id=t.claimed_by
      WHERE g.session_id=s.id AND c.state='stopped' AND t.state IN ('claimed','parked','failed')));
  END IF;
  IF op='draft.list' THEN
   RETURN jsonb_build_object('drafts',ARRAY(SELECT jsonb_build_object('id',id,'fingerprint',fingerprint,'state',state,'action',action)
     FROM drafts WHERE agent_id=a.id ORDER BY id DESC LIMIT 5));
  ELSIF op='task.list' THEN
   RETURN jsonb_build_object('tasks',ARRAY(SELECT jsonb_build_object('id',t.id,'title',t.title,'state',t.state,'role',t.role) FROM tasks t
     WHERE t.ticket_id=s.ticket_id ORDER BY t.id DESC LIMIT 10));
  ELSIF op='criterion.list' THEN
   RETURN jsonb_build_object('criteria',ARRAY(SELECT to_jsonb(k) FROM work_criteria k JOIN tickets t ON t.ticket_key=k.ticket WHERE t.id=s.ticket_id ORDER BY k.id));
  ELSIF op='result.list' THEN
   RETURN jsonb_build_object('results',ARRAY(SELECT jsonb_build_object('id','R'||id,'summary',left(summary,100),'outdated',outdated_at IS NOT NULL)
     FROM results WHERE ticket_id=s.ticket_id ORDER BY id DESC LIMIT 10));
  ELSIF op='draft.publish' THEN
   SELECT * INTO d FROM drafts WHERE agent_id=a.id AND id=(b->>'id')::bigint FOR UPDATE;
   IF d.code_version IS NOT NULL AND d.code_version IS DISTINCT FROM b->>'version' THEN
     IF b->>'version' IS NOT NULL AND NOT EXISTS(SELECT FROM publications WHERE draft_id=d.id AND state<>'failed') THEN
       UPDATE drafts SET code_version=b->>'version' WHERE id=d.id;
     END IF;
     RETURN issue('draft_changed','Code changed. Review again.');
   END IF;
   IF d.code_version IS NULL THEN b:=b-'version'; END IF;
  END IF;
 END IF;
 payload:=execute_work(caller,op,b);
 IF op='result.add' AND payload ? 'result' THEN
    UPDATE tickets SET accepted_at=NULL WHERE id=s.ticket_id AND EXISTS(SELECT FROM criteria_status WHERE ticket_id=s.ticket_id AND NOT met);
 END IF;
 RETURN payload;
END $$;

-- Record tool inventories only when a hook actually reports them.
CREATE FUNCTION note_inventory() RETURNS trigger LANGUAGE plpgsql SET search_path=agentdb,public AS $$
DECLARE k text; entry jsonb;
BEGIN
 FOREACH k IN ARRAY ARRAY['mcp','plugin','skill'] LOOP
  IF jsonb_typeof(NEW.payload->k)='array' THEN
   FOR entry IN SELECT jsonb_array_elements(NEW.payload->k) LOOP
    IF coalesce(entry->>'name',entry#>>'{}','')<>'' THEN
     INSERT INTO session_tools(session_id,kind,name,status)
      SELECT session_id,k,left(coalesce(entry->>'name',entry#>>'{}'),200),entry->>'status' FROM agents WHERE id=NEW.agent_id
      ON CONFLICT(session_id,kind,name) DO UPDATE SET status=excluded.status;
    END IF;
   END LOOP;
  END IF;
 END LOOP;
 RETURN NEW;
END $$;
CREATE TRIGGER inventory AFTER INSERT ON events FOR EACH ROW WHEN (NEW.type='session.started') EXECUTE FUNCTION note_inventory();
