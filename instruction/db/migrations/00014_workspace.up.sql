-- Conversations exist before an agent, a ticket or a repository does.
SET LOCAL search_path=agentdb,public;
CREATE TABLE conversations (
 id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
 title text NOT NULL CHECK(length(title) BETWEEN 1 AND 120),
 ticket text, agent bigint UNIQUE REFERENCES agents(short_no) ON DELETE RESTRICT,
 demo boolean NOT NULL DEFAULT false, pinned boolean NOT NULL DEFAULT false,
 archived boolean NOT NULL DEFAULT false, paused boolean NOT NULL DEFAULT false,
 seen bigint NOT NULL DEFAULT 0, updated timestamptz NOT NULL DEFAULT now(),
 CHECK (NOT demo OR agent IS NULL)
);
CREATE TABLE conversation_turns (
 id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
 thread bigint NOT NULL REFERENCES conversations, nonce uuid NOT NULL UNIQUE,
 body text NOT NULL CHECK(length(body) BETWEEN 1 AND 8000),
 instructions text, shortcut text, coding boolean NOT NULL DEFAULT false,
 state text NOT NULL CHECK(state IN ('queued','running','answered','interrupted','cancelled','failed','launched')),
 notice text, progress text, reply text, claimed_at timestamptz, write_root text,
 created timestamptz NOT NULL DEFAULT clock_timestamp(), finished timestamptz
);
CREATE INDEX conversation_history ON conversation_turns(thread,id DESC);
CREATE UNIQUE INDEX conversation_active ON conversation_turns(thread) WHERE state='running';
CREATE UNIQUE INDEX conversation_writer ON conversation_turns(write_root) WHERE state='running';
CREATE TABLE procedures (
 name text PRIMARY KEY CHECK(name ~ '^[a-z][a-z0-9 -]{0,39}$'),
 body text NOT NULL CHECK(length(body) BETWEEN 1 AND 3000),
 builtin boolean NOT NULL DEFAULT false
);
INSERT INTO procedures(name,body,builtin) VALUES
 ('backend review','Review the backend diff for correctness, data integrity, compatibility and test gaps. Cite file and line evidence. Return findings only. Do not edit or publish.',true),
 ('frontend review','Review the interface for correctness, accessibility, loading and error states. Cite the relevant changes. Do not edit or publish.',true),
 ('devops review','Review deployment order, permissions, observability, migrations and rollback. Report evidence and risks. Do not make changes.',true),
 ('security review','Review the supplied changes defensively for authorization, sensitive data handling and missing safeguards. Suggest fixes only.',true),
 ('architecture','Review the design, failure modes, dependencies, tradeoffs and migration path. Return a recommendation and unresolved questions. Do not change anything.',true),
 ('discover','Investigate with authorized read-only sources. Cite evidence, distinguish assumptions and say whether code changes are needed. Do not make changes.',true),
 ('plan','Prepare an implementation plan with dependencies, risks, tests and rollback. Wait for a separate instruction before editing.',true),
 ('support','Prepare a request only. Use authorized read-only references and cite them. Return a cURL or Postman draft with placeholders for host, credentials and private values. Flag unknowns. Never run the request or change anything.',true),
 ('code','Work in the assigned checkout. Confirm scope, implement and test. Report changes, evidence and open questions. Do not publish or deploy.',true);

CREATE FUNCTION pause_conversation() RETURNS trigger LANGUAGE plpgsql SET search_path=agentdb,public AS $$
DECLARE cid bigint;
BEGIN
 UPDATE conversations c SET paused=true,updated=now() FROM agents a
 WHERE a.session_id=NEW.id AND c.agent=a.short_no RETURNING c.id INTO cid;
 UPDATE conversation_turns SET state='interrupted',finished=now()
 WHERE thread=cid AND state='running';
 RETURN NEW;
END $$;
CREATE TRIGGER pause_conversation AFTER UPDATE ON sessions FOR EACH ROW
 WHEN (OLD.pid IS NOT NULL AND ((OLD.pid,OLD.pid_started_at,OLD.cwd,OLD.ticket_id,OLD.branch) IS DISTINCT FROM
 (NEW.pid,NEW.pid_started_at,NEW.cwd,NEW.ticket_id,NEW.branch) OR (OLD.ended_at IS NULL AND NEW.ended_at IS NOT NULL)))
 EXECUTE FUNCTION pause_conversation();

