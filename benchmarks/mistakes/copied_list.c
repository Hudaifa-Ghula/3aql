#include <stdio.h>

int main(void) {
    int original[] = {1, 2, 3};
    int *copy = original;
    copy[0] = 9;
    printf("%d\n", original[0]);
    return 0;
}
