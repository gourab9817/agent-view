SET LOCAL search_path=agentdb,public;
CREATE FUNCTION observe_work() RETURNS trigger LANGUAGE plpgsql SET search_path=agentdb,public AS $$
DECLARE s sessions; detail jsonb:=NEW.payload; f text; usage jsonb;
BEGIN
 SELECT y.* INTO s FROM sessions y JOIN agents a ON a.session_id=y.id WHERE a.id=NEW.agent_id;
 IF NEW.type='tool.finished' AND s.repository_id IS NOT NULL THEN
  FOR f IN SELECT jsonb_array_elements_text(detail->'paths') LOOP
   INSERT INTO file_changes(agent_id,repository_id,branch,path,changed_at)
    VALUES(NEW.agent_id,s.repository_id,s.branch,f,NEW.occurred_at);
  END LOOP;
 END IF;
 usage:=detail->'usage';
 IF usage IS NOT NULL AND jsonb_typeof(usage)='object' THEN
  INSERT INTO token_usage(agent_id,model,input_tokens,output_tokens,cached_tokens)
   VALUES(NEW.agent_id,coalesce(s.model,'unknown'),coalesce((usage->>'input')::bigint,0),
   coalesce((usage->>'output')::bigint,0),coalesce((usage->>'cached')::bigint,0));
 END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER observe_work AFTER INSERT ON events FOR EACH ROW EXECUTE FUNCTION observe_work();

CREATE VIEW collisions AS
 SELECT DISTINCT g.short_no no,h.short_no other,x.path,x.branch
 FROM file_changes x JOIN file_changes y ON y.repository_id=x.repository_id AND y.agent_id<>x.agent_id
 AND (x.path=y.path OR x.branch=y.branch)
 JOIN agents g ON g.id=x.agent_id AND g.execution='working'
 JOIN agents h ON h.id=y.agent_id AND h.execution='working'
 WHERE x.changed_at>now()-interval '30 minutes' AND y.changed_at>now()-interval '30 minutes';

CREATE VIEW activity AS
 SELECT g.short_no no,k.ticket_key ticket,r.name repo,g.name agent,y.occurred_at at,y.kind,y.body
 FROM agents g JOIN sessions s ON s.id=g.session_id LEFT JOIN tickets k ON k.id=s.ticket_id
 LEFT JOIN repositories r ON r.id=s.repository_id CROSS JOIN LATERAL (
  SELECT e.occurred_at,e.type kind,coalesce(nullif(e.payload->>'message',''),e.payload->>'tool',e.type) body FROM events e WHERE e.agent_id=g.id
  UNION ALL SELECT z.created_at,'result R'||z.id,z.summary FROM results z WHERE z.agent_id=g.id
  UNION ALL SELECT m.sent_at,'message',m.body FROM messages m WHERE m.from_agent=g.id
  UNION ALL SELECT v.created_at,'A'||g.short_no||'.v'||v.version_no,t.raw FROM context_versions v JOIN transcript_entries t ON t.agent_id=v.agent_id AND t.seq BETWEEN v.from_seq AND v.to_seq WHERE v.agent_id=g.id
 ) y;

CREATE FUNCTION work_page(visible bigint[],q jsonb) RETURNS jsonb LANGUAGE sql STABLE SET search_path=agentdb,public AS $$
 SELECT jsonb_build_object(
 'tasks',ARRAY(SELECT to_jsonb(t) FROM work_tasks t ORDER BY t.priority DESC,t.id),
 'criteria',ARRAY(SELECT to_jsonb(x) FROM work_criteria x ORDER BY id),
 'chains',ARRAY(SELECT to_jsonb(c)||jsonb_build_object('ticket',k.ticket_key) FROM chains c JOIN tickets k ON k.id=c.ticket_id ORDER BY c.id DESC),
 'tickets',ARRAY(SELECT jsonb_build_object('ticket',k.ticket_key,'accepted',k.accepted_at,'tokens',
   (SELECT coalesce(sum(u.input_tokens+u.output_tokens),0) FROM token_usage u JOIN agents a ON a.id=u.agent_id JOIN sessions s ON s.id=a.session_id WHERE s.ticket_id=k.id AND a.short_no=ANY(visible)))
   FROM tickets k WHERE k.ticket_key IS NOT NULL),
 'handoffs',ARRAY(SELECT to_jsonb(h)||jsonb_build_object('ticket',k.ticket_key) FROM handoff_rules h JOIN tickets k ON k.id=h.ticket_id),
 'rules',ARRAY(SELECT to_jsonb(z) FROM rules z WHERE kind='permission' AND owner_no=ANY(visible)),
 'conflicts',ARRAY(SELECT to_jsonb(x) FROM collisions x WHERE no=ANY(visible) AND other=ANY(visible)),
 'usage',ARRAY(SELECT jsonb_build_object('agent','A'||g.short_no,'input',sum(u.input_tokens),'output',sum(u.output_tokens),'cached',sum(u.cached_tokens))
    FROM token_usage u JOIN agents g ON g.id=u.agent_id WHERE g.short_no=ANY(visible) GROUP BY g.short_no),
 'results',ARRAY(SELECT to_jsonb(r)||jsonb_build_object('agent','A'||g.short_no,'ticket',k.ticket_key) FROM results r JOIN agents g ON g.id=r.agent_id JOIN tickets k ON k.id=r.ticket_id WHERE g.short_no=ANY(visible) ORDER BY r.id DESC LIMIT 200),
 'drafts',ARRAY(SELECT to_jsonb(d)||jsonb_build_object('agent','A'||g.short_no,'publication',p.id,'outcome',p.state,'link',p.external_ref) FROM drafts d JOIN agents g ON g.id=d.agent_id LEFT JOIN LATERAL(SELECT * FROM publications WHERE draft_id=d.id ORDER BY id DESC LIMIT 1)p ON true WHERE g.short_no=ANY(visible) ORDER BY d.id DESC LIMIT 200),
 'versions',ARRAY(SELECT 'A'||g.short_no||'.v'||v.version_no FROM context_versions v JOIN agents g ON g.id=v.agent_id WHERE g.short_no=ANY(visible) ORDER BY v.id DESC),
 'activity',ARRAY(SELECT to_jsonb(y)||jsonb_build_object('body',left(y.body,2000)) FROM activity y WHERE y.no=ANY(visible)
   AND y.at>=coalesce(nullif(q->>'since','')::timestamptz,'epoch') AND strpos(lower(concat_ws(' ',y.body,y.ticket,y.repo,y.agent,'A'||y.no,y.kind)),lower(coalesce(q->>'q','')))>0 ORDER BY y.at DESC LIMIT 100),
 'comparison',ARRAY(SELECT jsonb_build_object('version','A'||g.short_no||'.v'||v.version_no,'seq',x.seq,'body',x.raw) FROM context_versions v JOIN agents g ON g.id=v.agent_id JOIN transcript_entries x ON x.agent_id=g.id AND x.seq BETWEEN v.from_seq AND v.to_seq
   WHERE g.short_no=ANY(visible) AND 'A'||g.short_no||'.v'||v.version_no IN(q->>'left',q->>'right') ORDER BY v.id,x.seq LIMIT 2000)
 );
$$;
