#include <stdio.h>

const char *describe(int grade) {
    if (grade >= 50) {
        return "pass";
    }
}

int main(void) {
    printf("%s\n", describe(20));
    return 0;
}
