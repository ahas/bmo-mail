-- The owner key whose owner relation the service last wrote on the account's or the own server's object on the
-- account service (docs/mail.md, 「Who reaches what」); null where none is written yet.
ALTER TABLE accounts ADD COLUMN related_to TEXT;
ALTER TABLE servers ADD COLUMN related_to TEXT;

-- The id of the account an event is of, whose relations decide who reads it.
ALTER TABLE events ADD COLUMN account_id INTEGER;
UPDATE events SET account_id =
  (SELECT a.id FROM accounts a WHERE a.owner = events.owner AND a.name = events.account);

-- The objects of accounts forgotten, each with when, whose relations go once their events have left the window.
CREATE TABLE departed (
  object TEXT PRIMARY KEY,
  at INTEGER NOT NULL
);
