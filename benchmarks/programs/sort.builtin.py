def main():
    n = int(input())
    values = [0] * 1000
    x = 1
    total = 0
    for _ in range(n):
        for i in range(1000):
            x = (x * 1103515245 + 12345) % 2147483648
            values[i] = x % 1000
        values.sort()
        total += values[0] + values[500] * 3 + values[999] * 7
    print(total)

main()
