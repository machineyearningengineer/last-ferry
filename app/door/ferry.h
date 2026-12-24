// The way from an app into the engine. Written by hand to match src/lib.rs, which says what each one does.
#pragma once
char *_Nullable ferry_open(const char *_Nonnull folder, const char *_Nonnull home, const char *_Nonnull called);
char *_Nullable ferry_ask(const char *_Nonnull name, const char *_Nonnull told);
void ferry_free(char *_Nullable answer);
