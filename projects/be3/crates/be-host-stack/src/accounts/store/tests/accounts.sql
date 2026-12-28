CREATE TABLE saved_accounts (
    server_key        TEXT NOT NULL,
    server_url        TEXT,
    account_id        TEXT NOT NULL,
    email             TEXT NOT NULL,
    display_name      TEXT NOT NULL,
    token             TEXT NOT NULL,
    last_organization_id TEXT,
    authorization     TEXT,
    PRIMARY KEY (server_key, account_id)
);
CREATE TABLE account_settings (
    key   TEXT PRIMARY KEY,
    value BLOB NOT NULL
);
CREATE TABLE identity_secrets (
    server_key TEXT NOT NULL,
    account_id TEXT NOT NULL,
    secret     BLOB NOT NULL,
    PRIMARY KEY (server_key, account_id)
);
CREATE TABLE push_receiver (
    id       INTEGER PRIMARY KEY CHECK (id = 0),
    keys     BLOB NOT NULL,
    endpoint TEXT
);
CREATE TABLE shown_pushes (
    digest BLOB PRIMARY KEY,
    at     INTEGER NOT NULL
);

INSERT INTO saved_accounts VALUES
    ('https://blocks.example.com', 'https://blocks.example.com', '11111111-2222-4333-8444-555555555501',
     'ada@example.com', 'Ada', 'the-session-token',
     '11111111-2222-4333-8444-555555555503', 'the-authorization'),
    ('local', NULL, '11111111-2222-4333-8444-555555555502',
     '', 'On this device', '', NULL, NULL);
INSERT INTO account_settings VALUES
    ('active_account',
     x'182d171a68747470733a2f2f626c6f636b732e6578616d706c652e636f6d2511111111222243338444555555555501'),
    ('active_unclean_runs', x'1102'),
    ('client_id', x'1511111111222243338444555555555504');
INSERT INTO identity_secrets VALUES
    ('https://blocks.example.com', '11111111-2222-4333-8444-555555555501',
     x'a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1'),
    ('local', '11111111-2222-4333-8444-555555555502',
     x'b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2');
INSERT INTO push_receiver VALUES
    (0,
     x'0101010101010101010101010101010101010101010101010101010101010101c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3',
     'https://push.example.com/device');
INSERT INTO shown_pushes VALUES
    (x'd4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4', 1800000000000);
