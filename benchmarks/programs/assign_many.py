def main():
    n = int(input())
    values = [0] * 1000
    x = 1
    for i in range(1000):
        x = (x * 1103515245 + 12345) % 2147483648
        values[i] = x % 1000
    total = 0
    for _ in range(n):
        x = (x * 1103515245 + 12345) % 2147483648
        copy = values.copy()
        for i in range(1000):
            copy[i] += x % 7
        total += copy[x % 1000]
    print(total + values[5])

main()
