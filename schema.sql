CREATE TABLE Platforms (
    id                  INTEGER PRIMARY KEY AUTOINCREMENT,
    name                TEXT    NOT NULL UNIQUE,
    screenshots_path    TEXT    NOT NULL,  -- absolute path
    config              TEXT    NOT NULL DEFAULT '{}'
);


----------------------------------------------------------------


CREATE TABLE Games (
    id                  INTEGER PRIMARY KEY AUTOINCREMENT,
    name                TEXT NOT NULL,
    exec_path           TEXT,
    platform_game_id    TEXT,
    platform_id         INTEGER,
    is_default          INTEGER NOT NULL DEFAULT 0,

    FOREIGN KEY (platform_id) REFERENCES Platforms (id) ON DELETE RESTRICT,

    CHECK (is_default IN (0, 1)),
    CHECK ((platform_id IS NULL) = (platform_game_id IS NULL)),
    CHECK (exec_path IS NULL OR platform_id IS NULL),
    CHECK (is_default = 0 OR (platform_id IS NULL AND exec_path IS NULL))
);

 -- default game
CREATE UNIQUE INDEX idx_games_single_default ON Games (is_default) WHERE is_default = 1;

CREATE INDEX idx_games_platform_id ON Games (platform_id);
CREATE INDEX idx_games_platform_game_id ON Games (platform_game_id);
CREATE INDEX idx_games_exec_path ON Games (exec_path);
CREATE UNIQUE INDEX idx_games_platform_game ON Games (platform_id, platform_game_id) WHERE platform_id IS NOT NULL;

-- default game
INSERT INTO Games (id, name, exec_path, platform_game_id, platform_id, is_default)
VALUES (1, 'Default', NULL, NULL, NULL, 1);


----------------------------------------------------------------


CREATE TABLE Folders (
    id          INTEGER PRIMARY KEY,
    path        TEXT NOT NULL,   -- absolute path
    is_paused   INTEGER NOT NULL DEFAULT 0,
    game_id     INTEGER NOT NULL DEFAULT 1,

    FOREIGN KEY (game_id) REFERENCES Games (id) ON DELETE RESTRICT
);

CREATE INDEX idx_folders_game_id ON Folders (game_id);
CREATE UNIQUE INDEX indx_folders_path_game_id ON Folders (game_id, path);


----------------------------------------------------------------


CREATE TABLE IgnoredFolders (
    id                      INTEGER PRIMARY KEY,
    ignored_folder_path     TEXT NOT NULL, -- relative to folders
    folder_id               INTEGER NOT NULL,

    FOREIGN KEY (folder_id) REFERENCES Folders (id) ON DELETE CASCADE,
    UNIQUE (folder_id, ignored_folder_path)
);

CREATE INDEX idx_ignoredfolders_folder_id ON IgnoredFolders (folder_id);
