-- What you did, as opposed to what's in the folder. This can't be rebuilt, so it has a file of its own. It's a flat set of
-- small facts, and for each one the latest change wins. Taking something back is a change like any other, so it can't come
-- back from another device. research/proofs/Sync.tla is the model of it.
create table yours.fact(
  about blob not null,                 -- a work, by its pages, so moving or renaming a file changes nothing. Or a device
  what text not null,                  -- place, done, mark or gone. For a whole series, liked.rs says what
                                       -- when is the time you read a place that was put back later.
                                       -- For what you keep private, hidden.rs says what is written on what.
                                       -- For what you remember, entries.rs does. For a pile, piles.rs
                                       -- For a device: ferry, which is its link, and name
  spot integer not null default 0,     -- which page, for a mark. For private, which choice
  value text not null,                 -- empty if it was taken back
  at integer not null,                 -- the clock, but always later than the fact being replaced
  primary key(about, what, spot)
) without rowid;
create index yours.fact_at on fact(at);
create index yours.fact_name on fact(about) where what = 'name' and value <> '';
create index yours.fact_mark on fact(at) where what = 'mark' and value <> '';
create index yours.fact_gone on fact(at) where what = 'gone' and value <> '';