CREATE FUNCTION conversation_page(b jsonb) RETURNS jsonb LANGUAGE plpgsql SET search_path=agentdb,public AS $$
DECLARE cid bigint:=(b->>'thread')::bigint; sid uuid; visible bigint[]:=ARRAY(SELECT jsonb_array_elements_text(b->'visible')::bigint);
BEGIN
 IF cid IS NOT NULL THEN
   SELECT a.session_id INTO sid FROM conversations c LEFT JOIN agents a ON c.agent=a.short_no
    WHERE c.id=cid AND (c.agent IS NULL OR c.agent=ANY(visible));
   IF NOT FOUND THEN RETURN issue('missing','Session unavailable. Return to the workspace.'); END IF;
 END IF;
 RETURN jsonb_build_object(
  'sessions',ARRAY(SELECT to_jsonb(c)||jsonb_build_object('ticket',CASE WHEN c.agent IS NULL THEN c.ticket ELSE k.ticket_key END,
    'pending',p.pending,'running',coalesce(p.running,false),'unread',p.unread,'last',p.last_id,'latest',last_turn.state,'connected',s.ended_at IS NULL AND s.pid IS NOT NULL)
    FROM conversations c LEFT JOIN agents a ON a.short_no=c.agent LEFT JOIN sessions s ON s.id=a.session_id
    LEFT JOIN tickets k ON k.id=s.ticket_id
    CROSS JOIN LATERAL (SELECT count(*) FILTER(WHERE state='queued') pending,bool_or(state='running') running,
      count(*) FILTER(WHERE id>c.seen AND state IN ('answered','interrupted','failed')) unread,max(id) last_id
      FROM conversation_turns WHERE thread=c.id) p
    LEFT JOIN conversation_turns last_turn ON last_turn.id=p.last_id
    WHERE c.agent IS NULL OR c.agent=ANY(visible) ORDER BY c.pinned DESC,c.updated DESC,c.id DESC),
  'library',ARRAY(SELECT to_jsonb(p) FROM procedures p ORDER BY name),
  'turns',ARRAY(SELECT to_jsonb(t)-'nonce'-'write_root' FROM (
    SELECT * FROM conversation_turns WHERE thread=cid AND id<coalesce((b->>'before')::bigint,9223372036854775807)
    ORDER BY id DESC LIMIT 50) t ORDER BY id),
  'activity',ARRAY(SELECT jsonb_build_object('id',e.id,'agent',a.short_no,'at',e.occurred_at,'event',e.type,
      'tool',e.payload->>'tool','files',e.payload->'paths','message',left(e.payload->>'message',8000))
    FROM agents a JOIN events e ON e.agent_id=a.id WHERE a.session_id=sid AND a.short_no=ANY(visible)
    ORDER BY e.id DESC LIMIT 60));
END $$;

