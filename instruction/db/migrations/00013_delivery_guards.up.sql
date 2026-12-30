SET LOCAL search_path=agentdb,public;

-- A card may be resumed by a different process. A previous worker's
-- exemptions and unsent approvals cannot follow the new process.
CREATE FUNCTION reset_review() RETURNS trigger LANGUAGE plpgsql SET search_path=agentdb,public AS $$
BEGIN
 UPDATE rules r SET decision='ask' FROM agents a
   WHERE a.session_id=NEW.id AND r.owner_no=a.short_no AND r.kind='checkout';
 UPDATE drafts d SET state='held',approved_by=NULL,approved_print=NULL,rule_id=NULL,
    delivery=NULL,go_ahead_via=NULL,decided_at=NULL FROM agents a
   WHERE a.session_id=NEW.id AND d.agent_id=a.id AND d.state='approved'
     AND NOT EXISTS(SELECT FROM publications WHERE draft_id=d.id);
 RETURN NEW;
END $$;
CREATE TRIGGER reset_review AFTER UPDATE OF pid,pid_started_at,ended_at ON sessions FOR EACH ROW
 WHEN (OLD.pid IS NOT NULL AND ((OLD.pid,OLD.pid_started_at) IS DISTINCT FROM (NEW.pid,NEW.pid_started_at)
   OR (OLD.ended_at IS NULL AND NEW.ended_at IS NOT NULL))) EXECUTE FUNCTION reset_review();

ALTER FUNCTION work(bigint,text,jsonb) RENAME TO work_before_delivery_guards;
CREATE FUNCTION work(caller bigint,op text,b jsonb) RETURNS jsonb LANGUAGE plpgsql SET search_path=agentdb,public AS $$
DECLARE d drafts; a agents; answer jsonb; changed int:=0;
BEGIN
 IF op='delivery.queue' AND caller IS NULL THEN
   -- No follow-up event means the agent may never have received the message.
   UPDATE drafts x SET delivery='uncertain' FROM agents g
    WHERE x.agent_id=g.id AND x.delivery='sent' AND x.go_ahead_via IN ('message','typed')
    AND x.delivery_at<now()-interval '10 seconds' AND (g.last_seen_at IS NULL OR g.last_seen_at<x.delivery_at)
    AND NOT EXISTS(SELECT FROM publications WHERE draft_id=x.id);
   GET DIAGNOSTICS changed=ROW_COUNT;
   answer:=work_before_delivery_guards(caller,op,b);
   RETURN answer||jsonb_build_object('changed',changed);
 END IF;
 IF caller IS NULL AND op='draft.copied' AND EXISTS(
   SELECT FROM drafts d1 JOIN agents g ON g.id=d1.agent_id JOIN agents g2 ON g2.session_id=g.session_id
    JOIN requests q ON q.agent_id=g2.id WHERE d1.id=(b->>'id')::bigint AND q.outcome IS NULL) THEN
   RETURN issue('waiting','Resolve the session question first.');
 END IF;
 IF caller IS NOT NULL AND op='draft.list' THEN
   RETURN jsonb_build_object('drafts',ARRAY(SELECT jsonb_build_object('id',x.id,'state',x.state,'action',x.action,
     'fingerprint',x.fingerprint,'note',x.note) FROM drafts x JOIN agents g ON x.agent_id=g.id
     JOIN sessions s ON g.session_id=s.id WHERE g.short_no=caller AND s.ended_at IS NULL ORDER BY x.id DESC LIMIT 5));
 END IF;
 IF caller IS NOT NULL AND op='hook.checkout' THEN
   SELECT * INTO a FROM agents WHERE short_no=caller FOR UPDATE;
   IF NOT FOUND THEN RETURN '{"decision":"deny"}'; END IF;
   IF b ? 'resume' THEN
     SELECT * INTO d FROM drafts WHERE id=(b->>'resume')::bigint AND agent_id=a.id AND hook_tool=b->>'tool'
       AND fingerprint=b->>'fingerprint' AND state='approved' FOR UPDATE;
     IF NOT FOUND OR EXISTS(SELECT FROM publications WHERE draft_id=d.id) THEN RETURN '{"decision":"deny"}'; END IF;
     IF (d.body,d.destination,d.code_version) IS DISTINCT FROM (b->>'body',b->>'destination',b->>'version') THEN
       UPDATE drafts SET body=b->>'body',destination=b->>'destination',code_version=b->>'version',delivery=NULL
        WHERE id=d.id;
       RETURN '{"decision":"deny"}';
     END IF;
   END IF;
   IF b->>'simple'='true' AND EXISTS(SELECT FROM drafts x WHERE x.agent_id=a.id AND x.action=b->>'action'
      AND x.hook_tool=b->>'tool' AND x.body=b->>'body' AND x.destination=b->>'destination'
      AND (x.state IN ('discarded','changes_requested') OR EXISTS(SELECT FROM publications WHERE draft_id=x.id))) THEN
     b:=b-'simple';
   END IF;
 END IF;
 IF caller IS NOT NULL AND op='draft.publish' THEN
   SELECT * INTO a FROM agents WHERE short_no=caller FOR UPDATE;
   IF EXISTS(SELECT FROM drafts x JOIN drafts prior ON x.fingerprint=prior.fingerprint AND x.agent_id=prior.agent_id
     JOIN publications p ON p.draft_id=prior.id WHERE x.agent_id=a.id AND x.id=(b->>'id')::bigint AND p.state IN ('started','unknown')) THEN
     RETURN issue('unresolved','Check the earlier publication before retrying.');
   END IF;
 END IF;
 RETURN work_before_delivery_guards(caller,op,b);
END $$;
