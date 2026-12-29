SET LOCAL search_path = agentdb, public;
DROP TRIGGER terminal_resolution ON requests;
DROP FUNCTION terminal_resolution();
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
 RETURN save_context_version(aid,why,ok);
END $$;
