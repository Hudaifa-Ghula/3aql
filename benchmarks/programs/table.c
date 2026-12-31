#include <inttypes.h>
#include <stdio.h>

int main(void) {
    int64_t n;
    if (scanf("%" SCNd64, &n) != 1) {
        return 1;
    }
    static int64_t table[300][1000];
    int64_t x = 1;
    int64_t total = 0;
    for (int64_t i = 0; i < n; i++) {
        for (int row = 0; row < 300; row++) {
            for (int column = 0; column < 1000; column++) {
                x = (x * 1103515245 + 12345) % 2147483648;
                table[row][column] += x % 1000;
            }
        }
    }
    for (int row = 0; row < 300; row++) {
        for (int column = 0; column < 1000; column++) {
            total = (total * 31 + table[row][column]) % 1000003;
        }
    }
    printf("%" PRId64 "\n", total);
    return 0;
}
