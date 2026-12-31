def main():
    n = int(input())
    total = 0
    for row in range(n):
        for column in range(n):
            a = 3.0 * column / n - 2.0
            b = 2.0 * row / n - 1.0
            x = 0.0
            y = 0.0
            rounds = 0
            while rounds < 50 and x * x + y * y <= 4.0:
                following = x * x - y * y + a
                y = 2.0 * x * y + b
                x = following
                rounds += 1
            total += rounds
    print(total)

main()
