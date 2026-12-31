#include <inttypes.h>
#include <stdio.h>

static void sort(int64_t *values, int64_t length) {
    for (int64_t i = 1; i < length; i++) {
        int64_t current = values[i];
        int64_t place = i;
        while (place > 0 && values[place - 1] > current) {
            values[place] = values[place - 1];
            place = place - 1;
        }
        values[place] = current;
    }
}

int main(void) {
    int64_t n;
    if (scanf("%" SCNd64, &n) != 1) {
        return 1;
    }
    int64_t values[1000];
    int64_t x = 1;
    int64_t total = 0;
    for (int64_t i = 0; i < n; i++) {
        for (int j = 0; j < 1000; j++) {
            x = (x * 1103515245 + 12345) % 2147483648;
            values[j] = x % 1000;
        }
        sort(values, 1000);
        total += values[0] + values[500] * 3 + values[999] * 7;
    }
    printf("%" PRId64 "\n", total);
    return 0;
}
