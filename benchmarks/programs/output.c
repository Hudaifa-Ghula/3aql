#include <inttypes.h>
#include <stdio.h>

int main(void) {
    int64_t n;
    if (scanf("%" SCNd64, &n) != 1) {
        return 1;
    }
    for (int64_t i = 1; i <= n; i++) {
        printf("السطر %" PRId64 "\n", i);
    }
    return 0;
}
