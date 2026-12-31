def main():
    n = int(input())
    table = [[0] * 1000 for _ in range(300)]
    x = 1
    total = 0
    for _ in range(n):
        for row in range(300):
            for column in range(1000):
                x = (x * 1103515245 + 12345) % 2147483648
                table[row][column] += x % 1000
    for line in table:
        for value in line:
            total = (total * 31 + value) % 1000003
    print(total)

main()