-- Agent operations always receive their actor from the peer-verified socket.
CREATE FUNCTION conversation_agent(actor bigint,op text,b jsonb) RETURNS jsonb LANGUAGE plpgsql SET search_path=agentdb,public AS $$
DECLARE c conversations; t conversation_turns; s sessions; root text; txt text:=nullif(btrim(b->>'body'),'');
BEGIN
 SELECT x.* INTO s FROM agents a JOIN sessions x ON x.id=a.session_id
 WHERE a.short_no=actor AND a.parent_agent_id IS NULL AND x.ended_at IS NULL AND x.pid IS NOT NULL
 AND x.brand IN ('claude_code','codex') FOR UPDATE OF x;
 IF NOT FOUND OR (b ? 'pid' AND (s.pid,(extract(epoch FROM s.pid_started_at)*1000000)::bigint) IS DISTINCT FROM
 ((b->>'pid')::int,(b->>'birth')::bigint)) THEN RETURN issue('unknown_agent','Session unavailable.'); END IF;
 SELECT * INTO c FROM conversations WHERE agent=actor AND NOT archived FOR UPDATE;
 IF NOT FOUND THEN RETURN issue('missing','No active conversation for this session.'); END IF;
 SELECT * INTO t FROM conversation_turns WHERE thread=c.id AND id=(b->>'id')::bigint FOR UPDATE;
 IF NOT FOUND THEN RETURN issue('missing','Turn unavailable.'); END IF;
 IF op IN ('chat.take','chat.wake') THEN
   IF c.paused OR t.state<>'queued' OR EXISTS(SELECT FROM conversation_turns
       WHERE thread=c.id AND (state='running' OR (state='queued' AND id<t.id))) THEN
     RETURN issue('busy','Check the queue and finish the current turn first.');
   END IF;
   IF EXISTS(SELECT FROM requests r JOIN agents a ON a.id=r.agent_id WHERE a.session_id=s.id AND r.outcome IS NULL)
     THEN RETURN issue('waiting','Resolve the open question first.'); END IF;
   IF op='chat.wake' THEN
     IF t.notice IS NOT NULL OR NOT EXISTS(SELECT FROM agents WHERE short_no=actor AND execution IN ('idle','finished','queued'))
       THEN RETURN issue('busy','No idle target.'); END IF;
     UPDATE conversation_turns SET notice='uncertain' WHERE id=t.id;
     RETURN jsonb_build_object('id',t.id,'session',s.id,'active',true,'root',true,'idle',true);
   END IF;
   IF t.coding THEN
     SELECT path INTO root FROM repositories WHERE id=s.repository_id;
     IF root IS NULL OR root IS DISTINCT FROM b->>'root' THEN RETURN issue('checkout','Verify the working tree before coding.'); END IF;
   END IF;
   UPDATE conversation_turns SET state='running',claimed_at=clock_timestamp(),write_root=root WHERE id=t.id;
   UPDATE conversations SET updated=now() WHERE id=c.id;
   RETURN jsonb_build_object('id',t.id,'ticket',coalesce((SELECT ticket_key FROM tickets WHERE id=s.ticket_id),''),
     'body',concat_ws(E'\n\n',t.instructions,t.body),'report','Use acb chat update, reply or fail with this id and --body. Only reply when finished.');
 END IF;
 IF t.state<>'running' OR op NOT IN ('chat.update','chat.reply','chat.fail') OR txt IS NULL OR length(txt)>16000
 THEN RETURN issue('closed','Use a running turn and a nonempty message.'); END IF;
 IF op='chat.update' THEN
   UPDATE conversation_turns SET progress=txt WHERE id=t.id;
 ELSE
   UPDATE conversation_turns SET reply=txt,finished=now(),state=CASE WHEN op='chat.fail' THEN 'failed' ELSE 'answered' END WHERE id=t.id;
 END IF;
 UPDATE conversations SET updated=now(),paused=paused OR op='chat.fail' WHERE id=c.id;
 RETURN '{"ok":true}';
EXCEPTION WHEN unique_violation THEN RETURN issue('conflict','Another coding session owns this checkout. Use a separate worktree.');
END $$;

ALTER FUNCTION work(bigint,text,jsonb) RENAME TO work_before_workspace;
CREATE FUNCTION work(caller bigint,op text,b jsonb) RETURNS jsonb LANGUAGE plpgsql SET search_path=agentdb,public AS $$
DECLARE c conversations; t conversation_turns; p procedures; s sessions;
 cid bigint; target bigint; txt text; label text; key text; request_id uuid; visible bigint[]; is_demo boolean;
