def main():
    n = int(input())
    words = ["العلم", "نور", "والجهل", "ظلام", "ومن", "طلب", "العلا", "سهر", "الليالي", "بغداد", "طرابلس"]
    total = 0
    for i in range(1, n + 1):
        wanted = words[i % 11]
        for word in words:
            if word == wanted:
                total += 1
            else:
                total += len(word)
    print(total)

main()
