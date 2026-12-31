#include <inttypes.h>
#include <stdio.h>

/* The number of characters in correct UTF-8. */
static int64_t letters(const char *text) {
    int64_t count = 0;
    for (; *text != 0; text++) {
        count += (*text & 0xC0) != 0x80;
    }
    return count;
}

int main(void) {
    int64_t n;
    if (scanf("%" SCNd64, &n) != 1) {
        return 1;
    }
    int64_t total = 0;
    for (int64_t i = 1; i <= n; i++) {
        /* Two numbers of at most 20 digits, and 43 bytes of text. */
        char line[100];
        snprintf(line, sizeof line, "الطالب %" PRId64 " حصل على %" PRId64 " درجة", i, i % 100);
        total += letters(line);
    }
    printf("%" PRId64 "\n", total);
    return 0;
}
