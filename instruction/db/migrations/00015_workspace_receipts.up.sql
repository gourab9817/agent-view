SET LOCAL search_path=agentdb,public;

-- Match a Stop only to an observed, direct pickup command in that same native turn.
ALTER TABLE conversation_turns ADD COLUMN native_turn text, ADD COLUMN native_at timestamptz;
CREATE FUNCTION remember_pickup() RETURNS trigger LANGUAGE plpgsql SET search_path=agentdb,public AS $$
DECLARE e events;
BEGIN
 SELECT ev.* INTO e FROM events ev JOIN agents a ON a.id=ev.agent_id JOIN conversations c ON c.agent=a.short_no
  WHERE c.id=NEW.thread AND ev.type='tool.started' AND ev.received_at>=NEW.created ORDER BY ev.id DESC LIMIT 1;
 IF e.payload->>'native_turn' IS NOT NULL AND
    btrim(coalesce(e.payload#>>'{input,command}',e.payload#>>'{input,cmd}')) IN
       ('acb chat take '||NEW.id,'bin/acb chat take '||NEW.id,'./bin/acb chat take '||NEW.id)
 THEN
   NEW.native_turn:=e.payload->>'native_turn';
   NEW.native_at:=e.occurred_at;
 END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER remember_pickup BEFORE UPDATE OF state ON conversation_turns FOR EACH ROW
 WHEN (NEW.state='running') EXECUTE FUNCTION remember_pickup();

CREATE FUNCTION workspace_receipt() RETURNS trigger LANGUAGE plpgsql SET search_path=agentdb,public AS $$
DECLARE cid bigint; final_state text;
BEGIN
 SELECT c.id INTO cid FROM conversations c JOIN agents a ON a.short_no=c.agent
   WHERE a.id=NEW.agent_id AND a.parent_agent_id IS NULL FOR UPDATE OF c;
 IF NOT FOUND THEN RETURN NEW; END IF;
 final_state:=CASE WHEN NEW.type='turn.interrupted' THEN 'interrupted'
                   WHEN NEW.payload->>'outcome'='failed' THEN 'failed'
                   WHEN NEW.payload->>'outcome'='finished' AND nullif(btrim(NEW.payload->>'message'),'') IS NOT NULL THEN 'answered' END;
 IF final_state IS NULL THEN RETURN NEW; END IF;
 UPDATE conversation_turns SET state=final_state,finished=clock_timestamp(),reply=NEW.payload->>'message'
 WHERE thread=cid AND state='running' AND native_turn=NEW.payload->>'native_turn'
   AND native_at<=NEW.occurred_at;
 IF FOUND THEN UPDATE conversations SET updated=now(),paused=paused OR final_state<>'answered' WHERE id=cid; END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER workspace_receipt AFTER INSERT ON events FOR EACH ROW
 WHEN (NEW.type IN ('turn.ended','turn.interrupted') AND NEW.payload ? 'native_turn') EXECUTE FUNCTION workspace_receipt();

-- Protect the launch path and carry the head of long queues across history pages.
ALTER FUNCTION work(bigint,text,jsonb) RENAME TO work_before_receipts;
CREATE FUNCTION work(caller bigint,op text,b jsonb) RETURNS jsonb LANGUAGE plpgsql SET search_path=agentdb,public AS $$
DECLARE reply jsonb; cid bigint; destination bigint;
BEGIN
 IF caller IS NULL AND op IN ('chat.launch','chat.post','chat.edit','chat.page') THEN
   cid:=(b->>'thread')::bigint;
   IF op='chat.launch' THEN
     IF NOT EXISTS(SELECT FROM conversation_turns WHERE id=(b->>'id')::bigint AND thread=cid AND NOT coding
       AND octet_length(concat_ws(E'\n\n',instructions,body))<=8000)
     THEN RETURN issue('connect','Connect a verified agent for coding or long prompts.'); END IF;
   ELSIF op='chat.post' AND cid IS NOT NULL AND b ? 'expected' THEN
     SELECT agent INTO destination FROM conversations WHERE id=cid FOR UPDATE;
     IF coalesce(destination,0) IS DISTINCT FROM (b->>'expected')::bigint
       THEN RETURN issue('changed','The destination changed. Refresh and confirm the agent.'); END IF;
   ELSIF op='chat.edit' AND b ? 'seen' AND NOT EXISTS(SELECT FROM conversation_turns
     WHERE id=(b->>'seen')::bigint AND thread=cid AND state IN ('answered','failed','interrupted')) THEN
     RETURN issue('changed','Refresh before marking updates read.');
   END IF;
   reply:=work_before_receipts(caller,op,b);
   IF op='chat.page' AND cid IS NOT NULL AND NOT (reply ? 'error') THEN
     RETURN reply||jsonb_build_object('head',(SELECT to_jsonb(t)-'nonce'-'write_root'-'native_turn'-'native_at' FROM conversation_turns t
      WHERE thread=cid AND state IN ('queued','running') ORDER BY id LIMIT 1),
      'launch_id',(SELECT notice FROM conversation_turns WHERE thread=cid AND state='launched' LIMIT 1),
      'unread_through',(SELECT max(id) FROM conversation_turns WHERE thread=cid AND state IN ('answered','failed','interrupted')));
   END IF;
   RETURN reply;
 END IF;
 RETURN work_before_receipts(caller,op,b);
END $$;
