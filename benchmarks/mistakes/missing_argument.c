#include <stdio.h>

int area(int length, int width) {
    return length * width;
}

int main(void) {
    printf("start\n");
    printf("%d\n", area(5));
    return 0;
}
