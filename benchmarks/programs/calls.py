def tak(a, b, c):
    if b >= a:
        return c
    return tak(tak(a - 1, b, c), tak(b - 1, c, a), tak(c - 1, a, b))


def main():
    n = int(input())
    print(tak(3 * n, 2 * n, n))

main()
