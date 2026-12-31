import sys


def main():
    n = int(input())
    sys.stdout.write("".join([f"السطر {i}\n" for i in range(1, n + 1)]))


main()
