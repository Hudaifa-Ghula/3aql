#include <inttypes.h>
#include <stdio.h>

int main(void) {
    int64_t n;
    if (scanf("%" SCNd64, &n) != 1) {
        return 1;
    }
    int64_t x = 1;
    int64_t total = 0;
    for (int64_t i = 0; i < n; i++) {
        x = (x * 1103515245 + 12345) % 2147483648;
        if (x % 3 == 0) {
            total += x % 1000;
        } else {
            total = total - 1;
        }
    }
    printf("%" PRId64 "\n", total);
    return 0;
}
