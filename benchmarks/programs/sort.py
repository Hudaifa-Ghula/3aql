def sort(values):
    for i in range(1, len(values)):
        current = values[i]
        place = i
        while place > 0 and values[place - 1] > current:
            values[place] = values[place - 1]
            place = place - 1
        values[place] = current


def main():
    n = int(input())
    values = [0] * 1000
    x = 1
    total = 0
    for _ in range(n):
        for i in range(1000):
            x = (x * 1103515245 + 12345) % 2147483648
            values[i] = x % 1000
        sort(values)
        total += values[0] + values[500] * 3 + values[999] * 7
    print(total)

main()
