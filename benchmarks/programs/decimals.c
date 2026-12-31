#include <inttypes.h>
#include <stdio.h>

int main(void) {
    int64_t n;
    if (scanf("%" SCNd64, &n) != 1) {
        return 1;
    }
    int64_t total = 0;
    for (int64_t row = 0; row < n; row++) {
        for (int64_t column = 0; column < n; column++) {
            double a = 3.0 * column / n - 2.0;
            double b = 2.0 * row / n - 1.0;
            double x = 0.0;
            double y = 0.0;
            int64_t rounds = 0;
            while (rounds < 50 && x * x + y * y <= 4.0) {
                double following = x * x - y * y + a;
                y = 2.0 * x * y + b;
                x = following;
                rounds += 1;
            }
            total += rounds;
        }
    }
    printf("%" PRId64 "\n", total);
    return 0;
}
