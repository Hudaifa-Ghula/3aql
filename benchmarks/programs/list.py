def main():
    n = int(input())
    values = [0] * 1000
    x = 1
    for i in range(1000):
        x = (x * 1103515245 + 12345) % 2147483648
        values[i] = x % 1000
    total = 0
    for i in range(1, n + 1):
        for value in values:
            total += value
        values[i % 1000] = total % 1000
    print(total)

main()
