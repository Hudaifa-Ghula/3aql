#include <stdio.h>

int main(void) {
    long long result = 1;
    for (int i = 1; i <= 25; i++) {
        result = result * i;
    }
    printf("%lld\n", result);
    return 0;
}
