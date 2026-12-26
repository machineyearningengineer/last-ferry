// The Apple SDKs ship libarchive.tbd without C headers. These declarations follow the
// public libarchive 3.x API in apple-oss-distributions/libarchive, archive{,_entry}.h.
#pragma once
#include <sys/types.h>
#include <stdint.h>
#include <stddef.h>

struct archive;
struct archive_entry;
#pragma clang assume_nonnull begin
struct archive *_Nullable archive_read_new(void);
int archive_read_support_format_7zip(struct archive *);
int archive_read_support_format_rar(struct archive *);
int archive_read_support_format_rar5(struct archive *);
int archive_read_open_fd(struct archive *, int, size_t);
int archive_read_next_header(struct archive *, struct archive_entry *_Nullable *_Nonnull);
ssize_t archive_read_data(struct archive *, void *, size_t);
int archive_read_close(struct archive *);
int archive_read_free(struct archive *);
const char *_Nullable archive_entry_pathname_utf8(struct archive_entry *);
const char *_Nullable archive_entry_hardlink(struct archive_entry *);
const char *_Nullable archive_entry_symlink(struct archive_entry *);
mode_t archive_entry_filetype(struct archive_entry *);
int archive_entry_is_encrypted(struct archive_entry *);
int archive_entry_size_is_set(struct archive_entry *);
int64_t archive_entry_size(struct archive_entry *);
#pragma clang assume_nonnull end
