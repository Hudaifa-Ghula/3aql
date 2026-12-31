#include <inttypes.h>
#include <stdio.h>

static int64_t tak(int64_t a, int64_t b, int64_t c) {
    if (b >= a) {
        return c;
    }
    return tak(tak(a - 1, b, c), tak(b - 1, c, a), tak(c - 1, a, b));
}

int main(void) {
    int64_t n;
    if (scanf("%" SCNd64, &n) != 1) {
        return 1;
    }
    printf("%" PRId64 "\n", tak(3 * n, 2 * n, n));
    return 0;
}
