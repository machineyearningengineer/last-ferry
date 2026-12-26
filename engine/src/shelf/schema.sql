-- What Ferry remembers about a folder. It can be thrown away and rebuilt, because the files are the truth.

-- Works that share a folder are a series. A work on its own is a series of one, so nothing is left out.
create table series(
  id integer primary key,
  place blob not null unique,
  spot blob not null,
  title text not null,
  works integer not null default 0,
  chapters integer not null default 0, -- fewer than works, if some have several editions
  missing integer not null default 0,  -- whole chapters skipped between known numbers, across all editions
  done integer not null default 0,     -- how many chapters you've finished
  saved integer not null default 0,    -- how many chapters are really here, in one edition or another
  stale integer not null default 1,    -- something came or went, so its chapters have to be put in order again
  seen integer not null default 0,     -- when you last opened one
  came integer not null default 0,     -- when the newest of its files was written
  way text not null default '', maker text not null default '', rating text not null default '', nickname text not null default '', byline text not null default '', synopsis text not null default '', jacket text not null default '', -- what you chose for it. Copied from yours.db
  private integer not null default 1,  -- only your own devices see it. A new one is, until hidden.rs has looked
  checked integer not null default 0,  -- whether it has
  stage integer as (case when done > 0 and done >= chapters then 2 when seen > 0 or done > 0 then 1 else 0 end), -- from sift.rs
  lacks integer as (saved < chapters)
);
create index series_spot on series(spot);
create index series_seen on series(seen);
create index series_came on series(came);
create index series_stage on series(stage, spot);
create index series_stage_seen on series(stage, seen);
create index series_stage_came on series(stage, came);
create index series_lacks on series(id) where lacks = 1;
create index series_stale on series(id) where stale = 1;
create index series_private on series(id) where private = 1;
create index series_unchecked on series(id) where checked = 0;

-- One chapter, however many editions it has. chapter.rs decides what goes together.
create table chapter(
  id integer primary key,
  part integer not null references series,
  spot blob not null unique,           -- sorts in reading order
  missing integer not null,            -- how many chapters aren't here, just before this one
  done integer not null default 0,     -- you've finished one of its editions
  here integer not null default 0      -- all the pages of one of its editions are on this disk
);
create index chapter_part on chapter(part, spot);

-- A list can belong to several copies. Its key is shared even across different lists.
create table publisher(id integer primary key, token blob not null unique);
create table signed(
  print blob not null unique,
  publisher integer not null references publisher,
  at integer not null,
  packed blob not null
);
create index signed_publisher on signed(publisher);
create trigger signed_out after delete on signed begin
  delete from publisher where id = old.publisher and not exists(select 1 from signed where publisher = old.publisher);
end;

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
  leftward integer not null default 0, -- read from right to left
  blurb text not null default '',      -- what it's about, in the publisher's words
  name text not null default '',       -- a chapter's own name, if it has one besides its number
  label text not null default '',      -- what to show, such as "Chapter 10.5"
  front text not null default '', solely text not null default '', volume integer, number integer, -- from chapter.rs
  retitle text, renumber integer, -- your own corrections, separate from the signed details
  revision integer not null default 1,
  maker text not null default '',       -- who translated it
  lang text not null default '',
  chapter integer references chapter,
  date text not null default '',
  same blob,                           -- its pages, whatever it's called. How yours.db knows it
  page integer, done integer not null default 0, seen integer, -- where you are. Copied from yours.db
  sealed integer not null default 0,   -- the publisher's own seal came with it
  away integer not null default 0,     -- 0 is here, 1 is on its way, 2 comes when you open it
  source text not null default '',     -- the key of whoever has its pages, if they aren't here
  was text not null default '',        -- the key of whoever published it before somebody changed it
  told text not null default '',       -- what it says about itself, ready to sign
  "by" text, release blob references signed(print)    -- the signed list we hand out. Empty until it's signed
);
create index work_spot on work(spot);
create index work_part on work(part, spot);
create index work_chapter on work(chapter, spot);
create index work_maker on work(part, maker);
create index work_translators on work(maker collate nocase, part) where maker collate nocase > '';
create index work_langs on work(lang, part);
create index work_lang on work(part, lang, spot);
create index work_begun on work(seen) where seen > 0;
create index work_tongue on work(seen) where lang <> '';
create index work_release on work(release);
create index work_same on work(same);
create index work_seen on work(part, seen);
create index work_unsigned on work(id) where "by" is null;
create index work_shared on work(spot) where release is not null and away = 0;
create index work_away on work(away) where away > 0;

create trigger work_unsigned_now after update of release on work when old.release is not new.release begin
  delete from signed where print = old.release and not exists(select 1 from work where release = old.release);
end;

-- Everything a series or a work is called, and who made it. A name stays for as long as some work says it, or you do.
create table name(
  id integer primary key,
  part integer not null references series,
  kind integer not null,
  shown text not null,
  folded text not null,                -- made by find.rs
  yours integer not null default 0,    -- a tag: 1 if you added it, -1 if you took it off. From liked.rs
  unique(part, kind, folded)
);
create index name_folded on name(folded);
create index name_kind on name(kind, folded);
create table said(
  work integer not null references work on delete cascade,
  name integer not null references name,
  primary key(work, name)
) without rowid;
create index said_name on said(name);
-- Names cut into ones, twos and threes, so any part of one can be found in any language.
create virtual table piece using fts5(text, content = '', contentless_delete = 1, detail = none, tokenize = 'ascii');
create trigger said_out after delete on said begin
  delete from name where id = old.name and yours < 1 and not exists(select 1 from said where name = old.name);
