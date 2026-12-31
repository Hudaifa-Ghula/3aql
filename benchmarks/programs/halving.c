#include <inttypes.h>
#include <stdio.h>

int main(void) {
    int64_t n;
    if (scanf("%" SCNd64, &n) != 1) {
        return 1;
    }
    int64_t steps = 0;
    for (int64_t start = 1; start <= n; start++) {
        int64_t x = start;
        while (x != 1) {
            if (x % 2 == 0) {
                x = x / 2;
            } else {
                x = 3 * x + 1;
            }
            steps += 1;
        }
    }
    printf("%" PRId64 "\n", steps);
    return 0;
}
