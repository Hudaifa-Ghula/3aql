#include <stdio.h>

int count(int x) {
    return count(x + 1) + 1;
}

int main(void) {
    printf("%d\n", count(1));
    return 0;
}
