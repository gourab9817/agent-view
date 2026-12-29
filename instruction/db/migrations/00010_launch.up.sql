SET LOCAL search_path=agentdb,public;
-- Correlation is display metadata only. Process identity still comes from ingest.
ALTER TABLE agents ADD COLUMN launch_id uuid;
ALTER VIEW cards RENAME TO session_cards;
CREATE VIEW cards AS SELECT c.*,a.launch_id FROM session_cards c JOIN agents a ON a.short_no=c.no;

CREATE FUNCTION note_launch() RETURNS trigger LANGUAGE plpgsql SET search_path=agentdb,public AS $$
DECLARE def bigint; label text:=NEW.payload->>'preset';
BEGIN
 IF label IS NULL OR label !~ '^[A-Za-z0-9_][A-Za-z0-9_-]{0,79}$'
    OR NOT pg_input_is_valid(NEW.payload->>'launch_id','uuid') THEN RETURN NEW; END IF;
 INSERT INTO agent_definitions(brand,name)
 SELECT s.brand,label FROM sessions s JOIN agents a ON a.session_id=s.id
 WHERE a.id=NEW.agent_id AND a.parent_agent_id IS NULL
 ON CONFLICT(brand,name) DO UPDATE SET name=excluded.name RETURNING id INTO def;
 IF def IS NOT NULL THEN
   UPDATE agents SET launch_id=(NEW.payload->>'launch_id')::uuid,definition_id=def,name=label,origin='prebuilt'
   WHERE id=NEW.agent_id;
 END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER launched AFTER INSERT ON events FOR EACH ROW
 WHEN (NEW.type='session.started' AND NEW.payload ? 'launch_id') EXECUTE FUNCTION note_launch();