end;
create trigger name_dropped after update of yours on name when new.yours < 1 begin
  delete from name where id = new.id and not exists(select 1 from said where name = new.id);
end;
create trigger series_out before delete on series begin delete from name where part = old.id; end;
create trigger name_out after delete on name begin delete from piece where rowid = old.id; end;

create table file(
  id integer primary key,
  path blob not null unique,
  spot blob not null,
  work integer references work,
  size integer not null, changed integer not null, touched integer not null, inode integer not null,
  trouble text not null default '',
  hurt integer not null default 0      -- it went bad on the disk, and what it held is still written down here
);
create index file_work on file(work, spot);
create index file_hurt on file(path) where hurt = 1;
create index file_trouble on file(path) where trouble <> '';

create table page(
  file integer not null references file on delete cascade,
  spot integer not null,
  work integer not null,
  name text not null,
  print blob not null, kind text not null, bytes integer not null, wide integer not null, tall integer not null,
  start integer not null,
  packed integer not null,             -- 0 means it isn't here yet. Its list is, so we know what it'll be
  squeezed integer not null,
  primary key(file, spot)
) without rowid;
create index page_print on page(print);

-- A file that was only just written has no time yet, so that's now.
create trigger file_in after insert on file when new.work is not null begin
  update series set came = max(came, iif(new.changed < 0, cast(unixepoch('subsec') * 1000 as integer) * 1000000, new.changed))
    where id = (select part from work where id = new.work);
end;
create trigger file_told after update of work, changed on file when new.work is not null and new.changed >= 0 begin
  update series set came = max(came, new.changed) where id = (select part from work where id = new.work);
end;

-- Counts are kept as things change, so nobody has to count a whole shelf to say how big it is.
create table total(works integer not null, pages integer not null, bytes integer not null, twice integer not null);
insert into total values(0, 0, 0, 0);
create trigger work_in after insert on work begin
  update total set works = works + (new.away = 0);
  update series set works = works + 1, stale = 1 where id = new.part;
end;
create trigger work_came after update of away on work when (old.away > 0) <> (new.away > 0) begin
  update total set works = works + (new.away = 0) - (old.away = 0);
  update series set stale = 1 where id = new.part;
end;
create trigger work_out after delete on work begin
  delete from signed where print = old.release and not exists(select 1 from work where release = old.release);
  update total set works = works - (old.away = 0);
  update series set works = works - 1, stale = 1 where id = old.part;
  update chapter set done = exists(select 1 from work where chapter = old.chapter and done = 1),
    here = exists(select 1 from work where chapter = old.chapter and away = 0) where id = old.chapter;
  delete from chapter where id = old.chapter and not exists(select 1 from work where chapter = old.chapter);
  delete from series where id = old.part and works = 0;
end;
create trigger work_told after update of front, solely, volume, number on work
when (old.front, old.solely, old.volume, old.number) is not (new.front, new.solely, new.volume, new.number) begin
  update series set stale = 1 where id = new.part;
end;
create trigger work_moved after update of chapter, done, away on work begin
  update chapter set done = exists(select 1 from work where chapter = chapter.id and done = 1),
    here = exists(select 1 from work where chapter = chapter.id and away = 0) where id in (old.chapter, new.chapter);
end;
create trigger work_seen_now after update of seen on work begin
  update series set seen = coalesce((select max(seen) from work where part = new.part), 0) where id = new.part;
end;
create trigger chapter_in after insert on chapter begin update series set chapters = chapters + 1 where id = new.part; end;
create trigger chapter_read after update of done, here on chapter begin
  update series set done = done - old.done + new.done, saved = saved - old.here + new.here where id = new.part;
end;
create trigger chapter_out after delete on chapter begin
  update series set chapters = chapters - 1, done = done - old.done, saved = saved - old.here where id = old.part;
end;
create trigger page_in after insert on page begin
  update work set pages = pages + 1, bytes = bytes + new.bytes where id = new.work;
end;
create trigger page_here after insert on page when new.packed > 0 begin
  update total set pages = pages + 1, bytes = bytes + new.bytes, twice = twice +
    iif(exists(select 1 from page where print = new.print and packed > 0 and (file <> new.file or spot <> new.spot)), new.bytes, 0);
end;
create trigger page_out after delete on page begin
  update work set pages = pages - 1, bytes = bytes - old.bytes where id = old.work;
end;
create trigger page_gone after delete on page when old.packed > 0 begin
  update total set pages = pages - 1, bytes = bytes - old.bytes, twice = twice -
    iif(exists(select 1 from page where print = old.print and packed > 0), old.bytes, 0);
end;

-- What changed, for people and agents who follow along.
create table news(id integer primary key autoincrement, at integer not null, kind text not null, about text not null);
create table own(name text primary key, value) without rowid;

-- Rebuilding the index closes pile invitations.
create table selected(scope blob not null, release blob not null, primary key(scope, release)) without rowid;
