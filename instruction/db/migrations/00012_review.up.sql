SET LOCAL search_path=agentdb,public;
ALTER TABLE drafts
 ADD COLUMN delivery text CHECK(delivery IN ('pending','sending','sent','manual','uncertain')),
 ADD COLUMN delivery_at timestamptz;
CREATE INDEX pending_delivery ON drafts(delivery_at) WHERE delivery IN ('pending','sending');

-- Keep evidence scoped to the reporting card. A later missed interception
-- supersedes a previous block, and an exemption never counts as a block.
CREATE TABLE checkout_evidence(
 agent_id uuid REFERENCES agents ON DELETE CASCADE,
 action text NOT NULL, level text NOT NULL CHECK(level IN ('blocked','seen')),
 checked_at timestamptz NOT NULL, PRIMARY KEY(agent_id,action)
);
CREATE FUNCTION checkout_seen() RETURNS trigger LANGUAGE plpgsql SET search_path=agentdb,public AS $$
BEGIN
 IF EXISTS(SELECT FROM publications WHERE agent_id=NEW.agent_id AND hook_call=NEW.payload->>'tool_use_id') THEN RETURN NEW; END IF;
 INSERT INTO checkout_evidence
 SELECT NEW.agent_id,x,'seen',NEW.occurred_at FROM jsonb_array_elements_text(NEW.payload->'observed') x
 ON CONFLICT(agent_id,action) DO UPDATE SET level='seen',checked_at=excluded.checked_at
 WHERE checkout_evidence.checked_at<excluded.checked_at;
 RETURN NEW;
END $$;
CREATE TRIGGER checkout_seen AFTER INSERT ON events FOR EACH ROW
 WHEN (NEW.type IN ('tool.finished','tool.failed') AND NEW.payload ? 'observed') EXECUTE FUNCTION checkout_seen();

ALTER FUNCTION work_page(bigint[],jsonb) RENAME TO page_before_review;
CREATE FUNCTION work_page(visible bigint[],q jsonb) RETURNS jsonb LANGUAGE sql STABLE SET search_path=agentdb,public AS $$
 SELECT page_before_review(visible,q)||jsonb_build_object(
  'exemptions',ARRAY(SELECT to_jsonb(r) FROM rules r WHERE kind='checkout' AND decision='allow' AND owner_no=ANY(visible)),
  'protection',ARRAY(SELECT jsonb_build_object('no',a.short_no,'brand',s.brand,'action',e.action,'level',e.level,'at',e.checked_at)
    FROM checkout_evidence e JOIN agents a ON e.agent_id=a.id JOIN sessions s ON s.id=a.session_id
    WHERE a.short_no=ANY(visible) AND s.ended_at IS NULL))
$$;

CREATE FUNCTION review_delivery(caller bigint,op text,b jsonb) RETURNS jsonb LANGUAGE plpgsql SET search_path=agentdb,public AS $$
DECLARE d drafts; a agents; s sessions;
BEGIN
 IF op='delivery.queue' AND caller IS NULL THEN
   -- A crash after claiming may have left a message on the wire. Never resend it.
   UPDATE drafts SET delivery='uncertain' WHERE delivery='sending' AND delivery_at<now()-interval '30 seconds';
   RETURN jsonb_build_object('items',ARRAY(
     SELECT jsonb_build_object('id',x.id,'no',g.short_no,'fingerprint',x.fingerprint,'cwd',y.cwd)
       FROM drafts x JOIN agents g ON g.id=x.agent_id JOIN sessions y ON y.id=g.session_id
       WHERE x.delivery='pending' AND x.delivery_at<=now() AND x.state IN ('approved','changes_requested')
       AND NOT EXISTS(SELECT FROM publications WHERE draft_id=x.id)
       AND NOT EXISTS(SELECT FROM requests r JOIN agents z ON z.id=r.agent_id WHERE z.session_id=y.id AND r.outcome IS NULL)
       ORDER BY x.delivery_at));
 END IF;
 SELECT * INTO a FROM agents WHERE short_no=caller FOR UPDATE;
 IF NOT FOUND THEN RETURN '{}'; END IF;
 SELECT * INTO s FROM sessions WHERE id=a.session_id;
 SELECT * INTO d FROM drafts WHERE id=(b->>'id')::bigint AND agent_id=a.id AND fingerprint=b->>'fingerprint' FOR UPDATE;
 IF NOT FOUND OR d.state NOT IN ('approved','changes_requested') OR EXISTS(SELECT FROM publications WHERE draft_id=d.id) THEN RETURN '{}'; END IF;
 IF op='delivery.claim' AND d.delivery='pending' AND d.delivery_at<=now()
    AND NOT EXISTS(SELECT FROM requests r JOIN agents g ON g.id=r.agent_id WHERE g.session_id=s.id AND r.outcome IS NULL) THEN
    UPDATE drafts SET delivery='sending',delivery_at=now() WHERE id=d.id;
    RETURN jsonb_build_object('id',d.id,'state',d.state,'session',s.id,'root',a.parent_agent_id IS NULL,
     'idle',a.execution IN ('finished','idle'),'active',s.ended_at IS NULL AND work(caller,'gate','{}')->>'blocked'='false');
 ELSIF op='delivery.finish' AND d.delivery='sending' AND b->>'via' IN ('message','typed','manual','uncertain') THEN
    UPDATE drafts SET delivery=CASE WHEN b->>'via' IN ('message','typed') THEN 'sent' ELSE b->>'via' END,
      go_ahead_via=CASE WHEN b->>'via' IN ('message','typed') THEN b->>'via' END,delivery_at=now() WHERE id=d.id;
    RETURN '{"ok":true}';
 END IF;
 RETURN '{}';
