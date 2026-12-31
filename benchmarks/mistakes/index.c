#include <stdio.h>

int main(void) {
    int grades[] = {90, 80, 70};
    int total = 0;
    for (int i = 0; i <= 3; i++) {
        total += grades[i];
    }
    printf("%d\n", total);
    return 0;
}
