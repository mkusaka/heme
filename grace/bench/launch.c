/* launch OUT RUNS CMD [ARG...]: runs a command with its streams on /dev/null and appends "user_us sys_us wall_us maxrss status" for each run to OUT.
   A process inherits the peak memory of the one that starts it, so that one has to be small. */
#include <fcntl.h>
#include <spawn.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/resource.h>
#include <sys/time.h>
#include <sys/wait.h>
#include <time.h>
extern char **environ;
int main(int n, char **v) {
    FILE *out = fopen(v[1], "a");
    posix_spawn_file_actions_t a;
    posix_spawn_file_actions_init(&a);
    for (int fd = 0; fd < 3; fd++) posix_spawn_file_actions_addopen(&a, fd, "/dev/null", O_RDWR, 0);
    for (int i = atoi(v[2]); i > 0; i--) {
        struct timespec b, e; struct rusage u; pid_t p; int s;
        clock_gettime(CLOCK_MONOTONIC, &b);
        if (posix_spawn(&p, v[3], &a, 0, v + 3, environ)) return 1;
        wait4(p, &s, 0, &u);
        clock_gettime(CLOCK_MONOTONIC, &e);
        fprintf(out, "%ld %ld %ld %ld %d\n", u.ru_utime.tv_sec * 1000000L + u.ru_utime.tv_usec, u.ru_stime.tv_sec * 1000000L + u.ru_stime.tv_usec,
                (e.tv_sec - b.tv_sec) * 1000000L + (e.tv_nsec - b.tv_nsec) / 1000, (long)u.ru_maxrss, s);
    }
    return fclose(out);
}
