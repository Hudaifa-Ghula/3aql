class Account:
    def __init__(self, changes, balance):
        self.changes = changes
        self._balance = 0
        self.balance = balance

    @property
    def balance(self):
        return self._balance

    @balance.setter
    def balance(self, value):
        if value >= 0:
            self._balance = value


def main():
    n = int(input())
    account = Account(0, 1000)
    x = 1
    for _ in range(n):
        x = (x * 1103515245 + 12345) % 2147483648
        account.balance += x % 201 - 100
        account.changes += 1
    print(account.balance, account.changes)

main()
