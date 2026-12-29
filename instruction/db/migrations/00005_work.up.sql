-- The service supplies caller identity. Only the authenticated board may pass a null caller.
SET LOCAL search_path=agentdb,public;
ALTER TABLE tickets ADD COLUMN accepted_at timestamptz;
ALTER TABLE results ADD COLUMN pr_link text;
ALTER TABLE tasks ADD COLUMN released_by uuid REFERENCES agents;
CREATE INDEX work_queue ON tasks(ticket_id,role,state,priority DESC);
CREATE UNIQUE INDEX handoff_once ON handoff_rules(ticket_id,when_role,then_role);
CREATE FUNCTION issue(code text,msg text) RETURNS jsonb LANGUAGE sql IMMUTABLE AS $$
 SELECT jsonb_build_object('error',jsonb_build_object('code',code,'message',msg))
$$;

CREATE VIEW work_tasks AS
 SELECT t.id,k.ticket_key ticket,t.title,t.instructions,t.role,t.priority,t.state,t.chain_id,
 t.chain_step,t.attempts,t.max_attempts,t.lease_until,t.criterion_id,t.needs,t.produces,
 st.missing_needs,st.still_owes,'A'||a.short_no AS owner,
 ARRAY(SELECT coalesce('A'||w.short_no,'Task '||d.waits_for)||' · '||p.title
       FROM task_dependencies d JOIN tasks p ON p.id=d.waits_for LEFT JOIN agents w ON w.id=p.claimed_by
       WHERE d.task_id=t.id AND p.state<>'done') AS waiting,
 z.reason,z.needs AS help,z.tried
 FROM tasks t JOIN task_status st ON st.task_id=t.id JOIN tickets k ON k.id=t.ticket_id
 LEFT JOIN agents a ON a.id=t.claimed_by
 LEFT JOIN stops z ON z.task_id=t.id AND z.resolved_at IS NULL;

CREATE VIEW work_criteria AS
 SELECT c.id,c.body,k.ticket_key ticket,cs.met,cs.outdated,cs.verdict,
 ARRAY(SELECT DISTINCT 'A'||a.short_no FROM agents a WHERE EXISTS(
   SELECT 1 FROM tasks t WHERE t.claimed_by=a.id AND t.criterion_id=c.id)
   OR EXISTS(SELECT 1 FROM results r WHERE r.agent_id=a.id AND r.criterion_id=c.id)) agents
 FROM acceptance_criteria c JOIN criteria_status cs ON cs.criterion_id=c.id JOIN tickets k ON k.id=c.ticket_id;

CREATE FUNCTION work_limits() RETURNS int LANGUAGE plpgsql SET search_path=agentdb,public AS $$
DECLARE n int;
BEGIN
 UPDATE tasks SET state='failed',finished_at=now() WHERE state='claimed' AND lease_until<=now() AND attempts>=max_attempts;
 UPDATE chains c SET state='stopped',stop_reason=CASE WHEN now()>=started_at+make_interval(mins=>max_minutes)+slept
   THEN 'Time limit reached' ELSE 'Retry limit reached' END
 WHERE state='running' AND (now()>=started_at+make_interval(mins=>max_minutes)+slept
 OR EXISTS(SELECT 1 FROM tasks t WHERE t.chain_id=c.id AND t.state='failed' AND t.attempts>=t.max_attempts));
 GET DIAGNOSTICS n=ROW_COUNT;
 UPDATE publications SET state='unknown' WHERE state='started' AND started_at<now()-interval '2 minutes';
 RETURN n;
END $$;

