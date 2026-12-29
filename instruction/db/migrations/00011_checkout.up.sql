SET LOCAL search_path=agentdb,public;
ALTER TABLE drafts ADD COLUMN hook_tool text;
ALTER TABLE publications ADD COLUMN hook_call text;
CREATE UNIQUE INDEX one_hook_call ON publications(agent_id,hook_call) WHERE hook_call IS NOT NULL;

-- The service supplies the actor after checking the hook peer. Neither public
-- command surface can invoke this operation with a non-null actor.
ALTER FUNCTION work(bigint,text,jsonb) RENAME TO work_before_checkout;
CREATE FUNCTION work(caller bigint,op text,b jsonb) RETURNS jsonb LANGUAGE plpgsql SET search_path=agentdb,public AS $$
DECLARE a agents; d drafts; p publications; blocked jsonb:='{"decision":"deny"}';
BEGIN
 IF op IN ('draft.publish','draft.edit') AND EXISTS(
    SELECT FROM drafts WHERE id=(b->>'id')::bigint AND hook_tool IS NOT NULL)
 OR op='draft.receipt' AND EXISTS(
    SELECT FROM publications x JOIN drafts y ON y.id=x.draft_id
    WHERE x.id=(b->>'id')::bigint AND y.hook_tool IS NOT NULL) THEN
   RETURN issue('refused','Retry the original tool after approval.');
 END IF;
 IF op<>'hook.checkout' THEN RETURN work_before_checkout(caller,op,b); END IF;
 IF caller IS NULL OR nullif(b->>'body','') IS NULL OR nullif(b->>'tool','') IS NULL
    OR nullif(b->>'action','') IS NULL OR b->>'action'='denied' THEN RETURN blocked; END IF;
 SELECT * INTO a FROM agents WHERE short_no=caller FOR UPDATE;
 IF NOT FOUND OR (work_before_checkout(caller,'gate','{}')->>'blocked') IS DISTINCT FROM 'false'
    OR EXISTS(SELECT FROM publications WHERE agent_id=a.id AND hook_call=b->>'call') THEN
   RETURN blocked;
 END IF;
 SELECT * INTO d FROM drafts WHERE agent_id=a.id AND hook_tool=b->>'tool'
    AND action=b->>'action' AND destination=b->>'destination' AND body=b->>'body'
    AND state IN ('held','approved') ORDER BY id DESC LIMIT 1 FOR UPDATE;
 IF FOUND THEN
   SELECT * INTO p FROM publications WHERE draft_id=d.id ORDER BY id DESC LIMIT 1;
   IF p.state IN ('started','unknown') THEN RETURN blocked; END IF;
   IF p.id IS NOT NULL THEN
     -- Even a confirmed failure needs a new approval.
     d.id:=NULL;
   ELSIF d.code_version IS DISTINCT FROM b->>'version' THEN
     UPDATE drafts SET code_version=b->>'version' WHERE id=d.id RETURNING * INTO d;
   ELSIF d.state='approved' AND d.approved_print=d.fingerprint
     AND NOT EXISTS(SELECT FROM requests r JOIN agents g ON g.id=r.agent_id
                    WHERE g.session_id=a.session_id AND r.outcome IS NULL) THEN
     INSERT INTO publications(draft_id,agent_id,hook_call) VALUES(d.id,a.id,nullif(b->>'call','')) RETURNING * INTO p;
     RETURN jsonb_build_object('decision','release','publication',p.id);
   END IF;
 END IF;
 IF d.id IS NULL THEN
   INSERT INTO drafts(agent_id,hook_tool,action,destination,body,code_version)
   VALUES(a.id,b->>'tool',b->>'action',b->>'destination',b->>'body',b->>'version') RETURNING * INTO d;
 END IF;
 RETURN blocked||jsonb_build_object('id',d.id,'fingerprint',d.fingerprint);
END $$;

-- A missing or ambiguous receipt stays unresolved. Never infer success by time.
CREATE FUNCTION hook_receipt() RETURNS trigger LANGUAGE plpgsql SET search_path=agentdb,public AS $$
BEGIN
 UPDATE publications p SET state=CASE WHEN NEW.type='tool.finished' THEN 'published' ELSE 'unknown' END,
   finished_at=now(),external_ref=NEW.payload->>'tool_use_id'
 FROM drafts d WHERE d.id=p.draft_id AND d.hook_tool=NEW.payload->>'tool'
   AND p.agent_id=NEW.agent_id AND p.hook_call=NEW.payload->>'tool_use_id' AND p.state='started';
 RETURN NEW;
END $$;
CREATE TRIGGER hook_receipt AFTER INSERT ON events FOR EACH ROW
 WHEN (NEW.type IN ('tool.finished','tool.failed') AND NEW.payload->>'tool_use_id' IS NOT NULL)
 EXECUTE FUNCTION hook_receipt();
