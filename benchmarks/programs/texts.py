def main():
    n = int(input())
    total = 0
    for i in range(1, n + 1):
        line = f"الطالب {i} حصل على {i % 100} درجة"
        total += len(line)
    print(total)

main()
