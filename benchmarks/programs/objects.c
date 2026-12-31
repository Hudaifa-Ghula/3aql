#include <inttypes.h>
#include <stdio.h>

struct account {
    int64_t changes;
    int64_t balance;
};

static void set_balance(struct account *account, int64_t value) {
    if (value >= 0) {
        account->balance = value;
    }
}

int main(void) {
    int64_t n;
    if (scanf("%" SCNd64, &n) != 1) {
        return 1;
    }
    struct account account = {0, 1000};
    int64_t x = 1;
    for (int64_t i = 0; i < n; i++) {
        x = (x * 1103515245 + 12345) % 2147483648;
        set_balance(&account, account.balance + x % 201 - 100);
        account.changes += 1;
    }
    printf("%" PRId64 " %" PRId64 "\n", account.balance, account.changes);
    return 0;
}