END $$;

ALTER FUNCTION work(bigint,text,jsonb) RENAME TO work_before_review;
CREATE FUNCTION work(caller bigint,op text,b jsonb) RETURNS jsonb LANGUAGE plpgsql SET search_path=agentdb,public AS $$
DECLARE a agents; d drafts; r rules; reply jsonb; item bigint; act text:=b->>'action'; blocked jsonb:='{"decision":"deny"}';
BEGIN
 IF op LIKE 'delivery.%' THEN RETURN review_delivery(caller,op,b); END IF;
 IF op IN ('draft.changes','draft.approve','exemption.add','exemption.remove','draft.copied','hook.wait') THEN
   item:=(b->>'id')::bigint;
 END IF;
 IF op='hook.wait' THEN
   SELECT x.* INTO d FROM drafts x JOIN agents g ON g.id=x.agent_id WHERE g.short_no=caller
     AND x.id=item AND x.fingerprint=b->>'fingerprint' AND NOT EXISTS(SELECT FROM publications WHERE draft_id=x.id);
   IF NOT FOUND THEN RETURN blocked; END IF;
   IF d.state='approved' AND EXISTS(SELECT FROM requests q JOIN agents g ON g.id=q.agent_id
      WHERE q.outcome IS NULL AND g.session_id=(SELECT session_id FROM agents WHERE id=d.agent_id)) THEN RETURN '{"state":"held"}'; END IF;
   RETURN jsonb_build_object('state',d.state,'note',d.note);
 END IF;
 IF caller IS NULL THEN
   IF op='exemption.add' THEN
     IF act IN ('jira.comment','jira.status','confluence.comment','confluence.page','slack.message','email.send',
       'github.pr_open','github.pr_comment','github.pr_review','github.pr_merge','git.commit','git.push','file.save_outside_project') THEN
       INSERT INTO rules(kind,action,decision,agent_name,owner_no)
       SELECT 'checkout',act,'allow','A'||g.short_no,g.short_no FROM agents g JOIN sessions s ON g.session_id=s.id
        WHERE g.short_no=item AND s.brand IN ('claude_code','codex') AND s.ended_at IS NULL
       ON CONFLICT(kind,action,agent_name,repository_id) DO UPDATE SET decision='allow' RETURNING * INTO r;
       IF FOUND THEN RETURN jsonb_build_object('id',r.id); END IF;
     END IF;
     RETURN issue('refused','Select one live agent and one known action.');
   ELSIF op='exemption.remove' THEN
     UPDATE rules SET decision='ask' WHERE kind='checkout' AND id=item AND decision='allow';
     IF FOUND THEN RETURN '{"ok":true}'; END IF;
     RETURN issue('refused','Rule is no longer active.');
   ELSIF op='draft.changes' THEN
     UPDATE drafts SET state='changes_requested',note=b->>'note',decided_at=now(),delivery='pending',delivery_at=now()
       WHERE id=item AND state='held' AND fingerprint=b->>'fingerprint' AND length(trim(b->>'note')) BETWEEN 1 AND 1000
       AND b->>'note' !~ '[[:cntrl:]]';
     IF FOUND THEN RETURN '{"ok":true}'; END IF;
     RETURN issue('refused','Use a short note for the current held revision.');
   ELSIF op='draft.copied' THEN
     UPDATE drafts SET go_ahead_via='copied',delivery='sent',delivery_at=now()
       WHERE id=item AND fingerprint=b->>'fingerprint' AND delivery='manual'
       AND NOT EXISTS(SELECT FROM publications WHERE draft_id=item);
     IF FOUND THEN RETURN '{"ok":true}'; END IF;
     RETURN issue('refused','Delivery is no longer pending.');
   ELSIF op='draft.approve' THEN
     reply:=work_before_review(caller,op,b);
     IF reply->>'ok'='true' THEN
       UPDATE drafts SET delivery='pending',delivery_at=now() WHERE id=item;
     END IF;
     RETURN reply;
   END IF;
 END IF;
 IF op<>'hook.checkout' OR caller IS NULL THEN RETURN work_before_review(caller,op,b); END IF;
 SELECT * INTO a FROM agents WHERE short_no=caller FOR UPDATE;
 IF NOT FOUND OR act IS NULL OR act='denied' THEN RETURN blocked; END IF;
 IF EXISTS(SELECT FROM publications p JOIN drafts x ON x.id=p.draft_id WHERE x.agent_id=a.id
     AND x.hook_tool IS NOT NULL AND p.state IN ('started','unknown')
     AND string_to_array(x.action,', ') && string_to_array(act,', ')) THEN
   PERFORM work_limits();
   RETURN blocked;
 END IF;
 IF b ? 'resume' AND NOT EXISTS(SELECT FROM drafts WHERE id=(b->>'resume')::bigint AND agent_id=a.id
   AND state='approved' AND fingerprint=b->>'fingerprint' AND hook_tool=b->>'tool'
   AND action=act AND destination=b->>'destination' AND body=b->>'body'
   AND code_version IS NOT DISTINCT FROM b->>'version') THEN RETURN blocked; END IF;
 -- Retire old approval even if the old input is later presented again.
 UPDATE drafts x SET state='discarded',approved_by=NULL,approved_print=NULL,delivery=NULL,rule_id=NULL
  WHERE x.agent_id=a.id AND x.hook_tool=b->>'tool' AND x.action=act AND x.state='approved'
    AND (x.body,x.destination) IS DISTINCT FROM (b->>'body',b->>'destination')
    AND NOT EXISTS(SELECT FROM publications WHERE draft_id=x.id);
 reply:=work_before_review(caller,op,b);
 IF reply ? 'id' THEN
   SELECT * INTO d FROM drafts WHERE id=(reply->>'id')::bigint FOR UPDATE;
   IF d.state='held' AND b->>'simple'='true' AND NOT b ? 'resume' AND nullif(b->>'call','') IS NOT NULL
      AND NOT EXISTS(SELECT FROM requests q JOIN agents g ON g.id=q.agent_id WHERE q.outcome IS NULL AND g.session_id=a.session_id) THEN
      SELECT * INTO r FROM rules WHERE kind='checkout' AND owner_no=caller AND action=act AND decision='allow' FOR UPDATE;
      IF FOUND THEN
        UPDATE drafts SET state='approved',approved_by='rule',approved_print=fingerprint,rule_id=r.id,decided_at=now()
          WHERE id=d.id;
        reply:=work_before_review(caller,op,b);
        IF reply->>'decision' IS DISTINCT FROM 'release' THEN RAISE EXCEPTION 'Exempt action failed closed'; END IF;
      END IF;
   END IF;
   IF reply ? 'id' THEN
     INSERT INTO checkout_evidence SELECT a.id,x,'blocked',now() FROM unnest(string_to_array(act,', ')) x
       ON CONFLICT(agent_id,action) DO UPDATE SET level='blocked',checked_at=excluded.checked_at;
   END IF;
 END IF;
 IF reply->>'decision'='release' THEN
   UPDATE drafts SET delivery='sent',go_ahead_via=CASE WHEN b ? 'resume' THEN 'in_time' ELSE go_ahead_via END
     WHERE id=(SELECT draft_id FROM publications WHERE id=(reply->>'publication')::bigint);
 END IF;
 RETURN reply;
END $$;
