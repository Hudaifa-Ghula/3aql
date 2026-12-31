def main():
    n = int(input())
    x = 1
    total = 0
    for _ in range(n):
        x = (x * 1103515245 + 12345) % 2147483648
        if x % 3 == 0:
            total += x % 1000
        else:
            total = total - 1
    print(total)

main()
