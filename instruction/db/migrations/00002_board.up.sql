-- Local board projection. Initial migration stays immutable.
SET LOCAL search_path = agentdb, public;
ALTER TABLE sessions ADD COLUMN last_signal timestamptz, ADD COLUMN ticket_manual boolean NOT NULL DEFAULT false;
ALTER TABLE agents ADD COLUMN origin text NOT NULL DEFAULT 'session';
ALTER TABLE requests ADD COLUMN due_at timestamptz, ADD COLUMN notified_at timestamptz;
CREATE UNIQUE INDEX active_request ON requests(agent_id) WHERE outcome IS NULL;

CREATE VIEW cards AS
SELECT a.short_no AS no, 'A'||a.short_no AS agent, a.name, a.origin, a.execution, a.stage,
       a.current_action AS action, a.summary, a.stalled_reason, a.last_seen_at,
       b.board_column AS "column", b.not_seen, b.needs_you,
       coalesce(q.asked_at,a.execution_since) AS since, 'A'||parent.short_no AS parent,
       s.id AS session_id,s.brand,s.kind,s.cwd,s.branch,s.model,s.terminal_app,
       t.ticket_key AS ticket, repo.name AS repo,
       ARRAY(SELECT 'A'||c.short_no FROM agents c WHERE c.parent_agent_id=a.id) AS children,
       coalesce((SELECT jsonb_agg(name ORDER BY name) FROM session_tools WHERE session_id=s.id),'[]') AS tools,
       CASE WHEN q.id IS NOT NULL THEN jsonb_build_object(
         'id',q.id,'kind',q.kind,'source',q.source,'tool',q.tool_name,
         'detail',q.detail,'asked_at',q.asked_at,'due_at',q.due_at) END AS request
FROM agents a JOIN sessions s ON s.id=a.session_id JOIN board b ON b.agent_id=a.id
LEFT JOIN agents parent ON parent.id=a.parent_agent_id
LEFT JOIN requests q ON q.agent_id=a.id AND q.outcome IS NULL
LEFT JOIN tickets t ON s.ticket_id=t.id LEFT JOIN repositories repo ON repo.id=s.repository_id;

CREATE FUNCTION ticket_for(k text) RETURNS bigint LANGUAGE plpgsql SET search_path=agentdb,public AS $$
DECLARE n bigint;
BEGIN
 IF k IS NULL OR k='' THEN RETURN NULL; END IF;
 INSERT INTO tickets(ticket_key) VALUES(k) ON CONFLICT(ticket_key) DO UPDATE SET ticket_key=excluded.ticket_key RETURNING id INTO n;
 RETURN n;
END $$;

-- One transaction owns event deduplication, agent state and requests.
CREATE FUNCTION ingest(e jsonb) RETURNS jsonb LANGUAGE plpgsql SET search_path=agentdb,public AS $$
DECLARE
 s sessions; a agents; root_id uuid; repo bigint; rid bigint;
 stamp timestamptz := to_timestamp((e->>'at')::double precision/1000);
 child text := coalesce(nullif(e->>'child',''),'main');
 state execution_state := (e->>'state')::execution_state;
 old boolean; key uuid := (e->>'event_key')::uuid;
