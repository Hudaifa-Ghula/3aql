#include <stdio.h>

int main(void) {
    char word[20];
    scanf("%19s", word);
    if (word == "نعم") {
        printf("متفقان\n");
    } else {
        printf("مختلفان\n");
    }
    return 0;
}
