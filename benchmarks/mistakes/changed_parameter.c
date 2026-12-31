#include <stdio.h>

void clear_first(int values[]) {
    values[0] = 0;
}

int main(void) {
    int grades[] = {5, 6};
    clear_first(grades);
    printf("%d\n", grades[0]);
    return 0;
}
