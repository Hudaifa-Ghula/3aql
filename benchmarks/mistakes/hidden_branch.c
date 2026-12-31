#include <stdio.h>

int main(void) {
    int grade = 90;
    if (grade < 50) {
        printf("missing %s\n", 50 - grade);
    } else {
        printf("ناجح\n");
    }
    return 0;
}
