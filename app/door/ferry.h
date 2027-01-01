// The way from an app into the engine. Written by hand to match src/lib.rs, which says what each one does.
#pragma once
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
char *_Nullable ferry_open(const char *_Nonnull folder, const char *_Nonnull home, const char *_Nonnull called);
char *_Nullable ferry_ask(const char *_Nonnull name, const char *_Nonnull told);
char *_Nullable ferry_panels(const uint8_t *_Nonnull gray, size_t width, size_t height, bool right_to_left);
void ferry_free(char *_Nullable answer);
