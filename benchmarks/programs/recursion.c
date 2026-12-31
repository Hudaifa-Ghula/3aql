#include <inttypes.h>
#include <stdio.h>

static int64_t fibonacci(int64_t n) {
    if (n < 2) {
        return n;
    }
    return fibonacci(n - 1) + fibonacci(n - 2);
}

int main(void) {
    int64_t n;
    if (scanf("%" SCNd64, &n) != 1) {
        return 1;
    }
    printf("%" PRId64 "\n", fibonacci(n));
    return 0;
}