-- A chain lock serializes completions. Check all siblings after acquiring it.
CREATE FUNCTION advance_run(t agentdb.tasks) RETURNS void LANGUAGE plpgsql SET search_path=agentdb,public AS $$
DECLARE c chains; h handoff_rules; next_id bigint;
BEGIN
 IF t.chain_id IS NULL THEN RETURN; END IF;
 SELECT * INTO c FROM chains WHERE id=t.chain_id FOR UPDATE;
 IF c.state<>'running' OR EXISTS(SELECT 1 FROM tasks p WHERE p.chain_id=c.id AND p.chain_step=t.chain_step
    AND p.role=t.role AND p.state<>'done') THEN RETURN; END IF;
 FOR h IN SELECT * FROM handoff_rules WHERE enabled AND ticket_id=t.ticket_id AND when_role=t.role LOOP
  IF t.chain_step>=c.max_steps THEN
    PERFORM stop_chains(c.id,'Step limit reached. Review the run.'); RETURN;
  END IF;
  INSERT INTO tasks(ticket_id,chain_id,chain_step,role,title,instructions,handoff_key)
  VALUES(t.ticket_id,c.id,t.chain_step+1,h.then_role,'Review '||t.role||' results','Read the linked results and report findings.',
    concat_ws('/',c.id,h.id,t.chain_step)) ON CONFLICT(handoff_key) DO NOTHING RETURNING id INTO next_id;
  IF next_id IS NOT NULL THEN
   INSERT INTO task_dependencies SELECT next_id,p.id FROM tasks p
    WHERE p.chain_id=c.id AND p.role=t.role AND p.chain_step=t.chain_step;
  END IF;
 END LOOP;
 IF NOT EXISTS(SELECT 1 FROM tasks WHERE chain_id=c.id AND state<>'done') THEN
   UPDATE chains SET state='finished' WHERE id=c.id;
 END IF;
END $$;

CREATE FUNCTION work(caller bigint,op text,b jsonb) RETURNS jsonb LANGUAGE plpgsql SET search_path=agentdb,public AS $$
DECLARE
 a agents; s sessions; t tasks; c chains; d drafts; tid bigint; rid bigint; target uuid;
 item bigint:=(b->>'id')::bigint; crit bigint:=(b->>'criterion')::bigint;
 run_id bigint:=(b->>'chain')::bigint; txt text:=nullif(trim(b->>'body'),'');
 role_name text:=nullif(trim(b->>'role'),''); code text:=nullif(b->>'version','');
 payload jsonb; owes text[]; done jsonb:='{"ok":true}'; denied jsonb:=issue('refused','Unavailable or no longer yours.');
