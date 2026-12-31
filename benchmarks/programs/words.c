#include <inttypes.h>
#include <stdio.h>
#include <string.h>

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
    const char *words[] = {"العلم", "نور", "والجهل", "ظلام", "ومن", "طلب", "العلا", "سهر", "الليالي", "بغداد", "طرابلس"};
    int64_t total = 0;
    for (int64_t i = 1; i <= n; i++) {
        const char *wanted = words[i % 11];
        for (int j = 0; j < 11; j++) {
            if (strcmp(words[j], wanted) == 0) {
                total += 1;
            } else {
                total += letters(words[j]);
            }
        }
    }
    printf("%" PRId64 "\n", total);
    return 0;
}
