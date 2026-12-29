SET LOCAL search_path=agentdb,public;
DROP TRIGGER launched ON events;
DROP FUNCTION note_launch();
DROP VIEW cards;
ALTER VIEW session_cards RENAME TO cards;
ALTER TABLE agents DROP COLUMN launch_id;
