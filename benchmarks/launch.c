/* Runs one program and writes its wall time in nanoseconds, its largest
 * resident memory in kilobytes and its exit status to a file. It is small, so
 * the memory of the Python that measures is not counted. Unix only. */
#define _DEFAULT_SOURCE
#include <stdio.h>
#include <sys/resource.h>
#include <sys/time.h>
#include <sys/types.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

int main(int count, char **arguments) {
    if (count < 3) {
        return 2;
    }
    struct timespec start, end;
    clock_gettime(CLOCK_MONOTONIC, &start);
    pid_t child = fork();
    if (child == 0) {
        execvp(arguments[2], arguments + 2);
        _exit(127);
    }
    int status;
    struct rusage used;
    if (child < 0 || wait4(child, &status, 0, &used) != child) {
        return 2;
    }
    clock_gettime(CLOCK_MONOTONIC, &end);
    long long time = (end.tv_sec - start.tv_sec) * 1000000000LL + (end.tv_nsec - start.tv_nsec);
    FILE *file = fopen(arguments[1], "w");
    if (file == NULL) {
        return 2;
    }
#if defined(__APPLE__)
    used.ru_maxrss /= 1024;
#endif
    fprintf(file, "%lld %ld %d\n", time, (long)used.ru_maxrss, WIFEXITED(status) ? WEXITSTATUS(status) : -1);
    return fclose(file) == 0 ? 0 : 2;
}
