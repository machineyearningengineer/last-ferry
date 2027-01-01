// Stands in for a firewall. For its first seconds the app's own door takes every caller and hangs up, so words arrive and
// pictures don't. Loaded into a throwaway copy of the app by lost.py, and no part of Ferry.
#include <errno.h>
#include <stdlib.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>

static time_t began;
__attribute__((constructor)) static void start(void) { began = time(NULL); }

static int shut_accept(int door, struct sockaddr *who, socklen_t *size) {
  int line = accept(door, who, size);
  const char *until = getenv("FERRY_SHUT");
  if (line >= 0 && until && time(NULL) - began < atoi(until)) shutdown(line, SHUT_RDWR);
  return line;
}
__attribute__((used, section("__DATA,__interpose"))) static struct { const void *to, *from; } swap[] = {{(const void *)shut_accept, (const void *)accept}};
