#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>

int main(void) {
    int64_t n;
    if (scanf("%" SCNd64, &n) != 1) {
        return 1;
    }
    char values[1000][24];
    for (int i = 0; i < 1000; i++) {
        if (scanf("%23s", values[i]) != 1) {
            return 1;
        }
    }
    int64_t total = 0;
    for (int64_t i = 1; i <= n; i++) {
        for (int j = 0; j < 1000; j++) {
            total += strtoll(values[j], NULL, 10) % (i + 7);
        }
    }
    printf("%" PRId64 "\n", total);
    return 0;
}
