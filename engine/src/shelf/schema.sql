-- What Ferry remembers about a folder. It can be thrown away and rebuilt, because the files are the truth.

-- Works that share a folder are a series. A work on its own is a series of one, so nothing is left out.
create table series(
  id integer primary key,
  place blob not null unique,
  spot blob not null,
  title text not null,
  works integer not null default 0
);
create index series_spot on series(spot);

-- A CBZ is one work. So is a folder of loose pictures, and its place ends with a slash.
create table work(
  id integer primary key,
  place blob not null unique,
  spot blob not null,                  -- sorts in reading order. Made by ferry_core::order
  part integer not null references series,
  title text not null,
  series text,
  pages integer not null default 0,
  bytes integer not null default 0,
  "by" text, release blob, raw blob    -- the signed list we hand out. Empty until it's signed
);
create index work_spot on work(spot);
create index work_part on work(part, spot);
create index work_release on work(release);
create index work_unsigned on work(id) where "by" is null;

create table file(
  id integer primary key,
  path blob not null unique,
  spot blob not null,
  work integer references work,
  size integer not null, changed integer not null, touched integer not null, inode integer not null,
  trouble text not null default ''
);
create index file_work on file(work, spot);
create index file_trouble on file(path) where trouble <> '';

create table page(
  file integer not null references file on delete cascade,
  spot integer not null,
  work integer not null,
  name text not null,
  print blob not null, kind text not null, bytes integer not null, wide integer not null, tall integer not null,
  start integer not null, packed integer not null, squeezed integer not null,
  primary key(file, spot)
) without rowid;
create index page_print on page(print);

-- Counts are kept as things change, so nobody has to count a whole shelf to say how big it is.
create table total(works integer not null, pages integer not null, bytes integer not null, twice integer not null);
insert into total values(0, 0, 0, 0);
create trigger work_in after insert on work begin
  update total set works = works + 1;
  update series set works = works + 1 where id = new.part;
end;
create trigger work_out after delete on work begin
  update total set works = works - 1;
  update series set works = works - 1 where id = old.part;
  delete from series where id = old.part and works = 0;
end;
create trigger page_in after insert on page begin
  update total set pages = pages + 1, bytes = bytes + new.bytes, twice = twice +
    iif(exists(select 1 from page where print = new.print and (file <> new.file or spot <> new.spot)), new.bytes, 0);
  update work set pages = pages + 1, bytes = bytes + new.bytes where id = new.work;
end;
create trigger page_out after delete on page begin
  update total set pages = pages - 1, bytes = bytes - old.bytes, twice = twice -
    iif(exists(select 1 from page where print = old.print), old.bytes, 0);
  update work set pages = pages - 1, bytes = bytes - old.bytes where id = old.work;
end;

-- What changed, for people and agents who follow along.
create table news(id integer primary key autoincrement, at integer not null, kind text not null, about text not null);
create table own(name text primary key, value) without rowid;
