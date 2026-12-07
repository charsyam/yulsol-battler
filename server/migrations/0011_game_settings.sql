CREATE TABLE game_settings (
    id TINYINT UNSIGNED PRIMARY KEY CHECK (id = 1),
    revision INT UNSIGNED NOT NULL DEFAULT 0,
    settings JSON
);

INSERT INTO game_settings (id) VALUES (1);