BEGIN
 PERFORM pg_advisory_xact_lock(hashtext(e->>'brand'),hashtext(e->>'session'));
 IF EXISTS(SELECT 1 FROM events WHERE event_key=key) THEN RETURN '{}'; END IF;
 SELECT * INTO s FROM sessions WHERE brand=e->>'brand' AND external_id=e->>'session' FOR UPDATE;
 old := coalesce(s.last_signal>stamp,false);
 IF NOT old AND s.pid IS NOT NULL AND (s.pid,s.pid_started_at) IS DISTINCT FROM
    ((e->>'pid')::int,to_timestamp((e->>'birth')::double precision/1000000))
    AND s.ended_at IS NULL AND coalesce(e->>'type','') NOT IN ('session.started','background') THEN
   RETURN '{"refused":true}';
 END IF;
 IF e->>'repo' IS NOT NULL THEN
  INSERT INTO repositories(path,name) VALUES(e->>'repo_path',e->>'repo')
  ON CONFLICT(path) DO UPDATE SET name=excluded.name RETURNING id INTO repo;
 END IF;
 IF s.id IS NULL THEN
  INSERT INTO sessions(brand,external_id,cwd,started_at)
  VALUES(e->>'brand',e->>'session',e->>'cwd',stamp) RETURNING * INTO s;
 END IF;
 IF NOT old THEN
  UPDATE sessions SET cwd=coalesce(e->>'cwd',cwd),last_signal=stamp,
   repository_id=coalesce(repo,repository_id),
   ticket_id=CASE WHEN ticket_manual OR e->>'ticket' IS NULL THEN ticket_id ELSE ticket_for(e->>'ticket') END,
   branch=coalesce(e->>'branch',branch),model=coalesce(e->>'model',model),
   kind=CASE WHEN e->>'background' IS NOT NULL THEN 'background' ELSE kind END,
   background_id=coalesce(e->>'background',background_id),
   tty=coalesce(e->>'tty',tty),terminal_app=coalesce(e->>'term',terminal_app),
   pid=coalesce((e->>'pid')::int,pid),pid_started_at=coalesce(to_timestamp((e->>'birth')::double precision/1000000),pid_started_at),
   ended_at=CASE WHEN e->>'type'='session.ended' THEN stamp END,
   end_reason=e->>'reason' WHERE id=s.id;
 END IF;
 INSERT INTO agents(session_id,name,execution_since) VALUES(s.id,'Main session',stamp)
 ON CONFLICT(session_id,external_id) DO NOTHING;
 SELECT id INTO root_id FROM agents WHERE session_id=s.id AND external_id='main';
 IF child<>'main' THEN
  INSERT INTO agents(session_id,parent_agent_id,external_id,name,origin,execution_since)
   VALUES(s.id,root_id,child,coalesce(e->>'name','Subagent'),coalesce(e->>'origin','unknown'),stamp)
   ON CONFLICT(session_id,external_id) DO NOTHING;
 END IF;
 SELECT * INTO a FROM agents WHERE session_id=s.id AND external_id=child FOR UPDATE;
 old:=coalesce(a.last_seen_at>stamp,false);
 IF e->>'type'='session.ended' AND a.execution='finished' THEN state:=NULL; END IF;
 IF NOT record_event(key,a.id,e->>'type',CASE WHEN old THEN NULL ELSE state END,coalesce(e->'detail','{}'),stamp)
 THEN RETURN '{}'; END IF;
 IF NOT old THEN
  UPDATE agents SET current_action=e->>'action',summary=coalesce(e->>'summary',summary),
   stage=coalesce(e->>'stage',stage),stalled_reason=e->>'reason',
   transcript_path=coalesce(e->>'transcript_path',transcript_path),
   seen_at=CASE WHEN state IN ('finished','failed','stopped') THEN NULL ELSE seen_at END
   WHERE id=a.id;
  IF e->>'type' IN ('tool.finished','tool.failed','prompt.sent','turn.ended','session.ended','turn.interrupted','permission.asked','agent.finished','process.gone') THEN
   UPDATE requests SET outcome='answered',answered_in='terminal',answered_at=now()
    WHERE agent_id=a.id AND outcome IS NULL;
  END IF;
  IF e->>'request' IS NOT NULL THEN
   INSERT INTO requests(agent_id,kind,source,tool_name,detail,asked_at,due_at)
   VALUES(a.id,e->>'request',CASE WHEN e->>'request'='question' THEN 'text' ELSE 'signal' END,
   e->>'tool',e->'detail',stamp,to_timestamp((e->>'deadline')::double precision/1000)) RETURNING id INTO rid;
  END IF;
 END IF;
 RETURN jsonb_build_object('no',a.short_no,'request',rid,'offset',a.transcript_offset);
END $$;

CREATE FUNCTION save_lines(n bigint, prior bigint, lastbyte bigint, lines jsonb, why text, ok boolean)
RETURNS text LANGUAGE plpgsql SET search_path=agentdb,public AS $$
DECLARE aid uuid; base bigint;
BEGIN
 SELECT id INTO aid FROM agents WHERE short_no=n AND transcript_offset=prior FOR UPDATE;
 IF aid IS NULL THEN RETURN NULL; END IF;
 SELECT coalesce(max(seq),0) INTO base FROM transcript_entries WHERE agent_id=aid;
 INSERT INTO transcript_entries(agent_id,seq,kind,raw,occurred_at)
 SELECT aid,base+i,coalesce(item->>'type','unknown'),item::text,now()
 FROM jsonb_array_elements(lines) WITH ORDINALITY l(item,i);
 UPDATE agents SET transcript_offset=lastbyte WHERE id=aid;
 IF why IS NULL THEN RETURN NULL; END IF;
 RETURN save_context_version(aid,why,ok);
END $$;

CREATE FUNCTION delete_session(sid uuid) RETURNS boolean LANGUAGE plpgsql SET search_path=agentdb,public AS $$
DECLARE ids uuid[];
BEGIN
 PERFORM 1 FROM sessions WHERE id=sid FOR UPDATE;
 IF NOT FOUND THEN RETURN false; END IF;
 SELECT array_agg(id) INTO ids FROM agents WHERE session_id=sid;
 IF EXISTS(SELECT 1 FROM requests WHERE agent_id=ANY(ids) AND outcome IS NULL) THEN RETURN false; END IF;
 DELETE FROM context_versions WHERE agent_id=ANY(ids);
 DELETE FROM transcript_entries WHERE agent_id=ANY(ids);
 DELETE FROM requests WHERE agent_id=ANY(ids);
 DELETE FROM file_changes WHERE agent_id=ANY(ids);
 DELETE FROM token_usage WHERE agent_id=ANY(ids);
 DELETE FROM events WHERE agent_id=ANY(ids);
 DELETE FROM session_tools WHERE session_id=sid;
 DELETE FROM session_abilities WHERE session_id=sid;
 DELETE FROM agents WHERE session_id=sid;
 UPDATE sessions SET resumed_from=NULL WHERE resumed_from=sid;
 DELETE FROM sessions WHERE id=sid;
 RETURN true;
END $$;