BEGIN
 IF left(op,5)<>'chat.' THEN RETURN work_before_workspace(caller,op,b); END IF;
 IF caller IS NOT NULL THEN RETURN conversation_agent(caller,op,b); END IF;
 IF op='chat.page' THEN RETURN conversation_page(b); END IF;
 IF op='chat.ready' THEN
  RETURN jsonb_build_object('items',ARRAY(SELECT jsonb_build_object('no',c1.agent,'id',t1.id,'cwd',s1.cwd)
    FROM conversations c1 JOIN agents a ON c1.agent=a.short_no JOIN sessions s1 ON a.session_id=s1.id
    CROSS JOIN LATERAL (SELECT * FROM conversation_turns WHERE thread=c1.id AND state IN ('running','queued') ORDER BY id LIMIT 1) t1
    WHERE NOT c1.paused AND NOT c1.archived AND s1.ended_at IS NULL AND a.execution IN ('idle','queued','finished')
    AND t1.state='queued' AND t1.notice IS NULL));
 END IF;
 IF op='chat.notified' THEN
    UPDATE conversation_turns SET notice=b->>'via' WHERE id=(b->>'id')::bigint AND notice='uncertain';
    RETURN '{"ok":true}';
 END IF;
 IF op='chat.save' THEN
    INSERT INTO procedures(name,body) VALUES (b->>'name',b->>'body') ON CONFLICT(name) DO UPDATE SET body=excluded.body WHERE NOT procedures.builtin;
    IF NOT FOUND THEN RETURN issue('builtin','Choose a different shortcut name.'); END IF;
    RETURN '{"ok":true}';
 END IF;
 IF op='chat.remove' THEN
    DELETE FROM procedures WHERE name=b->>'name' AND NOT builtin;
    IF NOT FOUND THEN RETURN issue('missing','Choose a saved shortcut.'); END IF;
    RETURN '{"ok":true}';
 END IF;
 visible:=ARRAY(SELECT jsonb_array_elements_text(b->'visible')::bigint);
 cid:=(b->>'thread')::bigint; target:=(b->>'agent')::bigint;
 txt:=nullif(btrim(b->>'body'),''); label:=nullif(btrim(b->>'title'),''); key:=nullif(b->>'ticket','');
 is_demo:=coalesce((b->>'demo')::boolean,false);
 IF op='chat.post' THEN
   request_id:=(b->>'nonce')::uuid;
   IF txt IS NULL OR length(txt)>8000 OR request_id IS NULL THEN RETURN issue('invalid','Enter a prompt up to 8000 characters.'); END IF;
   PERFORM pg_advisory_xact_lock(hashtextextended(request_id::text,0));
   SELECT * INTO t FROM conversation_turns WHERE nonce=request_id;
   IF FOUND THEN
     IF txt<>t.body OR (cid IS NOT NULL AND t.thread<>cid) OR NOT EXISTS(SELECT FROM conversations x
       WHERE x.id=t.thread AND (x.agent IS NULL OR x.agent=ANY(visible)) AND (cid IS NOT NULL OR
        (x.agent IS NOT DISTINCT FROM target AND x.demo=is_demo AND x.ticket IS NOT DISTINCT FROM key)))
       THEN RETURN issue('conflict','Prompt already used. Refresh before submitting.'); END IF;
     RETURN jsonb_build_object('thread',t.thread,'turn',t.id);
   END IF;
   IF left(txt,1)=chr(92) THEN
     SELECT * INTO p FROM procedures WHERE starts_with(lower(txt)||' ',chr(92)||name||' ') ORDER BY length(name) DESC LIMIT 1;
     IF NOT FOUND THEN RETURN issue('shortcut','Unknown shortcut. Check the Library.'); END IF;
   END IF;
 END IF;
 IF target IS NOT NULL THEN
   IF is_demo OR NOT (target=ANY(visible)) OR NOT (op='chat.attach' OR (op='chat.post' AND cid IS NULL))
      THEN RETURN issue('missing','Select a visible session.'); END IF;
   SELECT x.* INTO s FROM sessions x JOIN agents a ON a.session_id=x.id
    WHERE a.short_no=target AND a.parent_agent_id IS NULL AND x.pid IS NOT NULL AND x.ended_at IS NULL
     AND x.brand IN ('claude_code','codex') FOR UPDATE OF x;
   IF NOT FOUND OR EXISTS(SELECT FROM conversations WHERE agent=target)
     THEN RETURN issue('busy','Choose an active root agent without a conversation.'); END IF;
 END IF;
 IF cid IS NOT NULL THEN
   SELECT * INTO c FROM conversations WHERE id=cid AND (agent IS NULL OR agent=ANY(visible)) FOR UPDATE;
   IF NOT FOUND THEN RETURN issue('missing','Session unavailable.'); END IF;
   IF op='chat.attach' THEN key:=c.ticket; END IF;
 END IF;
 IF key IS NOT NULL AND key !~ '^[A-Z0-9-]{1,40}$' THEN RETURN issue('ticket','Check the ticket key.'); END IF;
 IF target IS NOT NULL AND key IS NOT NULL AND s.ticket_id IS NOT NULL AND
    (SELECT ticket_key FROM tickets WHERE id=s.ticket_id)<>key THEN RETURN issue('ticket','The agent is working on another ticket.'); END IF;
 IF op='chat.post' AND cid IS NULL THEN
    INSERT INTO conversations(title,ticket,agent,demo) VALUES(coalesce(label,nullif(left(split_part(txt,E'\n',1),80),''),'Quick ask'),key,target,is_demo) RETURNING * INTO c;
    cid:=c.id;
 ELSIF cid IS NULL THEN RETURN issue('missing','Choose a conversation.');
 ELSIF op='chat.attach' THEN
   IF target IS NULL OR c.demo OR c.archived OR c.agent IS NOT NULL THEN RETURN issue('busy','Only unassigned sessions can connect.'); END IF;
   UPDATE conversations SET agent=target,updated=now() WHERE id=cid;
 ELSIF op='chat.edit' THEN
   IF (b->>'archived')::boolean AND EXISTS(SELECT FROM conversation_turns WHERE thread=cid AND state IN ('running','queued'))
     THEN RETURN issue('busy','Resolve active and queued prompts first.'); END IF;
   IF b ? 'ticket' AND c.agent IS NOT NULL THEN RETURN issue('ticket','Change the ticket on the agent card.'); END IF;
   UPDATE conversations SET title=coalesce(label,title),ticket=CASE WHEN b ? 'ticket' THEN key ELSE ticket END,
    pinned=coalesce((b->>'pinned')::boolean,pinned),paused=coalesce((b->>'paused')::boolean,paused),
    archived=coalesce((b->>'archived')::boolean,archived),
    seen=greatest(seen,coalesce((SELECT id FROM conversation_turns WHERE id=(b->>'seen')::bigint AND thread=cid AND finished IS NOT NULL),0))
    WHERE id=cid;
   RETURN '{"ok":true}';
 ELSIF op IN ('chat.cancel','chat.interrupt','chat.launch') THEN
   SELECT * INTO t FROM conversation_turns WHERE thread=cid AND id=(b->>'id')::bigint;
   IF NOT FOUND OR t.state<>(CASE WHEN op='chat.interrupt' THEN 'running' ELSE 'queued' END)
    THEN RETURN issue('closed','Refresh the conversation before changing this turn.'); END IF;
   IF op='chat.launch' THEN
     IF c.demo OR c.agent IS NOT NULL OR c.paused OR c.archived OR EXISTS(SELECT FROM conversation_turns WHERE thread=cid AND (id<t.id AND state='queued' OR state='launched'))
       THEN RETURN issue('busy','Check the session before launching.'); END IF;
     UPDATE conversation_turns SET state='launched',notice=b->>'launch_id',finished=now() WHERE id=t.id;
     RETURN jsonb_build_object('prompt',concat_ws(E'\n\n',t.instructions,t.body));
   END IF;
   UPDATE conversation_turns SET state=CASE WHEN op='chat.cancel' THEN 'cancelled' ELSE 'interrupted' END,finished=now() WHERE id=t.id;
   UPDATE conversations SET paused=paused OR op='chat.interrupt',updated=now() WHERE id=cid;
   RETURN '{"ok":true}';
 ELSIF op<>'chat.post' THEN RETURN issue('invalid','Unknown conversation action.'); END IF;
 IF target IS NOT NULL AND key IS NOT NULL AND s.ticket_id IS NULL THEN
   UPDATE sessions SET ticket_id=ticket_for(key),ticket_manual=true WHERE id=s.id;
   UPDATE conversations SET paused=c.paused WHERE id=cid;
 END IF;
 IF op='chat.attach' THEN RETURN '{"ok":true}'; END IF;
 IF c.archived OR (c.demo AND b->>'demo_reply' IS NULL) OR (c.demo AND c.paused) THEN RETURN issue('archived','Restore the conversation first.'); END IF;
 INSERT INTO conversation_turns(thread,nonce,body,shortcut,instructions,coding,state,reply,finished)
 VALUES(cid,request_id,txt,p.name,p.body,coalesce(p.name='code',false) OR coalesce((b->>'coding')::boolean,false),
   CASE WHEN c.demo THEN 'answered' ELSE 'queued' END,CASE WHEN c.demo THEN b->>'demo_reply' END,CASE WHEN c.demo THEN now() END)
 RETURNING * INTO t;
 UPDATE conversations SET updated=now() WHERE id=cid;
 RETURN jsonb_build_object('thread',cid,'turn',t.id);
END $$;
