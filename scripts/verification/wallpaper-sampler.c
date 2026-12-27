#include <libproc.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int main(int argc, char **argv) {
    if (argc != 2) return 2;
    char *end;
    long pid = strtol(argv[1], &end, 10);
    if (*end || pid <= 0 || pid > INT32_MAX) return 2;
    uint64_t threads[1024];
    int used = proc_pidinfo((int)pid, PROC_PIDLISTTHREADS, 0, threads, sizeof(threads));
    if (used <= 0 || used >= (int)sizeof(threads) || used % sizeof(threads[0])) return 1;
    unsigned workers = 0, read = 0;
    uint64_t ticks = 0, thread = 0;
    for (size_t i = 0; i < used / sizeof(threads[0]); i++) {
        struct proc_threadinfo info;
        if (proc_pidinfo((int)pid, PROC_PIDTHREADINFO, threads[i], &info, sizeof(info)) != sizeof(info)) continue;
        read++;
        if (strncmp(info.pth_name, "yukon-wallpaper", sizeof(info.pth_name)) != 0) continue;
        ticks += info.pth_user_time + info.pth_system_time;
        thread = threads[i];
        workers++;
    }
    if (read == 0 || workers > 1) return 1;
    printf("{\"workers\":%u,\"thread\":\"%llu\",\"ticks\":%llu}\n", workers, thread, ticks);
    return 0;
}