BEGIN
 IF caller IS NOT NULL THEN
  SELECT * INTO a FROM agents WHERE short_no=caller FOR UPDATE;
  SELECT * INTO s FROM sessions WHERE id=a.session_id AND ended_at IS NULL;
  IF s.ticket_id IS NULL THEN RETURN issue('no_ticket','Link a ticket on the board first.'); END IF;
  tid:=s.ticket_id;
  IF op NOT IN ('status','criterion.add','task.add','task.claim','task.done','task.fail','task.park','result.add','result.get',
   'message.send','message.list','context.get','draft.add','draft.publish','draft.receipt','version','gate','rule.match','prompt.take') THEN RETURN denied; END IF;
 ELSE
  IF op NOT IN ('criterion.add','task.add','task.resume','chain.add','chain.stop','handoff.add','ticket.accept',
     'draft.edit','draft.approve','draft.discard','draft.resolve','rule.add','rule.delete','prompt.send') THEN RETURN denied; END IF;
  IF op IN ('criterion.add','task.add','chain.add','handoff.add','ticket.accept') THEN
   IF coalesce(b->>'ticket','') !~ '^[A-Z][A-Z0-9]{0,19}-[0-9]+$' THEN RETURN issue('ticket','Use a ticket such as ABC-123.'); END IF;
   tid:=ticket_for(b->>'ticket');
  END IF;
 END IF;
 IF crit IS NOT NULL AND NOT EXISTS(SELECT FROM acceptance_criteria WHERE ticket_id=tid AND id=crit) THEN RETURN denied; END IF;
 IF op='status' THEN
  RETURN jsonb_build_object('agent','A'||caller,'ticket',(SELECT ticket_key FROM tickets WHERE id=tid),
   'task',(SELECT id FROM tasks WHERE claimed_by=a.id AND state='claimed' AND lease_until>now() LIMIT 1),
   'messages',(SELECT count(*) FROM message_recipients WHERE agent_id=a.id AND read_at IS NULL));
 ELSIF op='criterion.add' AND txt IS NOT NULL THEN
  PERFORM 1 FROM tickets WHERE id=tid FOR UPDATE;
  INSERT INTO acceptance_criteria(ticket_id,position,body) SELECT tid,coalesce(max(position),0)+1,txt FROM acceptance_criteria WHERE ticket_id=tid RETURNING id INTO rid;
  UPDATE tickets SET accepted_at=NULL WHERE id=tid;
  RETURN jsonb_build_object('criterion',rid);
 ELSIF op='ticket.accept' THEN
  IF NOT EXISTS(SELECT FROM work_criteria WHERE ticket=b->>'ticket') OR EXISTS(SELECT FROM work_criteria WHERE ticket=b->>'ticket' AND NOT met)
   OR EXISTS(SELECT FROM tasks WHERE ticket_id=tid AND state NOT IN ('done','cancelled'))
   OR EXISTS(SELECT FROM drafts x JOIN agents g ON g.id=x.agent_id JOIN sessions y ON y.id=g.session_id
     WHERE y.ticket_id=tid AND x.state IN ('held','approved') AND NOT EXISTS(SELECT FROM publications WHERE draft_id=x.id AND state='published')) THEN
   RETURN issue('unfinished','Resolve open work and verify every criterion first.'); END IF;
  UPDATE tickets SET accepted_at=now() WHERE id=tid;
  UPDATE agents SET accepted_by='you',accepted_at=now() WHERE session_id IN(SELECT id FROM sessions WHERE ticket_id=tid);
  RETURN done;
 ELSIF op='chain.add' THEN
  INSERT INTO chains(ticket_id,max_steps,max_agents,max_minutes) VALUES(tid,coalesce((b->>'steps')::int,5),coalesce((b->>'agents')::int,4),coalesce((b->>'minutes')::int,120)) RETURNING id INTO rid;
  RETURN jsonb_build_object('chain',rid);
 ELSIF op='chain.stop' THEN
  RETURN jsonb_build_object('stopped',stop_chains(item));
 ELSIF op='handoff.add' THEN
  INSERT INTO handoff_rules(ticket_id,when_role,then_role) VALUES(tid,b->>'from',b->>'to')
    ON CONFLICT(ticket_id,when_role,then_role) DO UPDATE SET enabled=coalesce((b->>'enabled')::boolean,true);
  RETURN done;
 ELSIF op='task.add' AND role_name IS NOT NULL AND nullif(trim(b->>'title'),'') IS NOT NULL THEN
  IF run_id IS NOT NULL AND NOT EXISTS(SELECT FROM chains WHERE id=run_id AND ticket_id=tid AND state='running' FOR UPDATE) THEN RETURN denied; END IF;
  IF caller IS NOT NULL AND (run_id IS NOT NULL OR EXISTS(SELECT FROM tasks WHERE claimed_by=a.id AND chain_id IS NOT NULL AND state='claimed')) THEN RETURN denied; END IF;
  INSERT INTO tasks(ticket_id,criterion_id,role,title,instructions,created_by,chain_id,priority,max_attempts,needs,produces)
   VALUES(tid,crit,role_name,b->>'title',coalesce(b->>'instructions',''),a.id,run_id,coalesce((b->>'priority')::int,0),
    coalesce((b->>'attempts')::int,3),ARRAY(SELECT jsonb_array_elements_text(b->'needs')),ARRAY(SELECT jsonb_array_elements_text(b->'produces'))) RETURNING id INTO rid;
  FOR item IN SELECT jsonb_array_elements_text(b->'waits')::bigint LOOP
   IF NOT EXISTS(SELECT FROM tasks WHERE id=item AND ticket_id=tid) THEN RAISE EXCEPTION 'wrong dependency'; END IF;
   INSERT INTO task_dependencies VALUES(rid,item);
  END LOOP;
  RETURN jsonb_build_object('task',rid);
 ELSIF op='task.resume' THEN
  IF resume_task(item) THEN RETURN done; END IF;
 ELSIF op='task.claim' AND role_name IS NOT NULL THEN
  PERFORM work_limits();
  IF EXISTS(SELECT FROM tasks WHERE claimed_by=a.id AND state='claimed' AND lease_until>now()) THEN RETURN issue('busy','Finish the current task first.'); END IF;
  FOR t IN SELECT x.* FROM tasks x JOIN task_status z ON z.task_id=x.id WHERE x.ticket_id=tid AND x.role=role_name AND x.attempts<x.max_attempts
   AND (x.state='open' OR (x.state='claimed' AND x.lease_until<now())) AND z.missing_needs='{}'
   AND NOT EXISTS(SELECT FROM task_dependencies l JOIN tasks p ON p.id=l.waits_for WHERE l.task_id=x.id AND p.state<>'done')
   ORDER BY x.priority DESC,x.id FOR UPDATE OF x SKIP LOCKED LOOP
   IF t.chain_id IS NOT NULL THEN
    SELECT * INTO c FROM chains WHERE id=t.chain_id FOR UPDATE;
    IF c.state<>'running' OR t.chain_step>c.max_steps OR (SELECT count(*) FROM tasks WHERE chain_id=c.id AND state='claimed' AND lease_until>now())>=c.max_agents THEN CONTINUE; END IF;
   END IF;
   UPDATE tasks SET state='claimed',claimed_by=a.id,attempts=attempts+1,lease_until=now()+interval '30 minutes' WHERE id=t.id;
   RETURN jsonb_build_object('task',t.id,'title',t.title,'instructions',t.instructions,'criterion',t.criterion_id,'must_leave',t.produces,
    'read',ARRAY(SELECT 'R'||r.id FROM task_dependencies l JOIN results r ON r.task_id=l.waits_for WHERE l.task_id=t.id AND r.outdated_at IS NULL));
  END LOOP;
  RETURN '{"task":null}';
 ELSIF op='gate' THEN
  PERFORM work_limits();
  RETURN jsonb_build_object('blocked',EXISTS(SELECT FROM tasks x JOIN chains y ON y.id=x.chain_id
    WHERE x.claimed_by=a.id AND y.state='stopped' AND x.state IN ('claimed','parked','failed')));
 ELSIF op IN ('task.done','task.fail','task.park','result.add','version') THEN
  SELECT * INTO t FROM tasks WHERE claimed_by=a.id AND state='claimed' AND lease_until>now() AND (item IS NULL OR id=item) FOR UPDATE;
  IF op<>'version' AND (item IS NOT NULL OR op LIKE 'task.%') AND t.id IS NULL THEN RETURN denied; END IF;
  IF t.chain_id IS NOT NULL AND op<>'version' THEN
   SELECT * INTO c FROM chains WHERE id=t.chain_id FOR UPDATE;
   IF c.state<>'running' THEN RETURN denied; END IF;
  END IF;
  IF op='task.park' THEN
   IF park_task(t.id,a.id,b->>'reason',b->>'needs',b->>'tried') THEN RETURN done; END IF;
  ELSIF op IN ('task.done','task.fail') THEN
   SELECT still_owes INTO owes FROM task_status WHERE task_id=t.id;
   IF op='task.done' AND cardinality(owes)>0 THEN RETURN issue('still_owes',array_to_string(owes,', ')); END IF;
   PERFORM finish_task(t.id,a.id,op='task.done');
   IF op='task.done' THEN PERFORM advance_run(t); ELSE PERFORM work_limits(); END IF;
   RETURN done;
  ELSE
   IF code IS NOT NULL AND s.repository_id IS NOT NULL AND s.branch IS NOT NULL THEN
    IF record_code_version(s.repository_id,s.branch,code)>0 THEN
     UPDATE tickets SET accepted_at=NULL WHERE id IN (SELECT ticket_id FROM results WHERE repository_id=s.repository_id AND branch=s.branch AND outdated_at IS NOT NULL);
     UPDATE agents SET accepted_at=NULL,accepted_by=NULL WHERE session_id IN(SELECT id FROM sessions WHERE repository_id=s.repository_id AND branch=s.branch);
    END IF;
   ELSIF op='version' OR b->>'verdict' IN ('pass','fail','needs_changes') THEN RETURN issue('no_version','A verified Git version is required.'); END IF;
   IF op='version' THEN RETURN done; END IF;
   IF nullif(trim(b->>'summary'),'') IS NULL THEN RETURN issue('summary','Provide a summary.'); END IF;
   INSERT INTO results(agent_id,task_id,ticket_id,criterion_id,verdict,repository_id,branch,code_version,summary,files_changed,tests,open_questions,pr_link)
   VALUES(a.id,t.id,tid,coalesce(crit,t.criterion_id),coalesce(b->>'verdict','info'),s.repository_id,s.branch,code,b->>'summary',
     ARRAY(SELECT jsonb_array_elements_text(b->'files')),coalesce(b->'tests','[]'),ARRAY(SELECT jsonb_array_elements_text(b->'questions')),b->>'pr') RETURNING id INTO rid;
   RETURN jsonb_build_object('result','R'||rid);
  END IF;
 ELSIF op='result.get' THEN
  SELECT to_jsonb(r)-'agent_id'||jsonb_build_object('agent','A'||g.short_no,'outdated',r.outdated_at IS NOT NULL) INTO payload FROM results r JOIN agents g ON g.id=r.agent_id WHERE r.id=item AND r.ticket_id=tid;
  RETURN coalesce(payload,denied);
 ELSIF op='message.send' AND txt IS NOT NULL THEN
  SELECT g.id INTO target FROM agents g JOIN sessions y ON y.id=g.session_id WHERE g.short_no=(b->>'to')::bigint AND y.ticket_id=tid;
  IF target IS NULL THEN RETURN denied; END IF;
  INSERT INTO threads(ticket_id,subject) VALUES(tid,'Agent message') RETURNING id INTO rid;
  INSERT INTO messages(thread_id,from_agent,body) VALUES(rid,a.id,txt) RETURNING id INTO rid;
  INSERT INTO message_recipients(message_id,agent_id) VALUES(rid,target);
  RETURN jsonb_build_object('message',rid);
 ELSIF op IN ('message.list','prompt.take') THEN
  IF op='prompt.take' AND EXISTS(SELECT FROM requests x JOIN agents g ON g.id=x.agent_id WHERE g.session_id=s.id AND x.outcome IS NULL) THEN RETURN denied; END IF;
  WITH inbox AS (UPDATE message_recipients x SET read_at=now(),delivered_at=now() FROM messages m JOIN threads u ON u.id=m.thread_id
    WHERE u.ticket_id=tid AND x.message_id=m.id AND x.agent_id=a.id AND x.read_at IS NULL AND (m.from_agent IS NULL)=(op='prompt.take')
    AND m.id=(SELECT min(mm.id) FROM messages mm JOIN message_recipients xx ON xx.message_id=mm.id JOIN threads uu ON uu.id=mm.thread_id WHERE uu.ticket_id=tid AND xx.agent_id=a.id AND xx.read_at IS NULL AND (mm.from_agent IS NULL)=(op='prompt.take'))
    RETURNING m.id,m.body,m.from_agent)
  SELECT jsonb_build_object('message',i.id,'body',i.body,'from','A'||g.short_no) INTO payload FROM inbox i LEFT JOIN agents g ON g.id=i.from_agent;
  RETURN coalesce(payload,'{"message":null}');
 ELSIF op='prompt.send' AND txt IS NOT NULL THEN
  SELECT g.id,y.ticket_id INTO target,tid FROM agents g JOIN sessions y ON y.id=g.session_id WHERE g.short_no=item AND y.ended_at IS NULL
   AND NOT EXISTS(SELECT FROM requests x JOIN agents h ON h.id=x.agent_id WHERE h.session_id=y.id AND x.outcome IS NULL);
  IF target IS NULL OR tid IS NULL THEN RETURN issue('question_open','Resolve requests and check the ticket first.'); END IF;
  INSERT INTO threads(ticket_id,subject) VALUES(tid,'Next prompt') RETURNING id INTO rid;
  INSERT INTO messages(thread_id,body) VALUES(rid,regexp_replace(txt,'[[:cntrl:]]','','g')) RETURNING id INTO rid;
  INSERT INTO message_recipients VALUES(rid,target,NULL,NULL); RETURN done;
 ELSIF op='context.get' THEN
  SELECT jsonb_build_object('text',left(string_agg(x.raw,E'\n' ORDER BY x.seq),least(32000,coalesce((b->>'limit')::int,1650)))) INTO payload
   FROM context_versions v JOIN agents g ON g.id=v.agent_id JOIN sessions y ON y.id=g.session_id
   JOIN transcript_entries x ON x.agent_id=g.id AND x.seq BETWEEN v.from_seq AND v.to_seq
   WHERE y.ticket_id=tid AND g.short_no=item AND v.version_no=(b->>'number')::int AND strpos(lower(x.raw),lower(coalesce(b->>'find','')))>0;
  RETURN payload;
 END IF;
 RETURN work_review(a,tid,op,b);
