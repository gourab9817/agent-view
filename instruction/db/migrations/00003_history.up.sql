-- Pass completeness separately from token count. Keep terminal resolutions on the timeline.
SET LOCAL search_path = agentdb, public;
CREATE OR REPLACE FUNCTION save_lines(n bigint, prior bigint, lastbyte bigint, lines jsonb, why text, ok boolean)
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
 RETURN save_context_version(aid,why,NULL,ok);
END $$;

CREATE FUNCTION terminal_resolution() RETURNS trigger LANGUAGE plpgsql SET search_path=agentdb,public AS $$
BEGIN
 IF NEW.outcome='expired' THEN
  UPDATE agents SET execution='idle', execution_since=NEW.answered_at
   WHERE id=NEW.agent_id AND execution='waiting';
 END IF;
 INSERT INTO events(event_key,agent_id,type,payload,occurred_at)
 VALUES(gen_random_uuid(),NEW.agent_id,'request.'||NEW.outcome,
        jsonb_build_object('request',NEW.id,'where','terminal','by',CASE WHEN NEW.outcome='expired' THEN 'timeout' ELSE 'unknown' END),
        NEW.answered_at);
 RETURN NEW;
END $$;
CREATE TRIGGER terminal_resolution AFTER UPDATE OF outcome ON requests FOR EACH ROW
WHEN (OLD.outcome IS NULL AND NEW.outcome IS NOT NULL AND NEW.answered_in='terminal')
EXECUTE FUNCTION terminal_resolution();
