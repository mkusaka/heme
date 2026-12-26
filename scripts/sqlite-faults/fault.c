// Fails or stops one file change of a child process. macOS only.
//
// compare.py builds this library in a temporary directory and names it in
// DYLD_INSERT_LIBRARIES of the children it starts. dyld then sends their calls
// to pwrite, write, ftruncate, fsync, fcntl, unlink, rename, open, openat and
// getentropy through the functions below. Nothing is installed, no other
// process loads the library, and system programs ignore the variable.
//
// Only files whose name starts with "t.db" count; everything else passes
// through. The databases are throwaway copies, so flushes are recorded and
// skipped: a killed process loses nothing the kernel already has.
//
// FAULT_LOG  append one line for every change
// FAULT_AT   act on the n-th change
// FAULT_HOW  eio, enospc: fail it. kill: exit before it. half: write the first
//            half and exit; a change that is not a write fails with EIO.
#include <errno.h>
#include <fcntl.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/syslimits.h>
#include <unistd.h>
#define HOOK(n) __attribute__((used)) static struct { const void *a, *b; } hook_##n __attribute__((section("__DATA,__interpose"))) = { (const void *)my_##n, (const void *)n };
static int logfd = -2, count, at; static char how;
static void init(void) {
    if (logfd != -2) return;
    const char *l = getenv("FAULT_LOG"), *a = getenv("FAULT_AT"), *h = getenv("FAULT_HOW");
    logfd = l ? open(l, O_WRONLY | O_CREAT | O_APPEND, 0644) : -1; at = a ? atoi(a) : 0; how = h ? h[0] : 0; if (h && !strcmp(h, "enospc")) how = 'n';
}
static const char *base(const char *p) { const char *s = strrchr(p, '/'); return s ? s + 1 : p; }
static void name(int fd, char *b) { char p[PATH_MAX]; strcpy(b, "?"); if (fcntl(fd, F_GETPATH, p) == 0) snprintf(b, 256, "%s", base(p)); }
static unsigned sum(const void *p, size_t n) { unsigned h = 2166136261u; const unsigned char *b = p; while (n--) h = (h ^ *b++) * 16777619u; return h; }
// A WAL starts with random salts, and the checksums depend on them. Leave both
// out: the header after byte 16, and bytes 8 to 24 of every 4120-byte frame.
static unsigned wal_sum(const unsigned char *b, size_t n, off_t o) {
    unsigned h = 2166136261u;
    for (size_t i = 0; i < n; i++) {
        long long at = o + (long long)i, p = at < 32 ? (at < 16 ? 0 : 8) : (at - 32) % 4120;
        if (p < 8 || p >= 24) h = (h ^ b[i]) * 16777619u;
    }
    return h;
}
// Scratch files have random names and are private to a run.
static int ours(const char *n) { return strncmp(n, "t.db", 4) == 0; }
static int step(const char *n, const char *fmt, ...) {
    init(); if (!ours(n)) return 0;
    char b[512]; va_list v; va_start(v, fmt); int k = snprintf(b, sizeof b, "%s ", n); k += vsnprintf(b + k, sizeof b - k, fmt, v); va_end(v); b[k++] = '\n';
    count++; if (logfd >= 0) write(logfd, b, k);
    if (count != at) return 0;
    if (how == 'k') _exit(99);
    errno = how == 'n' ? ENOSPC : EIO; return how == 'h' ? 2 : 1;
}
static ssize_t my_pwrite(int fd, const void *p, size_t n, off_t o) { char b[256]; name(fd, b); int s = step(b, "pwrite %lld %zu %08x", (long long)o, n, strstr(b, "-shm") ? 0 : strstr(b, "-wal") ? wal_sum(p, n, o) : sum(p, n)); if (s == 2) { pwrite(fd, p, n / 2, o); _exit(99); } return s ? -1 : pwrite(fd, p, n, o); }
static ssize_t my_write(int fd, const void *p, size_t n) { if (fd == logfd) return write(fd, p, n); char b[256]; name(fd, b); int s = step(b, "write %zu %08x", n, sum(p, n)); if (s == 2) { write(fd, p, n / 2); _exit(99); } return s ? -1 : write(fd, p, n); }
static int my_ftruncate(int fd, off_t n) { char b[256]; name(fd, b); return step(b, "truncate %lld", (long long)n) ? -1 : ftruncate(fd, n); }
static int my_fsync(int fd) { char b[256]; name(fd, b); return step(b, "fsync") ? -1 : 0; }
static int my_fcntl(int fd, int c, ...) {
    va_list v; va_start(v, c); void *x = va_arg(v, void *); va_end(v);
    if (c == F_FULLFSYNC || c == F_BARRIERFSYNC) { char b[256]; name(fd, b); if (step(ours(b) ? b : "t.db-dir", c == F_FULLFSYNC ? "full" : "barrier")) return -1; return 0; /* a killed process loses nothing, so the flush can be skipped */ }
    return fcntl(fd, c, x);
}
static int my_unlink(const char *p) { return step(base(p), "unlink") ? -1 : unlink(p); }
static int my_rename(const char *a, const char *b) { return step(base(b), "rename") ? -1 : rename(a, b); }
static int my_open(const char *p, int f, ...) { va_list v; va_start(v, f); int m = va_arg(v, int); va_end(v); if (f & (O_CREAT | O_TRUNC)) if (step(base(p), "create %x", f & (O_CREAT | O_TRUNC | O_EXCL))) return -1; return open(p, f, m); }
static int my_openat(int d, const char *p, int f, ...) { va_list v; va_start(v, f); int m = va_arg(v, int); va_end(v); if (f & (O_CREAT | O_TRUNC)) if (step(base(p), "create %x", f & (O_CREAT | O_TRUNC | O_EXCL))) return -1; return openat(d, p, f, m); }
// Fixed random bytes keep the two runs comparable.
#include <sys/random.h>
static int my_getentropy(void *p, size_t n) { memset(p, 0x5a, n); return 0; }
HOOK(getentropy) HOOK(pwrite) HOOK(write) HOOK(ftruncate) HOOK(fsync) HOOK(fcntl) HOOK(unlink) HOOK(rename) HOOK(open) HOOK(openat)