END $$;

ALTER TABLE tasks ADD CHECK(max_attempts BETWEEN 1 AND 100);
ALTER TABLE chains ADD CHECK(max_steps BETWEEN 1 AND 100 AND max_minutes BETWEEN 1 AND 10080 AND max_agents BETWEEN 1 AND 50);
ALTER TABLE rules ADD COLUMN owner_no bigint REFERENCES agents(short_no);
CREATE FUNCTION work_review(a agentdb.agents,tid bigint,op text,b jsonb) RETURNS jsonb LANGUAGE plpgsql SET search_path=agentdb,public AS $$
DECLARE d drafts; item bigint:=(b->>'id')::bigint; rid bigint; done jsonb:='{"ok":true}';
BEGIN
 IF op='rule.add' AND b->>'decision' IN ('allow','deny') AND b->>'action' LIKE 'shell:%' AND length(b->>'action')>6 THEN
  INSERT INTO rules(kind,action,decision,agent_name,owner_no) SELECT 'permission',b->>'action',b->>'decision','A'||short_no,short_no FROM agents WHERE short_no=item
  ON CONFLICT(kind,action,agent_name,repository_id) DO UPDATE SET decision=excluded.decision,owner_no=excluded.owner_no;
  IF FOUND THEN RETURN done; END IF;
 ELSIF op='rule.delete' THEN
  DELETE FROM rules WHERE kind='permission' AND owner_no IS NOT NULL AND id=item;
  IF FOUND THEN RETURN done; END IF;
 ELSIF op='rule.match' THEN
  UPDATE requests q SET outcome=CASE WHEN r.decision='allow' THEN 'allowed' ELSE 'denied' END,answered_at=now(),answered_in='rule',
    answer=jsonb_build_object('rule',r.id,'by','rule','where','board','decision',r.decision)
   FROM rules r WHERE q.id=item AND q.agent_id=a.id AND q.outcome IS NULL AND q.tool_name='Bash' AND q.kind='permission'
   AND r.kind='permission' AND r.owner_no=a.short_no AND r.action='shell:'||(q.detail#>>'{input,command}')
   AND r.decision IN ('allow','deny') AND q.detail::text NOT LIKE '%[masked]%' RETURNING r.id INTO rid;
  IF FOUND THEN
   INSERT INTO events(event_key,agent_id,type,payload,occurred_at) SELECT gen_random_uuid(),a.id,'request.'||outcome,answer,now() FROM requests WHERE id=item;
   UPDATE agents SET execution='working',execution_since=now() WHERE id=a.id;
   RETURN (SELECT answer FROM requests WHERE id=item);
  END IF;
  RETURN '{}';
 ELSIF op='draft.add' AND nullif(b->>'body','') IS NOT NULL AND nullif(b->>'destination','') IS NOT NULL THEN
  INSERT INTO drafts(agent_id,action,destination,body,code_version) VALUES(a.id,b->>'action',b->>'destination',b->>'body',b->>'version') RETURNING * INTO d;
 ELSIF op='draft.receipt' THEN
  UPDATE publications SET state='published',finished_at=now(),external_ref=b->>'link' WHERE id=item AND agent_id=a.id AND state='started' AND nullif(b->>'link','') IS NOT NULL;
  IF FOUND THEN RETURN done; END IF;
 ELSIF op='draft.resolve' AND b->>'state' IN ('published','failed') THEN
  UPDATE publications SET state=b->>'state',finished_at=now() WHERE id=item AND state='unknown';
  IF FOUND THEN RETURN done; END IF;
 ELSE
  SELECT * INTO d FROM drafts WHERE id=item AND fingerprint=b->>'fingerprint' FOR UPDATE;
  IF NOT FOUND THEN RETURN issue('draft_changed','Reload the draft before deciding.'); END IF;
  IF op='draft.edit' AND d.state='held' AND nullif(b->>'body','') IS NOT NULL THEN
   UPDATE drafts SET body=b->>'body' WHERE id=item RETURNING * INTO d;
  ELSIF op='draft.approve' AND approve_draft(item,d.fingerprint) THEN RETURN done;
  ELSIF op='draft.discard' AND d.state='held' THEN UPDATE drafts SET state='discarded',decided_at=now() WHERE id=item; RETURN done;
  ELSIF op='draft.publish' AND d.agent_id=a.id AND d.state='approved' AND d.approved_print=d.fingerprint
    AND d.code_version IS NOT DISTINCT FROM b->>'version'
    AND NOT EXISTS(SELECT FROM requests x JOIN agents g ON g.id=x.agent_id WHERE g.session_id=a.session_id AND x.outcome IS NULL)
    AND NOT EXISTS(SELECT FROM publications WHERE draft_id=item AND state<>'failed') THEN
   INSERT INTO publications(draft_id,agent_id) VALUES(item,a.id) RETURNING id INTO rid;
   RETURN jsonb_build_object('publication',rid,'body',d.body,'destination',d.destination,'action',d.action);
  ELSE RETURN issue('refused','Check draft state and outstanding requests.'); END IF;
 END IF;
 IF d.id IS NULL THEN RETURN issue('refused','Action unavailable.'); END IF;
 RETURN jsonb_build_object('id',d.id,'fingerprint',d.fingerprint);
END $$;
