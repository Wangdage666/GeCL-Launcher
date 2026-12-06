-- Instances that gecl runs as a local Minecraft server instead of a game client.
CREATE TABLE gecl_local_servers (
	instance_id TEXT PRIMARY KEY NOT NULL,
	installed INTEGER NOT NULL DEFAULT FALSE,
	-- 'jar' runs `java -jar <target>`; 'args' runs `java @<target>` (Forge/NeoForge 1.17+).
	launch_kind TEXT NULL,
	launch_target TEXT NULL,
	created INTEGER NOT NULL DEFAULT (unixepoch())
);
