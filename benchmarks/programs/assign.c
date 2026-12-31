#include <inttypes.h>
#include <stdio.h>

int main(void) {
    int64_t n;
    if (scanf("%" SCNd64, &n) != 1) {
        return 1;
    }
    int64_t values[1000];
    int64_t x = 1;
    for (int i = 0; i < 1000; i++) {
        x = (x * 1103515245 + 12345) % 2147483648;
        values[i] = x % 1000;
    }
    int64_t total = 0;
    for (int64_t i = 0; i < n; i++) {
        x = (x * 1103515245 + 12345) % 2147483648;
        const int64_t *copy = values;
        total += copy[x % 1000];
    }
    printf("%" PRId64 "\n", total + values[5]);
    return 0;
}
