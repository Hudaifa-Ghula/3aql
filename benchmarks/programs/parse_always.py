def main():
    n = int(input())
    values = [input() for _ in range(1000)]
    total = 0
    for i in range(1, n + 1):
        for value in values:
            total += int(value) % (i + 7)
    print(total)

main()
