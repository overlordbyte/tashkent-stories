// Applied in order, once each. Never edit an entry that has already run: add a new one at the end.
export const MIGRATIONS = [
  `
  CREATE TABLE players (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name text NOT NULL,
    password text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
  );
  CREATE UNIQUE INDEX players_name ON players (lower(name));

  CREATE TABLE sessions (
    token_hash bytea PRIMARY KEY,
    player_id bigint NOT NULL REFERENCES players ON DELETE CASCADE,
    expires_at timestamptz NOT NULL
  );
  CREATE INDEX sessions_player ON sessions (player_id);
  CREATE INDEX sessions_expires ON sessions (expires_at);

  CREATE TABLE saves (
    player_id bigint PRIMARY KEY REFERENCES players ON DELETE CASCADE,
    rev integer NOT NULL DEFAULT 0,
    money bigint NOT NULL DEFAULT 0 CHECK (money >= 0),
    earned bigint NOT NULL DEFAULT 0 CHECK (earned >= 0),
    missions jsonb,
    x double precision,
    z double precision,
    updated_at timestamptz NOT NULL DEFAULT now()
  );
  CREATE INDEX saves_earned ON saves (earned DESC);
  `,
  `
  ALTER TABLE players ADD COLUMN recovery bytea;

  CREATE TABLE login_fails (
    name text PRIMARY KEY,
    count integer NOT NULL,
    until timestamptz NOT NULL
  );
  `,
  `ALTER TABLE saves ADD COLUMN look jsonb;`, // the chosen character: { look, hat }
];
