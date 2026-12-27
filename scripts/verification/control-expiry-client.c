#include <errno.h>
#include <stdio.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <unistd.h>

static const char *const steps[] = CONTROL_STEPS;

int main(int argc, char **argv) {
    if (argc != 2 || strlen(argv[1]) != 1) return 64;
    unsigned step = (unsigned) (argv[1][0] - '0');
    if (step >= sizeof steps / sizeof steps[0]) return 64;
    struct sockaddr_un address = {.sun_family = AF_UNIX};
    if (strlen(CONTROL_SOCKET) >= sizeof address.sun_path) return 65;
    strcpy(address.sun_path, CONTROL_SOCKET);
    int fd = socket(AF_UNIX, SOCK_STREAM, 0);
    if (fd < 0 || connect(fd, (struct sockaddr *)&address, sizeof address) != 0) return 69;
    const char *next = steps[step];
    size_t left = strlen(next);
    while (left) {
        ssize_t sent = write(fd, next, left);
        if (sent < 0 && errno == EINTR) continue;
        if (sent <= 0) return 74;
        left -= (size_t) sent;
        next += sent;
    }
    char buf[4096];
    for (;;) {
        ssize_t n = read(fd, buf, sizeof buf);
        if (n < 0 && errno == EINTR) continue;
        if (!n) return 0;
        if (n < 0 || fwrite(buf, 1, (size_t) n, stdout) != (size_t) n || fflush(stdout)) return 74;
        if (step && memchr(buf, '\n', (size_t) n)) return 0;
    }
}
