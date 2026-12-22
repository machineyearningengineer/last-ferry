-- What you did, as opposed to what's in the folder. This can't be rebuilt, so it has a file of its own and is only ever
-- added to. A work is known by its pages, so moving or renaming a file doesn't lose your place in it.
create table if not exists yours.place(
  work blob primary key,
  page integer not null,               -- the first is 1
  pages integer not null,
  done integer not null,               -- finished once. Reading it again doesn't take that back
  seen integer not null
) without rowid;
create table if not exists yours.mark(
  work blob not null, page integer not null, seen integer not null,
  primary key(work, page)
) without rowid;
create index if not exists yours.mark_seen on mark(seen);
-- Which way you like to read a series, when that isn't what it says.
create table if not exists yours.way(series text primary key, way text not null) without rowid;
-- Whose edition you'd rather read.
create table if not exists yours.maker(series text primary key, maker text not null) without rowid;
